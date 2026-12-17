use super::{Error, Platform, Result, User};
use crate::security::strict;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use chrono::{Datelike, NaiveDate, NaiveTime};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde_json::{Value, json};
mod password;
pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/auth/register", post(register))
        .route("/api/auth/login", post(login))
        .route("/api/auth/verify", get(verify))
        .route("/api/auth/privy", post(privy))
        .route("/api/auth/alchemy", post(alchemy))
        .route("/api/auth/birth-data", get(get_birth).post(set_birth))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Credentials {
    email: String,
    password: String,
}
/// The length in bytes a new password may have. The upper bound was 72 while
/// bcrypt hashed them, which reads no further; Argon2id reads every byte.
const NEW_PASSWORD_BYTES: std::ops::RangeInclusive<usize> = 8..=128;
/// The longest password a sign-in reads, whatever the account was made with.
const SIGN_IN_PASSWORD_BYTES: usize = 1024;
fn valid_email(s: &str) -> bool {
    s.len() <= 254
        && s.split_once('@')
            .is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.starts_with('.'))
        && !s.chars().any(|c| c.is_whitespace() || c.is_control())
}
fn session(s: &Platform, u: User) -> Result<Json<Value>> {
    let token = s.core.auth.issue_session(u.id(), u.text("email"))?;
    Ok(Json(
        json!({"success":true,"token":token,"user":u.public()}),
    ))
}
/// The row of a new account, for both ways of signing up. The password hash
/// is stored as bytes in `password_hash_bytes` and in no other column.
async fn create_account(
    s: &Platform,
    id: &str,
    email: &str,
    hash: &str,
    identity: Option<&str>,
    wallet: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO users(id,email,password_hash_bytes,alchemy_id,wallet_address) VALUES($1,$2,$3,$4,$5)",
    )
    .bind(id)
    .bind(email)
    .bind(hash.as_bytes())
    .bind(identity)
    .bind(wallet)
    .execute(&s.db.pool)
    .await?;
    Ok(())
}
async fn register(
    State(s): State<Platform>,
    strict::Json(b): strict::Json<Credentials>,
) -> Result<(StatusCode, Json<Value>)> {
    if !valid_email(&b.email) || !NEW_PASSWORD_BYTES.contains(&b.password.len()) {
        return Err(Error::Invalid);
    }
    let permit = s.core.auth.hashing_permit()?;
    let hash = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        password::hash(b.password.as_bytes())
    })
    .await
    .map_err(|_| Error::Unavailable)?
    .ok_or(Error::Unavailable)?;
    let id = format!(
        "user_{}_{}",
        chrono::Utc::now().timestamp_millis(),
        uuid::Uuid::new_v4().simple()
    );
    create_account(&s, &id, &b.email, &hash, None, None).await?;
    Ok((
        StatusCode::CREATED,
        session(&s, s.db.user(&id).await?.ok_or(Error::Unavailable)?)?,
    ))
}
async fn login(
    State(s): State<Platform>,
    strict::Json(b): strict::Json<Credentials>,
) -> Result<Json<Value>> {
    if !valid_email(&b.email) || b.password.is_empty() || b.password.len() > SIGN_IN_PASSWORD_BYTES
    {
        return Err(Error::Invalid);
    }
    let user = s.db.email(&b.email).await?;
    // An account without a hash is checked like an email nobody has.
    let stored = match &user {
        Some(u) => match s.db.password(u.id()).await {
            Ok(hash) => Some(hash),
            Err(Error::Unauthorized) => None,
            Err(other) => return Err(other),
        },
        None => None,
    };
    let permit = s.core.auth.hashing_permit()?;
    let (check, stored) = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let hash = stored.as_ref().map(ExposeSecret::expose_secret);
        (password::check(b.password.as_bytes(), hash), stored)
    })
    .await
    .map_err(|_| Error::Unavailable)?;
    if check == password::Check::Invalid {
        return Err(Error::Unauthorized);
    }
    let user = user.ok_or(Error::Unauthorized)?;
    if let (password::Check::Replace(replacement), Some(stored)) = (check, stored) {
        replace_hash(&s, user.id(), &stored, &replacement).await;
    }
    session(&s, user)
}
/// Stores the Argon2id hash that replaces a member's older one, unless the
/// stored hash has changed since it was checked. The member is signed in
/// either way: a hash that could not be stored is replaced at a later sign-in.
async fn replace_hash(s: &Platform, id: &str, old: &SecretString, new: &str) {
    let replaced = sqlx::query(
        "UPDATE users SET password_hash_bytes=$1 WHERE id=$2 AND password_hash_bytes=$3",
    )
    .bind(new.as_bytes())
    .bind(id)
    .bind(old.expose_secret().as_bytes())
    .execute(&s.db.pool)
    .await;
    if replaced.is_err() {
        tracing::warn!(
            target: "astradia::auth",
            error_code = "password_hash_not_replaced",
            "A password hash was not replaced at sign-in; the member is signed in and it is replaced at a later sign-in"
        );
    }
}
async fn verify(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    let u = s.db.user(&id).await?.ok_or(Error::Unauthorized)?;
    Ok(Json(json!({"success":true,"user":u.public()})))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PrivyBody {
    access_token: String,
    email: Option<String>,
    wallet_address: Option<String>,
}
#[derive(Deserialize, Clone)]
struct PrivyClaims {
    sub: String,
    exp: u64,
}
/// How long a fetched Privy key set is used before it is fetched again.
const PRIVY_KEYS_TTL: std::time::Duration = std::time::Duration::from_secs(300);
/// After a failed fetch, sign-ins fail fast for this long instead of each
/// waiting on the same unavailable endpoint.
const PRIVY_KEYS_RETRY: std::time::Duration = std::time::Duration::from_secs(10);
struct PrivyKeys {
    app: String,
    at: std::time::Instant,
    /// `None` records a failed fetch.
    keys: Option<std::sync::Arc<JwkSet>>,
}
enum KeyLookup {
    Ready(std::sync::Arc<JwkSet>),
    Backoff,
    Fetch,
}
fn key_lookup(cache: &Option<PrivyKeys>, app: &str, now: std::time::Instant) -> KeyLookup {
    match cache {
        Some(cached) if cached.app == app => {
            let age = now.saturating_duration_since(cached.at);
            match &cached.keys {
                Some(keys) if age <= PRIVY_KEYS_TTL => KeyLookup::Ready(keys.clone()),
                None if age < PRIVY_KEYS_RETRY => KeyLookup::Backoff,
                _ => KeyLookup::Fetch,
            }
        }
        _ => KeyLookup::Fetch,
    }
}
async fn fetch_privy_keys(s: &Platform, app: &str) -> Result<JwkSet> {
    if !app.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
        return Err(Error::Unavailable);
    }
    let response = s
        .http
        .get(format!("https://auth.privy.io/api/v1/apps/{app}/jwks.json"))
        .send()
        .await
        .map_err(|_| Error::Unavailable)?;
    if !response.status().is_success() {
        return Err(Error::Unavailable);
    }
    serde_json::from_value(
        crate::exchange::bounded_json(response, 65536)
            .await
            .map_err(|_| Error::Unavailable)?,
    )
    .map_err(|_| Error::Unavailable)
}
/// Sign-ins one proven identity may make in a minute. The app signs in when
/// it opens and when its session is renewed; twenty covers many open tabs.
const SIGN_INS_PER_IDENTITY: u32 = 20;
async fn checked_identity(s: &Platform, token: &str) -> Result<(String, Value)> {
    if token.len() > 16000 {
        return Err(Error::Unauthorized);
    }
    let app = std::env::var("PRIVY_APP_ID").map_err(|_| Error::Unavailable)?;
    let header = decode_header(token).map_err(|_| Error::Unauthorized)?;
    if header.alg != Algorithm::ES256 {
        return Err(Error::Unauthorized);
    }
    let key = if let Ok(pem) = std::env::var("PRIVY_VERIFICATION_KEY") {
        DecodingKey::from_ec_pem(pem.as_bytes()).map_err(|_| Error::Unavailable)?
    } else {
        // The lock guards only the cached value, never the network call, so a
        // slow key-set endpoint cannot queue every sign-in behind one request.
        static CACHE: std::sync::Mutex<Option<PrivyKeys>> = std::sync::Mutex::new(None);
        let lookup = {
            let cache = CACHE.lock().map_err(|_| Error::Unavailable)?;
            key_lookup(&cache, &app, std::time::Instant::now())
        };
        let keys = match lookup {
            KeyLookup::Ready(keys) => keys,
            KeyLookup::Backoff => return Err(Error::Unavailable),
            KeyLookup::Fetch => {
                let fetched = fetch_privy_keys(s, &app).await.map(std::sync::Arc::new);
                *CACHE.lock().map_err(|_| Error::Unavailable)? = Some(PrivyKeys {
                    app: app.clone(),
                    at: std::time::Instant::now(),
                    keys: fetched.as_ref().ok().cloned(),
                });
                fetched?
            }
        };
        let kid = header.kid.ok_or(Error::Unauthorized)?;
        DecodingKey::from_jwk(keys.find(&kid).ok_or(Error::Unauthorized)?)
            .map_err(|_| Error::Unauthorized)?
    };
    let mut rules = Validation::new(Algorithm::ES256);
    rules.set_audience(&[&app]);
    rules.set_issuer(&["privy.io"]);
    rules.set_required_spec_claims(&["sub", "exp", "aud", "iss"]);
    let claims = decode::<PrivyClaims>(token, &key, &rules)
        .map_err(|_| Error::Unauthorized)?
        .claims;
    if !claims.sub.starts_with("did:privy:") || claims.exp <= chrono::Utc::now().timestamp() as u64
    {
        return Err(Error::Unauthorized);
    }
    // The signature is good, so from here the caller is this identity and
    // not an address. What follows asks the provider and then the database,
    // and is limited by the identity: one token sent from any number of
    // networks is still one caller.
    s.core
        .auth
        .scoped_quota("sign-in-identity", &claims.sub, SIGN_INS_PER_IDENTITY)?;
    let app_secret = crate::runtime::secret("PRIVY_APP_SECRET").map_err(|_| Error::Unavailable)?;
    let mut url =
        reqwest::Url::parse("https://api.privy.io/v1/users/").map_err(|_| Error::Unavailable)?;
    url.path_segments_mut()
        .map_err(|_| Error::Unavailable)?
        .pop_if_empty()
        .push(&claims.sub);
    let response = s
        .http
        .get(url)
        .basic_auth(&app, Some(app_secret.expose_secret()))
        .header("privy-app-id", &app)
        .send()
        .await
        .map_err(|_| Error::Unavailable)?;
    if !response.status().is_success() {
        return Err(Error::Unavailable);
    }
    let profile = crate::exchange::bounded_json(response, 262144)
        .await
        .map_err(|_| Error::Unavailable)?;
    if profile["id"] != claims.sub {
        return Err(Error::Unauthorized);
    }
    Ok((claims.sub, profile))
}
/// Joins a first Privy sign-in to the existing account that holds its wallet,
/// when there is exactly one account it can be.
///
/// Privy has proven the wallet is the caller's. The wallet in an account's row
/// has no such proof: it is whatever a member saved there, and nothing keeps
/// several accounts from saving the same address. So the wallet names an
/// account only if it names one alone, and that one has no Privy identity of
/// another person. With several accounts on the wallet, or one that already
/// belongs to someone else's identity, nothing is linked and `None` is
/// returned: the caller then gets an account of their own instead of being
/// bound to an arbitrary row, or locked out by one.
/// Whether Privy itself proved this e-mail: a code it sent there, or the
/// Google account it came from. Other linked accounts may carry an e-mail
/// nobody checked.
fn proven_email(linked: &[Value], email: &str) -> bool {
    linked.iter().any(|a| {
        (a["type"] == "email" && a["address"].as_str() == Some(email))
            || (a["type"] == "google_oauth" && a["email"].as_str() == Some(email))
    })
}

