//! The state every route shares, the settings routes of the bot, and how a
//! chart sent in a request is read.
//!
//! The routes that score a chart, decide a day or forecast an exit are
//! WITHHELD FROM THE PUBLIC SOURCE (see [`crate::withheld`]). The one of them
//! the published web app calls is still routed, and answers that it is not
//! part of this source.
use crate::{
    ephemeris::{self, Chart},
    exchange::Info,
    model::{Selection, Sizing, Strategy, valid_coin},
    security::{ApiError, Auth, Principal, strict},
    state::{self, Store},
    strategy::Scorers,
};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Extension, Request, State},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::Semaphore;
#[derive(Clone)]
pub struct AppState {
    pub auth: Arc<Auth>,
    pub store: Arc<dyn Store>,
    pub scorers: Arc<Scorers>,
    pub info: Info,
    pub cpu: Arc<Semaphore>,
}
/// The longest a request waits for one of the `cpu` slots. Past it the
/// request is answered "unavailable" at once instead of queueing until the
/// edge gives up on it.
pub const CPU_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
/// The longest trading work waits for a CPU slot. Page traffic never takes
/// trading work's own slot, so trading work only ever waits behind other
/// trading work; the bound still leaves time within the request deadline.
pub const TRADING_WAIT: std::time::Duration = std::time::Duration::from_secs(20);
impl AppState {
    /// One of the slots CPU-bound work runs in, after waiting at most
    /// [`CPU_WAIT`] for it; `None` when none came free in time.
    pub async fn cpu_permit(&self) -> Option<tokio::sync::OwnedSemaphorePermit> {
        let waiting = self.cpu.clone().acquire_owned();
        tokio::time::timeout(CPU_WAIT, waiting).await.ok()?.ok()
    }
    /// A CPU slot for trading work.
    ///
    /// Trading work has a slot of its own that nothing else takes, and it
    /// also takes one of the shared `cpu` slots when that comes free first.
    /// So page traffic can hold every shared slot without making trading
    /// work wait, let alone fail. Waits at most [`TRADING_WAIT`].
    pub async fn trading_permit(&self) -> Option<tokio::sync::OwnedSemaphorePermit> {
        let own = self.scorers.trading_slot.clone();
        let shared = self.cpu.clone();
        let waiting = async move {
            tokio::select! {
                biased;
                permit = own.acquire_owned() => permit.ok(),
                permit = shared.acquire_owned() => permit.ok(),
            }
        };
        tokio::time::timeout(TRADING_WAIT, waiting)
            .await
            .ok()
            .flatten()
    }
}
pub fn platform_core_router(state: AppState) -> Router {
    Router::new()
        .route(
            "/api/bot-internal/strategy",
            get(get_strategy).post(set_strategy),
        )
        .route(
            "/api/bot-internal/position-sizing",
            get(get_sizing).post(set_sizing),
        )
        .route_layer(middleware::from_fn_with_state(state.clone(), auth))
        .with_state(state)
}
pub fn router(state: AppState) -> Router {
    let protected = Router::new()
        .route(
            "/api/bot-internal/strategy",
            get(get_strategy).post(set_strategy),
        )
        .route(
            "/api/bot-internal/position-sizing",
            get(get_sizing).post(set_sizing),
        )
        .route(
            "/api/bot-internal/my-signals",
            get(crate::withheld::response),
        )
        .route_layer(middleware::from_fn_with_state(state.clone(), auth));
    Router::new()
        .route("/health", get(|| async { Json(json!({"ok":true})) }))
        .merge(protected)
        .fallback(|| async { (StatusCode::NOT_FOUND, Json(json!({"error":"Not found"}))) })
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(middleware::from_fn(headers))
        .with_state(state)
}
async fn headers(req: Request, next: Next) -> Response {
    let mut response = next.run(req).await;
    response.headers_mut().insert(
        "cache-control",
        const { HeaderValue::from_static("private, no-store") },
    );
    response.headers_mut().insert(
        "x-content-type-options",
        const { HeaderValue::from_static("nosniff") },
    );
    response
}
async fn auth(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    // Behind the platform guard the request is already authenticated and
    // counted against its caller's quota; only a standalone router does it here.
    if req.extensions().get::<Principal>().is_some() {
        return next.run(req).await;
    }
    match state.auth.authenticate(req.headers()) {
        Ok(p) => {
            req.extensions_mut().insert(p);
            next.run(req).await
        }
        Err(e) => e.into_response(),
    }
}
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UserQuery {
    user_id: Option<String>,
    coins: Option<String>,
}
async fn get_strategy(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    strict::Query(q): strict::Query<UserQuery>,
) -> Result<Json<Value>, ApiError> {
    let user = p.user(q.user_id.as_deref())?;
    let selection: Selection = state::read(s.store.as_ref(), &format!("strategy:{user}"))
        .await
        .map_err(|_| ApiError::Unavailable)?
        .unwrap_or_default();
    Ok(Json(json!({"success":true,"mode":selection.mode})))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StrategyBody {
    mode: Strategy,
    user_id: Option<String>,
}
async fn set_strategy(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    strict::Json(b): strict::Json<StrategyBody>,
) -> Result<Json<Value>, ApiError> {
    let user = p.user(b.user_id.as_deref())?;
    let lease = state::Lease::acquire(s.store.clone(), format!("account:{user}"), 600000)
        .await
        .map_err(|_| ApiError::Unavailable)?
        .ok_or(ApiError::Unavailable)?;
    let selection = Selection {
        mode: b.mode,
        revision: uuid::Uuid::new_v4().to_string(),
    };
    s.store
        .delete(&format!("native-exits:{user}"))
        .await
        .map_err(|_| ApiError::Unavailable)?;
    let key = format!("strategy:{user}");
    state::write(s.store.as_ref(), &key, &selection, 0)
        .await
        .map_err(|_| ApiError::Unavailable)?;
    let confirmed: Selection = state::read(s.store.as_ref(), &key)
        .await
        .map_err(|_| ApiError::Unavailable)?
        .ok_or(ApiError::Unavailable)?;
    if confirmed.revision != selection.revision {
        return Err(ApiError::Unavailable);
    }
    lease.release().await.map_err(|_| ApiError::Unavailable)?;
    Ok(Json(json!({"success":true,"mode":selection.mode})))
}
async fn get_sizing(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    strict::Query(q): strict::Query<UserQuery>,
) -> Result<Json<Value>, ApiError> {
    let user = p.user(q.user_id.as_deref())?;
    let sizing: Sizing = state::read(s.store.as_ref(), &format!("sizing:{user}"))
        .await
        .map_err(|_| ApiError::Unavailable)?
        .unwrap_or_default();
    Ok(Json(json!({"success":true,"sizing":sizing})))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SizingBody {
    user_id: Option<String>,
    budget: Option<f64>,
    coin: Option<String>,
    scale: Option<f64>,
}
async fn set_sizing(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    strict::Json(b): strict::Json<SizingBody>,
) -> Result<Json<Value>, ApiError> {
    let user = p.user(b.user_id.as_deref())?;
    let account_lease = state::Lease::acquire(s.store.clone(), format!("account:{user}"), 600000)
        .await
        .map_err(|_| ApiError::Unavailable)?
        .ok_or(ApiError::Unavailable)?;
    let key = format!("sizing:{user}");
    let lock = format!("settings:{user}");
    let owner = uuid::Uuid::new_v4().to_string();
    if !s
        .store
        .lease(&lock, &owner, 15_000)
        .await
        .map_err(|_| ApiError::Unavailable)?
    {
        return Err(ApiError::Unavailable);
    }
    let result = async {
        let mut sizing: Sizing = state::read(s.store.as_ref(), &key)
            .await
            .map_err(|_| ApiError::Unavailable)?
            .unwrap_or_default();
        if let Some(budget) = b.budget {
            if !budget.is_finite() || budget <= 0. {
                return Err(ApiError::Invalid);
            }
            sizing.budget = Some(budget.clamp(0.1, 1.));
        } else {
            if b.scale.is_some_and(|v| !v.is_finite() || v <= 0.) {
                return Err(ApiError::Invalid);
            }
            let scale = b.scale.map(|v| v.clamp(0.02, 0.5));
            if let Some(coin) = b.coin {
                let coin = coin.to_uppercase();
                if !valid_coin(&coin) {
                    return Err(ApiError::Invalid);
                }
                if scale.is_none() {
                    sizing.per_coin.remove(&coin);
                } else {
                    sizing.per_coin.insert(coin, scale);
                }
            } else {
                sizing.default = scale;
            }
        }
        if !sizing.validate() {
            return Err(ApiError::Invalid);
        }
        state::write(s.store.as_ref(), &key, &sizing, 0)
            .await
            .map_err(|_| ApiError::Unavailable)?;
        let confirmed: Value = s
            .store
            .get(&key)
            .await
            .map_err(|_| ApiError::Unavailable)?
            .ok_or(ApiError::Unavailable)?;
        if confirmed != serde_json::to_value(&sizing).map_err(|_| ApiError::Unavailable)? {
            return Err(ApiError::Unavailable);
        }
        Ok(Json(json!({"success":true,"sizing":sizing})))
    }
    .await;
    s.store
        .release(&lock, &owner)
        .await
        .map_err(|_| ApiError::Unavailable)?;
    account_lease
        .release()
        .await
        .map_err(|_| ApiError::Unavailable)?;
    result
}
/// A chart as a request carries it: the fields of the chart this service
/// builds (`ephemeris::chart`, which the natal-chart route returns) and of the
/// TypeScript reference's chart, and nothing else. `Chart` keeps its planets
/// in a flattened map, which takes any further key whose value looks like a
/// planet for a planet, and serde cannot refuse unknown fields beside a
/// flattened one. Requests read a chart through this type instead, so a chart
/// field the server does not read is refused like any other.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ChartInput {
    sun: PlanetInput,
    moon: PlanetInput,
    mercury: PlanetInput,
    venus: PlanetInput,
    mars: PlanetInput,
    jupiter: PlanetInput,
    saturn: PlanetInput,
    uranus: PlanetInput,
    neptune: PlanetInput,
    pluto: PlanetInput,
    ascendant: f64,
    midheaven: f64,
    house_cusps: Vec<f64>,
    aspects: Vec<AspectInput>,
    houses: Vec<HouseInput>,
    birth_latitude: f64,
    birth_longitude: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlanetInput {
    name: String,
    symbol: String,
    longitude: f64,
    sign: String,
    sign_symbol: String,
    degree: f64,
    minute: f64,
    house: usize,
    retrograde: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AspectInput {
    planet1: String,
    planet2: String,
    #[serde(rename = "type")]
    kind: String,
    angle: f64,
    orb: f64,
    symbol: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HouseInput {
    number: u32,
    sign: String,
    sign_symbol: String,
    degree: f64,
    cusp: f64,
    planets: Vec<PlanetInput>,
}
impl From<PlanetInput> for ephemeris::Planet {
    fn from(p: PlanetInput) -> Self {
        Self {
            name: p.name,
            symbol: p.symbol,
            longitude: p.longitude,
            sign: p.sign,
            sign_symbol: p.sign_symbol,
            degree: p.degree,
            minute: p.minute,
            house: p.house,
            retrograde: p.retrograde,
        }
    }
}
impl From<ChartInput> for Chart {
    fn from(c: ChartInput) -> Self {
        let planets = [
            c.sun, c.moon, c.mercury, c.venus, c.mars, c.jupiter, c.saturn, c.uranus, c.neptune,
            c.pluto,
        ];
        let houses = c.houses.into_iter().map(|h| {
            let planets: Vec<ephemeris::Planet> = h.planets.into_iter().map(Into::into).collect();
            json!({"number":h.number,"sign":h.sign,"signSymbol":h.sign_symbol,"degree":h.degree,"cusp":h.cusp,"planets":planets})
        });
        let aspects = c.aspects.into_iter().map(|a| ephemeris::Aspect {
            planet1: a.planet1,
            planet2: a.planet2,
            kind: a.kind,
            angle: a.angle,
            orb: a.orb,
            symbol: a.symbol,
        });
        Self {
            // Keyed as a deserialized chart keys them: by the field's name.
            planets: ephemeris::PLANETS
                .iter()
                .zip(planets)
                .map(|(name, planet)| (name.to_lowercase(), planet.into()))
                .collect(),
            ascendant: c.ascendant,
            midheaven: c.midheaven,
            house_cusps: c.house_cusps,
            aspects: aspects.collect(),
            houses: houses.collect(),
            birth_latitude: c.birth_latitude,
            birth_longitude: c.birth_longitude,
            true_node: None,
        }
    }
}
/// The longest text a chart field may carry: a planet or sign name, an aspect
/// name or a symbol is at most 11 bytes in every chart the reference or this
/// service builds.
const CHART_TEXT_BYTES: usize = 32;
impl PlanetInput {
    fn bounded(&self) -> bool {
        [&self.name, &self.symbol, &self.sign, &self.sign_symbol]
            .iter()
            .all(|text| text.len() <= CHART_TEXT_BYTES)
    }
}
impl ChartInput {
    /// Whether the chart has the size of a chart: short text everywhere, 12
    /// houses and cusps at most, at most every planet in a house, and no more
    /// aspects than `Chart::validate` accepts. Every request path that reads a
    /// chart reads it here, so this holds for all of them.
    fn bounded(&self) -> bool {
        let planets = [
            &self.sun,
            &self.moon,
            &self.mercury,
            &self.venus,
            &self.mars,
            &self.jupiter,
            &self.saturn,
            &self.uranus,
            &self.neptune,
            &self.pluto,
        ];
        planets.iter().all(|p| p.bounded())
            && self.house_cusps.len() <= 12
            && self.aspects.len() <= 200
            && self.aspects.iter().all(|a| {
                [&a.planet1, &a.planet2, &a.kind, &a.symbol]
                    .iter()
                    .all(|text| text.len() <= CHART_TEXT_BYTES)
            })
            && self.houses.len() <= 12
            && self.houses.iter().all(|h| {
                h.sign.len() <= CHART_TEXT_BYTES
                    && h.sign_symbol.len() <= CHART_TEXT_BYTES
                    && h.planets.len() <= ephemeris::PLANETS.len()
                    && h.planets.iter().all(PlanetInput::bounded)
            })
    }
}
fn bounded<E: serde::de::Error>(chart: ChartInput) -> Result<Chart, E> {
    if chart.bounded() {
        Ok(Chart::from(chart))
    } else {
        Err(E::custom("chart larger than a chart"))
    }
}
/// A request's chart, read through `ChartInput` and its size bounds.
pub(crate) fn chart_input<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Chart, D::Error> {
    bounded(ChartInput::deserialize(d)?)
}
/// A request's chart that may be left out or `null`. The field also needs
/// `#[serde(default)]`.
pub(crate) fn optional_chart_input<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Chart>, D::Error> {
    Option::<ChartInput>::deserialize(d)?
        .map(bounded)
        .transpose()
}
