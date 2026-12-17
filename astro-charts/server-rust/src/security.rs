//! Fail-closed authentication, transport policy and bounded per-principal quotas.
//! Secrets have no serializing API; error values contain no request or upstream body.
use axum::{
    Json,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    sync::Mutex,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("Authentication required")]
    Unauthorized,
    #[error("Access denied")]
    Forbidden,
    #[error("Invalid request")]
    Invalid,
    #[error("Too many requests")]
    RateLimited,
    #[error("Service unavailable")]
    Unavailable,
}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::Invalid => StatusCode::BAD_REQUEST,
            Self::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        };
        let mut response = (
            status,
            Json(serde_json::json!({"success":false,"error":self.to_string()})),
        )
            .into_response();
        response.headers_mut().insert(
            "cache-control",
            const { axum::http::HeaderValue::from_static("private, no-store") },
        );
        response
    }
}
/// Extractors for what a request carries: a JSON body or a query string. A
/// request they cannot read is refused the way this service refuses any
/// invalid input, `400 {"success":false,"error":"Invalid request"}`.
///
/// The parser's own message is never sent and never logged. It names the
/// field it did not expect and lists the fields it does, and it can quote
/// what the caller sent. axum would log it while turning its refusal into a
/// response; here the refusal is dropped unread instead.
///
/// Request types read through these declare `#[serde(deny_unknown_fields)]`,
/// so a field the server does not read is refused rather than ignored.
///
/// Except the bodies and queries the bot worker sends (trade receipts,
/// positions, scheduled-exit acknowledgements, exit predictions and the
/// active-traders query): those types ignore a field they do not read, and
/// are still refused, with the same answer, when they are malformed. They are
/// authenticated service-to-service calls; a refusal stops that account's
/// trading and its exits (a receipt that cannot be flushed fails the cycle);
/// and the worker and the API restart at different moments in a deploy, so a
/// field added on one side would halt trading until the other side is up.
pub mod strict {
    use super::ApiError;
    use axum::{
        extract::{FromRequest, FromRequestParts, OptionalFromRequest, Request},
        http::request::Parts,
    };
    use serde::de::DeserializeOwned;

