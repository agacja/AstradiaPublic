//! What the sky is doing now, and the routes of a member's own sky.
//!
//! Two routes of the private source are WITHHELD FROM THE PUBLIC SOURCE (see
//! [`crate::withheld`]): the personal calendar, and the score of a chart
//! against a listed asset. The first is still routed, because a page calls
//! it, and answers that it is not part of the public source.
use super::{Error, Platform, Result, signals};
use crate::{
    display::celestial,
    ephemeris::{self as eph, Chart},
    flight,
    security::strict,
};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, HeaderValue, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    future::Future,
    sync::{Arc, LazyLock},
    time::Duration,
};
pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/astrology/eclipse", get(eclipse))
        .route("/api/astrology/retrogrades", get(retrogrades))
        .route("/api/astrology/lunar-nodes", get(nodes))
        .route("/api/astrology/global", get(global))
        .route("/api/astrology/current-transits", get(current))
        .route("/api/astrology/moon-phase", get(moon))
        .route("/api/astrology/synastry-aspects", post(synastry_aspects))
        .route(
            "/api/astrology/personal-calendar",
            get(crate::withheld::response),
        )
        .route(
            "/api/astrology/astrocartography-interpretations",
            get(cartography),
        )
}
pub async fn compute<F>(s: &Platform, f: F) -> Result<Json<Value>>
where
    F: FnOnce() -> anyhow::Result<Value> + Send + 'static,
{
    let permit = s
        .core
        .cpu
        .clone()
        .try_acquire_owned()
        .map_err(|_| Error::RateLimited)?;
    let v = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        f()
    })
    .await
    .map_err(|_| Error::Unavailable)?
    .map_err(|_| Error::Unavailable)?;
    Ok(Json(v))
}

