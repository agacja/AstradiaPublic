//! Complete platform replacement is assembled here. Never forwards to Node.
mod access;
mod activity;
mod affiliate;
mod analysis;
mod apple;
mod arcana;
mod auth;
mod billing;
mod birthcards;
mod briefings;
mod challenge;
mod charts;
mod chinese;
mod coins;
mod compare;
mod comparison;
mod dayline;
mod db;
mod deletion;
mod durable;
mod financial;
mod forecasts;
pub mod hosting;
mod medical;
mod moderation;
mod operations;
mod oracle;
mod pages;
mod settings;
mod signal_log;
mod signals;
mod sky;
mod tarot;
mod totems;
mod upkeep;
mod wallet;
mod wellbeing;
mod wheel;
use crate::{api::AppState, vault::Vault};
use axum::{
    Json, Router,
    http::StatusCode,
    response::{IntoResponse, Response},
};
pub use db::{Database, User};
use serde_json::json;
use std::sync::Arc;
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("Invalid request")]
    Invalid,
    #[error("Authentication required")]
    Unauthorized,
    #[error("Access denied")]
    Forbidden,
    #[error("Astradia {0} is required for this feature")]
    SubscriptionRequired(access::Plan),
    #[error("Not found")]
    NotFound,
    #[error("Account already exists or conflicts with this identity")]
    Conflict,
    /// The account is held by the worker's cycle or by another request of the
    /// member's own. Nothing was done; the same request works a moment later.
    #[error("Your account is in the middle of a trade. Try again in a few seconds.")]
    AccountBusy,
    /// An order the member asked for was certainly not placed: it was stopped
    /// before it was sent, or the exchange answered that it refused it.
    #[error("The order was not placed. No position was opened or changed.")]
    OrderNotPlaced,
    /// An order that opens or adds was not placed because the service is
    /// holding all such orders back (`state::hold`). It is told apart from
    /// `OrderNotPlaced` so that the member learns it is not about their
    /// order, and says no more than that: not what holds them back, nor
    /// since when.
    #[error(
        "The order was not placed. Astradia is holding new positions back for now. You can still close open positions."
    )]
    NewPositionsHeld,
    /// Card checkout was asked for while a membership is running. A card
    /// subscription charges at once and then every month, so it starts only
    /// when nothing else is paid for.
    #[error("Your membership is still active. You can start paying by card once it has ended.")]
    MembershipActive,
    #[error("Too many requests")]
    RateLimited,
    #[error("Service unavailable")]
    Unavailable,
}
pub type Result<T> = std::result::Result<T, Error>;
/// What this process's background maintenance found: counts only. It is what
/// tells, from outside, whether the retired columns and the replaced table are
/// still there and whether they hold anything that was never moved.
static MAINTENANCE: std::sync::Mutex<Option<serde_json::Value>> = std::sync::Mutex::new(None);
/// The counts of the last maintenance run, or `null` before it has finished.
pub fn maintenance_report() -> serde_json::Value {
    let published = MAINTENANCE.lock();
    published
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .unwrap_or(serde_json::Value::Null)
}
/// How long after start the inventory is taken.
const MAINTENANCE_DELAY: std::time::Duration = std::time::Duration::from_secs(600);
impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        if e.as_database_error()
            .is_some_and(|d| d.is_unique_violation())
        {
            Self::Conflict
        } else {
            Self::Unavailable
        }
    }
}
impl From<crate::state::StateError> for Error {
    fn from(_: crate::state::StateError) -> Self {
        Self::Unavailable
    }
}
impl From<crate::security::ApiError> for Error {
    fn from(e: crate::security::ApiError) -> Self {
        match e {
            crate::security::ApiError::Unauthorized => Self::Unauthorized,
            crate::security::ApiError::Forbidden => Self::Forbidden,
            crate::security::ApiError::Invalid => Self::Invalid,
            crate::security::ApiError::RateLimited => Self::RateLimited,
            _ => Self::Unavailable,
        }
    }
}
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let status = match self {
            Self::Invalid => StatusCode::BAD_REQUEST,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::SubscriptionRequired(_) => StatusCode::PAYMENT_REQUIRED,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Conflict | Self::AccountBusy | Self::MembershipActive => StatusCode::CONFLICT,
            // The same status for both: a page that does not know the newer
            // code still reads it as an order that was not placed.
            Self::OrderNotPlaced | Self::NewPositionsHeld => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::RateLimited => StatusCode::TOO_MANY_REQUESTS,
        };
        let mut body = json!({"success":false,"error":self.to_string()});
        match self {
            Self::SubscriptionRequired(plan) => {
                body["code"] = "SUBSCRIPTION_REQUIRED".into();
                body["plan"] = plan.name().into();
            }
            Self::AccountBusy => body["code"] = "ACCOUNT_BUSY".into(),
            Self::OrderNotPlaced => body["code"] = "ORDER_NOT_PLACED".into(),
            Self::NewPositionsHeld => body["code"] = "NEW_POSITIONS_HELD".into(),
            Self::MembershipActive => body["code"] = "MEMBERSHIP_ACTIVE".into(),
            _ => {}
        }
        (status, Json(body)).into_response()
    }
}
/// A refusal the member can act on: a status, a stable code for the page and
/// a sentence for the person.
pub(crate) fn refused(status: StatusCode, code: &str, message: &str) -> Response {
    (
        status,
        Json(json!({"success":false,"code":code,"error":message})),
    )
        .into_response()
}
#[derive(Clone)]
pub struct Platform {
    pub core: AppState,
    pub db: Database,
    pub vault: Arc<Vault>,
    pub http: reqwest::Client,
}
impl Platform {
    /// The verified caller of a route behind `auth_guard`. The guard has
    /// already authenticated the request and counted it against the caller's
    /// quota exactly once; handlers re-verify the credential for their own
    /// authorization checks without counting it again.
    pub fn principal(&self, headers: &axum::http::HeaderMap) -> Result<crate::security::Principal> {
        Ok(self.core.auth.verify(headers)?)
    }
    /// Starts this process's background maintenance once. It must not delay
    /// startup or depend on a request. The one-off part drops the retired
    /// columns once nothing names them and takes the inventory; only counts
    /// are published. The hourly upkeep (`upkeep.rs`) does the database work
    /// that must not run on a request path, one instance at a time.
    pub fn start_maintenance(&self) {
        static STARTED: std::sync::Once = std::sync::Once::new();
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        STARTED.call_once(|| {
            let platform = self.clone();
            runtime.spawn(async move { platform.maintain().await });
            upkeep::start(&runtime, self.clone());
            signal_log::start(&runtime, self.db.pool.clone());
        });
    }
    async fn maintain(&self) {
        // Older instances of a rolling deploy have stopped by the time this runs.
        tokio::time::sleep(MAINTENANCE_DELAY).await;
        let mut report = serde_json::Map::new();
        // The columns and the table that were replaced are dropped once no
        // running code names them. This service stopped a release ago, and
        // any instance of that release has stopped by now. The social service
        // has to say so itself: if it is still on an older build, or does not
        // answer, nothing is dropped and the next start asks again.
        let retired = if hosting::social_released_legacy_columns(&self.http).await {
            match self.db.retire_legacy_schema().await {
                Ok(db::Retirement::Dropped) => {
                    tracing::info!(
                        target: "astradia::maintenance",
                        "Retired columns and the old briefings table were dropped"
                    );
                    "dropped"
                }
                Ok(db::Retirement::NothingLeft) => "nothing-left",
                Ok(db::Retirement::StillHolds(held)) => {
                    tracing::warn!(
                        target: "astradia::maintenance",
                        error_code = "retired_columns_still_hold_values",
                        held,
                        "A retired column holds values kept nowhere else; nothing was dropped"
                    );
                    "still-holds-values"
                }
                Err(_) => {
                    tracing::warn!(
                        target: "astradia::maintenance",
                        error_code = "retire_unavailable",
                        "Retired columns could not be dropped; tried again at the next start"
                    );
                    "failed"
                }
            }
        } else {
            "waiting-for-social-service"
        };
        report.insert("retired".into(), json!(retired));
        match self.db.legacy_inventory().await {
            Ok(inventory) => {
                report.insert("legacyValues".into(), inventory);
            }
            Err(_) => tracing::warn!(
                target: "astradia::maintenance",
                error_code = "legacy_inventory_unavailable",
                "Legacy inventory was not taken; it is taken again at the next start"
            ),
        }
        report.insert("finishedAt".into(), json!(chrono::Utc::now()));
        let published = MAINTENANCE.lock();
        *published.unwrap_or_else(std::sync::PoisonError::into_inner) = Some(report.into());
    }
    pub fn user_id(&self, headers: &axum::http::HeaderMap) -> Result<String> {
        match self.principal(headers)? {
            crate::security::Principal::User(id) => Ok(id),
            _ => Err(Error::Unauthorized),
        }
    }
}
/// How long a request that takes risk off an account (switching the bot off,
/// removing its key, closing or reducing a position, moving funds) waits for
/// the account when the worker's cycle or another request holds it. Any other
/// request does not wait.
pub(crate) const ACCOUNT_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
/// How often a waiting request asks for the account again.
const ACCOUNT_RETRY: std::time::Duration = std::time::Duration::from_millis(400);
/// The shared lease on one trading account. Asks again until `wait` has
/// passed, then gives up with `AccountBusy`: nothing was done.
async fn account_lease(
    store: Arc<dyn crate::state::Store>,
    id: &str,
    wait: std::time::Duration,
) -> Result<crate::state::Lease> {
    let give_up = tokio::time::Instant::now() + wait;
    loop {
        let lease = crate::state::Lease::acquire(store.clone(), format!("account:{id}"), 600000);
        if let Some(lease) = lease.await? {
            return Ok(lease);
        }
        if tokio::time::Instant::now() >= give_up {
            return Err(Error::AccountBusy);
        }
        tokio::time::sleep(ACCOUNT_RETRY).await;
    }
}
/// Runs work on one trading account under the shared account lease, detached
/// from the HTTP request. A browser that disconnects cancels only its handler:
/// the submission still finishes and records its outcome, and the lease is
/// released when the work ends (or dropped, which also releases it) instead of
/// blocking the account until its ten-minute expiry. `wait` is how long to
/// wait for an account that is busy; see `ACCOUNT_WAIT`.
pub(crate) async fn account_task<T, F>(
    store: Arc<dyn crate::state::Store>,
    id: &str,
    wait: std::time::Duration,
    work: F,
) -> Result<T>
where
    F: std::future::Future<Output = Result<T>> + Send + 'static,
    T: Send + 'static,
{
    let lease = account_lease(store, id, wait).await?;
    tokio::spawn(async move {
        let result = work.await;
        lease.release().await?;
        result
    })
    .await
    .map_err(|_| Error::Unavailable)?
}
pub fn router(state: Platform) -> Router {
    let core = crate::api::platform_core_router(state.core.clone());
    let guard = state.clone();
    auth::router()
        .merge(deletion::router())
        .merge(moderation::router())
        .merge(settings::router())
        .merge(signals::router())
        .merge(coins::router())
        .merge(activity::router())
        .merge(forecasts::router())
        .merge(wallet::router())
        .merge(operations::router())
        .merge(charts::router())
        .merge(chinese::router())
        .merge(birthcards::router())
        .merge(challenge::router())
        .merge(dayline::router())
        .merge(compare::router())
        .merge(comparison::router())
        .merge(pages::router())
        .merge(tarot::router())
        .merge(medical::router())
        .merge(sky::router())
        .merge(totems::router())
        .merge(wheel::router())
        .merge(oracle::router())
        .merge(financial::router())
        .merge(analysis::router())
        .merge(affiliate::router())
        .merge(billing::router())
        .merge(apple::router())
        .merge(arcana::router())
        .merge(briefings::router())
        .merge(wellbeing::router())
        .with_state(state)
        .merge(core)
        .layer(axum::middleware::from_fn_with_state(guard, auth_guard))
        .layer(axum::extract::DefaultBodyLimit::max(128 * 1024))
        .layer(axum::middleware::from_fn(response_headers))
}

