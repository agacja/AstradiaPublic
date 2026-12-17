//! Native HTTP hosting: only the built frontend is public. Private source,
//! engine tables and credentials never enter the static directory.
use super::{Error, Platform};
use axum::{
    Json, Router,
    body::Body,
    extract::{Request, State},
    http::{Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{any, get},
};
use serde_json::json;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};
#[derive(Clone)]
pub struct Hosting {
    pub platform: Platform,
    pub ready: Arc<AtomicBool>,
    pub started_at: String,
    pub ephemeris_url: reqwest::Url,
}
pub fn router(state: Hosting, dist: PathBuf) -> anyhow::Result<Router> {
    anyhow::ensure!(dist.join("index.html").is_file(), "frontend build missing");
    state.platform.start_maintenance();
    let mut origins = vec![
        "https://astradia.xyz".to_owned(),
        "https://www.astradia.xyz".into(),
        "https://astroclanker.xyz".into(),
        "https://www.astroclanker.xyz".into(),
    ];
    if let Ok(url) = std::env::var("FRONTEND_URL") {
        let url = reqwest::Url::parse(&url)?;
        anyhow::ensure!(
            url.scheme() == "https" || matches!(url.host_str(), Some("127.0.0.1" | "localhost")),
            "invalid frontend origin"
        );
        origins.push(url.origin().ascii_serialization());
    }
    let origins = origins
        .iter()
        .map(|s| s.parse())
        .collect::<Result<Vec<axum::http::HeaderValue>, _>>()?;
    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
            axum::http::HeaderName::from_static("idempotency-key"),
        ]);
    let platform = super::router(state.platform.clone());
    let members = state.platform.clone();
    let auth = state.platform.core.auth.clone();
    let routes = Router::new()
        .route("/api/health", get(health))
        .route("/api/version", get(version))
        .route("/ephemeris/source", get(source))
        .route(
            "/privacy",
            get(|| async { axum::response::Html(include_str!("../../data/privacy.html")) }),
        )
        .route(
            "/terms",
            get(|| async { axum::response::Html(include_str!("../../data/terms.html")) }),
        )
        .route("/api/social/{*path}", any(social))
        .route("/api/track-record", any(social))
        .route("/api/track-record/{*path}", any(social))
        .route("/api/{*path}", any(not_found))
        .route("/internal/{*path}", any(not_found))
        .route("/bot-api/{*path}", any(not_found))
        .with_state(state)
        .merge(platform)
        .merge(frontend(dist, members));
    let app = guarded(routes)
        .layer(cors)
        .layer(axum::middleware::from_fn(super::response_headers));
    // Outermost, so nothing inside ever sees Cloudflare's secret, and only
    // behind Railway's edge, whose word on where a request came from tells a
    // relayed request from a call over the private network.
    let mode = EdgeOnly::parse(std::env::var("EDGE_ONLY").ok().as_deref())?;
    if mode == EdgeOnly::Off || std::env::var("RAILWAY_ENVIRONMENT_ID").is_err() {
        return Ok(app);
    }
    let secret = edge_secret(std::env::var("EDGE_SECRET").ok().as_deref())?;
    Ok(app.layer(axum::middleware::from_fn_with_state(
        (Edge { mode, secret }, auth),
        edge_only,
    )))
}
/// Whether visitors must arrive through Cloudflare (`EDGE_ONLY`).
///
/// A domain can be served through Cloudflare and still be reached around it:
/// Railway's edge answers anyone who connects to it and names the domain, and
/// the service's generated address is public too. Whatever Cloudflare is set
/// to stop is then stopped only for callers polite enough to use it.
///
/// An address cannot tell the two apart. Railway's edge takes the visitor
/// from Cloudflare's own header, so a relayed request arrives named as its
/// visitor, exactly like one sent straight to Railway (measured 2026-11-25).
/// And Cloudflare's addresses would prove little anyway: anyone can put a
/// zone of their own in front of this service. What proves it is a secret
/// only Cloudflare adds: a transform rule in each of this service's zones
/// writes [`EDGE_HEADER`] with `EDGE_SECRET` on every request it relays.
///
/// - unset: nothing is checked.
/// - `cloudflare-report`: a request without the secret is counted and the
///   count logged at most once a minute; nothing is refused. Run this first:
///   a count that stays at zero says nothing legitimate would be.
/// - `cloudflare`: such a request is refused with 403.
///
/// Never checked, because each proves itself another way and none of them
/// comes through Cloudflare: the platform's health check, the two payment
/// notices (their signatures), the trading worker (its secret), and a call
/// from inside the private network, which no edge relayed at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeOnly {
    Off,
    Report,
    Enforce,
}
impl EdgeOnly {
    /// A value nobody has defined stops the start: a typo here must not read
    /// as "off" on the day the setting is relied on.
    pub fn parse(setting: Option<&str>) -> anyhow::Result<Self> {
        match setting.map(str::trim) {
            None | Some("") => Ok(Self::Off),
            Some("cloudflare-report") => Ok(Self::Report),
            Some("cloudflare") => Ok(Self::Enforce),
            Some(_) => anyhow::bail!("invalid EDGE_ONLY"),
        }
    }
}
/// The header Cloudflare's transform rule writes on every request it relays.
const EDGE_HEADER: &str = "x-edge-secret";
/// What the lock does, and the secret that marks a request Cloudflare relayed.
/// Not `Debug`: nothing may print the secret.
#[derive(Clone)]
struct Edge {
    mode: EdgeOnly,
    secret: Arc<str>,
}
/// `EDGE_SECRET`, required once `EDGE_ONLY` is set. Long enough not to be
/// guessed, and only characters a header carries as they are. The error never
/// repeats the value.
fn edge_secret(setting: Option<&str>) -> anyhow::Result<Arc<str>> {
    let secret = setting.map(str::trim).unwrap_or_default();
    if secret.len() < 32 || !secret.bytes().all(|b| b.is_ascii_graphic()) {
        anyhow::bail!("EDGE_ONLY needs EDGE_SECRET: 32 or more visible characters");
    }
    Ok(secret.into())
}
/// Whether a request reached Railway's edge without passing through
/// Cloudflare. `worker` says it carries the trading worker's secret.
fn around_edge(headers: &axum::http::HeaderMap, path: &str, worker: bool, secret: &str) -> bool {
    let proven = worker
        || matches!(
            path,
            "/api/health"
                | "/api/stripe/webhook"
                | "/api/nowpayments/webhook"
                | "/api/apple/notifications"
        );
    // Railway's edge names where each request it relays came from. A request
    // it did not relay carries no such word: it came over the private network.
    if proven || super::forwarded_client(headers).is_none() {
        return false;
    }
    let mut sent = headers.get_all(EDGE_HEADER).iter();
    let relayed = match (sent.next(), sent.next()) {
        (Some(only), None) => only
            .to_str()
            .is_ok_and(|value| crate::security::secure_eq(value.trim(), secret)),
        // None, or a second copy: Cloudflare writes exactly one.
        _ => false,
    };
    !relayed
}
/// Requests that came around Cloudflare since the start, and the second of
/// this process's life in which the count was last logged.
static AROUND_EDGE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static AROUND_EDGE_LOGGED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Counts one request that came around Cloudflare, and gives the count when
/// it is due to be logged: at most once a minute, so a flood writes one line.
fn count_around_edge(
    seen: &std::sync::atomic::AtomicU64,
    logged: &std::sync::atomic::AtomicU64,
    second: u64,
) -> Option<u64> {
    let count = seen.fetch_add(1, Ordering::Relaxed).saturating_add(1);
    let last = logged.load(Ordering::Relaxed);
    let due = last == 0 || second.saturating_sub(last) >= 60;
    let mine = due
        && logged
            .compare_exchange(last, second.max(1), Ordering::Relaxed, Ordering::Relaxed)
            .is_ok();
    mine.then_some(count)
}
async fn edge_only(
    State((edge, auth)): State<(Edge, Arc<crate::security::Auth>)>,
    mut req: Request,
    next: axum::middleware::Next,
) -> Response {
    let worker = req.headers().contains_key("x-bot-secret")
        && matches!(
            auth.verify(req.headers()),
            Ok(crate::security::Principal::Bot)
        );
    let around = around_edge(req.headers(), req.uri().path(), worker, &edge.secret);
    // Nothing past this point needs the secret, so nothing past it can repeat it.
    req.headers_mut().remove(EDGE_HEADER);
    if !around {
        return next.run(req).await;
    }
    static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let second = STARTED
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs();
    if let Some(seen) = count_around_edge(&AROUND_EDGE, &AROUND_EDGE_LOGGED, second) {
        tracing::warn!(
            target: "astradia::http",
            error_code = "request_around_edge",
            requests = seen,
            refused = edge.mode == EdgeOnly::Enforce,
            "Requests are reaching the service without Cloudflare's secret"
        );
    }
    if edge.mode == EdgeOnly::Enforce {
        return crate::security::ApiError::Forbidden.into_response();
    }
    next.run(req).await
}
/// How long a request may run before it is answered "unavailable": less than
/// the 30 s after which the edge proxy gives up on it, so the caller gets an
/// answer it understands instead of the proxy's.
pub(super) const REQUEST_DEADLINE: std::time::Duration = std::time::Duration::from_secs(25);
/// Every route with a deadline, and a handler that panics answered with a
/// 500 instead of a dropped connection.
fn guarded(routes: Router) -> Router {
    routes
        .layer(axum::middleware::from_fn(deadline))
        .layer(tower_http::catch_panic::CatchPanicLayer::custom(panicked))
}
/// Routes that run longer than the deadline by design. Generating the spoken
/// briefing waits up to 45 s for the voice provider, and the narration is
/// finished and kept even when the caller leaves.
fn long_lived(method: &Method, path: &str) -> bool {
    method == Method::POST && path == "/api/briefings/daily"
}
async fn deadline(req: Request, next: axum::middleware::Next) -> Response {
    if long_lived(req.method(), req.uri().path()) {
        return next.run(req).await;
    }
    match tokio::time::timeout(REQUEST_DEADLINE, next.run(req)).await {
        Ok(response) => response,
        Err(_) => {
            tracing::warn!(
                target: "astradia::http",
                error_code = "request_deadline_passed",
                "A request ran past its deadline and was answered unavailable"
            );
            super::refused(
                StatusCode::SERVICE_UNAVAILABLE,
                "REQUEST_TIMEOUT",
                "The request took too long. Please try again.",
            )
        }
    }
}
/// Makes every panic in this process log where it happened and not what it
/// said: a panic's message can hold request or provider data, which the logs
/// must not. Rust's own hook would print the message. Installed at start by
/// the API and by the worker.
pub fn log_panics_by_place() {
    std::panic::set_hook(Box::new(|info| {
        let place = info.location();
        tracing::error!(
            target: "astradia::panic",
            error_code = "panicked",
            file = place.map_or("unknown", |p| p.file()),
            line = place.map_or(0, |p| p.line()),
            "A thread panicked"
        );
    }));
}
/// The answer to a handler that panicked. Neither it nor the log line carries
/// the panic's message, which can hold request data.
fn panicked(_: Box<dyn std::any::Any + Send + 'static>) -> Response {
    tracing::error!(
        target: "astradia::http",
        error_code = "handler_panicked",
        "A request handler panicked and was answered with an error"
    );
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({"success":false,"error":"Internal server error"})),
    )
        .into_response()
}
#[cfg(test)]
mod deadline_tests {
    use super::*;
    use std::sync::Mutex;
    use tower::ServiceExt;