/// A public fact about the sky, as every caller of the same minute is shown
/// it: the value, and the same value already written out as the reply.
#[derive(Clone, Debug)]
pub struct Shown {
    pub value: Arc<Value>,
    body: axum::body::Bytes,
}
/// Set on a reply that is the same for everyone and may be kept by browsers
/// and by a cache in front of this service: `response_headers` then leaves
/// its caching rule in place instead of writing `private, no-store`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SharedCaching;
/// How long such a reply may be handed out again without asking. The answer
/// itself changes once a minute.
const SHARED_CACHING: HeaderValue = HeaderValue::from_static("public, max-age=30");
impl IntoResponse for Shown {
    fn into_response(self) -> Response {
        let mut response = Response::new(axum::body::Body::from(self.body));
        let headers = response.headers_mut();
        headers.insert(
            header::CONTENT_TYPE,
            const { HeaderValue::from_static("application/json") },
        );
        headers.insert(header::CACHE_CONTROL, SHARED_CACHING);
        response.extensions_mut().insert(SharedCaching);
        response
    }
}
/// Why a minute's answer could not be had: every CPU slot for pages was
/// taken, or the calculation itself failed. Nothing more is passed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lapse {
    Busy,
    Failed,
}
/// The answers kept, by what was asked and the minute it was asked in.
type Minutes = flight::Cached<(&'static str, i64), Shown, Lapse>;
/// An answer is kept through its own minute and the one after it, when it is
/// what is shown if that next minute cannot be calculated.
const SHOWN_FOR: Duration = Duration::from_secs(150);
static SHOWN: LazyLock<Minutes> = LazyLock::new(|| flight::Cached::new(SHOWN_FOR, 64));

/// What `name` answers in `minute`: calculated by `work` for the start of
/// that minute if nobody has asked yet, and otherwise the answer already
/// held. However many callers ask, a minute is calculated once.
///
/// When a minute cannot be calculated (no CPU slot free, the astronomy
/// service not answering) the minute before is shown instead. The sky a
/// minute ago is the same to every digit these answers show, so a caller is
/// better served by it than by an error. After two such minutes there is
/// nothing recent left, and the caller is told what a caller of a busy or
/// failing page has always been told: 429 for busy, 503 for failing.
async fn shown<W, Fut>(kept: &Minutes, name: &'static str, minute: i64, work: W) -> Result<Shown>
where
    W: FnOnce(DateTime<Utc>) -> Fut,
    Fut: Future<Output = std::result::Result<Value, Lapse>>,
{
    let fresh = kept
        .get((name, minute), || async move {
            let start = minute.checked_mul(60).ok_or(Lapse::Failed)?;
            let at = DateTime::from_timestamp(start, 0).ok_or(Lapse::Failed)?;
            let value = work(at).await?;
            let body = serde_json::to_vec(&value).map_err(|_| Lapse::Failed)?;
            Ok(Shown {
                value: Arc::new(value),
                body: body.into(),
            })
        })
        .await;
    let lapse = match fresh {
        Ok(shown) => return Ok(shown),
        Err(lapse) => lapse,
    };
    let before = match minute.checked_sub(1) {
        Some(before) => kept.get((name, before), || async { Err(lapse) }).await,
        None => Err(lapse),
    };
    before.map_err(|lapse| match lapse {
        Lapse::Busy => Error::RateLimited,
        Lapse::Failed => Error::Unavailable,
    })
}
/// A public answer that depends on nothing but the time. It is calculated
/// once a minute, for the minute's start, and every caller of that minute is
/// handed the same reply: asking costs a lookup, whoever asks and however
/// often, so these routes need no count of their callers and cannot be used
/// to spend the astronomy service's requests or the CPU slots.
///
/// The one calculation takes a page CPU slot only if one is free. It never
/// waits for one: while the slots are taken, callers are shown the minute
/// before, and the first caller to find a slot free calculates this one.
pub async fn published<F>(s: &Platform, name: &'static str, f: F) -> Result<Shown>
where
    F: FnOnce(DateTime<Utc>) -> anyhow::Result<Value> + Send + 'static,
{
    let minute = Utc::now().timestamp().div_euclid(60);
    shown(&SHOWN, name, minute, |at| async move {
        let slots = s.core.cpu.clone();
        let permit = slots.try_acquire_owned().map_err(|_| Lapse::Busy)?;
        let calculated = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            f(at)
        });
        match calculated.await {
            Ok(Ok(value)) => Ok(value),
            _ => Err(Lapse::Failed),
        }
    })
    .await
}
async fn eclipse(State(s): State<Platform>) -> Result<Shown> {
    published(&s, "eclipse", |at| {
        Ok(json!({"success":true,"eclipse":celestial::eclipse(at)?}))
    })
    .await
}
async fn retrogrades(State(s): State<Platform>) -> Result<Shown> {
    published(&s, "retrogrades", |at| {
        let r = celestial::retrogrades(at)?;
        let active = r
            .iter()
            .filter(|r| r["isRetrograde"] == true)
            .map(|r| r["planet"].clone())
            .collect::<Vec<_>>();
        Ok(json!({"success":true,"retrogrades":r,"activeRetrogrades":active}))
    })
    .await
}
async fn nodes(State(s): State<Platform>) -> Result<Shown> {
    published(&s, "lunar-nodes", |at| {
        Ok(json!({"success":true,"lunarNodes":celestial::nodes(at)?}))
    })
    .await
}
async fn global(State(s): State<Platform>) -> Result<Shown> {
    published(&s,"global",|at|{let e=celestial::eclipse(at)?;let r=celestial::retrogrades(at)?;let n=celestial::nodes(at)?;Ok(json!({"success":true,"global":{"eclipse":e,"retrogrades":r.iter().filter(|r|r["isRetrograde"]==true).map(|r|r["planet"].clone()).collect::<Vec<_>>(),"lunarNodes":{"northNode":n["northNode"]["sign"],"southNode":n["southNode"]["sign"]},"timestamp":at}}))}).await
}
async fn current(State(s): State<Platform>) -> Result<Shown> {
    published(&s,"current-transits",|at|{let c=eph::chart(at,0.,0.)?;let e=celestial::eclipse(at)?;let n=celestial::nodes(at)?;let transits=eph::PLANETS.iter().filter_map(|name|{let p=c.planet(name)?;Some(json!({"planet":p.name,"symbol":p.symbol,"currentSign":p.sign,"signSymbol":p.sign_symbol,"currentDegree":p.degree,"longitude":p.longitude,"retrograde":p.retrograde}))}).collect::<Vec<_>>();let retro=transits.iter().filter(|p|p["retrograde"]==true).map(|p|p["planet"].clone()).collect::<Vec<_>>();Ok(json!({"success":true,"transits":transits,"globalContext":{"activeRetrogrades":retro,"isEclipseSeason":e["isEclipseSeason"],"eclipseProximity":e["proximity"],"lunarNodesSign":n["northNode"]["sign"]}}))}).await
}
async fn moon(State(s): State<Platform>) -> Result<Shown> {
    published(&s,"moon-phase",|at|{let m=celestial::moon(&eph::sky(at)?);let angle=m["angle"].as_f64().unwrap_or(0.);let i=(angle/45.) as usize;let names=["New Moon","Waxing Crescent","First Quarter","Waxing Gibbous","Full Moon","Waning Gibbous","Last Quarter","Waning Crescent"];let emoji=["🌑","🌒","🌓","🌔","🌕","🌖","🌗","🌘"];let descriptions=["New beginnings.","Growth phase.","Decision point.","Refinement phase.","Peak illumination.","Dissemination phase.","Re-evaluation phase.","Rest and reset."];Ok(json!({"success":true,"moonPhase":{"phase":eph::round(angle).to_string(),"phaseName":names[i],"illumination":m["illumination"],"emoji":emoji[i],"description":descriptions[i],"tradingAdvice":"Lunar phase is context for the experimental model, not a standalone order signal."}}))}).await
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Synastry {
    #[serde(deserialize_with = "crate::api::chart_input")]
    chart1: Chart,
    #[serde(deserialize_with = "crate::api::chart_input")]
    chart2: Chart,
    chart2_label: Option<String>,
}
async fn synastry_aspects(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Synastry>,
) -> Result<Json<Value>> {
    s.user_id(&h)?;
    b.chart1.validate().map_err(|_| Error::Invalid)?;
    b.chart2.validate().map_err(|_| Error::Invalid)?;
    let label = b.chart2_label.unwrap_or_else(|| "Chart 2".into());
    if label.len() > 100 {
        return Err(Error::Invalid);
    }
    Ok(Json(
        json!({"success":true,"aspects":celestial::synastry(&b.chart1,&b.chart2,&label)}),
    ))
}
async fn cartography(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    let u = s.db.user(&id).await?.ok_or(Error::Unauthorized)?;
    let (birth, lat, lon) = signals::parse_birth(&u).ok_or(Error::Invalid)?;
    compute(&s, move || {
        Ok(crate::display::cartography::all(&eph::chart(
            birth, lat, lon,
        )?))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::atomic::{AtomicUsize, Ordering};

    fn minutes() -> Minutes {
        flight::Cached::new(SHOWN_FOR, 64)
    }
    /// An answer that counts how often it was calculated and says for when.
    async fn counted(
        kept: &Minutes,
        name: &'static str,
        minute: i64,
        calls: &AtomicUsize,
    ) -> Result<Shown> {
        shown(kept, name, minute, |at| async move {
            calls.fetch_add(1, Ordering::SeqCst);
            tokio::task::yield_now().await;
            Ok(json!({"at": at.timestamp()}))
        })
        .await
    }

    #[tokio::test]
    async fn a_minute_is_calculated_once_however_many_callers_ask() {
        let (kept, calls) = (minutes(), AtomicUsize::new(0));
        let ask = || counted(&kept, "moon-phase", 100, &calls);
        let (a, b, c) = tokio::join!(ask(), ask(), ask());
        for answer in [a, b, c] {
            // Calculated for the start of the minute, not for when it was asked.
            assert_eq!(answer.unwrap().value["at"], 6_000);
        }
        for _ in 0..1_000 {
            ask().await.unwrap();
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        // The next minute is a new calculation, and so is another answer.
        counted(&kept, "moon-phase", 101, &calls).await.unwrap();
        counted(&kept, "eclipse", 100, &calls).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn a_minute_that_cannot_be_calculated_is_answered_with_the_one_before() {
        let kept = minutes();
        let failing = |minute| {
            shown(&kept, "moon-phase", minute, |_| async {
                Err(Lapse::Failed)
            })
        };
        // Nothing to fall back on yet.
        assert!(matches!(failing(100).await, Err(Error::Unavailable)));
        let good = shown(&kept, "moon-phase", 100, |_| async {
            Ok(json!({"minute":100}))
        });
        let good = good.await.unwrap();
        assert_eq!(failing(101).await.unwrap().value, good.value);
        // Two minutes in a row have nothing recent left to show.
        assert!(matches!(failing(102).await, Err(Error::Unavailable)));
        // A failure is not kept: the minute is calculated as soon as it can be.
        let healed = shown(&kept, "moon-phase", 101, |_| async {
            Ok(json!({"minute":101}))
        });
        assert_eq!(healed.await.unwrap().value["minute"], 101);
        // And another answer's minute is never shown in its place.
        assert!(matches!(
            shown(&kept, "eclipse", 101, |_| async { Err(Lapse::Failed) }).await,
            Err(Error::Unavailable)
        ));
    }

    #[tokio::test]
    async fn while_every_page_slot_is_taken_callers_are_shown_the_minute_before() {
        let kept = minutes();
        let busy = |minute| shown(&kept, "moon-phase", minute, |_| async { Err(Lapse::Busy) });
        // With nothing held yet a busy page is told so, as it always was.
        assert!(matches!(busy(100).await, Err(Error::RateLimited)));
        let good = shown(&kept, "moon-phase", 100, |_| async {
            Ok(json!({"minute":100}))
        });
        let good = good.await.unwrap();
        // Busy now: every caller still gets an answer, and none of them waits.
        for _ in 0..100 {
            assert_eq!(busy(101).await.unwrap().value, good.value);
        }
        // The first caller to find a slot free calculates the minute.
        let free = shown(&kept, "moon-phase", 101, |_| async {
            Ok(json!({"minute":101}))
        });
        assert_eq!(free.await.unwrap().value["minute"], 101);
        assert_eq!(busy(101).await.unwrap().value["minute"], 101);
    }

    #[tokio::test]
    async fn the_reply_is_the_calculated_answer_and_may_be_kept_by_caches() {
        let kept = minutes();
        let answer = shown(&kept, "moon-phase", 100, |_| async {
            Ok(json!({"success":true}))
        });
        let response = answer.await.unwrap().into_response();
        assert_eq!(response.headers()["cache-control"], "public, max-age=30");
        assert_eq!(response.headers()["content-type"], "application/json");
        assert!(response.extensions().get::<SharedCaching>().is_some());
        let body = axum::body::to_bytes(response.into_body(), 1024);
        assert_eq!(&body.await.unwrap()[..], br#"{"success":true}"#);
    }

    #[tokio::test]
    async fn only_a_shared_answer_keeps_a_public_caching_rule() {
        use tower::ServiceExt;
        let kept = minutes();
        let shared = shown(&kept, "moon-phase", 100, |_| async {
            Ok(json!({"success":true}))
        });
        let shared = shared.await.unwrap();
        let app = Router::new()
            .route("/shared", get(move || async move { shared }))
            .route(
                "/claimed",
                // A reply that only says it is public, without being one of
                // the shared answers, is still never stored.
                get(|| async { ([(header::CACHE_CONTROL, "public, max-age=30")], "{}") }),
            )
            .layer(axum::middleware::from_fn(crate::platform::response_headers));
        let rule = |path: &'static str| {
            let app = app.clone();
            async move {
                let request = axum::http::Request::get(path)
                    .body(axum::body::Body::empty())
                    .unwrap();
                let response = app.oneshot(request).await.unwrap();
                response.headers()["cache-control"].clone()
            }
        };
        assert_eq!(rule("/shared").await, "public, max-age=30");
        assert_eq!(rule("/claimed").await, "private, no-store");
    }
}