async fn response_headers(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    // The frontend build names every file under /assets/ after a hash of its
    // content, so a kept copy can never be stale.
    let fingerprinted = req.uri().path().starts_with("/assets/");
    let mut res = next.run(req).await;
    // Such a file, once found, may be kept for a year by browsers and by
    // Cloudflare; a missing one, and every page, is fetched fresh each time.
    let found = res.status().is_success() || res.status() == axum::http::StatusCode::NOT_MODIFIED;
    // A proxied reply keeps the private caching rule its service chose, and a
    // public answer that is the same for everyone keeps its own; every other
    // reply, and a proxied one without such a rule, is never stored.
    let upstream = (res.extensions().get::<hosting::PrivateCaching>().is_some()
        || res.extensions().get::<sky::SharedCaching>().is_some())
        && res.headers().contains_key("cache-control");
    let h = res.headers_mut();
    if fingerprinted && found {
        h.insert(
            "cache-control",
            const { axum::http::HeaderValue::from_static("public, max-age=31536000, immutable") },
        );
    } else if !upstream {
        h.insert(
            "cache-control",
            const { axum::http::HeaderValue::from_static("private, no-store") },
        );
    }
    h.insert(
        "x-content-type-options",
        const { axum::http::HeaderValue::from_static("nosniff") },
    );
    h.insert(
        "referrer-policy",
        const { axum::http::HeaderValue::from_static("same-origin") },
    );
    res
}