    /// A JSON request body.
    pub struct Json<T>(pub T);
    impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Json<T> {
        type Rejection = ApiError;
        async fn from_request(req: Request, state: &S) -> Result<Self, ApiError> {
            match <axum::Json<T> as FromRequest<S>>::from_request(req, state).await {
                Ok(axum::Json(value)) => Ok(Self(value)),
                Err(_) => Err(ApiError::Invalid),
            }
        }
    }
    /// A body that may be left out: a request with no `Content-Type` at all
    /// has none. A body that is sent is read like any other.
    impl<T: DeserializeOwned, S: Send + Sync> OptionalFromRequest<S> for Json<T> {
        type Rejection = ApiError;
        async fn from_request(req: Request, state: &S) -> Result<Option<Self>, ApiError> {
            match <axum::Json<T> as OptionalFromRequest<S>>::from_request(req, state).await {
                Ok(body) => Ok(body.map(|axum::Json(value)| Self(value))),
                Err(_) => Err(ApiError::Invalid),
            }
        }
    }
    /// A query string. None at all reads as an empty one.
    pub struct Query<T>(pub T);
    impl<T: DeserializeOwned, S: Send + Sync> FromRequestParts<S> for Query<T> {
        type Rejection = ApiError;
        async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, ApiError> {
            match axum::extract::Query::<T>::try_from_uri(&parts.uri) {
                Ok(axum::extract::Query(value)) => Ok(Self(value)),
                Err(_) => Err(ApiError::Invalid),
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Principal {
    Bot,
    User(String),
}
impl Principal {
    pub fn user(&self, requested: Option<&str>) -> Result<String, ApiError> {
        match self {
            Self::Bot => requested
                .filter(|s| valid_user_id(s))
                .map(str::to_owned)
                .ok_or(ApiError::Invalid),
            Self::User(id) => {
                if requested.is_some_and(|s| s != id) {
                    Err(ApiError::Forbidden)
                } else {
                    Ok(id.clone())
                }
            }
        }
    }
    pub fn bot_only(&self) -> Result<(), ApiError> {
        if *self == Self::Bot {
            Ok(())
        } else {
            Err(ApiError::Forbidden)
        }
    }
}
fn valid_user_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 256 && !id.chars().any(|c| c.is_control())
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Claims {
    pub user_id: String,
    pub exp: u64,
    pub iat: u64,
}

const WINDOW: Duration = Duration::from_secs(60);
const WORKER_LIMIT: u32 = 6000;
pub(crate) const MEMBER_LIMIT: u32 = 300;
/// Distinct keys one table may hold inside a window. This bounds memory only;
/// a full table refuses new keys for that table and for no other.
const MEMBER_KEYS: usize = 250_000;
const SCOPE_KEYS: usize = 100_000;
/// Passwords hashed or verified at once. Hashing has slots of its own and
/// shares none with the pages computed for members: a stream of sign-in
/// attempts cannot refuse those pages, and busy pages cannot refuse a sign-in.
const HASHING_SLOTS: usize = 2;

/// Fixed-window counters for one class of caller. Every class has a table of
/// its own, so a flood that fills one can never refuse a key from another.
struct Quotas {
    windows: HashMap<String, (Instant, u32)>,
    capacity: usize,
    swept: Instant,
}
impl Quotas {
    fn new(capacity: usize, now: Instant) -> Self {
        Self {
            windows: HashMap::new(),
            capacity,
            swept: now,
        }
    }
    /// Expired windows are dropped once per window, or once a second while
    /// the table is full, never on every request.
    fn sweep(&mut self, now: Instant) {
        let due = if self.windows.len() >= self.capacity {
            Duration::from_secs(1)
        } else {
            WINDOW
        };
        if now.duration_since(self.swept) >= due {
            self.windows
                .retain(|_, (at, _)| now.duration_since(*at) < WINDOW);
            self.swept = now;
        }
    }
    fn admit(&mut self, key: &str, limit: u32, now: Instant) -> bool {
        self.sweep(now);
        if let Some(window) = self.windows.get_mut(key) {
            return count(window, limit, now);
        }
        if limit == 0 || self.windows.len() >= self.capacity {
            return false;
        }
        self.windows.insert(key.to_owned(), (now, 1));
        true
    }
    /// Whether `admit` would take `key` now. Nothing is counted and no key is
    /// added.
    fn room(&mut self, key: &str, limit: u32, now: Instant) -> bool {
        self.sweep(now);
        match self.windows.get(key) {
            Some((started, used)) => now.duration_since(*started) >= WINDOW || *used < limit,
            None => limit > 0 && self.windows.len() < self.capacity,
        }
    }
}
fn count((started, used): &mut (Instant, u32), limit: u32, now: Instant) -> bool {
    if now.duration_since(*started) >= WINDOW {
        *started = now;
        *used = 0;
    }
    if *used >= limit {
        return false;
    }
    *used += 1;
    true
}

/// The network a caller who has not signed in is counted under.
///
/// One caller is not one address. An IPv6 subscriber is given a /64 at the
/// least (RFC 6177): 2^64 addresses, a new one for every request if they
/// like. A hosting customer commonly holds a /48, and an IPv4 one can hold a
/// /24. So a request is counted twice: under its `site` (the IPv4 address, or
/// the IPv6 /64) and under its `block` (the IPv4 /24, or the IPv6 /48), each
/// against a limit of its own. Moving to another address inside either one
/// changes neither count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    site: String,
    block: String,
}
impl Network {
    pub fn of(address: IpAddr) -> Self {
        // An IPv4 caller reached over IPv6 is still that IPv4 caller.
        let address = match address {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(address, IpAddr::V4),
            IpAddr::V4(_) => address,
        };
        match address {
            IpAddr::V4(v4) => {
                let [a, b, c, _] = v4.octets();
                Self {
                    site: v4.to_string(),
                    block: format!("{a}.{b}.{c}.0/24"),
                }
            }
            IpAddr::V6(v6) => {
                let [a, b, c, d, ..] = v6.segments();
                Self {
                    site: format!("{a:x}:{b:x}:{c:x}:{d:x}::/64"),
                    block: format!("{a:x}:{b:x}:{c:x}::/48"),
                }
            }
        }
    }
    /// Callers whose address is not known are all one caller, named `name`.
    pub fn unnamed(name: &str) -> Self {
        Self {
            site: name.to_owned(),
            block: name.to_owned(),
        }
    }
}

/// The address ranges Cloudflare's edge connects to an origin from, as
/// Cloudflare publishes them at <https://www.cloudflare.com/ips-v4> and
/// <https://www.cloudflare.com/ips-v6> (read 2026-11-25). They change rarely
/// and Cloudflare announces a change beforehand. A range missing here has
/// one effect: visitors relayed from it are counted together under
/// Cloudflare's own address, and are refused while `EDGE_ONLY` is enforced,
/// until the list is brought up to date or that setting is switched off.
const CLOUDFLARE_V4: [([u8; 4], u32); 15] = [
    ([173, 245, 48, 0], 20),
    ([103, 21, 244, 0], 22),
    ([103, 22, 200, 0], 22),
    ([103, 31, 4, 0], 22),
    ([141, 101, 64, 0], 18),
    ([108, 162, 192, 0], 18),
    ([190, 93, 240, 0], 20),
    ([188, 114, 96, 0], 20),
    ([197, 234, 240, 0], 22),
    ([198, 41, 128, 0], 17),
    ([162, 158, 0, 0], 15),
    ([104, 16, 0, 0], 13),
    ([104, 24, 0, 0], 14),
    ([172, 64, 0, 0], 13),
    ([131, 0, 72, 0], 22),
];
const CLOUDFLARE_V6: [([u16; 8], u32); 7] = [
    ([0x2400, 0xcb00, 0, 0, 0, 0, 0, 0], 32),
    ([0x2606, 0x4700, 0, 0, 0, 0, 0, 0], 32),
    ([0x2803, 0xf800, 0, 0, 0, 0, 0, 0], 32),
    ([0x2405, 0xb500, 0, 0, 0, 0, 0, 0], 32),
    ([0x2405, 0x8100, 0, 0, 0, 0, 0, 0], 32),
    ([0x2a06, 0x98c0, 0, 0, 0, 0, 0, 0], 29),
    ([0x2c0f, 0xf248, 0, 0, 0, 0, 0, 0], 32),
];
/// Whether `address` is one Cloudflare's edge connects from.
pub fn from_cloudflare(address: IpAddr) -> bool {
    // An IPv4 address reached over IPv6 is still that IPv4 address.
    let address = match address {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(address, IpAddr::V4),
        IpAddr::V4(_) => address,
    };
    match address {
        IpAddr::V4(v4) => {
            let address = u32::from(v4);
            CLOUDFLARE_V4.iter().any(|(network, bits)| {
                let unused = 32u32.saturating_sub(*bits);
                unused < 32 && address >> unused == u32::from(Ipv4Addr::from(*network)) >> unused
            })
        }
        IpAddr::V6(v6) => {
            let address = u128::from(v6);
            CLOUDFLARE_V6.iter().any(|(network, bits)| {
                let unused = 128u32.saturating_sub(*bits);
                unused < 128 && address >> unused == u128::from(Ipv6Addr::from(*network)) >> unused
            })
        }
    }
}

/// One kind of work done for callers who have not signed in, and how much of
/// it is done.
///
/// A limit per caller cannot hold alone: whoever has many networks is many
/// callers. So each kind also has a budget for all anonymous callers together
/// (a token bucket: `burst` at once and `per_minute` a minute after that, so
/// at most their sum in any one minute). The budget is sized from what the
/// work costs the parts of the service that members and trading share, and it
/// is the most a flood of networks can make this service do. Members are
/// counted by account and the worker by its own counter; neither is ever
/// counted against a budget here, so a spent budget refuses anonymous callers
/// of that one kind of work and nobody else.
#[derive(Debug)]
pub struct Anonymous {
    pub name: &'static str,
    /// Requests a minute from one site.
    pub site: u32,
    /// Requests a minute from one block, whatever its sites.
    pub block: u32,
    /// Requests from all anonymous callers together: at once, and a minute
    /// after that.
    pub burst: u32,
    pub per_minute: u32,
}
/// A token bucket: what is left, and when that was last worked out.
struct Budget {
    left: f64,
    at: Instant,
}
impl Budget {
    fn take(&mut self, kind: &Anonymous, now: Instant) -> bool {
        let waited = now.saturating_duration_since(self.at).as_secs_f64();
        let refilled = self.left + waited * f64::from(kind.per_minute) / 60.;
        self.left = refilled.min(f64::from(kind.burst));
        self.at = now;
        if self.left < 1. {
            return false;
        }
        self.left -= 1.;
        true
    }
}
/// The counts and the budget of one kind of anonymous work.
struct Gate {
    sites: Quotas,
    blocks: Quotas,
    budget: Budget,
}
impl Gate {
    fn admit(&mut self, kind: &Anonymous, from: &Network, now: Instant) -> bool {
        // A caller past its own limit is refused before the budget is
        // touched: one network spends its own share of it and no more.
        if !self.sites.room(&from.site, kind.site, now)
            || !self.blocks.room(&from.block, kind.block, now)
        {
            return false;
        }
        // A newcomer is kept only once the budget has admitted it. A refused
        // request adds no key, so the tables hold at most what the budget
        // admits in a window, however many networks ask: they cannot be
        // filled to lock later callers out.
        if !self.budget.take(kind, now) {
            return false;
        }
        let site = self.sites.admit(&from.site, kind.site, now);
        let block = self.blocks.admit(&from.block, kind.block, now);
        site && block
    }
}

pub struct Auth {
    bot_secret: SecretString,
    jwt_secret: SecretString,
    // The worker has a counter of its own rather than a table entry: no volume
    // of member or anonymous traffic can make its key the one that is refused.
    worker: Mutex<(Instant, u32)>,
    members: Mutex<Quotas>,
    scopes: Mutex<HashMap<&'static str, Quotas>>,
    scope_keys: usize,
    // Each kind of anonymous work has counts and a budget of its own, so one
    // kind running out refuses no other.
    anonymous: Mutex<HashMap<&'static str, Gate>>,
    hashing: std::sync::Arc<tokio::sync::Semaphore>,
}
impl Auth {
    /// A slot to hash or verify one password in, held until that is done, or
    /// `RateLimited` while every slot is taken.
    pub fn hashing_permit(&self) -> Result<tokio::sync::OwnedSemaphorePermit, ApiError> {
        self.hashing
            .clone()
            .try_acquire_owned()
            .map_err(|_| ApiError::RateLimited)
    }
    pub fn issue_session(&self, user_id: &str, email: &str) -> Result<String, ApiError> {
        let now = Utc::now().timestamp() as u64;
        jsonwebtoken::encode(
            &jsonwebtoken::Header::new(Algorithm::HS256),
            &serde_json::json!({"userId":user_id,"email":email,"iat":now,"exp":now+7*86400}),
            &jsonwebtoken::EncodingKey::from_secret(self.jwt_secret.expose_secret().as_bytes()),
        )
        .map_err(|_| ApiError::Unavailable)
    }

    /// How many requests this member has been counted for in the current window.
    #[cfg(test)]
    pub(crate) fn member_requests(&self, id: &str) -> u32 {
        self.members
            .lock()
            .unwrap()
            .windows
            .get(id)
            .map_or(0, |window| window.1)
    }
    pub fn new(bot_secret: SecretString, jwt_secret: SecretString) -> Result<Self, ApiError> {
        Self::with_capacity(bot_secret, jwt_secret, MEMBER_KEYS, SCOPE_KEYS)
    }
    fn with_capacity(
        bot_secret: SecretString,
        jwt_secret: SecretString,
        member_keys: usize,
        scope_keys: usize,
    ) -> Result<Self, ApiError> {
        // Deployment must supply independent high-entropy keys. A missing key
        // must never turn a protected route into a public route.
        if bot_secret.expose_secret().len() < 32
            || jwt_secret.expose_secret().len() < 32
            || secure_eq(bot_secret.expose_secret(), jwt_secret.expose_secret())
        {
            return Err(ApiError::Invalid);
        }
        let now = Instant::now();
        Ok(Self {
            bot_secret,
            jwt_secret,
            worker: Mutex::new((now, 0)),
            members: Mutex::new(Quotas::new(member_keys, now)),
            scopes: Mutex::new(HashMap::new()),
            scope_keys,
            anonymous: Mutex::new(HashMap::new()),
            hashing: std::sync::Arc::new(tokio::sync::Semaphore::new(HASHING_SLOTS)),
        })
    }
    pub fn authenticate(&self, headers: &HeaderMap) -> Result<Principal, ApiError> {
        let principal = self.verify(headers)?;
        self.check_quota(&principal, Instant::now())?;
        Ok(principal)
    }
    pub fn verify(&self, headers: &HeaderMap) -> Result<Principal, ApiError> {
        let principal = if let Some(provided) = headers.get("x-bot-secret") {
            // Invalid bot credentials never fall through to a user identity.
            if headers.get_all("x-bot-secret").iter().count() != 1
                || !secure_eq(
                    provided.to_str().map_err(|_| ApiError::Unauthorized)?,
                    self.bot_secret.expose_secret(),
                )
            {
                return Err(ApiError::Unauthorized);
            }
            Principal::Bot
        } else {
            let auth = headers
                .get("authorization")
                .and_then(|s| s.to_str().ok())
                .and_then(|s| s.strip_prefix("Bearer "))
                .filter(|s| s.len() <= 8192)
                .ok_or(ApiError::Unauthorized)?;
            if headers.get_all("authorization").iter().count() != 1 {
                return Err(ApiError::Unauthorized);
            }
            let mut validation = Validation::new(Algorithm::HS256);
            validation.leeway = 0;
            validation.set_required_spec_claims(&["exp", "iat"]);
            let claims = decode::<Claims>(
                auth,
                &DecodingKey::from_secret(self.jwt_secret.expose_secret().as_bytes()),
                &validation,
            )
            .map_err(|_| ApiError::Unauthorized)?
            .claims;
            if !valid_user_id(&claims.user_id)
                || claims.iat > Utc::now().timestamp().max(0) as u64 + 60
                || claims.exp <= claims.iat
            {
                return Err(ApiError::Unauthorized);
            }
            Principal::User(claims.user_id)
        };
        Ok(principal)
    }
    fn check_quota(&self, who: &Principal, now: Instant) -> Result<(), ApiError> {
        let admitted = match who {
            Principal::Bot => count(
                &mut *self.worker.lock().map_err(|_| ApiError::Unavailable)?,
                WORKER_LIMIT,
                now,
            ),
            Principal::User(id) => self
                .members
                .lock()
                .map_err(|_| ApiError::Unavailable)?
                .admit(id, MEMBER_LIMIT, now),
        };
        if admitted {
            Ok(())
        } else {
            Err(ApiError::RateLimited)
        }
    }
    /// A limit for one named kind of request, counted per subject (a client
    /// address, an account). Scopes are fixed in code and independent of each
    /// other and of authenticated traffic.
    pub fn scoped_quota(
        &self,
        scope: &'static str,
        subject: &str,
        limit: u32,
    ) -> Result<(), ApiError> {
        self.scoped_quota_at(scope, subject, limit, Instant::now())
    }
    fn scoped_quota_at(
        &self,
        scope: &'static str,
        subject: &str,
        limit: u32,
        now: Instant,
    ) -> Result<(), ApiError> {
        let mut scopes = self.scopes.lock().map_err(|_| ApiError::Unavailable)?;
        let table = scopes
            .entry(scope)
            .or_insert_with(|| Quotas::new(self.scope_keys, now));
        if table.admit(subject, limit, now) {
            Ok(())
        } else {
            Err(ApiError::RateLimited)
        }
    }
    /// Admits one request for a kind of anonymous work from a network, or
    /// answers `RateLimited`: the network is past its own limit, or all
    /// anonymous callers together have spent that work's budget.
    pub fn admit_anonymous(&self, kind: &Anonymous, from: &Network) -> Result<(), ApiError> {
        self.admit_anonymous_at(kind, from, Instant::now())
    }
    fn admit_anonymous_at(
        &self,
        kind: &Anonymous,
        from: &Network,
        now: Instant,
    ) -> Result<(), ApiError> {
        let mut gates = self.anonymous.lock().map_err(|_| ApiError::Unavailable)?;
        let gate = gates.entry(kind.name).or_insert_with(|| Gate {
            sites: Quotas::new(self.scope_keys, now),
            blocks: Quotas::new(self.scope_keys, now),
            budget: Budget {
                left: f64::from(kind.burst),
                at: now,
            },
        });
        if gate.admit(kind, from, now) {
            Ok(())
        } else {
            Err(ApiError::RateLimited)
        }
    }
}
pub fn secure_eq(a: &str, b: &str) -> bool {
    bool::from(Sha256::digest(a.as_bytes()).ct_eq(&Sha256::digest(b.as_bytes())))
}
/// Credentials go only to a configured HTTPS origin, a Railway private host,
/// or an explicitly permitted local development origin. Never follow redirects.
pub fn backend_url(raw: &str, allow_loopback: bool) -> Result<reqwest::Url, ApiError> {
    let url = reqwest::Url::parse(raw).map_err(|_| ApiError::Invalid)?;
    let host = url.host_str().ok_or(ApiError::Invalid)?;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(ApiError::Invalid);
    }
    let local = matches!(host, "localhost" | "127.0.0.1" | "[::1]");
    let private = host.ends_with(".railway.internal") && host != ".railway.internal";
    if url.scheme() != "https"
        && !(url.scheme() == "http" && (private || (allow_loopback && local)))
    {
        return Err(ApiError::Invalid);
    }
    Ok(url)
}
pub fn http_client() -> Result<reqwest::Client, ApiError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| ApiError::Unavailable)
}
/// The one client, and so the one connection pool, for callers that would
/// otherwise build a client per account or per request. Same timeouts and
/// no-redirect policy as [`http_client`]; clones share the pool.
pub fn shared_http_client() -> Result<reqwest::Client, ApiError> {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client.clone());
    }
    let client = http_client()?;
    Ok(CLIENT.get_or_init(|| client).clone())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn auth() -> Auth {
        Auth::new("b".repeat(48).into(), "j".repeat(48).into()).unwrap()
    }
    fn headers(id: &str, exp: u64, iat: u64) -> HeaderMap {
        let c = Claims {
            user_id: id.into(),
            exp,
            iat,
        };
        let jwt = jsonwebtoken::encode(
            &jsonwebtoken::Header::new(Algorithm::HS256),
            &c,
            &jsonwebtoken::EncodingKey::from_secret("j".repeat(48).as_bytes()),
        )
        .unwrap();
        let mut h = HeaderMap::new();
        h.insert("authorization", format!("Bearer {jwt}").parse().unwrap());
        h
    }
    #[test]
    fn auth_fails_closed_and_user_cannot_get_credentials() {
        let a = auth();
        assert!(a.authenticate(&HeaderMap::new()).is_err());
        let now = Utc::now().timestamp() as u64;
        let p = a.authenticate(&headers("alice", now + 100, now)).unwrap();
        assert!(p.bot_only().is_err());
        assert_eq!(p.user(None).unwrap(), "alice");
        assert!(p.user(Some("bob")).is_err());
        assert!(
            a.authenticate(&headers("alice", now - 1, now - 100))
                .is_err()
        );
        assert!(a.authenticate(&headers("", now + 100, now)).is_err());
    }
    #[test]
    fn bot_is_separate_and_wrong_secret_cannot_fall_through() {
        let a = auth();
        let now = Utc::now().timestamp() as u64;
        let mut h = headers("alice", now + 100, now);
        h.insert("x-bot-secret", "incorrect".parse().unwrap());
        assert!(a.authenticate(&h).is_err());
        h.insert("x-bot-secret", "b".repeat(48).parse().unwrap());
        let p = a.authenticate(&h).unwrap();
        assert_eq!(p, Principal::Bot);
        assert!(p.bot_only().is_ok());
        assert!(p.user(None).is_err());
        assert_eq!(p.user(Some("bob")).unwrap(), "bob");
    }
    #[test]
    fn transport_rejects_credential_urls() {
        for s in [
            "http://public.example",
            "https://key:secret@example.com",
            "https://example.com?apiKey=secret",
            "file:///tmp/key",
        ] {
            assert!(backend_url(s, false).is_err());
        }
        assert!(backend_url("http://localhost:3001", false).is_err());
        assert!(backend_url("http://localhost:3001", true).is_ok());
        assert!(backend_url("http://api.railway.internal:3001", false).is_ok());
    }
    #[tokio::test]
    async fn the_shared_client_is_one_connection_pool_with_the_usual_transport_policy() {
        use axum::{extract::ConnectInfo, http::header::LOCATION, routing::get};
        use std::{collections::BTreeSet, net::SocketAddr, sync::Arc};
        // The server tells connections apart by the port each one comes from.
        let connections: Arc<Mutex<BTreeSet<u16>>> = Arc::default();
        let seen = connections.clone();
        let routes = axum::Router::new()
            .route(
                "/",
                get(move |ConnectInfo(peer): ConnectInfo<SocketAddr>| {
                    seen.lock().unwrap().insert(peer.port());
                    async {}
                }),
            )
            .route(
                "/moved",
                get(|| async { (StatusCode::FOUND, [(LOCATION, "/")]) }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let service = routes.into_make_service_with_connect_info::<SocketAddr>();
        tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });
        let fetch = |client: reqwest::Client, path: &'static str| {
            let url = format!("{url}{path}");
            async move {
                let response = client.get(url).send().await.unwrap();
                let status = response.status();
                response.bytes().await.unwrap();
                status
            }
        };
        // Every caller gets the same pool: later requests reuse the connection.
        for _ in 0..3 {
            let status = fetch(shared_http_client().unwrap(), "/").await;
            assert_eq!(status, StatusCode::OK);
        }
        assert_eq!(connections.lock().unwrap().len(), 1);
        // A client built for the occasion opens a connection of its own.
        fetch(http_client().unwrap(), "/").await;
        assert_eq!(connections.lock().unwrap().len(), 2);
        // Redirects are still never followed.
        let status = fetch(shared_http_client().unwrap(), "/moved").await;
        assert_eq!(status, StatusCode::FOUND);
        assert_eq!(connections.lock().unwrap().len(), 2);
    }
    /// What every unreadable request gets back from the strict extractors.
    const REFUSAL: &str = r#"{"success":false,"error":"Invalid request"}"#;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Order {
        coin: String,
        #[serde(default)]
        reduce_only: bool,
    }
    fn order_routes() -> axum::Router {
        use axum::routing::{get, post};
        axum::Router::new()
            .route(
                "/body",
                post(|strict::Json(o): strict::Json<Order>| async move {
                    format!("{} {}", o.coin, o.reduce_only)
                }),
            )
            .route(
                "/optional",
                post(|o: Option<strict::Json<Order>>| async move {
                    o.map_or("none".to_owned(), |strict::Json(o)| o.coin)
                }),
            )
            .route(
                "/query",
                get(|strict::Query(o): strict::Query<Order>| async move { o.coin }),
            )
            // The parser's refusal as axum gives it, for comparison only.
            .route(
                "/plain",
                post(|axum::Json(o): axum::Json<Order>| async move { o.coin }),
            )
    }
    async fn send(
        app: &axum::Router,
        method: &str,
        uri: &str,
        content_type: Option<&str>,
        body: &str,
    ) -> (StatusCode, String) {
        use tower::ServiceExt;
        let mut request = axum::http::Request::builder().method(method).uri(uri);
        if let Some(content_type) = content_type {
            request = request.header("content-type", content_type);
        }
        let response = app
            .clone()
            .oneshot(
                request
                    .body(axum::body::Body::from(body.to_owned()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), 64 * 1024)
            .await
            .unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn a_request_that_cannot_be_read_gets_the_usual_refusal_and_nothing_about_why() {
        let app = order_routes();
        let json = Some("application/json");
        let post = |body: &'static str| send(&app, "POST", "/body", json, body);
        assert_eq!(post(r#"{"coin":"BTC"}"#).await.1, "BTC false");
        assert_eq!(
            post(r#"{"coin":"BTC","reduceOnly":true}"#).await.1,
            "BTC true"
        );
        // A field the type does not declare is refused like anything else
        // that cannot be read, and the answer names no field and quotes nothing.
        for body in [
            r#"{"coin":"BTC","unexpectedField":"quoted-value"}"#,
            r#"{"reduceOnly":true}"#,
            r#"{"coin":7}"#,
            r#"{"coin":"BTC""#,
            "",
        ] {
            let (status, reply) = post(body).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
            assert_eq!(reply, REFUSAL, "{body}");
        }
        let (status, reply) = send(&app, "POST", "/body", None, r#"{"coin":"BTC"}"#).await;
        assert_eq!((status, reply.as_str()), (StatusCode::BAD_REQUEST, REFUSAL));
        // An optional body: none at all is no body; one that is sent is read
        // as strictly as any other.
        let optional = |content_type, body| send(&app, "POST", "/optional", content_type, body);
        assert_eq!(optional(None, "").await.1, "none");
        assert_eq!(optional(json, r#"{"coin":"ETH"}"#).await.1, "ETH");
        let (status, reply) = optional(json, r#"{"coin":"ETH","unexpectedField":1}"#).await;
        assert_eq!((status, reply.as_str()), (StatusCode::BAD_REQUEST, REFUSAL));
        // Query strings the same way.
        let query = |uri| send(&app, "GET", uri, None, "");
        assert_eq!(query("/query?coin=SOL").await.1, "SOL");
        for uri in [
            "/query?coin=SOL&unexpectedField=quoted-value",
            "/query?coin=SOL&reduceOnly=maybe",
            "/query",
        ] {
            let (status, reply) = query(uri).await;
            assert_eq!(
                (status, reply.as_str()),
                (StatusCode::BAD_REQUEST, REFUSAL),
                "{uri}"
            );
        }
    }

    #[tokio::test]
    async fn what_the_caller_sent_is_never_logged_when_a_request_is_refused() {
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
            .with_max_level(tracing::Level::TRACE)
            .with_writer(move || writer.clone())
            .finish();
        let _logging = tracing::dispatcher::set_default(&subscriber.into());
        let app = order_routes();
        let json = Some("application/json");
        let body = r#"{"coin":"BTC","unexpectedField":"quoted-value"}"#;
        let logged = || String::from_utf8(output.lock().unwrap().clone()).unwrap();
        send(&app, "POST", "/body", json, body).await;
        send(&app, "POST", "/optional", json, body).await;
        send(
            &app,
            "GET",
            "/query?coin=SOL&unexpectedField=quoted-value",
            None,
            "",
        )
        .await;
        assert!(!logged().contains("unexpectedField"), "{}", logged());
        assert!(!logged().contains("quoted-value"), "{}", logged());
        // axum's own extractor does log the parser's words at trace level,
        // which is what the strict extractors keep out of the log.
        send(&app, "POST", "/plain", json, body).await;
        assert!(logged().contains("unexpectedField"), "{}", logged());
    }

    #[test]
    fn password_hashing_has_a_few_slots_of_its_own() {
        let a = auth();
        let held: Vec<_> = (0..HASHING_SLOTS)
            .map(|_| a.hashing_permit().unwrap())
            .collect();
        assert!(matches!(a.hashing_permit(), Err(ApiError::RateLimited)));
        // A slot is free again as soon as a hash is done.
        drop(held);
        drop(a.hashing_permit().unwrap());
        // Another instance has slots of its own.
        let _held: Vec<_> = (0..HASHING_SLOTS)
            .map(|_| a.hashing_permit().unwrap())
            .collect();
        drop(auth().hashing_permit().unwrap());
    }
    #[test]
    fn secrets_are_required_and_distinct() {
        assert!(Auth::new("".into(), "j".repeat(48).into()).is_err());
        assert!(Auth::new("x".repeat(48).into(), "x".repeat(48).into()).is_err());
    }
    fn small(member_keys: usize, scope_keys: usize) -> Auth {
        Auth::with_capacity(
            "b".repeat(48).into(),
            "j".repeat(48).into(),
            member_keys,
            scope_keys,
        )
        .unwrap()
    }
    fn bot_headers() -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert("x-bot-secret", "b".repeat(48).parse().unwrap());
        h
    }
    #[test]
    fn each_key_is_limited_and_recovers_with_the_window() {
        let a = auth();
        let t = Instant::now();
        let alice = Principal::User("alice".into());
        for _ in 0..MEMBER_LIMIT {
            a.check_quota(&alice, t).unwrap();
        }
        assert!(matches!(
            a.check_quota(&alice, t),
            Err(ApiError::RateLimited)
        ));
        // Another member and the worker are unaffected by alice's limit.
        a.check_quota(&Principal::User("bob".into()), t).unwrap();
        for _ in 0..WORKER_LIMIT {
            a.check_quota(&Principal::Bot, t).unwrap();
        }
        assert!(a.check_quota(&Principal::Bot, t).is_err());
        // Inside the window nothing has recovered; at the boundary it has.
        let late = t + WINDOW - Duration::from_secs(1);
        assert!(a.check_quota(&alice, late).is_err());
        assert!(a.check_quota(&Principal::Bot, late).is_err());
        a.check_quota(&alice, t + WINDOW).unwrap();
        a.check_quota(&Principal::Bot, t + WINDOW).unwrap();

        for _ in 0..3 {
            a.scoped_quota_at("auth", "203.0.113.7", 3, t).unwrap();
        }
        assert!(a.scoped_quota_at("auth", "203.0.113.7", 3, t).is_err());
        a.scoped_quota_at("auth", "203.0.113.8", 3, t).unwrap();
        a.scoped_quota_at("auth", "203.0.113.7", 3, t + WINDOW)
            .unwrap();
        assert!(a.scoped_quota_at("auth", "203.0.113.9", 0, t).is_err());
    }
    #[test]
    fn a_flood_of_anonymous_clients_cannot_refuse_the_worker_or_members() {
        let a = small(8, 8);
        let t = Instant::now();
        for client in 0..8 {
            a.scoped_quota_at("sky", &format!("198.51.100.{client}"), 180, t)
                .unwrap();
        }
        // That table is full: it fails closed for new anonymous clients only.
        assert!(matches!(
            a.scoped_quota_at("sky", "198.51.100.200", 180, t),
            Err(ApiError::RateLimited)
        ));
        a.scoped_quota_at("sky", "198.51.100.3", 180, t).unwrap();

        // The worker, members who were already active, members arriving now,
        // and every other scope are untouched.
        assert_eq!(a.authenticate(&bot_headers()).unwrap(), Principal::Bot);
        let now = Utc::now().timestamp() as u64;
        for member in ["alice", "bob"] {
            let p = a.authenticate(&headers(member, now + 100, now)).unwrap();
            assert_eq!(p, Principal::User(member.into()));
        }
        a.scoped_quota_at("auth", "198.51.100.200", 30, t).unwrap();
        a.scoped_quota_at("payment-recovery", "alice", 5, t)
            .unwrap();
    }
    #[test]
    fn a_full_member_table_cannot_refuse_the_worker_and_frees_itself() {
        let a = small(4, 4);
        let t = Instant::now();
        for member in 0..4 {
            a.check_quota(&Principal::User(format!("m{member}")), t)
                .unwrap();
        }
        assert!(a.check_quota(&Principal::User("late".into()), t).is_err());
        a.check_quota(&Principal::User("m2".into()), t).unwrap();
        a.check_quota(&Principal::Bot, t).unwrap();
        a.scoped_quota_at("sky", "198.51.100.1", 180, t).unwrap();
        // Capacity is a per-window bound: once the window has passed, expired
        // keys are swept and newcomers are admitted again.
        let later = t + WINDOW;
        a.check_quota(&Principal::User("late".into()), later)
            .unwrap();
        assert_eq!(a.members.lock().unwrap().windows.len(), 1);
    }
    #[test]
    fn a_full_table_is_swept_at_most_once_a_second() {
        let mut q = Quotas::new(2, Instant::now());
        let t = q.swept;
        assert!(q.admit("a", 5, t));
        assert!(q.admit("b", 5, t + Duration::from_secs(30)));
        // Full, nothing expired yet: this request sweeps and is refused.
        assert!(!q.admit("c", 5, t + WINDOW - Duration::from_millis(1)));
        // "a" has now expired, but the table was swept a millisecond ago.
        assert!(!q.admit("c", 5, t + WINDOW));
        assert!(q.admit("c", 5, t + WINDOW + Duration::from_secs(1)));
        assert_eq!(q.windows.len(), 2);
        assert!(q.windows.contains_key("b") && q.windows.contains_key("c"));
    }

    #[test]
    fn cloudflares_addresses_are_the_ranges_it_publishes() {
        // Written out the way cloudflare.com/ips lists them, to compare by eye.
        let v4 = CLOUDFLARE_V4.map(|(net, bits)| format!("{}/{bits}", Ipv4Addr::from(net)));
        assert_eq!(
            v4,
            [
                "173.245.48.0/20",
                "103.21.244.0/22",
                "103.22.200.0/22",
                "103.31.4.0/22",
                "141.101.64.0/18",
                "108.162.192.0/18",
                "190.93.240.0/20",
                "188.114.96.0/20",
                "197.234.240.0/22",
                "198.41.128.0/17",
                "162.158.0.0/15",
                "104.16.0.0/13",
                "104.24.0.0/14",
                "172.64.0.0/13",
                "131.0.72.0/22",
            ]
        );
        let v6 = CLOUDFLARE_V6.map(|(net, bits)| format!("{}/{bits}", Ipv6Addr::from(net)));
        assert_eq!(
            v6,
            [
                "2400:cb00::/32",
                "2606:4700::/32",
                "2803:f800::/32",
                "2405:b500::/32",
                "2405:8100::/32",
                "2a06:98c0::/29",
                "2c0f:f248::/32",
            ]
        );
        let from = |address: &str| from_cloudflare(address.parse().unwrap());
        // Both ends of a range are in it, also reached over IPv6.
        for inside in [
            "188.114.96.0",
            "188.114.111.255",
            "104.16.0.1",
            "172.71.255.255",
            "2606:4700::1",
            "2a06:98c7:ffff::1",
            "::ffff:188.114.97.0",
        ] {
            assert!(from(inside), "{inside}");
        }
        // The address either side of one is not, and neither is anyone else.
        for outside in [
            "188.114.95.255",
            "188.114.112.0",
            "172.72.0.0",
            "153.52.255.57",
            "203.0.113.7",
            "10.250.0.4",
            "2606:4701::1",
            "2a06:98c8::1",
            "2001:db8::1",
            "::1",
        ] {
            assert!(!from(outside), "{outside}");
        }
    }

    fn net(address: &str) -> Network {
        Network::of(address.parse().unwrap())
    }
    /// Three a minute from a site, five from a block, and for everyone
    /// together eight at once and four a minute after that.
    const CHARTS: Anonymous = Anonymous {
        name: "charts",
        site: 3,
        block: 5,
        burst: 8,
        per_minute: 4,
    };
    fn charts(a: &Auth, from: &str, at: Instant) -> bool {
        a.admit_anonymous_at(&CHARTS, &net(from), at).is_ok()
    }
    #[test]
    fn a_caller_is_its_network_not_its_address() {
        // Every address of one IPv6 site is the same caller.
        assert_eq!(
            net("2001:db8:1:2::1"),
            net("2001:db8:1:2:ffff:ffff:ffff:ffff")
        );
        // Another site of the same block is another caller under one ceiling.
        let (here, next_door) = (net("2001:db8:1:2::1"), net("2001:db8:1:3::1"));
        assert_ne!(here.site, next_door.site);
        assert_eq!(here.block, next_door.block);
        assert_ne!(net("2001:db8:1::1").block, net("2001:db8:2::1").block);
        // IPv4 is the address under its /24, also when it arrives over IPv6.
        let four = net("203.0.113.7");
        assert_eq!(four.site, "203.0.113.7");
        assert_eq!(four.block, "203.0.113.0/24");
        assert_eq!(net("::ffff:203.0.113.7"), four);
        assert_eq!(net("203.0.113.200").block, four.block);
        assert_ne!(net("203.0.114.7").block, four.block);
    }
    #[test]
    fn changing_address_inside_a_network_gains_nothing() {
        let a = auth();
        let t = Instant::now();
        // Three a minute from one site, whichever of its addresses sends them.
        for host in 1..=3 {
            assert!(charts(&a, &format!("2001:db8:1:2::{host}"), t));
        }
        assert!(!charts(&a, "2001:db8:1:2::99", t));
        // The block allows five: two more from its other sites, then nothing,
        // however many sites it has.
        assert!(charts(&a, "2001:db8:1:3::1", t));
        assert!(charts(&a, "2001:db8:1:4::1", t));
        for site in 5..500 {
            assert!(!charts(&a, &format!("2001:db8:1:{site:x}::1"), t));
        }
        // Another block is another caller, and the window gives the first back.
        assert!(charts(&a, "2001:db8:2:1::1", t));
        assert!(charts(&a, "2001:db8:1:2::1", t + WINDOW));
    }
    #[test]
    fn anonymous_callers_together_cannot_pass_their_budget() {
        let a = auth();
        let t = Instant::now();
        // Each of these is a block of its own, well within its own limits.
        let from = |n: u32| format!("2001:db8:{n:x}::1");
        for n in 0..8 {
            assert!(charts(&a, &from(n), t));
        }
        // The budget is spent: a ninth network is refused, and so is the first.
        assert!(!charts(&a, &from(8), t));
        assert!(!charts(&a, &from(0), t));
        // It comes back at four a minute: after half a minute, two more.
        let later = t + Duration::from_secs(30);
        assert!(charts(&a, &from(8), later));
        assert!(charts(&a, &from(9), later));
        assert!(!charts(&a, &from(10), later));
        // However long nobody asks, it never holds more than its eight.
        let rested = t + Duration::from_secs(3600);
        for n in 20..28 {
            assert!(charts(&a, &from(n), rested));
        }
        assert!(!charts(&a, &from(28), rested));
    }
    #[test]
    fn a_caller_past_its_own_limit_spends_none_of_the_budget() {
        let a = auth();
        let t = Instant::now();
        for _ in 0..3 {
            assert!(charts(&a, "198.51.100.7", t));
        }
        for _ in 0..1000 {
            assert!(!charts(&a, "198.51.100.7", t));
        }
        // Five of the eight are still there for everyone else.
        for n in 0..5 {
            assert!(charts(&a, &format!("203.0.{n}.1"), t));
        }
        assert!(!charts(&a, "203.0.9.1", t));
    }
    #[test]
    fn refused_newcomers_are_not_kept_so_a_flood_of_networks_fills_no_table() {
        let a = small(8, 16);
        let t = Instant::now();
        for n in 0..10_000u32 {
            charts(&a, &format!("2001:{:x}:{:x}::1", n >> 16, n & 0xffff), t);
        }
        {
            let gates = a.anonymous.lock().unwrap();
            // Eight were admitted, and only they are remembered.
            assert_eq!(gates["charts"].sites.windows.len(), 8);
            assert_eq!(gates["charts"].blocks.windows.len(), 8);
        }
        // So a newcomer is admitted again as soon as the budget has one.
        assert!(charts(&a, "2001:ffff:1::1", t + Duration::from_secs(15)));
    }
    #[test]
    fn one_kind_of_anonymous_work_running_out_leaves_the_rest_alone() {
        const SIGN_IN: Anonymous = Anonymous {
            name: "sign-in",
            ..CHARTS
        };
        let a = auth();
        let t = Instant::now();
        for n in 0..8 {
            assert!(charts(&a, &format!("203.0.{n}.1"), t));
        }
        assert!(!charts(&a, "203.0.99.1", t));
        // Another kind of work has counts and a budget of its own.
        a.admit_anonymous_at(&SIGN_IN, &net("203.0.99.1"), t)
            .unwrap();
        a.admit_anonymous_at(&SIGN_IN, &net("203.0.0.1"), t)
            .unwrap();
        // Members, the worker and the limits counted by account never drew on
        // it either.
        assert_eq!(a.authenticate(&bot_headers()).unwrap(), Principal::Bot);
        let now = Utc::now().timestamp() as u64;
        a.authenticate(&headers("alice", now + 100, now)).unwrap();
        a.scoped_quota_at("payment-recovery", "alice", 5, t)
            .unwrap();
    }
}