/// A member of the sign-in before Privy whose wallet never moved to Privy has
/// nothing to be matched by but the e-mail. Their first Privy sign-in used to
/// make a second, empty account beside the old one, because the e-mail was
/// taken. It is joined to the one account that holds the e-mail, if that
/// account was made by the earlier sign-in provider. An account made with a
/// password is left alone: anyone could have typed someone else's e-mail into
/// it, and joining it would hand the member to whoever did.
async fn link_by_email(s: &Platform, did: &str, email: &str) -> Result<Option<User>> {
    // One statement, so the count and the link see the same rows.
    sqlx::query(
        "UPDATE users SET alchemy_id=$1 WHERE lower(email)=lower($2) \
         AND alchemy_id IS NOT NULL AND alchemy_id<>'' AND alchemy_id NOT LIKE 'did:privy:%' \
         AND (SELECT count(*) FROM users WHERE lower(email)=lower($2))=1",
    )
    .bind(did)
    .bind(email)
    .execute(&s.db.pool)
    .await?;
    s.db.external(did).await
}
async fn link_by_wallet(s: &Platform, did: &str, wallet: &str) -> Result<Option<User>> {
    // One statement, so the count and the link see the same rows.
    sqlx::query(
        "UPDATE users SET alchemy_id=$1 WHERE lower(wallet_address)=lower($2) \
         AND (alchemy_id IS NULL OR alchemy_id NOT LIKE 'did:privy:%' OR alchemy_id=$1) \
         AND (SELECT count(*) FROM users WHERE lower(wallet_address)=lower($2))=1",
    )
    .bind(did)
    .bind(wallet)
    .execute(&s.db.pool)
    .await?;
    s.db.external(did).await
}
async fn privy(
    State(s): State<Platform>,
    strict::Json(b): strict::Json<PrivyBody>,
) -> Result<Json<Value>> {
    let (did, profile) = checked_identity(&s, &b.access_token).await?;
    let linked = profile["linked_accounts"]
        .as_array()
        .ok_or(Error::Unavailable)?;
    let wallet = b.wallet_address.filter(|w| {
        w.parse::<ethers_core::types::Address>().is_ok()
            && linked.iter().any(|a| {
                a["type"] == "wallet"
                    && a["address"]
                        .as_str()
                        .is_some_and(|x| x.eq_ignore_ascii_case(w))
            })
    });
    let email = b.email.filter(|email| {
        valid_email(email)
            && linked.iter().any(|a| {
                (a["type"] == "email" && a["address"].as_str() == Some(email.as_str()))
                    || a["email"].as_str() == Some(email.as_str())
            })
    });
    let mut user = s.db.external(&did).await?;
    if user.is_none()
        && let Some(wallet) = &wallet
    {
        user = link_by_wallet(&s, &did, wallet).await?;
    }
    if user.is_none()
        && let Some(email) = email.as_deref().filter(|e| proven_email(linked, e))
    {
        user = link_by_email(&s, &did, email).await?;
    }
    let user = if let Some(u) = user {
        u
    } else {
        let generated = format!(
            "{}@privy.user",
            did.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
        );
        let chosen = if let Some(e) = &email {
            if s.db.email(e).await?.is_none() {
                e.clone()
            } else {
                generated
            }
        } else {
            generated
        };
        let id = format!(
            "user_{}_{}",
            chrono::Utc::now().timestamp_millis(),
            uuid::Uuid::new_v4().simple()
        );
        // The account gets a password nobody knows, hashed like any other.
        let permit = s.core.auth.hashing_permit()?;
        let hash = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            password::hash(uuid::Uuid::new_v4().to_string().as_bytes())
        })
        .await
        .map_err(|_| Error::Unavailable)?
        .ok_or(Error::Unavailable)?;
        create_account(&s, &id, &chosen, &hash, Some(&did), wallet.as_deref()).await?;
        s.db.user(&id).await?.ok_or(Error::Unavailable)?
    };
    if user.text("wallet_address").is_empty() && wallet.is_some() {
        sqlx::query("UPDATE users SET wallet_address=$1 WHERE id=$2 AND wallet_address IS NULL")
            .bind(&wallet)
            .bind(user.id())
            .execute(&s.db.pool)
            .await?;
    }
    if user.text("email").ends_with("@privy.user")
        && let Some(email) = email
        && s.db.email(&email).await?.is_none()
    {
        sqlx::query("UPDATE users SET email=$1 WHERE id=$2")
            .bind(email)
            .bind(user.id())
            .execute(&s.db.pool)
            .await?;
    }
    session(&s, s.db.user(user.id()).await?.ok_or(Error::Unavailable)?)
}
// Unverified client-supplied Alchemy IDs never issue sessions. The current
// Privy frontend supplies cryptographic proof through /auth/privy.
async fn alchemy() -> Result<Json<Value>> {
    Err(Error::Unauthorized)
}
async fn get_birth(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    let user = s.db.user(&id).await?.ok_or(Error::Unauthorized)?;
    Ok(Json(json!({"success":true,"birthData":birth_data(&user)})))
}
pub fn birth_data(user: &User) -> Value {
    if user.data["birth_date"].is_null() {
        return Value::Null;
    }
    let names = [
        ("birthDate", "birth_date"),
        ("birthTime", "birth_time"),
        ("birthLocation", "birth_location"),
        ("birthLatitude", "birth_latitude"),
        ("birthLongitude", "birth_longitude"),
        ("birthTimezoneOffset", "birth_timezone_offset"),
        ("currentLocation", "current_location"),
        ("currentLatitude", "current_latitude"),
        ("currentLongitude", "current_longitude"),
    ];
    let mut data = serde_json::Map::new();
    for (key, col) in names {
        let v = user.data[col].clone();
        data.insert(
            key.into(),
            if key.ends_with("Latitude") || key.ends_with("Longitude") {
                v.as_str()
                    .and_then(|s| s.parse::<f64>().ok())
                    .map_or(v, |n| json!(n))
            } else if key == "birthTimezoneOffset" {
                // The browser always receives hours, whatever the row stores.
                match v.as_f64().map(offset_hours) {
                    Some(hours) if hours.fract() == 0. => json!(hours as i64),
                    Some(hours) => json!(hours),
                    None => v,
                }
            } else {
                v
            },
        );
    }
    Value::Object(data)
}
/// The astronomy service serves these UTC years and rejects every other date.
const EPHEMERIS_YEARS: std::ops::Range<i32> = 1800..2400;
/// How a UTC offset in hours is kept in `birth_timezone_offset INTEGER`.
/// Whole hours are stored as hours, as they always were. Every other offset is
/// stored as minutes west of UTC (the JavaScript sign), the legacy form that
/// both readers of this column, the signal engine and the social service,
/// already recognise by a magnitude above 14 and convert with `-value / 60`.
fn stored_offset(hours: f64) -> Option<i32> {
    if !(-14.0..=14.0).contains(&hours) {
        return None;
    }
    let minutes = (hours * 60.).round() as i32;
    if minutes % 60 == 0 {
        return Some(minutes / 60);
    }
    // One to fourteen minutes would read back as hours; no time zone uses them.
    (minutes.abs() > 14).then_some(-minutes)
}
/// The UTC offset in hours for either stored representation.
fn offset_hours(stored: f64) -> f64 {
    if stored.abs() > 14. {
        -stored / 60.
    } else {
        stored
    }
}
/// The stored offset for a birth moment the astronomy service can compute,
/// both as the local date entered and as the UTC instant derived from it.
fn birth_offset(date: &str, time: &str, hours: f64) -> Option<i32> {
    let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
    let time = NaiveTime::parse_from_str(time, "%H:%M").ok()?;
    let stored = stored_offset(hours)?;
    let minutes = (offset_hours(f64::from(stored)) * 60.).round() as i64;
    let utc = date
        .and_time(time)
        .checked_sub_signed(chrono::Duration::minutes(minutes))?;
    (EPHEMERIS_YEARS.contains(&date.year()) && EPHEMERIS_YEARS.contains(&utc.year()))
        .then_some(stored)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Birth {
    birth_date: String,
    birth_time: String,
    birth_location: String,
    birth_latitude: f64,
    birth_longitude: f64,
    birth_timezone_offset: f64,
    current_location: Option<String>,
    current_latitude: Option<f64>,
    current_longitude: Option<f64>,
}
/// Changes of saved birth data one account may make per UTC day.
const BIRTH_CHANGES_PER_DAY: i64 = 20;
/// How long a day's count of changes is kept, in seconds.
const BIRTH_CHANGES_KEPT: u64 = 86_400;
/// Gives back a change that was counted and then not saved. If the store
/// cannot take it back, the change stays counted: the member may lose one
/// change for the day, and the limit is never exceeded.
async fn uncount_birth_change(s: &Platform, key: &str) {
    let _ = s.core.store.add(key, -1, BIRTH_CHANGES_KEPT).await;
}
async fn set_birth(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Birth>,
) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    let offset = birth_offset(&b.birth_date, &b.birth_time, b.birth_timezone_offset)
        .ok_or(Error::Invalid)?;
    if b.birth_location.is_empty()
        || b.birth_location.len() > 500
        || b.current_location.as_ref().is_some_and(|l| l.len() > 500)
        || !(-90.0..=90.0).contains(&b.birth_latitude)
        || !(-180.0..=180.0).contains(&b.birth_longitude)
        || b.current_latitude
            .is_some_and(|v| !(-90.0..=90.0).contains(&v))
        || b.current_longitude
            .is_some_and(|v| !(-180.0..=180.0).contains(&v))
    {
        return Err(Error::Invalid);
    }
    // A member's personal reading is scored for the saved birth data only.
    // Without a limit on changes, saving a new chart before every request
    // would bring back a free choice of chart. Re-saving the same data, and
    // the first save, do not count; neither does input refused above.
    let existing = s.db.user(&id).await?.ok_or(Error::Unauthorized)?;
    let proposed = User {
        data: json!({"birth_date":b.birth_date,"birth_time":b.birth_time,"birth_latitude":b.birth_latitude,"birth_longitude":b.birth_longitude,"birth_timezone_offset":offset}),
    };
    let before = super::signals::parse_birth(&existing);
    let mut counted = None;
    if !existing.data["birth_date"].is_null() && before != super::signals::parse_birth(&proposed) {
        let key = format!(
            "birthchanges:{id}:{}",
            chrono::Utc::now().format("%Y-%m-%d")
        );
        // Counted in one atomic step before it is saved, so changes sent in
        // parallel cannot all pass the check. A change refused here, or one
        // that is then not saved, is given back: only saved changes count.
        let used = s.core.store.add(&key, 1, BIRTH_CHANGES_KEPT).await?;
        if used > BIRTH_CHANGES_PER_DAY {
            uncount_birth_change(&s, &key).await;
            return Err(Error::RateLimited);
        }
        counted = Some(key);
    }
    let saved = sqlx::query("UPDATE users SET birth_date=$1,birth_time=$2,birth_location=$3,birth_latitude=$4::float8,birth_longitude=$5::float8,birth_timezone_offset=$6,current_location=$7,current_latitude=$8::float8,current_longitude=$9::float8 WHERE id=$10")
 .bind(&b.birth_date).bind(&b.birth_time).bind(&b.birth_location).bind(b.birth_latitude).bind(b.birth_longitude).bind(offset).bind(b.current_location.as_ref().unwrap_or(&b.birth_location)).bind(b.current_latitude.unwrap_or(b.birth_latitude)).bind(b.current_longitude.unwrap_or(b.birth_longitude)).bind(&id).execute(&s.db.pool).await;
    if saved.is_err()
        && let Some(key) = &counted
    {
        uncount_birth_change(&s, key).await;
    }
    saved?;
    s.core.store.delete(&format!("predictions:{id}")).await?;
    Ok(Json(
        json!({"success":true,"message":"Birth data saved successfully","note":"Scheduled exits will be recalculated with your new birth data"}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Utc};

    fn row(stored: i32) -> User {
        User {
            data: json!({"birth_date":"1990-01-02","birth_time":"12:34","birth_location":"Test",
                "birth_latitude":"27.7172000","birth_longitude":"85.3240000","birth_timezone_offset":stored}),
        }
    }

    #[test]
    fn utc_offsets_are_stored_without_truncation_and_read_back_in_hours() {
        for (hours, stored, utc) in [
            // Whole hours keep the representation they always had.
            (0., 0, "1990-01-02T12:34:00Z"),
            (1., 1, "1990-01-02T11:34:00Z"),
            (-5., -5, "1990-01-02T17:34:00Z"),
            (14., 14, "1990-01-01T22:34:00Z"),
            (-12., -12, "1990-01-03T00:34:00Z"),
            // India, Nepal, Newfoundland, Marquesas, Chatham: legacy minutes.
            (5.5, -330, "1990-01-02T07:04:00Z"),
            (5.75, -345, "1990-01-02T06:49:00Z"),
            (-3.5, 210, "1990-01-02T16:04:00Z"),
            (-9.5, 570, "1990-01-02T22:04:00Z"),
            (12.75, -765, "1990-01-01T23:49:00Z"),
            (0.5, -30, "1990-01-02T12:04:00Z"),
        ] {
            assert_eq!(stored_offset(hours), Some(stored), "{hours}");
            assert_eq!(
                birth_offset("1990-01-02", "12:34", hours),
                Some(stored),
                "{hours}"
            );
            assert_eq!(offset_hours(f64::from(stored)), hours, "{hours}");
            // The signal engine's own reader lands on the same instant...
            let (moment, ..) = crate::platform::signals::parse_birth(&row(stored)).unwrap();
            assert_eq!(moment, utc.parse::<DateTime<Utc>>().unwrap(), "{hours}");
            // ...and the browser gets hours back, integers staying integers.
            let shown = &birth_data(&row(stored))["birthTimezoneOffset"];
            assert_eq!(shown.as_f64(), Some(hours), "{hours}");
            assert_eq!(shown.is_i64(), hours.fract() == 0., "{hours}");
        }
        // Rows written before this change in legacy minutes read back in hours too.
        for (legacy, hours) in [(-330, 5.5), (-60, 1.), (300, -5.), (-345, 5.75), (0, 0.)] {
            assert_eq!(
                birth_data(&row(legacy))["birthTimezoneOffset"].as_f64(),
                Some(hours),
                "{legacy}"
            );
        }
        for invalid in [14.25, -14.5, 15., f64::NAN, f64::INFINITY, 0.1, -0.2] {
            assert_eq!(stored_offset(invalid), None, "{invalid}");
        }
        assert_eq!(birth_data(&User { data: json!({}) }), Value::Null);
    }

    /// Passwords on a real database. A sign-up stores an Argon2id hash as
    /// bytes and nowhere else, and sign-in reads the bytes only. An account
    /// written by an earlier release (a bcrypt hash, in both columns) signs in
    /// as before and its hash is replaced in the bytes; the VARCHAR column is
    /// neither read nor written.
    #[tokio::test]
    async fn passwords_are_argon2id_bytes_and_bcrypt_is_replaced_at_sign_in() {
        use crate::platform::tests::{call, database, drop_database, platform_on};
        use axum::http::StatusCode;
        let Some(db) = database().await else {
            return;
        };
        // The start makes the VARCHAR column optional; before it, a row
        // without a value there is refused, as in production today.
        let bare = "INSERT INTO users(id,email) VALUES($1,$1||'@example.test')";
        assert!(
            sqlx::query(bare)
                .bind("early")
                .execute(&db.pool)
                .await
                .is_err()
        );
        db.init_audio_briefings().await.unwrap();
        db.init_audio_briefings().await.unwrap();
        let account = |id: &'static str, text: Option<String>, bytes: Option<Vec<u8>>| {
            let db = db.clone();
            async move {
                sqlx::query("INSERT INTO users(id,email,password_hash,password_hash_bytes) VALUES($1,$1||'@example.test',$2,$3)")
                    .bind(id)
                    .bind(text)
                    .bind(bytes)
                    .execute(&db.pool)
                    .await
                    .unwrap();
            }
        };
        let previous = bcrypt::hash("previous-password", 4).unwrap();
        account(
            "previous",
            Some(previous.clone()),
            Some(previous.clone().into_bytes()),
        )
        .await;
        let (s, _) = platform_on(db.clone());
        let app = crate::platform::router(s.clone());
        let sign_in = |email: &'static str, password: &'static str| {
            let app = app.clone();
            async move {
                call(
                    &app,
                    "POST",
                    "/api/auth/login",
                    ("x-none", "x"),
                    json!({"email":email,"password":password}),
                )
                .await
                .0
            }
        };
        let sign_up = |email: &'static str, password: String| {
            let app = app.clone();
            async move {
                call(
                    &app,
                    "POST",
                    "/api/auth/register",
                    ("x-none", "x"),
                    json!({"email":email,"password":password}),
                )
                .await
                .0
            }
        };
        let columns = |id: &'static str| {
            let db = db.clone();
            async move {
                sqlx::query_as::<_, (Option<Vec<u8>>, Option<String>)>(
                    "SELECT password_hash_bytes,password_hash FROM users WHERE id=$1 OR email=$1",
                )
                .bind(id)
                .fetch_one(&db.pool)
                .await
                .unwrap()
            }
        };
        let stored = |id: &'static str| {
            let columns = columns(id);
            async move { String::from_utf8(columns.await.0.unwrap()).unwrap() }
        };
        let argon2id = |hash: &str| hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$");

        // An account from before: a wrong password changes nothing, the right
        // one signs in and leaves an Argon2id hash in the bytes, from which it
        // signs in again. The VARCHAR column keeps what it had.
        assert_eq!(
            sign_in("previous@example.test", "wrong-password").await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(stored("previous").await, previous);
        assert_eq!(
            sign_in("previous@example.test", "previous-password").await,
            StatusCode::OK
        );
        let replaced = stored("previous").await;
        assert!(argon2id(&replaced), "{replaced}");
        assert_eq!(columns("previous").await.1, Some(previous.clone()));
        assert_eq!(
            sign_in("previous@example.test", "previous-password").await,
            StatusCode::OK
        );
        // A current hash is kept as it is.
        assert_eq!(stored("previous").await, replaced);
        assert_eq!(
            sign_in("previous@example.test", "wrong-password").await,
            StatusCode::UNAUTHORIZED
        );

        // A sign-up writes an Argon2id hash to the bytes and leaves the
        // VARCHAR column empty. A release before this one cannot read it.
        assert_eq!(
            sign_up("new@example.test", "new-password".into()).await,
            StatusCode::CREATED
        );
        let (bytes, text) = columns("new@example.test").await;
        assert_eq!(text, None);
        assert!(argon2id(&String::from_utf8(bytes.unwrap()).unwrap()));
        assert_eq!(
            sign_in("new@example.test", "new-password").await,
            StatusCode::OK
        );
        assert_eq!(
            sign_in("new@example.test", "wrong-password").await,
            StatusCode::UNAUTHORIZED
        );
        // The same email cannot sign up twice.
        assert_eq!(
            sign_up("new@example.test", "new-password".into()).await,
            StatusCode::CONFLICT
        );
        // Every byte of a password counts now, up to 128 of them.
        assert_eq!(
            sign_up("long@example.test", "p".repeat(128)).await,
            StatusCode::CREATED
        );
        for refused in ["p".repeat(129), "p".repeat(7)] {
            assert_eq!(
                sign_up("other@example.test", refused).await,
                StatusCode::BAD_REQUEST
            );
        }
        let long = "p".repeat(128);
        let (status, _) = call(
            &app,
            "POST",
            "/api/auth/login",
            ("x-none", "x"),
            json!({"email":"long@example.test","password":long}),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = call(
            &app,
            "POST",
            "/api/auth/login",
            ("x-none", "x"),
            json!({"email":"long@example.test","password":"p".repeat(127)}),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);

        // Nobody signs in with an email nobody has, nor into an account whose
        // stored value is no hash this service writes; nothing panics.
        assert_eq!(
            sign_in("nobody@example.test", "previous-password").await,
            StatusCode::UNAUTHORIZED
        );
        let costly = "$argon2id$v=19$m=4194304,t=1,p=1$fKAs/fqvmWPkv47m+YAFUA$pEJL1E65I+1g+gKtLh3xUrlQoHjp+/z/uGztPktua2w";
        for (id, bytes) in [
            ("broken", b"not-a-hash".to_vec()),
            ("cut", replaced.as_bytes()[..40].to_vec()),
            ("costly", costly.as_bytes().to_vec()),
        ] {
            account(id, None, Some(bytes)).await;
        }
        for email in [
            "broken@example.test",
            "cut@example.test",
            "costly@example.test",
        ] {
            assert_eq!(
                sign_in(email, "previous-password").await,
                StatusCode::UNAUTHORIZED,
                "{email}"
            );
        }

        // A replacement that cannot be stored does not fail the sign-in: the
        // bcrypt hash stays and is replaced at a later one.
        sqlx::raw_sql(
            "CREATE FUNCTION refuse_hash_change() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'refused'; END $$; \
             CREATE TRIGGER refuse_hash_change BEFORE UPDATE OF password_hash_bytes ON users FOR EACH ROW WHEN (OLD.id = 'stuck') EXECUTE FUNCTION refuse_hash_change();",
        )
        .execute(&db.pool)
        .await
        .unwrap();
        account("stuck", None, Some(previous.clone().into_bytes())).await;
        assert_eq!(
            sign_in("stuck@example.test", "previous-password").await,
            StatusCode::OK
        );
        assert_eq!(stored("stuck").await, previous);

        // The row a first sign-in through Privy creates: identity and wallet
        // beside the hash, and again nothing in the VARCHAR column.
        let wallet = "0x00000000000000000000000000000000000000aa";
        create_account(
            &s,
            "privy",
            "privy@example.test",
            "generated-hash",
            Some("did:privy:abc"),
            Some(wallet),
        )
        .await
        .unwrap();
        assert_eq!(
            columns("privy").await,
            (Some(b"generated-hash".to_vec()), None)
        );
        let privy = db.external("did:privy:abc").await.unwrap().unwrap();
        assert_eq!(privy.id(), "privy");
        assert_eq!(privy.text("wallet_address"), wallet);
        assert_eq!(db.wallet(wallet).await.unwrap().unwrap().id(), "privy");
        // The VARCHAR column is not read: what it holds decides nothing, and
        // a hash that is only there signs nobody in.
        sqlx::query("UPDATE users SET password_hash=$1 WHERE id='previous'")
            .bind(bcrypt::hash("other-password", 4).unwrap())
            .execute(&db.pool)
            .await
            .unwrap();
        assert_eq!(
            sign_in("previous@example.test", "previous-password").await,
            StatusCode::OK
        );
        assert_eq!(
            sign_in("previous@example.test", "other-password").await,
            StatusCode::UNAUTHORIZED
        );
        account(
            "textonly",
            Some(bcrypt::hash("textonly-password", 4).unwrap()),
            None,
        )
        .await;
        assert_eq!(
            sign_in("textonly@example.test", "textonly-password").await,
            StatusCode::UNAUTHORIZED
        );
        // Neither column is ever part of a loaded user.
        let user = db.user("previous").await.unwrap().unwrap();
        assert!(user.data.get("password_hash").is_none());
        assert!(user.data.get("password_hash_bytes").is_none());
        drop_database(db).await;
    }

    /// A first Privy sign-in, whose wallet Privy has proven, against accounts
    /// that merely have that wallet saved.
    #[tokio::test]
    async fn a_privy_sign_in_is_joined_by_wallet_only_to_the_one_account_that_holds_it() {
        use crate::platform::tests::{database, drop_database, platform_on};
        let Some(db) = database().await else {
            return;
        };
        let (s, _) = platform_on(db.clone());
        let add = |id: &'static str, identity: Option<&'static str>, wallet: &'static str| {
            let db = db.clone();
            async move {
                sqlx::query("INSERT INTO users(id,email,password_hash,alchemy_id,wallet_address) VALUES($1,$1||'@example.test','x',$2,$3)")
                    .bind(id)
                    .bind(identity)
                    .bind(wallet)
                    .execute(&db.pool)
                    .await
                    .unwrap();
            }
        };
        let identity = |id: &'static str| {
            let db = db.clone();
            async move {
                sqlx::query_scalar::<_, Option<String>>("SELECT alchemy_id FROM users WHERE id=$1")
                    .bind(id)
                    .fetch_one(&db.pool)
                    .await
                    .unwrap()
            }
        };
        let joined = |did: &'static str, wallet: &'static str| {
            let s = s.clone();
            async move {
                let linked = link_by_wallet(&s, did, wallet).await.unwrap();
                linked.map(|user| user.id().to_owned())
            }
        };
        // An account from before Privy, alone on its wallet: the member who
        // proves that wallet gets it back, however the address was spelled.
        add("legacy", None, "0x00000000000000000000000000000000000000AA").await;
        let wallet_a = "0x00000000000000000000000000000000000000aa";
        assert_eq!(
            joined("did:privy:a", wallet_a).await.as_deref(),
            Some("legacy")
        );
        assert_eq!(identity("legacy").await.as_deref(), Some("did:privy:a"));
        // It is theirs now: another identity proving the same wallet is not
        // joined to it and does not change it. It is given its own account.
        assert_eq!(joined("did:privy:b", wallet_a).await, None);
        assert_eq!(identity("legacy").await.as_deref(), Some("did:privy:a"));
        // A wallet saved by two accounts names neither. Anyone can save an
        // address that is not theirs and wait for its owner's first sign-in.
        let wallet_c = "0x00000000000000000000000000000000000000cc";
        add("owner", Some("old-provider-id"), wallet_c).await;
        add("squatter", None, wallet_c).await;
        assert_eq!(joined("did:privy:c", wallet_c).await, None);
        assert_eq!(identity("owner").await.as_deref(), Some("old-provider-id"));
        assert_eq!(identity("squatter").await, None);
        // An identity of the provider before Privy is replaced, as it was.
        let wallet_d = "0x00000000000000000000000000000000000000dd";
        add("migrating", Some("old-provider-id-2"), wallet_d).await;
        assert_eq!(
            joined("did:privy:d", wallet_d).await.as_deref(),
            Some("migrating")
        );
        // Nobody holds the wallet: nothing to join.
        let unknown = "0x00000000000000000000000000000000000000ee";
        assert_eq!(joined("did:privy:e", unknown).await, None);
        drop_database(db).await;
    }

    /// Only an e-mail Privy checked itself may join an old account.
    #[test]
    fn only_an_email_privy_proved_counts() {
        let linked = [
            json!({"type":"google_oauth","email":"google@example.test"}),
            json!({"type":"email","address":"code@example.test"}),
            json!({"type":"discord_oauth","email":"unchecked@example.test"}),
        ];
        assert!(proven_email(&linked, "google@example.test"));
        assert!(proven_email(&linked, "code@example.test"));
        assert!(!proven_email(&linked, "unchecked@example.test"));
        assert!(!proven_email(&linked, "nobody@example.test"));
        assert!(!proven_email(&[], "google@example.test"));
    }

    /// A first Privy sign-in with no wallet to match, against accounts that
    /// hold its e-mail.
    #[tokio::test]
    async fn a_privy_sign_in_is_joined_by_email_only_to_the_one_old_account_that_holds_it() {
        use crate::platform::tests::{database, drop_database, platform_on};
        let Some(db) = database().await else {
            return;
        };
        let (s, _) = platform_on(db.clone());
        let add = |id: &'static str, email: &'static str, identity: Option<&'static str>| {
            let db = db.clone();
            async move {
                sqlx::query(
                    "INSERT INTO users(id,email,password_hash,alchemy_id) VALUES($1,$2,'x',$3)",
                )
                .bind(id)
                .bind(email)
                .bind(identity)
                .execute(&db.pool)
                .await
                .unwrap();
            }
        };
        let identity = |id: &'static str| {
            let db = db.clone();
            async move {
                sqlx::query_scalar::<_, Option<String>>("SELECT alchemy_id FROM users WHERE id=$1")
                    .bind(id)
                    .fetch_one(&db.pool)
                    .await
                    .unwrap()
            }
        };
        let joined = |did: &'static str, email: &'static str| {
            let s = s.clone();
            async move {
                let linked = link_by_email(&s, did, email).await.unwrap();
                linked.map(|user| user.id().to_owned())
            }
        };
        // An account of the earlier provider gets its member back, however
        // the address was spelled.
        add("old", "Member@Example.test", Some("old-provider-id")).await;
        assert_eq!(
            joined("did:privy:a", "member@example.test")
                .await
                .as_deref(),
            Some("old")
        );
        assert_eq!(identity("old").await.as_deref(), Some("did:privy:a"));
        // It is theirs now: another identity with the same e-mail is not
        // joined to it and does not change it.
        assert_eq!(joined("did:privy:b", "member@example.test").await, None);
        assert_eq!(identity("old").await.as_deref(), Some("did:privy:a"));
        // An account made with a password never proved its e-mail.
        add("typed", "typed@example.test", None).await;
        assert_eq!(joined("did:privy:c", "typed@example.test").await, None);
        assert_eq!(identity("typed").await, None);
        // An e-mail two accounts hold names neither.
        add("first", "twice@example.test", Some("old-provider-id-2")).await;
        add("second", "TWICE@example.test", Some("old-provider-id-3")).await;
        assert_eq!(joined("did:privy:d", "twice@example.test").await, None);
        assert_eq!(
            identity("first").await.as_deref(),
            Some("old-provider-id-2")
        );
        // Nobody holds the e-mail: nothing to join.
        assert_eq!(joined("did:privy:e", "unknown@example.test").await, None);
        drop_database(db).await;
    }

    /// Without a database: a sign-up that gets a slot hashes its password and
    /// then fails with 503; one that gets none is refused with 429.
    #[tokio::test]
    async fn password_hashing_and_member_pages_cannot_refuse_each_other() {
        use crate::platform::tests::{call, platform};
        use axum::http::StatusCode;
        let s = platform();
        let app = crate::platform::router(s.clone());
        let nobody = ("x-none", "x");
        let sign_up = || async {
            let body = json!({"email":"new@example.test","password":"long-enough-password"});
            call(&app, "POST", "/api/auth/register", nobody, body)
                .await
                .0
        };
        let page = || async {
            let path = "/api/astrology/moon-phase";
            call(&app, "GET", path, nobody, Value::Null).await.0
        };
        // Every slot for computing members' pages is taken.
        let pages = s.core.cpu.clone().try_acquire_many_owned(2).unwrap();
        assert_eq!(page().await, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(sign_up().await, StatusCode::SERVICE_UNAVAILABLE);
        drop(pages);
        // Every slot for hashing passwords is taken.
        let hashing = [(); 2].map(|()| s.core.auth.hashing_permit().unwrap());
        assert_eq!(sign_up().await, StatusCode::TOO_MANY_REQUESTS);
        assert_ne!(page().await, StatusCode::TOO_MANY_REQUESTS);
        drop(hashing);
        assert_eq!(sign_up().await, StatusCode::SERVICE_UNAVAILABLE);
    }

    #[test]
    fn privy_keys_are_reused_refetched_when_stale_and_backed_off_after_a_failure() {
        use std::time::{Duration, Instant};
        let at = Instant::now();
        let cached = |keys: bool| {
            Some(PrivyKeys {
                app: "app-1".into(),
                at,
                keys: keys.then(|| std::sync::Arc::new(JwkSet { keys: vec![] })),
            })
        };
        let ready = |cache: &Option<PrivyKeys>, app: &str, after: Duration| {
            matches!(key_lookup(cache, app, at + after), KeyLookup::Ready(_))
        };
        let fetch = |cache: &Option<PrivyKeys>, app: &str, after: Duration| {
            matches!(key_lookup(cache, app, at + after), KeyLookup::Fetch)
        };
        assert!(fetch(&None, "app-1", Duration::ZERO));
        // A fetched set serves every sign-in for its lifetime, then is refreshed.
        assert!(ready(&cached(true), "app-1", Duration::ZERO));
        assert!(ready(&cached(true), "app-1", PRIVY_KEYS_TTL));
        assert!(fetch(
            &cached(true),
            "app-1",
            PRIVY_KEYS_TTL + Duration::from_secs(1)
        ));
        assert!(fetch(&cached(true), "app-2", Duration::ZERO));
        // A failed fetch is remembered briefly: sign-ins fail fast, then retry.
        assert!(matches!(
            key_lookup(&cached(false), "app-1", at + Duration::from_secs(9)),
            KeyLookup::Backoff
        ));
        assert!(fetch(&cached(false), "app-1", PRIVY_KEYS_RETRY));
        assert!(fetch(&cached(false), "app-2", Duration::ZERO));
    }

    /// A store whose reads take a while, as they can in production: a limit
    /// checked by reading and then writing lets through every parallel
    /// request that read before the first one wrote.
    struct SlowReads(std::sync::Arc<crate::state::MemoryStore>);
    #[async_trait::async_trait]
    impl crate::state::Store for SlowReads {
        async fn get(&self, key: &str) -> crate::state::Result<Option<Value>> {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            self.0.get(key).await
        }
        async fn put(&self, key: &str, value: Value, ttl: u64) -> crate::state::Result<()> {
            self.0.put(key, value, ttl).await
        }
        async fn delete(&self, key: &str) -> crate::state::Result<()> {
            self.0.delete(key).await
        }
        async fn lease(&self, key: &str, owner: &str, ttl: u64) -> crate::state::Result<bool> {
            self.0.lease(key, owner, ttl).await
        }
        async fn release(&self, key: &str, owner: &str) -> crate::state::Result<()> {
            self.0.release(key, owner).await
        }
        async fn nonce(&self, signer: &str, now: u64) -> crate::state::Result<u64> {
            self.0.nonce(signer, now).await
        }
        async fn add(&self, key: &str, by: i64, ttl: u64) -> crate::state::Result<i64> {
            self.0.add(key, by, ttl).await
        }
    }

    /// The daily limit on birth-data changes, on a real database, with
    /// changes sent in parallel: exactly what is left of the day goes
    /// through, and only changes that were saved count.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn parallel_birth_data_changes_never_pass_the_daily_limit() {
        use crate::platform::tests::{call, database, drop_database, platform_on};
        use crate::state::Store;
        use axum::http::StatusCode;
        let Some(db) = database().await else {
            return;
        };
        sqlx::query("INSERT INTO users(id,email,password_hash,birth_date,birth_time,birth_location,birth_latitude,birth_longitude,birth_timezone_offset) VALUES('member','member@example.test','x','1990-01-02','12:34','Test',27.7172,85.324,0)")
            .execute(&db.pool)
            .await
            .unwrap();
        let (mut s, store) = platform_on(db.clone());
        s.core.store = std::sync::Arc::new(SlowReads(store.clone()));
        let app = crate::platform::router(s.clone());
        let session = s.core.auth.issue_session("member", "member@example.test");
        let bearer = format!("Bearer {}", session.unwrap());
        let change = |date: String, location: &str| {
            json!({"birthDate":date,"birthTime":"12:34","birthLocation":location,
                "birthLatitude":27.7172,"birthLongitude":85.324,"birthTimezoneOffset":0})
        };
        let save = |body: Value| {
            let (app, bearer) = (app.clone(), bearer.clone());
            async move {
                let member = ("authorization", bearer.as_str());
                call(&app, "POST", "/api/auth/birth-data", member, body)
                    .await
                    .0
            }
        };
        // Seventeen changes today already, counted as the previous release
        // counted them: three are left.
        let key = format!("birthchanges:member:{}", Utc::now().format("%Y-%m-%d"));
        store.put(&key, json!(17), 86_400).await.unwrap();
        let sent: Vec<_> = (1..=10)
            .map(|day| {
                let body = change(format!("1991-01-{day:02}"), "Test");
                tokio::spawn(save(body))
            })
            .collect();
        let mut statuses = Vec::new();
        for request in sent {
            statuses.push(request.await.unwrap());
        }
        let count = |status: StatusCode| statuses.iter().filter(|s| **s == status).count();
        assert_eq!(count(StatusCode::OK), 3, "{statuses:?}");
        assert_eq!(count(StatusCode::TOO_MANY_REQUESTS), 7, "{statuses:?}");
        // The refused changes did not count.
        assert_eq!(store.get(&key).await.unwrap(), Some(json!(20)));

        // A change that could not be saved does not count either.
        store.put(&key, json!(5), 86_400).await.unwrap();
        sqlx::query("ALTER TABLE users ADD CONSTRAINT refused CHECK (birth_location <> 'Refused')")
            .execute(&db.pool)
            .await
            .unwrap();
        let refused = save(change("1992-02-02".into(), "Refused")).await;
        assert_eq!(refused, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(store.get(&key).await.unwrap(), Some(json!(5)));
        // Nor does input that is turned away, or the data saved already.
        let mut invalid = change("1992-02-02".into(), "Test");
        invalid["birthLatitude"] = json!(91);
        assert_eq!(save(invalid).await, StatusCode::BAD_REQUEST);
        // The current place has the same 500-byte limit as the birth place.
        let mut far = change("1992-02-02".into(), "Test");
        far["currentLocation"] = json!("x".repeat(501));
        assert_eq!(save(far).await, StatusCode::BAD_REQUEST);
        let saved: String =
            sqlx::query_scalar("SELECT birth_date::text FROM users WHERE id='member'")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(save(change(saved, "Test")).await, StatusCode::OK);
        assert_eq!(store.get(&key).await.unwrap(), Some(json!(5)));
        // A change that is saved counts once.
        assert_eq!(
            save(change("1993-03-03".into(), "Test")).await,
            StatusCode::OK
        );
        assert_eq!(store.get(&key).await.unwrap(), Some(json!(6)));
        drop_database(db).await;
    }

    #[test]
    fn birth_moment_must_be_one_the_astronomy_service_serves() {
        for (date, time, hours, accepted) in [
            ("1990-01-02", "12:34", 1., true),
            ("1800-01-01", "12:00", 0., true),
            ("2399-12-31", "12:00", 0., true),
            ("1799-12-31", "23:59", 0., false),
            ("2400-01-01", "00:00", 0., false),
            // The local date is in range but the UTC instant is not.
            ("1800-01-01", "00:00", 14., false),
            ("2399-12-31", "23:00", -5., false),
            // Typos that used to be stored and later failed every calculation.
            ("0199-05-01", "12:00", 0., false),
            ("1090-05-05", "12:00", 0., false),
            ("9000-01-01", "12:00", 0., false),
            ("+262143-12-31", "23:59", -14., false),
            ("-262143-01-01", "00:00", 14., false),
            ("1990-02-30", "12:00", 0., false),
            ("1990-01-02", "25:00", 0., false),
            ("1990-01-02", "12:00", 0.1, false),
        ] {
            assert_eq!(
                birth_offset(date, time, hours).is_some(),
                accepted,
                "{date} {time} {hours}"
            );
        }
    }
}