/// The network that limits on anonymous work are counted against: the
/// client's address, widened to the network one caller holds.
pub(crate) fn client_network(req: &axum::extract::Request) -> crate::security::Network {
    let peer = req
        .extensions()
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
        .map(|c| c.0.ip());
    let managed = std::env::var("RAILWAY_ENVIRONMENT_ID").is_ok();
    network(client_address(req.headers(), peer, managed))
}
/// A request with no address at all (one made inside a test) is counted with
/// every other such request.
fn network(address: Option<std::net::IpAddr>) -> crate::security::Network {
    use crate::security::Network;
    address.map_or_else(|| Network::unnamed("local-test"), Network::of)
}
/// Proxy headers are only trusted behind Railway's edge (`managed`), never
/// for direct local deployments, where the peer address is the client.
///
/// Behind Cloudflare, Railway's edge already reports the visitor: it takes
/// them from Cloudflare's header when Cloudflare connects (measured
/// 2026-11-25). Should a host in front ever report one of Cloudflare's own
/// addresses instead, every visitor of the domain would count as the same few
/// callers, so the visitor is then read from `CF-Connecting-IP`, which
/// Cloudflare writes itself on every request it relays. That header is
/// believed only when the reported address is one of Cloudflare's: from
/// anywhere else it is something the caller typed.
fn client_address(
    headers: &axum::http::HeaderMap,
    peer: Option<std::net::IpAddr>,
    managed: bool,
) -> Option<std::net::IpAddr> {
    let forwarded = if managed {
        forwarded_client(headers)
    } else {
        None
    };
    if let Some(hop) = forwarded
        && crate::security::from_cloudflare(hop)
        && let Some(visitor) = cloudflare_visitor(headers)
    {
        return Some(visitor);
    }
    forwarded.or(peer)
}
/// The visitor as Cloudflare names it: exactly one well-formed address. With
/// none, or with a second value, the caller is counted as the address that
/// relayed it.
fn cloudflare_visitor(headers: &axum::http::HeaderMap) -> Option<std::net::IpAddr> {
    let mut named = headers.get_all("cf-connecting-ip").iter();
    match (named.next(), named.next()) {
        (Some(only), None) => only.to_str().ok()?.trim().parse().ok(),
        _ => None,
    }
}
/// The client address as Railway's edge reports it.
///
/// `X-Real-IP` is the header Railway documents for the client's address. Its
/// edge writes the header itself on every request and replaces whatever the
/// caller sent, so it is used when exactly one well-formed value is there. A
/// second value would mean a caller's copy had survived, and then none is
/// believed. Otherwise the address is the last `X-Forwarded-For` entry, as it
/// always was: the one the nearest proxy added. That entry can be a hop of
/// Railway's own network instead of the client, which is why it comes second.
/// An entry further left may be the caller's own invention and is never read.
fn forwarded_client(headers: &axum::http::HeaderMap) -> Option<std::net::IpAddr> {
    let address = |value: &str| value.trim().parse::<std::net::IpAddr>().ok();
    let mut real = headers.get_all("x-real-ip").iter();
    if let (Some(only), None) = (real.next(), real.next())
        && let Some(client) = only.to_str().ok().and_then(address)
    {
        return Some(client);
    }
    headers
        .get("x-forwarded-for")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.rsplit(',').next())
        .and_then(address)
}
async fn auth_guard(
    axum::extract::State(s): axum::extract::State<Platform>,
    mut req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let path = req.uri().path();
    let open = access::open(path);
    let public = open.is_some();
    if let Some(access::Open::Counted(kind)) = open {
        // A caller who is signed in is counted as that account, which no
        // change of network multiplies, and is never refused because
        // anonymous callers spent a budget. The count is this kind of work's
        // own: a public route costs nothing of a member's allowance for the
        // routes that need a session. Signing in is anonymous work whatever
        // the request carries.
        use crate::security::Principal;
        let caller = if path.starts_with("/api/auth/") {
            None
        } else {
            s.core.auth.verify(req.headers()).ok()
        };
        let auth = &s.core.auth;
        let admitted = match caller {
            Some(Principal::User(id)) => auth.scoped_quota(kind.name, &id, kind.site),
            Some(Principal::Bot) => auth.scoped_quota(kind.name, "worker", kind.site),
            None => auth.admit_anonymous(kind, &client_network(&req)),
        };
        if let Err(e) = admitted {
            return e.into_response();
        }
    }
    if operations::operator_path(path) {
        if let Err(e) = operations::operator(req.headers()) {
            return e.into_response();
        }
    } else if path == "/api/bot-internal/bot-status" && operations::operator(req.headers()).is_ok()
    {
    } else if path.starts_with("/api/affiliate/admin/") || path.starts_with("/api/affiliate/stats/")
    {
        if let Err(e) = affiliate::admin(req.headers()) {
            return e.into_response();
        }
    } else if !public {
        // The one place a request is authenticated and counted against its
        // caller's quota. Handlers and the core routes reuse this result.
        match s.core.auth.authenticate(req.headers()) {
            Ok(principal) => {
                req.extensions_mut().insert(principal);
            }
            Err(error) => return error.into_response(),
        }
    }
    let principal = req
        .extensions()
        .get::<crate::security::Principal>()
        .cloned();
    let path = req.uri().path();
    // Preserve worker/operator authentication and its existing per-route
    // authorization. Browser sessions must also hold a current membership, of
    // the plan the route is part of.
    if let Some(plan) = access::required(path)
        && let Some(crate::security::Principal::User(id)) = principal
            .clone()
            .or_else(|| s.core.auth.verify(req.headers()).ok())
        && let Err(error) = s.require_plan(&id, plan).await
    {
        return error.into_response();
    }
    // Wallet/credential changes serialize with execution. A revision rejects
    // credentials fetched by a worker before an account setting changed.
    let account_change = req.method() == axum::http::Method::POST
        && matches!(
            path,
            "/api/trading-config/set-key"
                | "/api/trading-config/set-wallet"
                | "/api/trading-config/clear-key"
                | "/api/trading-config/enable"
                | "/api/trading-config/disable"
                | "/api/trading-config/setup-privy-agent"
                | "/api/trading-config/toggle-coin"
                | "/api/trading-config/ignore-personal-luck"
                | "/api/bot-internal/personal-luck"
        );
    let _lease = if account_change {
        let Some(crate::security::Principal::User(id)) = principal else {
            return Error::Unauthorized.into_response();
        };
        // Switching the bot off and removing its key are how a member stops
        // it: they wait for a cycle in progress instead of failing on it.
        let wait = if matches!(
            path,
            "/api/trading-config/disable" | "/api/trading-config/clear-key"
        ) {
            ACCOUNT_WAIT
        } else {
            std::time::Duration::ZERO
        };
        let lease = match account_lease(s.core.store.clone(), &id, wait).await {
            Ok(lease) => lease,
            Err(error) => return error.into_response(),
        };
        if s.core
            .store
            .put(
                &format!("configuration:{id}"),
                serde_json::json!(uuid::Uuid::new_v4().to_string()),
                0,
            )
            .await
            .is_err()
        {
            return Error::Unavailable.into_response();
        }
        Some(lease)
    } else {
        None
    };
    let result = next.run(req).await;
    if let Some(lease) = _lease
        && lease.release().await.is_err()
    {
        return Error::Unavailable.into_response();
    }
    result
}