    async fn slow() -> &'static str {
        tokio::time::sleep(std::time::Duration::from_secs(40)).await;
        "done"
    }
    async fn fails() -> &'static str {
        panic!("secret-request-detail");
    }
    async fn ask(app: &Router, method: &str, path: &str) -> (StatusCode, serde_json::Value) {
        let request = Request::builder().method(method).uri(path);
        let response = app.clone().oneshot(request.body(Body::empty()).unwrap());
        let response = response.await.unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), 1 << 20).await;
        let body = serde_json::from_slice(&body.unwrap()).unwrap_or(serde_json::Value::Null);
        (status, body)
    }
    fn app() -> Router {
        guarded(
            Router::new()
                .route("/api/slow", get(slow))
                .route("/api/briefings/daily", get(slow).post(slow))
                .route("/api/fails", get(fails)),
        )
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_past_its_deadline_gets_an_answer_the_pages_understand() {
        let started = tokio::time::Instant::now();
        let (status, body) = ask(&app(), "GET", "/api/slow").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["success"], false);
        assert_eq!(body["code"], "REQUEST_TIMEOUT");
        assert!(body["error"].is_string());
        assert_eq!(started.elapsed(), REQUEST_DEADLINE);
        // Reading the briefing has the same deadline...
        let (status, _) = ask(&app(), "GET", "/api/briefings/daily").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        // ...generating it is allowed its provider's time.
        let started = tokio::time::Instant::now();
        let (status, _) = ask(&app(), "POST", "/api/briefings/daily").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(started.elapsed(), std::time::Duration::from_secs(40));
    }

    #[tokio::test]
    async fn a_handler_that_panics_gets_a_plain_error_and_its_message_is_not_logged() {
        #[derive(Clone)]
        struct Capture(std::sync::Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Capture {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let output = std::sync::Arc::new(Mutex::new(Vec::new()));
        let writer = Capture(output.clone());
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_writer(move || writer.clone())
            .finish();
        let logging = tracing::subscriber::set_default(subscriber);
        let (status, body) = ask(&app(), "GET", "/api/fails").await;
        drop(logging);
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            body,
            json!({"success":false,"error":"Internal server error"})
        );
        let logged = String::from_utf8(output.lock().unwrap().clone()).unwrap();
        assert!(logged.contains("handler_panicked"), "{logged}");
        assert!(!logged.contains("secret-request-detail"), "{logged}");
        // The service goes on answering.
        let (status, _) = ask(&app(), "GET", "/api/fails").await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[test]
    fn a_panic_is_logged_by_its_place_and_never_by_its_message() {
        #[derive(Clone)]
        struct Capture(std::sync::Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Capture {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let output = std::sync::Arc::new(Mutex::new(Vec::new()));
        let writer = Capture(output.clone());
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_writer(move || writer.clone())
            .finish();
        let logging = tracing::subscriber::set_default(subscriber);
        // The hook is the whole process's: put the test harness's back after.
        let previous = std::panic::take_hook();
        log_panics_by_place();
        let line = line!() + 1;
        let failed = std::panic::catch_unwind(|| panic!("secret-panic-detail"));
        std::panic::set_hook(previous);
        drop(logging);
        assert!(failed.is_err());
        let logged = String::from_utf8(output.lock().unwrap().clone()).unwrap();
        let entry: serde_json::Value = serde_json::from_str(logged.trim()).unwrap();
        assert_eq!(entry["fields"]["error_code"], "panicked");
        assert!(
            entry["fields"]["file"]
                .as_str()
                .unwrap()
                .ends_with("hosting.rs")
        );
        assert_eq!(entry["fields"]["line"], line);
        assert!(!logged.contains("secret-panic-detail"), "{logged}");
    }
}
/// The application's client routes. They answer 200, on reload and direct
/// navigation too. Missing assets and unknown or private paths keep their 404.
pub(super) const CLIENT: [&str; 32] = [
    "/",
    "/today",
    "/today/challenge",
    "/personal",
    "/market",
    "/markets",
    "/signals",
    "/signals/{symbol}",
    "/kabbalah",
    "/kabbalah/{symbol}",
    "/chinese",
    "/medical",
    "/native-american",
    "/oracle",
    "/wealth",
    "/birth-cards",
    "/dashboard",
    "/calendar",
    "/wellbeing",
    "/upgrade",
    "/crypto",
    "/crypto/{symbol}",
    "/commodities",
    "/trump",
    "/custom",
    "/clanker",
    "/manual-trade",
    "/backtest",
    "/comparison",
    "/astromap",
    "/astromap-live",
    "/tarot",
];
fn frontend(dist: PathBuf, platform: Platform) -> Router {
    let built = std::fs::read_to_string(dist.join("index.html")).unwrap_or_default();
    let template = super::pages::Template::cut(&built);
    let router = if let Some(template) = template.clone() {
        super::pages::routes(template, &CLIENT, platform)
    } else {
        let index = ServeFile::new(dist.join("index.html"));
        let mut router = Router::new();
        for path in CLIENT {
            router = router.route_service(path, index.clone());
        }
        router
    };
    router
        .route(
            "/challenge/v1/{date}",
            get(
                move |axum::extract::Path(date): axum::extract::Path<String>| {
                    let page = super::pages::shared_challenge(&date, template.as_ref(), &built);
                    async move { page }
                },
            ),
        )
        .route(
            "/.well-known/apple-app-site-association",
            get(|| async {
                Json(json!({"applinks":{"details":[{
                    "appIDs":["B36329SC72.xyz.astradia.app"],
                    "components":[{"/":"/challenge/v1/????-??-??"}]
                }]}}))
            }),
        )
        .fallback_service(ServeDir::new(dist))
}

async fn not_found() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(json!({"success":false,"error":"Not found"})),
    )
}
async fn health(State(s): State<Hosting>) -> Response {
    let ready = s.ready.load(Ordering::Acquire);
    (if ready {StatusCode::OK} else {StatusCode::SERVICE_UNAVAILABLE}, Json(json!({"status":if ready{"ok"}else{"unavailable"},"runtime":"rust","timestamp":chrono::Utc::now()}))).into_response()
}
async fn version(State(s): State<Hosting>) -> Json<serde_json::Value> {
    Json(
        json!({"commit":std::env::var("RAILWAY_GIT_COMMIT_SHA").unwrap_or_else(|_|"local".into()),"startedAt":s.started_at,"runtime":"rust","engine":"rust","maintenance":super::maintenance_report()}),
    )
}
/// Downloads of the published astronomy source. Each one sends the whole
/// archive, megabytes of it, so what all anonymous callers together may take
/// in a minute is kept small: nobody can turn the download into a way of
/// making this service send data by the gigabyte.
const SOURCE_DOWNLOADS: crate::security::Anonymous = crate::security::Anonymous {
    name: "source",
    site: 3,
    block: 5,
    burst: 10,
    per_minute: 20,
};
const MAX_SOURCE_BYTES: usize = 32 * 1024 * 1024;
/// The archive is compiled into the astronomy service, so it is fetched once
/// per process and every later download shares that one copy.
static SOURCE: tokio::sync::OnceCell<axum::body::Bytes> = tokio::sync::OnceCell::const_new();
/// Reads a body up to `max` bytes, refusing a larger one as soon as that is
/// known rather than after buffering it.
async fn bounded_bytes(
    mut response: reqwest::Response,
    max: usize,
) -> super::Result<axum::body::Bytes> {
    if response.content_length().is_some_and(|n| n > max as u64) {
        return Err(Error::Unavailable);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Error::Unavailable)? {
        if body.len() + chunk.len() > max {
            return Err(Error::Unavailable);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body.into())
}
async fn source(State(s): State<Hosting>, req: Request) -> super::Result<Response> {
    s.platform
        .core
        .auth
        .admit_anonymous(&SOURCE_DOWNLOADS, &super::client_network(&req))?;
    let body = SOURCE
        .get_or_try_init(|| async {
            // Fixed local URL, no credentials and no user-controlled path.
            let response = s
                .platform
                .http
                .get(
                    s.ephemeris_url
                        .join("/source")
                        .map_err(|_| Error::Unavailable)?,
                )
                .send()
                .await
                .map_err(|_| Error::Unavailable)?;
            if !response.status().is_success() {
                return Err(Error::Unavailable);
            }
            bounded_bytes(response, MAX_SOURCE_BYTES).await
        })
        .await?
        .clone();
    Ok((
        [
            ("content-type", "application/gzip"),
            (
                "content-disposition",
                "attachment; filename=astradia-ephemeris-source.tar.gz",
            ),
        ],
        body,
    )
        .into_response())
}
/// The only prefixes the social service publishes through this origin.
fn proxied(path: &str) -> bool {
    path.starts_with("/api/social/")
        || path == "/api/track-record"
        || path.starts_with("/api/track-record/")
}
/// A request path is forwarded only if it names a published route literally:
/// no "." or ".." segment and no separator hidden by percent-encoding or a
/// backslash, each of which a URL parser or the upstream router may resolve
/// to a different route.
fn proxy_path(path: &str) -> bool {
    proxied(path)
        && path.split('/').all(|segment| {
            let mut decoded = Vec::with_capacity(segment.len());
            let mut bytes = segment.bytes();
            while let Some(byte) = bytes.next() {
                if byte != b'%' {
                    decoded.push(byte);
                    continue;
                }
                let pair = [bytes.next(), bytes.next()];
                let hex = |b: Option<u8>| b.and_then(|b| (b as char).to_digit(16));
                match (hex(pair[0]), hex(pair[1])) {
                    (Some(high), Some(low)) => decoded.push((high * 16 + low) as u8),
                    _ => return false,
                }
            }
            decoded != b"."
                && decoded != b".."
                && !decoded.iter().any(|b| matches!(b, b'/' | b'\\'))
        })
}
/// Whether a `/version` answer from the social service says it no longer uses
/// the retired columns. Only that exact statement counts: an older build does
/// not make it, and neither does anything unreadable.
fn releases_legacy_columns(version: &serde_json::Value) -> bool {
    version["legacyColumns"] == "unused"
}
/// Asks the social service whether it has stopped using the retired columns.
/// No answer is a no.
pub(super) async fn social_released_legacy_columns(http: &reqwest::Client) -> bool {
    let Ok(base) = social_base() else {
        return false;
    };
    let Ok(url) = base.join("/version") else {
        return false;
    };
    let asked = tokio::time::timeout(std::time::Duration::from_secs(10), http.get(url).send());
    let Ok(Ok(response)) = asked.await else {
        return false;
    };
    if !response.status().is_success() {
        return false;
    }
    match crate::exchange::bounded_json(response, 16_384).await {
        Ok(version) => releases_legacy_columns(&version),
        Err(_) => false,
    }
}
fn social_base() -> super::Result<reqwest::Url> {
    #[cfg(test)]
    if let Some(url) = tests::SOCIAL.get() {
        return Ok(url.clone());
    }
    let base = std::env::var("GO_SOCIAL_URL").map_err(|_| Error::Unavailable)?;
    crate::security::backend_url(
        &base,
        std::env::var("BACKEND_ALLOW_LOOPBACK").as_deref() == Ok("true"),
    )
    .map_err(|_| Error::Unavailable)
}
/// Set on a proxied reply that carries the social service's own caching rule,
/// a private one: `response_headers` then leaves that rule in place instead
/// of writing its own `private, no-store`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PrivateCaching;
/// The longest entity tag or tag list passed between a member and the social
/// service. Anything longer is not passed: the read is then unconditional.
const MAX_VALIDATOR_BYTES: usize = 1024;
/// The social service's Cache-Control, if it keeps the reply in the member's
/// own cache only: it has the plain `private` or `no-store` directive, and no
/// `public` or `s-maxage`. Anything else, and no rule at all, leaves the
/// default `private, no-store`.
fn private_caching(rule: &axum::http::HeaderValue) -> Option<axum::http::HeaderValue> {
    let text = rule.to_str().ok().filter(|text| text.len() <= 256)?;
    let directives: Vec<String> = text
        .split(',')
        .map(|directive| directive.trim().to_ascii_lowercase())
        .collect();
    let named = |name: &str| {
        directives
            .iter()
            .any(|d| d.split('=').next().map(str::trim) == Some(name))
    };
    if named("public") || named("s-maxage") {
        return None;
    }
    // Only the plain directives: `private="field"` lets shared caches keep
    // the rest of the reply.
    let private = directives.iter().any(|d| d == "private" || d == "no-store");
    private.then(|| rule.clone())
}
async fn social(State(s): State<Hosting>, req: Request) -> super::Result<Response> {
    if !proxy_path(req.uri().path()) {
        return Err(Error::NotFound);
    }
    // Only signed-in members reach the social service, and every forwarded
    // request counts against that member's quota like any other API call.
    if !matches!(
        s.platform.core.auth.authenticate(req.headers())?,
        crate::security::Principal::User(_)
    ) {
        return Err(Error::Unauthorized);
    }
    // The already-existing independent social service retains its own JWT and
    // authorization rules. Only Authorization is forwarded, never bot/API
    // keys, and on a read the member's cache validator (If-None-Match), so the
    // service can answer that the copy the member holds is still current.
    let mut url = social_base()?;
    url.set_path(req.uri().path());
    if !proxied(url.path()) {
        return Err(Error::NotFound);
    }
    url.set_query(req.uri().query());
    let read = matches!(*req.method(), Method::GET | Method::HEAD);
    let mut call = s.platform.http.request(req.method().clone(), url);
    if let Some(auth) = req.headers().get("authorization") {
        call = call.header("authorization", auth);
    }
    let mut conditional = false;
    if read {
        for tags in req.headers().get_all("if-none-match") {
            if tags.len() <= MAX_VALIDATOR_BYTES {
                call = call.header("if-none-match", tags);
                conditional = true;
            }
        }
    }
    let body = axum::body::to_bytes(req.into_body(), 256 * 1024)
        .await
        .map_err(|_| Error::Invalid)?;
    if !body.is_empty() {
        call = call.header("content-type", "application/json").body(body);
    }
    let upstream = call.send().await.map_err(|_| Error::Unavailable)?;
    let status = upstream.status();
    let not_modified = status == StatusCode::NOT_MODIFIED;
    // Caching headers count only on a successful read. A service that sends
    // none (any build before it learnt them) gets the old behaviour.
    let (tag, caching) = if read && (status == StatusCode::OK || not_modified) {
        let headers = upstream.headers();
        (
            headers
                .get("etag")
                .filter(|tag| tag.len() <= MAX_VALIDATOR_BYTES)
                .cloned(),
            headers.get("cache-control").and_then(private_caching),
        )
    } else {
        (None, None)
    };
    let mut response = if not_modified {
        // The member's copy is current. A 304 has no body, so nothing is read
        // or parsed; one that answers an unconditional request is an error.
        if !conditional {
            return Err(Error::Unavailable);
        }
        let mut response = Response::new(Body::empty());
        *response.status_mut() = status;
        response
    } else {
        let value = crate::exchange::bounded_json(upstream, 4_000_000)
            .await
            .map_err(|_| Error::Unavailable)?;
        let mut response = Response::new(Body::from(
            serde_json::to_vec(&value).map_err(|_| Error::Unavailable)?,
        ));
        *response.status_mut() = status;
        response.headers_mut().insert(
            "content-type",
            const { axum::http::HeaderValue::from_static("application/json") },
        );
        response
    };
    // Each reply is the signed-in member's own: a cache keeps it per member.
    response.headers_mut().insert(
        "vary",
        const { axum::http::HeaderValue::from_static("Authorization") },
    );
    if let Some(tag) = tag {
        response.headers_mut().insert("etag", tag);
    }
    if let Some(caching) = caching {
        response.headers_mut().insert("cache-control", caching);
        response.extensions_mut().insert(PrivateCaching);
    }
    Ok(response)
}
pub async fn readiness(s: &Platform) -> anyhow::Result<()> {
    sqlx::query("SELECT 1").execute(&s.db.pool).await?;
    s.core.store.get("runtime-readiness").await?;
    tokio::task::spawn_blocking(|| crate::ephemeris::sky(chrono::Utc::now())).await??;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_an_explicit_statement_releases_the_retired_columns() {
        use serde_json::json;
        assert!(super::releases_legacy_columns(
            &json!({"commit":"abc","service":"social","legacyColumns":"unused"})
        ));
        for other in [
            json!({"commit":"abc","service":"social"}),
            json!({"legacyColumns":"used"}),
            json!({"legacyColumns":true}),
            json!({"legacyColumns":null}),
            json!("unused"),
            json!(null),
        ] {
            assert!(!super::releases_legacy_columns(&other), "{other}");
        }
    }
    use super::*;
    use crate::{
        api::AppState,
        exchange::Info,
        security::{Auth, MEMBER_LIMIT},
        state::MemoryStore,
        strategy::Scorers,
        vault::Vault,
    };
    use serde_json::Value;
    use std::sync::atomic::AtomicUsize;
    use tower::ServiceExt;

    /// Test-only upstream for the social proxy; production reads GO_SOCIAL_URL.
    pub(super) static SOCIAL: std::sync::OnceLock<reqwest::Url> = std::sync::OnceLock::new();
    /// Requests the stand-in social service echoed back.
    static ECHOED: AtomicUsize = AtomicUsize::new(0);
    /// The stand-in social service, on a thread and runtime of its own so it
    /// outlives any one test: every test of the proxy in this process uses it.
    /// `/api/social/cache/*` behaves like the service with and without
    /// conditional reads; anything else is echoed back.
    fn social_service() {
        SOCIAL.get_or_init(|| {
            let (address, known) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                runtime.block_on(async move {
                    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                    address
                        .send(format!("http://{}", listener.local_addr().unwrap()))
                        .unwrap();
                    let service = Router::new()
                        .route("/api/social/cache/{kind}", any(cached))
                        .fallback(|uri: axum::http::Uri| async move {
                            ECHOED.fetch_add(1, Ordering::SeqCst);
                            Json(json!({"path":uri.path(),"query":uri.query()}))
                        });
                    axum::serve(listener, service).await.unwrap();
                });
            });
            known.recv().unwrap().parse().unwrap()
        });
    }
    /// A wall as the social service may serve it: `current` with an entity
    /// tag and a private caching rule, answering 304 when the member's copy
    /// is current; `old` as a build that knows neither; `public` with a rule
    /// that would let shared caches keep it; `stray` with a 304 whatever was
    /// asked. Each reply says what reached the service.
    async fn cached(
        axum::extract::Path(kind): axum::extract::Path<String>,
        method: Method,
        uri: axum::http::Uri,
        headers: axum::http::HeaderMap,
    ) -> Response {
        let validator = headers
            .get_all("if-none-match")
            .iter()
            .map(|tag| tag.to_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        let body = Json(
            json!({"wall":["comment"],"method":method.as_str(),"query":uri.query(),"ifNoneMatch":validator}),
        );
        let current = validator.iter().any(|tags| tags.contains("\"v1\""));
        match kind.as_str() {
            "current" if current => (
                StatusCode::NOT_MODIFIED,
                [("etag", "\"v1\""), ("cache-control", "private, no-cache")],
            )
                .into_response(),
            "current" => (
                [("etag", "\"v1\""), ("cache-control", "private, no-cache")],
                body,
            )
                .into_response(),
            "public" => (
                [("etag", "\"p1\""), ("cache-control", "public, max-age=600")],
                body,
            )
                .into_response(),
            "stray" => StatusCode::NOT_MODIFIED.into_response(),
            _ => body.into_response(),
        }
    }

    fn hosted(ephemeris_url: &str) -> (Router, Arc<Auth>, PathBuf) {
        let dist = std::env::temp_dir().join(format!("astradia-host-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dist).unwrap();
        std::fs::write(
            dist.join("index.html"),
            "<!doctype html><title>Test</title>",
        )
        .unwrap();
        let auth = Arc::new(Auth::new("b".repeat(40).into(), "j".repeat(40).into()).unwrap());
        let platform = Platform {
            core: AppState {
                auth: auth.clone(),
                store: Arc::new(MemoryStore::default()),
                scorers: Arc::new(Scorers::new().unwrap()),
                info: Info::new(true, None).unwrap(),
                cpu: Arc::new(tokio::sync::Semaphore::new(2)),
            },
            // No database exists in these tests; nothing here may need one.
            db: crate::platform::Database {
                pool: sqlx::postgres::PgPoolOptions::new()
                    .acquire_timeout(std::time::Duration::from_millis(100))
                    .connect_lazy("postgres://test:test@127.0.0.1:1/not_used")
                    .unwrap(),
            },
            vault: Arc::new(Vault::new("11".repeat(32).into()).unwrap()),
            http: crate::security::http_client().unwrap(),
        };
        let app = router(
            Hosting {
                platform,
                ready: Arc::new(AtomicBool::new(true)),
                started_at: "test".into(),
                ephemeris_url: ephemeris_url.parse().unwrap(),
            },
            dist.clone(),
        )
        .unwrap();
        (app, auth, dist)
    }
    async fn get(app: &Router, path: &str, headers: &[(&str, &str)]) -> (StatusCode, Vec<u8>) {
        let mut request = Request::builder().uri(path);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = app
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), 64 * 1024 * 1024)
            .await
            .unwrap();
        (status, body.to_vec())
    }

    #[tokio::test]
    async fn social_proxy_needs_a_session_and_cannot_leave_its_prefixes() {
        social_service();
        let hits = &ECHOED;
        let (app, auth, dist) = hosted("http://127.0.0.1:1");
        let bearer = format!(
            "Bearer {}",
            auth.issue_session("member", "member@example.test").unwrap()
        );
        let member = [("authorization", bearer.as_str())];

        // The exact path the browser requests exists and is forwarded unchanged.
        for (path, forwarded, query) in [
            (
                "/api/track-record?days=90",
                "/api/track-record",
                json!("days=90"),
            ),
            (
                "/api/track-record/summary",
                "/api/track-record/summary",
                Value::Null,
            ),
            (
                "/api/social/friends/a/wall",
                "/api/social/friends/a/wall",
                Value::Null,
            ),
        ] {
            let (status, body) = get(&app, path, &member).await;
            assert_eq!(status, StatusCode::OK, "{path}");
            let body: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(body, json!({"path":forwarded,"query":query}), "{path}");
        }
        assert_eq!(hits.load(Ordering::SeqCst), 3);

        // No session, a worker credential or a forged token never reaches upstream.
        let secret = "b".repeat(40);
        for headers in [
            vec![],
            vec![("x-bot-secret", secret.as_str())],
            vec![("authorization", "Bearer not-a-session")],
        ] {
            for path in ["/api/track-record", "/api/social/friends"] {
                assert_eq!(
                    get(&app, path, &headers).await.0,
                    StatusCode::UNAUTHORIZED,
                    "{path}"
                );
            }
        }
        // Dot segments and hidden separators are refused before authentication
        // and before any URL parser can resolve them to another upstream route.
        for path in [
            "/api/social/../internal/active-traders",
            "/api/social/friends/../../../metrics",
            "/api/social/%2e%2e/operator/x",
            "/api/social/.%2E/x",
            "/api/social/%2E./x",
            "/api/social/./friends",
            "/api/social/%2e/friends",
            "/api/social/friends/..",
            "/api/track-record/../social/friends",
            "/api/track-record/..",
            "/api/social/a%2f..%2f..%2fmetrics",
            "/api/social/a%5c..%5cmetrics",
            "/api/social/%zz",
            "/api/social/%2",
        ] {
            assert_eq!(
                get(&app, path, &member).await.0,
                StatusCode::NOT_FOUND,
                "{path}"
            );
        }
        // Neighbouring paths are not part of the proxy.
        for path in ["/api/track-records", "/api/socialx/friends", "/api/social"] {
            assert_eq!(
                get(&app, path, &member).await.0,
                StatusCode::NOT_FOUND,
                "{path}"
            );
        }
        assert_eq!(hits.load(Ordering::SeqCst), 3);

        // Forwarded requests are counted against the member's own quota.
        let bearer = format!(
            "Bearer {}",
            auth.issue_session("busy", "busy@example.test").unwrap()
        );
        let busy = [("authorization", bearer.as_str())];
        for _ in 0..MEMBER_LIMIT {
            assert_eq!(
                get(&app, "/api/track-record", &busy).await.0,
                StatusCode::OK
            );
        }
        assert_eq!(
            get(&app, "/api/track-record", &busy).await.0,
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(hits.load(Ordering::SeqCst), 3 + MEMBER_LIMIT as usize);
        assert_eq!(
            get(&app, "/api/track-record", &member).await.0,
            StatusCode::OK
        );
        std::fs::remove_dir_all(dist).unwrap();
    }

    /// One request through the hosted router, with its whole reply.
    async fn send(
        app: &Router,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
    ) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let mut request = Request::builder().method(method).uri(path);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = app
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let (parts, body) = response.into_parts();
        let body = axum::body::to_bytes(body, 1024 * 1024).await.unwrap();
        (parts.status, parts.headers, body.to_vec())
    }

    #[tokio::test]
    async fn social_proxy_relays_conditional_reads_and_private_caching_rules() {
        social_service();
        let (app, auth, dist) = hosted("http://127.0.0.1:1");
        let bearer = format!(
            "Bearer {}",
            auth.issue_session("reader", "reader@example.test").unwrap()
        );
        let member = ("authorization", bearer.as_str());
        let header = |headers: &axum::http::HeaderMap, name: &str| {
            headers
                .get(name)
                .map(|value| value.to_str().unwrap().to_owned())
        };

        // A first read, with the query the service's newer builds take: the
        // query arrives, and the service's tag and private rule come back.
        let (status, headers, body) = send(
            &app,
            "GET",
            "/api/social/cache/current?pictures=once",
            &[member],
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["query"], "pictures=once");
        assert_eq!(body["ifNoneMatch"], json!([]));
        assert_eq!(header(&headers, "etag").as_deref(), Some("\"v1\""));
        assert_eq!(
            header(&headers, "cache-control").as_deref(),
            Some("private, no-cache")
        );
        assert_eq!(header(&headers, "vary").as_deref(), Some("Authorization"));
        assert_eq!(
            header(&headers, "content-type").as_deref(),
            Some("application/json")
        );
        // The member's cache asks whether its copy is current: it is, and the
        // answer is an empty 304 with the same caching headers.
        let current = [member, ("if-none-match", "\"v1\"")];
        let (status, headers, body) = send(
            &app,
            "GET",
            "/api/social/cache/current?pictures=once",
            &current,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_MODIFIED);
        assert!(body.is_empty());
        assert_eq!(header(&headers, "etag").as_deref(), Some("\"v1\""));
        assert_eq!(
            header(&headers, "cache-control").as_deref(),
            Some("private, no-cache")
        );
        assert_eq!(header(&headers, "vary").as_deref(), Some("Authorization"));
        assert!(header(&headers, "content-type").is_none());
        // A copy that is not current gets the whole reply.
        let stale = [member, ("if-none-match", "\"v0\"")];
        let (status, _, body) = send(&app, "GET", "/api/social/cache/current", &stale).await;
        assert_eq!(status, StatusCode::OK);
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["ifNoneMatch"], json!(["\"v0\""]));

        // A build of the service that knows no conditional reads: the
        // validator is passed and ignored, and the reply is never stored.
        let (status, headers, body) = send(&app, "GET", "/api/social/cache/old", &current).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap()["wall"],
            json!(["comment"])
        );
        assert_eq!(
            header(&headers, "cache-control").as_deref(),
            Some("private, no-store")
        );
        assert!(header(&headers, "etag").is_none());
        // A rule that would let a shared cache keep a member's reply is not
        // passed on.
        let (status, headers, _) = send(&app, "GET", "/api/social/cache/public", &[member]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            header(&headers, "cache-control").as_deref(),
            Some("private, no-store")
        );
        // A 304 to a read that asked nothing conditional is the service's
        // error, not an empty reply for the member.
        let (status, _, _) = send(&app, "GET", "/api/social/cache/stray", &[member]).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        // Writes are never conditional: the validator is not passed on.
        let (status, headers, body) =
            send(&app, "PUT", "/api/social/cache/current", &current).await;
        assert_eq!(status, StatusCode::OK);
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            (&body["method"], &body["ifNoneMatch"]),
            (&json!("PUT"), &json!([]))
        );
        assert_eq!(
            header(&headers, "cache-control").as_deref(),
            Some("private, no-store")
        );
        std::fs::remove_dir_all(dist).unwrap();
    }

    #[test]
    fn only_a_private_caching_rule_is_kept() {
        for (rule, kept) in [
            ("private, no-cache", true),
            ("private, max-age=60", true),
            ("no-store", true),
            ("Private, Max-Age=0", true),
            ("no-cache", false),
            ("max-age=60", false),
            ("public, max-age=600", false),
            ("private, public", false),
            ("private, s-maxage=60", false),
            ("private=\"set-cookie\", max-age=60", false),
            ("", false),
        ] {
            let value = axum::http::HeaderValue::from_str(rule).unwrap();
            assert_eq!(private_caching(&value).is_some(), kept, "{rule}");
        }
    }

    #[tokio::test]
    async fn published_source_is_fetched_once_and_limited_per_address() {
        let hits = Arc::new(AtomicUsize::new(0));
        let seen = hits.clone();
        let archive = vec![7u8; 300_000];
        let served = archive.clone();
        let upstream = Router::new().route(
            "/source",
            axum::routing::get(move || {
                let (seen, served) = (seen.clone(), served.clone());
                async move {
                    seen.fetch_add(1, Ordering::SeqCst);
                    served
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
        let (app, _, dist) = hosted(&url);
        // Concurrent first downloads and every later one share a single fetch.
        let (a, b, c) = tokio::join!(
            get(&app, "/ephemeris/source", &[]),
            get(&app, "/ephemeris/source", &[]),
            get(&app, "/ephemeris/source", &[])
        );
        for (status, body) in [a, b, c] {
            assert_eq!(status, StatusCode::OK);
            assert_eq!(body, archive);
        }
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        // Those three were all one network may take in a minute.
        assert_eq!(SOURCE_DOWNLOADS.site, 3);
        assert_eq!(
            get(&app, "/ephemeris/source", &[]).await.0,
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        std::fs::remove_dir_all(dist).unwrap();
    }

    #[tokio::test]
    async fn upstream_bodies_are_refused_as_soon_as_they_exceed_the_limit() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        // A raw chunked response: no content-length announces its size.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut request = [0u8; 2048];
                    let _ = socket.read(&mut request).await;
                    let _ = socket
                        .write_all(b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n")
                        .await;
                    for _ in 0..3 {
                        let _ = socket.write_all(b"400\r\n").await;
                        let _ = socket.write_all(&[b'x'; 1024]).await;
                        let _ = socket.write_all(b"\r\n").await;
                        let _ = socket.flush().await;
                        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                    }
                    let _ = socket.write_all(b"0\r\n\r\n").await;
                });
            }
        });
        let client = crate::security::http_client().unwrap();
        let fetch = || async { client.get(&url).send().await.unwrap() };
        assert_eq!(
            bounded_bytes(fetch().await, 3072).await.unwrap().len(),
            3072
        );
        assert!(matches!(
            bounded_bytes(fetch().await, 3071).await,
            Err(Error::Unavailable)
        ));
        assert!(matches!(
            bounded_bytes(fetch().await, 1024).await,
            Err(Error::Unavailable)
        ));
    }

    #[test]
    fn proxy_paths_are_literal_published_routes() {
        for path in [
            "/api/social/friends",
            "/api/social/friends/user_1_abc/synastry",
            "/api/social/a%20b",
            "/api/social/..hidden",
            "/api/social/a..b",
            "/api/track-record",
            "/api/track-record/",
        ] {
            assert!(proxy_path(path), "{path}");
        }
        for path in [
            "/api/social",
            "/api/other",
            "/api/social/..",
            "/api/social/%2e%2E",
            "/api/social/x/%2F",
            "/api/social/x\\..\\y",
            "/api/track-record/%2e",
        ] {
            assert!(!proxy_path(path), "{path}");
        }
    }

    #[tokio::test]
    async fn direct_reading_links_work_without_masking_missing_assets_or_apis() {
        // With the marks a path's own head goes between, and without them.
        for index in [
            "<!doctype html><title>Astradia</title>",
            "<!doctype html><!--head--><title>Astradia</title><!--/head--><div id=\"root\"><!--root--><!--/root--></div>",
        ] {
            let dist = std::env::temp_dir().join(format!("astradia-spa-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir(&dist).unwrap();
            std::fs::write(dist.join("index.html"), index).unwrap();
            let app = frontend(dist.clone(), crate::platform::tests::platform());
            let get = |path: &str| {
                app.clone()
                    .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            };
            for path in [
                "/",
                "/today",
                "/today/challenge",
                "/challenge/v1/2028-02-29",
                "/personal",
                "/market",
                "/markets",
                "/signals",
                "/signals/nvda",
                "/kabbalah",
                "/kabbalah/sp500",
                "/chinese",
                "/medical",
                "/native-american",
                "/oracle",
                "/wealth",
                "/birth-cards",
                "/dashboard",
                "/wellbeing",
                "/crypto/btc",
                "/tarot",
            ] {
                let response = get(path).await.unwrap();
                assert_eq!(response.status(), StatusCode::OK, "{path}");
                let kind = response.headers()["content-type"].to_str().unwrap();
                assert!(kind.starts_with("text/html"), "{path}: {kind}");
            }
            for path in [
                "/assets/missing.js",
                "/api/unknown",
                "/internal/private",
                "/server-rust/src/main.rs",
                "/birth-charts/unknown",
                "/challenge/v1/2026-02-29",
                "/challenge/v1/2026-2-3",
                "/challenge/v2/2026-12-03",
            ] {
                let status = get(path).await.unwrap().status();
                assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
            }
            let (status, headers, body) =
                send(&app, "GET", "/.well-known/apple-app-site-association", &[]).await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(headers["content-type"], "application/json");
            let association: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let rules = &association["applinks"]["details"][0];
            assert_eq!(rules["appIDs"], json!(["B36329SC72.xyz.astradia.app"]));
            assert_eq!(
                rules["components"],
                json!([{"/":"/challenge/v1/????-??-??"}])
            );
            // The pages made to be found, and a member's link (one that names
            // nobody too, and without a database), need the marks.
            if index.contains("<!--head-->") {
                let (_, _, body) =
                    send(&app, "GET", "/challenge/v1/2026-12-03?preview=1", &[]).await;
                let page = std::str::from_utf8(&body).unwrap();
                assert!(page.contains("Read Your Chart · 3 December 2026"));
                assert!(
                    page.contains(
                        "Which of these is closest to your natal Sun on the zodiac wheel?"
                    )
                );
                assert!(page.contains("https://astradia.xyz/challenge/v1/2026-12-03\""));
                assert!(!page.contains("preview=1"));
                for path in [
                    "/birth-chart-calculator",
                    "/compare",
                    "/birth-charts",
                    "/birth-charts/nvidia",
                    "/with/0123456789",
                    "/sitemap.xml",
                ] {
                    let status = get(path).await.unwrap().status();
                    assert_eq!(status, StatusCode::OK, "{path}");
                }
            }
            std::fs::remove_dir_all(dist).unwrap();
        }
    }

    async fn caching_rule(app: &Router, request: Request<Body>) -> (StatusCode, String) {
        let response = app.clone().oneshot(request).await.unwrap();
        let rule = response.headers()["cache-control"]
            .to_str()
            .unwrap()
            .to_owned();
        (response.status(), rule)
    }
    #[tokio::test]
    async fn only_files_named_after_their_content_are_kept() {
        let dist = std::env::temp_dir().join(format!("astradia-cache-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dist.join("assets")).unwrap();
        std::fs::write(
            dist.join("index.html"),
            "<!doctype html><title>Astradia</title>",
        )
        .unwrap();
        std::fs::write(dist.join("assets/index-Ab12Cd34.js"), "console.log(1)").unwrap();
        std::fs::write(dist.join("favicon.svg"), "<svg/>").unwrap();
        let app = frontend(dist.clone(), crate::platform::tests::platform())
            .layer(axum::middleware::from_fn(super::super::response_headers));
        let get = |path: &str| Request::builder().uri(path).body(Body::empty()).unwrap();
        let kept = "public, max-age=31536000, immutable".to_owned();
        let fresh = "private, no-store".to_owned();
        assert_eq!(
            caching_rule(&app, get("/assets/index-Ab12Cd34.js")).await,
            (StatusCode::OK, kept.clone())
        );
        // A copy checked again keeps the same rule, or the check would drop it.
        let again = Request::builder()
            .uri("/assets/index-Ab12Cd34.js")
            .header("if-modified-since", "Fri, 01 Jan 2100 00:00:00 GMT")
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            caching_rule(&app, again).await,
            (StatusCode::NOT_MODIFIED, kept)
        );
        // A file gone with an old build is not kept, so it is asked for again.
        assert_eq!(
            caching_rule(&app, get("/assets/index-gone.js")).await,
            (StatusCode::NOT_FOUND, fresh.clone())
        );
        // Pages, and files not named after their content, are always fetched fresh.
        for path in ["/", "/astromap", "/favicon.svg"] {
            assert_eq!(
                caching_rule(&app, get(path)).await,
                (StatusCode::OK, fresh.clone()),
                "{path}"
            );
        }
        std::fs::remove_dir_all(dist).unwrap();
    }
    fn lines(lines: &[(&'static str, &'static str)]) -> axum::http::HeaderMap {
        let mut headers = axum::http::HeaderMap::new();
        for (name, value) in lines {
            headers.append(*name, value.parse().unwrap());
        }
        headers
    }
    #[test]
    fn the_edge_setting_is_off_report_or_enforce_and_nothing_else() {
        assert_eq!(EdgeOnly::parse(None).unwrap(), EdgeOnly::Off);
        assert_eq!(EdgeOnly::parse(Some("")).unwrap(), EdgeOnly::Off);
        let report = EdgeOnly::parse(Some("cloudflare-report")).unwrap();
        assert_eq!(report, EdgeOnly::Report);
        let enforce = EdgeOnly::parse(Some(" cloudflare ")).unwrap();
        assert_eq!(enforce, EdgeOnly::Enforce);
        // A typo stops the start instead of reading as "off".
        for typo in ["Cloudflare", "cloudfare", "true", "on", "report"] {
            assert!(EdgeOnly::parse(Some(typo)).is_err(), "{typo}");
        }
    }
    const SECRET: &str = "test-edge-secret-0123456789abcdef";
    #[test]
    fn the_edge_secret_is_long_and_plain_or_the_start_stops() {
        for bad in [
            None,
            Some(""),
            Some(&SECRET[..31]),
            Some("test-edge-secret 0123456789abcdef"),
        ] {
            let refused = edge_secret(bad).err().map(|e| e.to_string());
            let message = refused.unwrap_or_else(|| panic!("accepted {bad:?}"));
            // The value is never repeated, even in the refusal.
            assert!(!message.contains("0123"), "{message}");
        }
        assert_eq!(&*edge_secret(Some(SECRET)).unwrap(), SECRET);
        assert_eq!(
            &*edge_secret(Some(&format!(" {SECRET}\n"))).unwrap(),
            SECRET
        );
    }
    #[test]
    fn only_a_request_carrying_cloudflares_secret_counts_as_relayed_by_it() {
        let through = lines(&[("x-real-ip", "203.0.113.7"), (EDGE_HEADER, SECRET)]);
        let around = lines(&[("x-real-ip", "203.0.113.7")]);
        assert!(!around_edge(&through, "/api/auth/privy", false, SECRET));
        assert!(around_edge(&around, "/api/auth/privy", false, SECRET));
        assert!(around_edge(&around, "/", false, SECRET));
        // Coming from Cloudflare's addresses proves nothing: any zone can put
        // Cloudflare in front of this service.
        let other_zone = lines(&[
            ("x-real-ip", "188.114.97.0"),
            ("cf-connecting-ip", "203.0.113.7"),
        ]);
        assert!(around_edge(
            &other_zone,
            "/api/astrology/natal-chart",
            false,
            SECRET
        ));
        // A guess, a secret with more around it, or two copies are not it.
        let longer = format!("{SECRET}x");
        for sent in [
            &[(EDGE_HEADER, "test-edge-secret-0123456789abcdeX")][..],
            &[(EDGE_HEADER, &SECRET[1..])][..],
            &[(EDGE_HEADER, SECRET), (EDGE_HEADER, SECRET)][..],
        ] {
            let mut headers = lines(sent);
            headers.append("x-real-ip", "203.0.113.7".parse().unwrap());
            assert!(around_edge(&headers, "/", false, SECRET), "{sent:?}");
        }
        let mut headers = lines(&[("x-real-ip", "203.0.113.7")]);
        headers.append(EDGE_HEADER, longer.parse().unwrap());
        assert!(around_edge(&headers, "/", false, SECRET));
        // What proves itself another way is never stopped: a call over the
        // private network, the worker's secret, the health check, the signed
        // notices of the payment providers and of the App Store.
        let private = lines(&[]);
        let worker_route = "/api/bot-internal/active-traders";
        assert!(!around_edge(&private, worker_route, false, SECRET));
        assert!(!around_edge(&around, worker_route, true, SECRET));
        for path in [
            "/api/health",
            "/api/stripe/webhook",
            "/api/nowpayments/webhook",
            "/api/apple/notifications",
        ] {
            assert!(!around_edge(&around, path, false, SECRET), "{path}");
        }
        // A path that only looks like one of those is, and so is the worker's
        // route without the worker's secret.
        assert!(around_edge(&around, "/api/stripe/webhook/", false, SECRET));
        assert!(around_edge(&around, "/api/healthz", false, SECRET));
        assert!(around_edge(&around, worker_route, false, SECRET));
    }
    #[tokio::test]
    async fn the_secret_never_reaches_a_route_and_enforcing_refuses_its_absence() {
        let auth = Arc::new(
            crate::security::Auth::new("b".repeat(40).into(), "j".repeat(40).into()).unwrap(),
        );
        let echo = Router::new().route(
            "/api/echo",
            axum::routing::get(|headers: axum::http::HeaderMap| async move {
                if headers.contains_key(EDGE_HEADER) {
                    "seen"
                } else {
                    "unseen"
                }
            }),
        );
        let app = |mode| {
            echo.clone().layer(axum::middleware::from_fn_with_state(
                (
                    Edge {
                        mode,
                        secret: SECRET.into(),
                    },
                    auth.clone(),
                ),
                edge_only,
            ))
        };
        let ask = |app: Router, secret: Option<&'static str>| async move {
            let mut request = Request::builder()
                .uri("/api/echo")
                .header("x-real-ip", "203.0.113.7");
            if let Some(secret) = secret {
                request = request.header(EDGE_HEADER, secret);
            }
            let response = app
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap();
            let status = response.status();
            let body = axum::body::to_bytes(response.into_body(), 64)
                .await
                .unwrap();
            (status, String::from_utf8(body.to_vec()).unwrap())
        };
        assert_eq!(
            ask(app(EdgeOnly::Enforce), Some(SECRET)).await,
            (StatusCode::OK, "unseen".into())
        );
        assert_eq!(
            ask(app(EdgeOnly::Enforce), None).await.0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            ask(
                app(EdgeOnly::Enforce),
                Some("wrong-wrong-wrong-wrong-wrong-wrong")
            )
            .await
            .0,
            StatusCode::FORBIDDEN
        );
        // Reporting refuses nothing, and a wrong copy is removed all the same.
        assert_eq!(
            ask(app(EdgeOnly::Report), None).await,
            (StatusCode::OK, "unseen".into())
        );
        assert_eq!(
            ask(
                app(EdgeOnly::Report),
                Some("wrong-wrong-wrong-wrong-wrong-wrong")
            )
            .await,
            (StatusCode::OK, "unseen".into())
        );
    }
    #[test]
    fn a_flood_around_cloudflare_is_counted_whole_and_logged_once_a_minute() {
        use std::sync::atomic::AtomicU64;
        let (seen, logged) = (AtomicU64::new(0), AtomicU64::new(0));
        assert_eq!(count_around_edge(&seen, &logged, 0), Some(1));
        for _ in 0..1_000 {
            assert_eq!(count_around_edge(&seen, &logged, 30), None);
        }
        assert_eq!(count_around_edge(&seen, &logged, 61), Some(1_002));
        assert_eq!(count_around_edge(&seen, &logged, 62), None);
    }
}