// Open to the crate: the worker's tests run its loop against this router.
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::state::{MemoryStore, Store};
    use std::sync::atomic::{AtomicBool, Ordering};

    pub(crate) const BOT_SECRET: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const NO_WAIT: std::time::Duration = std::time::Duration::ZERO;
    /// Held by tests that use what all schemas of the one test database, or
    /// all tests of this process, share: advisory locks, timed lock waits,
    /// transactions that other sessions wait for, and state kept per process.
    pub(crate) static DATABASE_WIDE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    /// The briefing table of an earlier release, as it still exists in
    /// production. Nothing reads or writes it; a later release drops it.
    pub(crate) const OLD_BRIEFINGS_TABLE: &str = "CREATE TABLE IF NOT EXISTS audio_briefings (
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    briefing_date DATE NOT NULL,
    cache_key VARCHAR(64) NOT NULL,
    transcript TEXT NOT NULL,
    status VARCHAR(16) NOT NULL CHECK (status IN ('generating', 'ready', 'failed')),
    attempts INTEGER NOT NULL DEFAULT 1,
    lease_id UUID NOT NULL,
    lease_expires_at TIMESTAMPTZ NOT NULL,
    audio BYTEA,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, briefing_date)
);
CREATE INDEX IF NOT EXISTS audio_briefings_date_idx ON audio_briefings(briefing_date);";
    /// In-memory state and no reachable database: for routes that need neither.
    pub(crate) fn platform() -> Platform {
        Platform {
            core: AppState {
                auth: Arc::new(
                    crate::security::Auth::new(BOT_SECRET.into(), "j".repeat(40).into()).unwrap(),
                ),
                store: Arc::new(MemoryStore::default()),
                scorers: Arc::new(crate::strategy::Scorers::new().unwrap()),
                info: crate::exchange::Info::new(true, None).unwrap(),
                cpu: Arc::new(tokio::sync::Semaphore::new(2)),
            },
            db: Database {
                pool: sqlx::postgres::PgPoolOptions::new()
                    .acquire_timeout(std::time::Duration::from_millis(100))
                    .connect_lazy("postgres://test:test@127.0.0.1:1/not_used")
                    .unwrap(),
            },
            vault: Arc::new(Vault::new("11".repeat(32).into()).unwrap()),
            http: crate::security::http_client().unwrap(),
        }
    }
    /// A private schema provisioned from the same file CI provisions its
    /// database from, on the disposable loopback test server only. `None`
    /// when no test database is configured, so callers skip.
    pub(crate) async fn database() -> Option<Database> {
        let url = std::env::var("PLATFORM_TEST_DATABASE_URL").ok()?;
        let parsed = reqwest::Url::parse(&url).unwrap();
        assert_eq!(parsed.host_str(), Some("127.0.0.1"));
        assert!(parsed.port().is_some_and(|port| port != 5432));
        let schema = format!("api_test_{}", uuid::Uuid::new_v4().simple());
        let admin = sqlx::PgPool::connect(&url).await.unwrap();
        sqlx::query(&format!("CREATE SCHEMA {schema}"))
            .execute(&admin)
            .await
            .unwrap();
        admin.close().await;
        let search_path = format!("SET search_path TO {schema}");
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(4)
            .after_connect(move |conn, _| {
                let sql = search_path.clone();
                Box::pin(async move {
                    sqlx::query(&sql).execute(conn).await?;
                    Ok(())
                })
            })
            .connect(&url)
            .await
            .unwrap();
        sqlx::raw_sql(include_str!("../../schema/legacy.sql"))
            .execute(&pool)
            .await
            .unwrap();
        Some(Database { pool })
    }
    /// Runs `work`, a schema change on `users`, while a reader keeps the
    /// table. Once the change is queued for its lock on the table, an
    /// ordinary lookup is sent; the reader keeps the table for five seconds
    /// more. Returns how long the lookup waited, and what `work` came to once
    /// the reader had finished. The reader and the lookup have connections of
    /// their own, so nothing but the table's locks can hold them up.
    pub(crate) async fn lookup_queued_behind<T>(
        db: &Database,
        work: impl std::future::Future<Output = T>,
    ) -> (std::time::Duration, T) {
        use sqlx::Connection;
        use std::time::Duration;
        let url = std::env::var("PLATFORM_TEST_DATABASE_URL").unwrap();
        let schema: String = sqlx::query_scalar("SELECT current_schema()::text")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        let connect = || async {
            let mut connection = sqlx::PgConnection::connect(&url).await.unwrap();
            sqlx::query(&format!("SET search_path TO {schema}"))
                .execute(&mut connection)
                .await
                .unwrap();
            connection
        };
        let (mut reader, mut asker, mut watcher) =
            (connect().await, connect().await, connect().await);
        sqlx::query("BEGIN").execute(&mut reader).await.unwrap();
        sqlx::query("SELECT count(*) FROM users")
            .execute(&mut reader)
            .await
            .unwrap();
        let (asked_at, asked) = tokio::sync::oneshot::channel();
        let lookup = async {
            let give_up = tokio::time::Instant::now() + Duration::from_secs(20);
            loop {
                let queued: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT 1 FROM pg_locks WHERE relation = to_regclass('users') AND NOT granted)",
                )
                .fetch_one(&mut watcher)
                .await
                .unwrap();
                if queued {
                    break;
                }
                assert!(
                    tokio::time::Instant::now() < give_up,
                    "the schema change never waited for its lock on users"
                );
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            asked_at.send(tokio::time::Instant::now()).unwrap();
            let started = std::time::Instant::now();
            sqlx::query("SELECT 1 FROM users WHERE id='nobody'")
                .fetch_optional(&mut asker)
                .await
                .unwrap();
            started.elapsed()
        };
        let reading = async {
            let asked = asked.await.unwrap();
            tokio::time::sleep_until(asked + Duration::from_secs(5)).await;
            sqlx::query("ROLLBACK").execute(&mut reader).await.unwrap();
        };
        let (done, waited, ()) = tokio::join!(work, lookup, reading);
        (waited, done)
    }
    pub(crate) async fn drop_database(db: Database) {
        let schema: String = sqlx::query_scalar("SELECT current_schema()::text")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert!(schema.starts_with("api_test_"));
        sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
            .execute(&db.pool)
            .await
            .unwrap();
        db.pool.close().await;
    }
    /// The platform over a real test database, with its in-memory state store.
    pub(crate) fn platform_on(db: Database) -> (Platform, Arc<MemoryStore>) {
        let store = Arc::new(MemoryStore::default());
        let mut s = platform();
        s.core.store = store.clone();
        s.db = db;
        (s, store)
    }
    /// One request through the real router; `auth` is a header name and value.
    pub(crate) async fn call(
        app: &Router,
        method: &str,
        path: &str,
        auth: (&str, &str),
        body: serde_json::Value,
    ) -> (StatusCode, serde_json::Value) {
        use tower::ServiceExt;
        let response = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method(method)
                    .uri(path)
                    .header(auth.0, auth.1)
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 8 * 1024 * 1024)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    async fn free(store: &Arc<dyn Store>, id: &str) -> bool {
        for _ in 0..200 {
            if account_task(store.clone(), id, NO_WAIT, async { Ok(()) })
                .await
                .is_ok()
            {
                return true;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        false
    }

    #[tokio::test]
    async fn a_request_is_counted_against_its_member_exactly_once() {
        let s = platform();
        let auth = s.core.auth.clone();
        let bearer = format!(
            "Bearer {}",
            auth.issue_session("member", "m@example.test").unwrap()
        );
        let member = ("authorization", bearer.as_str());
        let app = router(s);
        // A free route, an account-changing route (guard + lease + handler) and
        // a paid core route (guard + membership + core middleware): one each.
        // No database exists here, so the last two stop with 503 after counting.
        for (n, (method, path, status)) in [
            ("GET", "/api/bot-internal/activity", StatusCode::OK),
            (
                "POST",
                "/api/trading-config/disable",
                StatusCode::SERVICE_UNAVAILABLE,
            ),
            (
                "GET",
                "/api/bot-internal/strategy",
                StatusCode::SERVICE_UNAVAILABLE,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let (got, _) = call(&app, method, path, member, serde_json::Value::Null).await;
            assert_eq!(got, status, "{path}");
            assert_eq!(auth.member_requests("member"), n as u32 + 1, "{path}");
        }
        // Routes the guard does not authenticate cost a member nothing.
        call(
            &app,
            "POST",
            "/api/affiliate/validate-code",
            member,
            serde_json::json!({"code":"NONE"}),
        )
        .await;
        assert_eq!(auth.member_requests("member"), 3);
        // The full allowance is usable, and only then is the member limited.
        for _ in 3..crate::security::MEMBER_LIMIT {
            let (status, _) = call(
                &app,
                "GET",
                "/api/bot-internal/activity",
                member,
                serde_json::Value::Null,
            )
            .await;
            assert_eq!(status, StatusCode::OK);
        }
        let (status, _) = call(
            &app,
            "GET",
            "/api/bot-internal/activity",
            member,
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        // Authorization is unchanged: no session, a forged one, and a member on
        // a worker-only route are all still refused.
        for (auth, path, status) in [
            (
                ("x-none", "x"),
                "/api/bot-internal/activity",
                StatusCode::UNAUTHORIZED,
            ),
            (
                ("authorization", "Bearer forged"),
                "/api/bot-internal/activity",
                StatusCode::UNAUTHORIZED,
            ),
            (
                ("x-bot-secret", BOT_SECRET),
                "/api/bot-internal/activity",
                StatusCode::UNAUTHORIZED,
            ),
            (
                ("x-bot-secret", "wrong"),
                "/api/bot-internal/debug-trades",
                StatusCode::UNAUTHORIZED,
            ),
        ] {
            let (got, _) = call(&app, "GET", path, auth, serde_json::Value::Null).await;
            assert_eq!(got, status, "{path} {}", auth.0);
        }
    }

    /// The paid paths that used to count two or three times, on a real database.
    #[tokio::test]
    async fn paid_and_core_routes_count_once_with_a_membership() {
        let Some(db) = database().await else {
            return;
        };
        sqlx::query("INSERT INTO users(id,email,password_hash,subscription_status,subscription_expires_at) VALUES('member','m@example.test','x','active',now()+interval '1 day')")
            .execute(&db.pool)
            .await
            .unwrap();
        let (s, _) = platform_on(db.clone());
        let auth = s.core.auth.clone();
        let bearer = format!(
            "Bearer {}",
            auth.issue_session("member", "m@example.test").unwrap()
        );
        let member = ("authorization", bearer.as_str());
        let app = router(s);
        for (n, (method, path, body)) in [
            ("GET", "/api/bot-internal/strategy", serde_json::Value::Null),
            (
                "GET",
                "/api/bot-internal/position-sizing",
                serde_json::Value::Null,
            ),
            (
                "POST",
                "/api/trading-config/ignore-personal-luck",
                serde_json::json!({"ignore":true}),
            ),
            ("GET", "/api/trading-config/status", serde_json::Value::Null),
        ]
        .into_iter()
        .enumerate()
        {
            let (status, reply) = call(&app, method, path, member, body).await;
            assert_eq!(status, StatusCode::OK, "{path} {reply}");
            assert_eq!(auth.member_requests("member"), n as u32 + 1, "{path}");
        }
        // A member cannot act for another account through the core routes.
        let (status, _) = call(
            &app,
            "GET",
            "/api/bot-internal/strategy?userId=someone-else",
            member,
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        // Without a membership the paid route is still refused.
        sqlx::query("UPDATE users SET subscription_status='expired' WHERE id='member'")
            .execute(&db.pool)
            .await
            .unwrap();
        let (status, _) = call(
            &app,
            "GET",
            "/api/bot-internal/strategy",
            member,
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::PAYMENT_REQUIRED);
        drop_database(db).await;
    }

    #[tokio::test]
    async fn account_work_outlives_a_dropped_request_and_then_frees_the_account() {
        let store: Arc<dyn Store> = Arc::new(MemoryStore::default());
        let (started, running) = tokio::sync::oneshot::channel();
        let (finish, finished) = tokio::sync::oneshot::channel::<()>();
        let done = Arc::new(AtomicBool::new(false));
        let flag = done.clone();
        let request = tokio::spawn(account_task(store.clone(), "member", NO_WAIT, async move {
            started.send(()).ok();
            finished.await.ok();
            flag.store(true, Ordering::SeqCst);
            Ok(7)
        }));
        running.await.unwrap();
        // The browser goes away: axum drops the handler future mid-flight.
        request.abort();
        assert!(request.await.unwrap_err().is_cancelled());
        // The submission is still in flight, so the account stays exclusive...
        assert!(!done.load(Ordering::SeqCst));
        assert!(matches!(
            account_task(store.clone(), "member", NO_WAIT, async { Ok(()) }).await,
            Err(Error::AccountBusy)
        ));
        // ...without touching any other account.
        account_task(store.clone(), "other", NO_WAIT, async { Ok(()) })
            .await
            .unwrap();
        // It runs to completion and only then is the account available again.
        finish.send(()).unwrap();
        assert!(free(&store, "member").await);
        assert!(done.load(Ordering::SeqCst));
    }

    #[test]
    fn the_client_address_is_the_one_the_edge_wrote_never_one_the_caller_sent() {
        let headers = |lines: &[(&'static str, &'static str)]| {
            let mut headers = axum::http::HeaderMap::new();
            for (name, value) in lines {
                headers.append(*name, value.parse().unwrap());
            }
            headers
        };
        let peer = Some("10.250.0.4".parse().unwrap());
        let shown = |address: Option<std::net::IpAddr>| address.unwrap().to_string();
        let behind_edge = |lines| shown(client_address(&headers(lines), peer, true));
        // The edge's own header is the client, whatever the chain says. The
        // last hop of the chain can be one of the platform's own proxies.
        assert_eq!(
            behind_edge(&[
                ("x-real-ip", "203.0.113.7"),
                ("x-forwarded-for", "203.0.113.7, 100.64.0.3"),
            ]),
            "203.0.113.7"
        );
        assert_eq!(
            behind_edge(&[("x-real-ip", " 2001:db8::7 ")]),
            "2001:db8::7"
        );
        // Without it, or with anything but one well-formed value, the last
        // entry of the chain is used as before. The leftmost entry, which a
        // caller can write, is never the answer.
        for lines in [
            &[("x-forwarded-for", "198.51.100.1, 203.0.113.9")][..],
            &[
                ("x-real-ip", "not-an-address"),
                ("x-forwarded-for", "198.51.100.1, 203.0.113.9"),
            ],
            &[
                ("x-real-ip", "198.51.100.1"),
                ("x-real-ip", "198.51.100.2"),
                ("x-forwarded-for", "198.51.100.1, 203.0.113.9"),
            ],
            &[
                ("x-real-ip", "198.51.100.1, 198.51.100.2"),
                ("x-forwarded-for", "203.0.113.9"),
            ],
        ] {
            assert_eq!(behind_edge(lines), "203.0.113.9", "{lines:?}");
        }
        // No usable header at all: the connection's own address.
        assert_eq!(behind_edge(&[]), "10.250.0.4");
        assert_eq!(behind_edge(&[("x-forwarded-for", "unknown")]), "10.250.0.4");
        // Away from the edge no header is believed.
        let spoofed = headers(&[
            ("x-real-ip", "203.0.113.7"),
            ("x-forwarded-for", "203.0.113.9"),
        ]);
        assert_eq!(shown(client_address(&spoofed, peer, false)), "10.250.0.4");
        assert_eq!(client_address(&spoofed, None, false), None);
        // What is counted is the network the address belongs to: any other
        // address of the same IPv6 site is the same caller.
        use crate::security::Network;
        let edge = client_address(&headers(&[("x-real-ip", "2001:db8:1:2::7")]), peer, true);
        assert_eq!(
            network(edge),
            Network::of("2001:db8:1:2:aaaa:bbbb:cccc:dddd".parse().unwrap())
        );
        assert_eq!(network(None), Network::unnamed("local-test"));
    }

    #[test]
    fn through_cloudflare_the_visitor_is_the_address_cloudflare_names() {
        let headers = |lines: &[(&'static str, &'static str)]| {
            let mut headers = axum::http::HeaderMap::new();
            for (name, value) in lines {
                headers.append(*name, value.parse().unwrap());
            }
            headers
        };
        let peer = Some("10.250.0.4".parse().unwrap());
        let seen = |lines| {
            let address = client_address(&headers(lines), peer, true);
            address.unwrap().to_string()
        };
        // Railway reports one of Cloudflare's addresses: the visitor is the
        // one Cloudflare names, over IPv4 or IPv6.
        let relayed = [
            ("x-real-ip", "188.114.97.0"),
            ("cf-connecting-ip", "203.0.113.7"),
        ];
        assert_eq!(seen(&relayed), "203.0.113.7");
        let relayed = [
            ("x-real-ip", "2606:4700::6810:1"),
            ("cf-connecting-ip", "2001:db8:1:2::7"),
        ];
        assert_eq!(seen(&relayed), "2001:db8:1:2::7");
        // From anywhere else the header is something the caller typed.
        let typed = [
            ("x-real-ip", "203.0.113.50"),
            ("cf-connecting-ip", "198.51.100.1"),
        ];
        assert_eq!(seen(&typed), "203.0.113.50");
        // Cloudflare naming nobody, two addresses or no address: the caller
        // is counted as the Cloudflare address that relayed it.
        assert_eq!(seen(&[("x-real-ip", "188.114.97.0")]), "188.114.97.0");
        let twice = [
            ("x-real-ip", "188.114.97.0"),
            ("cf-connecting-ip", "203.0.113.7"),
            ("cf-connecting-ip", "203.0.113.8"),
        ];
        assert_eq!(seen(&twice), "188.114.97.0");
        let unreadable = [
            ("x-real-ip", "188.114.97.0"),
            ("cf-connecting-ip", "not-an-address"),
        ];
        assert_eq!(seen(&unreadable), "188.114.97.0");
        // Away from Railway's edge no header is believed, this one included.
        let relayed = headers(&[
            ("x-real-ip", "188.114.97.0"),
            ("cf-connecting-ip", "203.0.113.7"),
        ]);
        assert_eq!(client_address(&relayed, peer, false), peer);
        // So two visitors of a domain served through Cloudflare are two
        // callers, where they used to be counted as one.
        let caller = |visitor: &'static str| {
            let lines = [("x-real-ip", "188.114.97.0"), ("cf-connecting-ip", visitor)];
            network(client_address(&headers(&lines), peer, true))
        };
        assert_ne!(caller("203.0.113.7"), caller("198.51.100.9"));
        assert_eq!(caller("2001:db8:1:2::7"), caller("2001:db8:1:2::99"));
    }

    /// The worker (or another request) holding an account, as its lease.
    async fn held(store: &Arc<dyn Store>, id: &str) -> crate::state::Lease {
        let key = format!("account:{id}");
        let lease = crate::state::Lease::acquire(store.clone(), key, 600000).await;
        lease.unwrap().unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn work_that_takes_risk_off_waits_for_a_busy_account_and_then_gives_up() {
        use std::time::Duration;
        let store: Arc<dyn Store> = Arc::new(MemoryStore::default());
        // A cycle of the worker holds the account for three more seconds.
        let cycle = held(&store, "member").await;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            cycle.release().await.unwrap();
        });
        // Work that does not wait is told at once that the account is busy.
        let started = tokio::time::Instant::now();
        assert!(matches!(
            account_task(store.clone(), "member", NO_WAIT, async { Ok(()) }).await,
            Err(Error::AccountBusy)
        ));
        assert_eq!(started.elapsed(), Duration::ZERO);
        // Work that waits runs as soon as the cycle is over.
        let waited = account_task(store.clone(), "member", ACCOUNT_WAIT, async { Ok(7) });
        assert_eq!(waited.await.unwrap(), 7);
        let took = started.elapsed();
        assert!(
            took >= Duration::from_secs(3) && took < Duration::from_secs(4),
            "{took:?}"
        );
        // An account that stays busy is given up on when the wait is over.
        let _stuck = held(&store, "member").await;
        let started = tokio::time::Instant::now();
        assert!(matches!(
            account_task(store.clone(), "member", ACCOUNT_WAIT, async { Ok(()) }).await,
            Err(Error::AccountBusy)
        ));
        let took = started.elapsed();
        assert!(
            took >= ACCOUNT_WAIT && took < ACCOUNT_WAIT + Duration::from_secs(1),
            "{took:?}"
        );
    }

    /// Through the router, with no database: a request that gets the account
    /// goes on to fail with 503, one that does not is refused with 409.
    #[tokio::test(start_paused = true)]
    async fn stopping_the_bot_waits_for_a_busy_account_and_then_says_it_is_busy() {
        use std::time::Duration;
        let s = platform();
        let bearer = format!(
            "Bearer {}",
            s.core
                .auth
                .issue_session("member", "m@example.test")
                .unwrap()
        );
        let member = ("authorization", bearer.as_str());
        let store = s.core.store.clone();
        let app = router(s);
        let post = |path: &'static str| {
            let app = app.clone();
            async move {
                let started = tokio::time::Instant::now();
                let (status, body) =
                    call(&app, "POST", path, member, serde_json::Value::Null).await;
                (status, body, started.elapsed())
            }
        };
        let cycle = held(&store, "member").await;
        // Both ways of stopping the bot wait ten seconds before they give up.
        for path in [
            "/api/trading-config/disable",
            "/api/trading-config/clear-key",
        ] {
            let (status, body, took) = post(path).await;
            assert_eq!(status, StatusCode::CONFLICT, "{path}");
            assert_eq!(body["success"], false);
            assert_eq!(body["code"], "ACCOUNT_BUSY", "{path}");
            assert_eq!(
                body["error"],
                "Your account is in the middle of a trade. Try again in a few seconds."
            );
            assert!(took >= ACCOUNT_WAIT, "{path} {took:?}");
        }
        // The cycle ends two seconds into the wait: the request gets through.
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            cycle.release().await.unwrap();
        });
        let (status, _, took) = post("/api/trading-config/disable").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert!(took >= Duration::from_secs(2), "{took:?}");
    }

    /// On a real database, in real time.
    #[tokio::test]
    async fn switching_the_bot_off_waits_for_the_cycle_in_progress() {
        let Some(db) = database().await else {
            return;
        };
        sqlx::query("INSERT INTO users(id,email,password_hash,trading_bot_enabled,subscription_status) VALUES('member','m@example.test','x',true,'active')")
            .execute(&db.pool)
            .await
            .unwrap();
        let (s, store) = platform_on(db.clone());
        let bearer = format!(
            "Bearer {}",
            s.core
                .auth
                .issue_session("member", "m@example.test")
                .unwrap()
        );
        let member = ("authorization", bearer.as_str());
        let store: Arc<dyn Store> = store;
        let app = router(s);
        let cycle = held(&store, "member").await;
        // Changing a setting does not wait, and is told what is in the way.
        for (path, body) in [
            ("/api/trading-config/enable", serde_json::Value::Null),
            (
                "/api/trading-config/toggle-coin",
                json!({"coin":"BTC","enabled":true}),
            ),
        ] {
            let started = std::time::Instant::now();
            let (status, body) = call(&app, "POST", path, member, body).await;
            assert_eq!(status, StatusCode::CONFLICT, "{path}");
            assert_eq!(body["code"], "ACCOUNT_BUSY", "{path}");
            assert!(started.elapsed() < ACCOUNT_WAIT / 2, "{path}");
        }
        // Switching the bot off waits for the cycle to end, and then does it.
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            cycle.release().await.unwrap();
        });
        let off = "/api/trading-config/disable";
        let (status, body) = call(&app, "POST", off, member, serde_json::Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let on: bool =
            sqlx::query_scalar("SELECT trading_bot_enabled FROM users WHERE id='member'")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert!(!on);
        drop_database(db).await;
    }

    #[tokio::test]
    async fn failed_or_panicking_account_work_never_strands_the_lease() {
        let store: Arc<dyn Store> = Arc::new(MemoryStore::default());
        assert!(matches!(
            account_task(store.clone(), "member", NO_WAIT, async {
                Err::<(), _>(Error::Invalid)
            })
            .await,
            Err(Error::Invalid)
        ));
        assert_eq!(
            account_task(store.clone(), "member", NO_WAIT, async { Ok(1) })
                .await
                .unwrap(),
            1
        );
        assert!(matches!(
            account_task(store.clone(), "member", NO_WAIT, async {
                if true {
                    panic!("simulated failure inside account work");
                }
                Ok(())
            })
            .await,
            Err(Error::Unavailable)
        ));
        assert!(free(&store, "member").await);
    }

    /// The public routes that do work for each request, through the router.
    #[tokio::test]
    async fn an_anonymous_caller_is_counted_by_network_and_a_member_by_account() {
        let s = platform();
        let auth = s.core.auth.clone();
        let bearer = |id: &str| {
            let session = auth.issue_session(id, "m@example.test").unwrap();
            format!("Bearer {session}")
        };
        let (alice, bob) = (bearer("alice"), bearer("bob"));
        let app = router(s);
        // No database exists here: a lookup that is let in stops with 503.
        let lookup = |who: (&'static str, String)| {
            let app = app.clone();
            async move {
                let body = serde_json::json!({"code":"NONE"});
                let path = "/api/affiliate/validate-code";
                call(&app, "POST", path, (who.0, who.1.as_str()), body)
                    .await
                    .0
            }
        };
        let nobody = || ("x-none", "x".to_owned());
        // Thirty lookups a minute from one network, then none.
        for _ in 0..30 {
            assert_eq!(lookup(nobody()).await, StatusCode::SERVICE_UNAVAILABLE);
        }
        assert_eq!(lookup(nobody()).await, StatusCode::TOO_MANY_REQUESTS);
        // A session that is not one (expired, forged) is nobody's.
        let forged = ("authorization", "Bearer not-a-session".to_owned());
        assert_eq!(lookup(forged).await, StatusCode::TOO_MANY_REQUESTS);
        // From that same network a member is still served: counted by
        // account, thirty a minute each, whatever anonymous callers used.
        for _ in 0..30 {
            let member = ("authorization", alice.clone());
            assert_eq!(lookup(member).await, StatusCode::SERVICE_UNAVAILABLE);
        }
        let member = ("authorization", alice.clone());
        assert_eq!(lookup(member).await, StatusCode::TOO_MANY_REQUESTS);
        let other = ("authorization", bob.clone());
        assert_eq!(lookup(other).await, StatusCode::SERVICE_UNAVAILABLE);
        // None of it came out of a member's allowance for the session routes.
        assert_eq!(auth.member_requests("alice"), 0);
        assert_eq!(auth.member_requests("bob"), 0);
    }

    #[tokio::test]
    async fn signing_in_is_anonymous_work_whatever_the_request_carries() {
        let s = platform();
        let auth = s.core.auth.clone();
        let session = auth.issue_session("alice", "m@example.test").unwrap();
        let bearer = format!("Bearer {session}");
        let app = router(s);
        let sign_in = |who: (&'static str, &str)| {
            let (app, who) = (app.clone(), (who.0, who.1.to_owned()));
            async move {
                let path = "/api/auth/alchemy";
                let who = (who.0, who.1.as_str());
                call(&app, "POST", path, who, serde_json::Value::Null)
                    .await
                    .0
            }
        };
        // A session does not buy more sign-in attempts than the network has.
        for _ in 0..30 {
            let member = ("authorization", bearer.as_str());
            assert_eq!(sign_in(member).await, StatusCode::UNAUTHORIZED);
        }
        let member = ("authorization", bearer.as_str());
        assert_eq!(sign_in(member).await, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            sign_in(("x-none", "x")).await,
            StatusCode::TOO_MANY_REQUESTS
        );
    }

    #[tokio::test]
    async fn a_shared_answer_is_never_refused_for_being_asked_for_too_often() {
        let app = router(platform());
        // Far past every limit an anonymous network has anywhere.
        for _ in 0..400 {
            let asked = call(
                &app,
                "GET",
                "/api/astrology/moon-phase",
                ("x-none", "x"),
                serde_json::Value::Null,
            );
            assert_ne!(asked.await.0, StatusCode::TOO_MANY_REQUESTS);
        }
    }
}
