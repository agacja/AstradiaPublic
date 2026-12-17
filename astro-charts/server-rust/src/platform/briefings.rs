//! Account-bound, paid daily narration. PostgreSQL coordinates paid calls across replicas.
use super::{Database, Error, Platform, signals, sky};
use crate::security::strict;
use axum::{
    Extension, Json, Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::{NaiveDate, Utc};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::{sync::Arc, time::Duration};

const MAX_ATTEMPTS: i32 = 3;
const MAX_AUDIO_BYTES: usize = 4 * 1024 * 1024;
const TABLE: &str = include_str!("../../data/audio-briefings.sql");
const INDEX: &str =
    "CREATE INDEX IF NOT EXISTS audio_briefings_v2_date_idx ON audio_briefings_v2(briefing_date)";
/// The VARCHAR password column was `NOT NULL` while every writer filled it.
/// A sign-up now stores the hash in `password_hash_bytes` only, so the old
/// column has to accept an empty value until a later release drops it. An
/// instance of the previous release keeps filling both and is unaffected.
const PASSWORD_TEXT_OPTIONAL: &str = "ALTER TABLE users ALTER COLUMN password_hash DROP NOT NULL";
/// The trade history the track record reads, as the retired Node bootstrap
/// created it, with the index that read uses. Only for a database provisioned
/// without it; an existing table is never changed beyond `RECEIPT_COLUMN`.
const TRADES_TABLE: &str = "CREATE TABLE IF NOT EXISTS bot_trades (
  id SERIAL PRIMARY KEY,
  user_id VARCHAR(64) NOT NULL,
  coin VARCHAR(20) NOT NULL,
  action VARCHAR(20) NOT NULL,
  side VARCHAR(10) NOT NULL,
  size DECIMAL(20, 10),
  price DECIMAL(20, 2),
  leverage INTEGER DEFAULT 1,
  status VARCHAR(20) NOT NULL,
  error TEXT,
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_bot_trades_user_created ON bot_trades(user_id, created_at DESC);";
/// Each trade receipt's own id, so a receipt that arrives again, or is copied
/// from the activity list, is kept once. Nullable: the rows of the retired
/// writers have none. Adding it rewrites nothing.
const RECEIPT_COLUMN: &str = "ALTER TABLE bot_trades ADD COLUMN IF NOT EXISTS receipt_id BYTEA";
const RECEIPT_INDEX: &str =
    "CREATE UNIQUE INDEX IF NOT EXISTS idx_bot_trades_receipt_id ON bot_trades (receipt_id)";
/// How long a membership is a Markets one (`access::Plan`), and what a payment
/// was for. Nullable: no date and no word are what every membership and every
/// payment was before there were two plans. Adding them rewrites nothing.
const MARKETS_UNTIL: &str = "ALTER TABLE users ADD COLUMN IF NOT EXISTS markets_until TIMESTAMP";
const PAYMENT_PLAN: &str = "ALTER TABLE payments ADD COLUMN IF NOT EXISTS plan VARCHAR(16)";
/// The price before any promotion, recorded when the checkout is created.
/// Nullable so an older instance can still finish writing its $7.99 orders.
const PAYMENT_LIST_PRICE: &str =
    "ALTER TABLE payments ADD COLUMN IF NOT EXISTS list_price_cents INTEGER";
/// Audio is kept for seven UTC days, today included.
const AUDIO_EXPIRED: &str = "briefing_date < (now() AT TIME ZONE 'UTC')::date - 6";
/// Expired briefings deleted per statement by the background cleanup. Each
/// row holds up to 4 MB of audio, so a batch stays well under a second.
pub(super) const AUDIO_EXPIRY_BATCH: i64 = 20;
type Result<T> = std::result::Result<T, BriefingError>;

#[derive(Debug)]
struct BriefingError(StatusCode, &'static str);
impl IntoResponse for BriefingError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"success":false,"error":self.1}))).into_response()
    }
}
impl From<Error> for BriefingError {
    fn from(e: Error) -> Self {
        match e {
            Error::Unauthorized => Self(
                StatusCode::UNAUTHORIZED,
                "Please sign in to hear your briefing.",
            ),
            Error::SubscriptionRequired(_) => Self(
                StatusCode::PAYMENT_REQUIRED,
                "Astradia Pro is required for audio briefings.",
            ),
            Error::Invalid => Self(
                StatusCode::BAD_REQUEST,
                "Save your birth details to prepare your briefing.",
            ),
            Error::RateLimited => Self(
                StatusCode::TOO_MANY_REQUESTS,
                "Please try again in a moment.",
            ),
            _ => Self(
                StatusCode::SERVICE_UNAVAILABLE,
                "Your briefing could not be loaded. Please try again.",
            ),
        }
    }
}
impl From<sqlx::Error> for BriefingError {
    fn from(_: sqlx::Error) -> Self {
        Error::Unavailable.into()
    }
}
fn provider_error() -> BriefingError {
    BriefingError(
        StatusCode::BAD_GATEWAY,
        "Narration could not be generated. Please try again later.",
    )
}

struct Voice {
    key: SecretString,
    id: String,
    model: String,
    endpoint: String,
}
impl Voice {
    fn from_env() -> Self {
        let setting = |key, fallback: &str| {
            std::env::var(key)
                .ok()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| fallback.into())
        };
        Self {
            key: setting("ELEVENLABS_API_KEY", "").into(),
            // The product's own voice is named in the environment.
            id: setting("ELEVENLABS_VOICE_ID", ""),
            model: setting("ELEVENLABS_MODEL_ID", "eleven_multilingual_v2"),
            endpoint: "https://api.elevenlabs.io/v1/text-to-speech/".into(),
        }
    }
}

pub fn router() -> Router<Platform> {
    routes(Arc::new(Voice::from_env()))
}
fn routes(voice: Arc<Voice>) -> Router<Platform> {
    Router::new()
        .route("/api/briefings/daily", get(status).post(generate))
        .route("/api/briefings/daily/audio", get(audio))
        .layer(Extension(voice))
}
impl Database {
    /// The startup migration. Idempotent, and it never rewrites existing user
    /// or billing data: nullable BYTEA columns for secrets, the retired
    /// password column made optional, the briefing table, and the two tables
    /// that keep the global stop and the marks on positions opened by hand
    /// (`durable.rs`). After the start that does this, every later start
    /// finds nothing pending and issues no DDL and no table lock at all.
    pub async fn init_audio_briefings(&self) -> super::Result<()> {
        self.create_missing_schema().await?;
        self.verify_user_projection().await
    }
    /// The DDL statements a start still has to run, found by reading the
    /// catalog only: no lock is requested on `users` or any other table.
    /// `users` is resolved exactly as the unqualified statements resolve it.
    pub(super) async fn pending_schema<'e, E>(executor: E) -> sqlx::Result<Vec<String>>
    where
        E: sqlx::PgExecutor<'e>,
    {
        let row = sqlx::query("SELECT ARRAY(SELECT a.attname::text FROM pg_attribute a WHERE a.attrelid = to_regclass('users') AND a.attnum > 0 AND NOT a.attisdropped AND a.attname = ANY($1)) AS columns, EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid = to_regclass('users') AND a.attnum > 0 AND NOT a.attisdropped AND a.attname = 'password_hash' AND a.attnotnull) AS password_text_required, to_regclass('audio_briefings_v2') IS NOT NULL AS has_table, to_regclass('audio_briefings_v2_date_idx') IS NOT NULL AS has_index, to_regclass('bot_trades') IS NOT NULL AS has_trades, EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid = to_regclass('bot_trades') AND a.attnum > 0 AND NOT a.attisdropped AND a.attname = 'receipt_id') AS has_receipt_column, to_regclass('idx_bot_trades_receipt_id') IS NOT NULL AS has_receipt_index, to_regclass('signal_decisions') IS NOT NULL AS has_signal_decisions, to_regclass('trading_stop') IS NOT NULL AS has_trading_stop, to_regclass('manual_marks') IS NOT NULL AS has_manual_marks, to_regclass('wellbeing_journal') IS NOT NULL AS has_journal, to_regclass('hermetic_journal') IS NOT NULL AS has_hermetic_journal, to_regclass('apple_subscriptions') IS NOT NULL AS has_apple_subscriptions, to_regclass('compare_links') IS NOT NULL AS has_compare_links, EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid = to_regclass('users') AND a.attnum > 0 AND NOT a.attisdropped AND a.attname = 'markets_until') AS has_markets_until, to_regclass('payments') IS NOT NULL AND NOT EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid = to_regclass('payments') AND a.attnum > 0 AND NOT a.attisdropped AND a.attname = 'plan') AS lacks_payment_plan, to_regclass('payments') IS NOT NULL AND NOT EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid = to_regclass('payments') AND a.attnum > 0 AND NOT a.attisdropped AND a.attname = 'list_price_cents') AS lacks_payment_list_price, EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid = to_regclass('apple_subscriptions') AND a.attnum > 0 AND NOT a.attisdropped AND a.attname = 'plan') AS has_apple_plan, to_regclass('arcana_trials') IS NOT NULL AS has_arcana, EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid = to_regclass('arcana_profiles') AND a.attnum > 0 AND NOT a.attisdropped AND a.attname = 'loadout') AS has_arcana_loadout, to_regclass('arcana_equipment') IS NOT NULL AS has_arcana_equipment, to_regclass('arcana_campaigns') IS NOT NULL AS has_arcana_campaigns, to_regclass('arcana_sanctum') IS NOT NULL AS has_arcana_sanctum, to_regclass('arcana_light') IS NOT NULL AND to_regclass('apple_light_packs') IS NOT NULL AND to_regclass('apple_light_active') IS NOT NULL AS has_arcana_light, to_regclass('arcana_light_earned') IS NOT NULL AND EXISTS (SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('arcana_light') AND attname='visions' AND NOT attisdropped) AS has_arcana_light_progress")
            .bind(&super::db::SECRET_COLUMNS[..])
            .fetch_one(executor)
            .await?;
        let present: Vec<String> = row.try_get("columns")?;
        let mut pending: Vec<String> = super::db::SECRET_COLUMNS
            .iter()
            .filter(|column| !present.iter().any(|name| name == *column))
            .map(|column| format!("ALTER TABLE users ADD COLUMN IF NOT EXISTS {column} BYTEA"))
            .collect();
        // Pending only while the column exists and still refuses an empty
        // value: not after it has run once, and not after the column is gone.
        if row.try_get::<bool, _>("password_text_required")? {
            pending.push(PASSWORD_TEXT_OPTIONAL.into());
        }
        if !row.try_get::<bool, _>("has_table")? {
            pending.push(TABLE.into());
        }
        if !row.try_get::<bool, _>("has_index")? {
            pending.push(INDEX.into());
        }
        if !row.try_get::<bool, _>("has_trades")? {
            pending.push(TRADES_TABLE.into());
        }
        if !row.try_get::<bool, _>("has_receipt_column")? {
            pending.push(RECEIPT_COLUMN.into());
        }
        if !row.try_get::<bool, _>("has_receipt_index")? {
            pending.push(RECEIPT_INDEX.into());
        }
        if !row.try_get::<bool, _>("has_signal_decisions")? {
            pending.push(super::signal_log::TABLE.into());
        }
        // The durable copy of the global stop and of the marks on positions
        // opened by hand (`durable.rs`): two new tables, nothing existing.
        if !row.try_get::<bool, _>("has_trading_stop")? {
            pending.push(super::durable::STOP_TABLE.into());
        }
        if !row.try_get::<bool, _>("has_manual_marks")? {
            pending.push(super::durable::MARKS_TABLE.into());
        }
        if !row.try_get::<bool, _>("has_journal")? {
            pending.push(super::wellbeing::TABLE.into());
        }
        // The Hermetic journal (`wellbeing/hermetic.rs`): a new table,
        // nothing existing.
        if !row.try_get::<bool, _>("has_hermetic_journal")? {
            pending.push(super::wellbeing::hermetic::TABLE.into());
        }
        // App Store subscriptions and the accounts they pay for (`apple.rs`):
        // a new table, nothing existing.
        if !row.try_get::<bool, _>("has_apple_subscriptions")? {
            pending.push(super::apple::TABLE.into());
        }
        // Members' links to compare charts with (`compare.rs`): a new table,
        // nothing existing.
        if !row.try_get::<bool, _>("has_compare_links")? {
            pending.push(super::compare::TABLE.into());
        }
        // The two plans (`access.rs`): three nullable columns. None of the
        // rows there are is written, and each reads as Markets.
        if !row.try_get::<bool, _>("has_markets_until")? {
            pending.push(MARKETS_UNTIL.into());
        }
        if row.try_get::<bool, _>("lacks_payment_plan")? {
            pending.push(PAYMENT_PLAN.into());
        }
        if row.try_get::<bool, _>("lacks_payment_list_price")? {
            pending.push(PAYMENT_LIST_PRICE.into());
        }
        if !row.try_get::<bool, _>("has_apple_plan")? {
            pending.push(super::apple::PLAN_COLUMN.into());
        }
        // Arcana Journey (`arcana/store.rs`): six new tables, made together,
        // nothing existing. The last of them stands for all.
        if !row.try_get::<bool, _>("has_arcana")? {
            pending.push(super::arcana::TABLES.into());
        } else {
            if !row.try_get::<bool, _>("has_arcana_loadout")? {
                pending.push(super::arcana::LOADOUT_COLUMN.into());
            }
            if !row.try_get::<bool, _>("has_arcana_equipment")? {
                pending.push(super::arcana::EQUIPMENT_TABLE.into());
            }
            if !row.try_get::<bool, _>("has_arcana_campaigns")? {
                pending.push(super::arcana::CAMPAIGN_TABLE.into());
            }
        }
        if !row.try_get::<bool, _>("has_arcana_sanctum")? {
            pending.push(super::arcana::SANCTUM_TABLE.into());
        }
        if !row.try_get::<bool, _>("has_arcana_light")? {
            pending.push(super::apple::SPIN_TABLES.into());
        }
        if !row.try_get::<bool, _>("has_arcana_light_progress")? {
            pending.push(super::apple::SPIN_PROGRESS.into());
        }
        Ok(pending)
    }
    /// Runs whatever is pending and returns the statements it ran. Only a
    /// start that has DDL to run opens the transaction: it takes the advisory
    /// lock so concurrent starts take turns, looks again, and commits before
    /// anything else happens. Every query on a table queues behind a schema
    /// change waiting for that table's lock, so the wait is short and the
    /// change is tried again after a pause (`retrying_lock_timeouts`): a start
    /// can never hang on a long reader, and never holds others up for long.
    pub(super) async fn create_missing_schema(&self) -> super::Result<Vec<String>> {
        if Self::pending_schema(&self.pool).await?.is_empty() {
            return Ok(Vec::new());
        }
        Ok(super::db::retrying_lock_timeouts(|| self.try_create_missing_schema()).await?)
    }
    async fn try_create_missing_schema(&self) -> sqlx::Result<Vec<String>> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(714284903)")
            .execute(&mut *tx)
            .await?;
        // Another instance starting at the same moment may just have done it.
        let pending = Self::pending_schema(&mut *tx).await?;
        if !pending.is_empty() {
            sqlx::query(&format!(
                "SET LOCAL lock_timeout = '{}'",
                super::db::DDL_LOCK_TIMEOUT
            ))
            .execute(&mut *tx)
            .await?;
            for statement in &pending {
                sqlx::raw_sql(statement).execute(&mut *tx).await?;
            }
        }
        tx.commit().await?;
        Ok(pending)
    }
    /// Deletes one batch of briefings older than the seven days kept, and
    /// returns how many rows went. Only the background cleanup calls this,
    /// never a member's request: deleting a day of audio rewrites every page
    /// of it.
    pub(super) async fn expire_audio_batch(
        connection: &mut sqlx::PgConnection,
    ) -> sqlx::Result<u64> {
        use sqlx::Executor;
        let statement = format!(
            "DELETE FROM audio_briefings_v2 WHERE (user_id, briefing_date) IN \
             (SELECT user_id, briefing_date FROM audio_briefings_v2 WHERE {AUDIO_EXPIRED} LIMIT $1)"
        );
        Ok(connection
            .execute(sqlx::query(&statement).bind(AUDIO_EXPIRY_BATCH))
            .await?
            .rows_affected())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Draft {
    id: String,
    date: NaiveDate,
    transcript: String,
    estimated_seconds: usize,
}
fn spoken(text: &str) -> String {
    text.chars()
        .filter(|c| !('\u{2600}'..='\u{27bf}').contains(c))
        .map(|c| if c == '_' { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn build(day: &Value, profile: &str, voice: &Voice) -> Result<Draft> {
    let date = NaiveDate::parse_from_str(day["date"].as_str().unwrap_or(""), "%Y-%m-%d")
        .map_err(|_| Error::Invalid)?;
    let overall = day["overallLabel"]
        .as_str()
        .unwrap_or("neutral day")
        .to_lowercase();
    let article = if overall.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    let mut parts = vec![
        format!(
            "Here is your Astradia briefing for {}.",
            date.format("%A, %B %-d")
        ),
        format!("Your personal astrology reading describes today as {article} {overall}."),
        format!(
            "The financial theme is: {}. This is an astrological interpretation, not a market forecast.",
            day["financialLabel"]
                .as_str()
                .unwrap_or("neutral for money")
                .to_lowercase()
        ),
    ];
    let ranked = |key: &str| {
        let mut items = day[key].as_array().cloned().unwrap_or_default();
        items.sort_by(|a, b| {
            b["score"]
                .as_f64()
                .unwrap_or(0.)
                .abs()
                .total_cmp(&a["score"].as_f64().unwrap_or(0.).abs())
        });
        items
    };
    let aspects = ranked("aspects");
    if !aspects.is_empty() {
        parts.push("The strongest themes in your chart today are these.".into());
    }
    for item in aspects
        .iter()
        .take(2)
        .chain(ranked("moneyHouseTransits").iter().take(1))
    {
        if let Some(plain) = item["plain"].as_str() {
            parts.push(spoken(plain));
        }
    }
    if let Some(plain) = day["retrogrades"][0]["plain"].as_str() {
        parts.push(spoken(plain));
    }
    if let Some(moon) = day["moonPhase"].as_str() {
        parts.push(format!(
            "The moon is in its {} phase.",
            spoken(moon).to_lowercase()
        ));
    }
    parts.push("You can find the full breakdown in your Astradia calendar. This reading is for reflection and entertainment, not financial advice.".into());
    let transcript = parts.join(" ");
    if transcript.chars().count() > 3500 {
        return Err(Error::Unavailable.into());
    }
    let id = hex::encode(Sha256::digest(
        json!([
            "personal-western-rust-v1",
            date,
            profile,
            transcript,
            voice.id,
            voice.model
        ])
        .to_string(),
    ));
    let estimated_seconds = (transcript.split_whitespace().count() * 2).div_ceil(5);
    Ok(Draft {
        id,
        date,
        transcript,
        estimated_seconds,
    })
}
async fn draft(s: &Platform, h: &HeaderMap, voice: &Voice) -> Result<(String, Draft)> {
    // Handler-level authorization also rejects worker tokens and protects cached downloads.
    s.require_subscription(h).await?;
    let id = s.user_id(h)?;
    let user = s.db.user(&id).await?.ok_or(Error::Unauthorized)?;
    let (birth, lat, lon) = signals::parse_birth(&user).ok_or(Error::Invalid)?;
    let now = Utc::now();
    let profile = format!("{birth}:{lat}:{lon}");
    let cache_key = format!(
        "audio-draft:{id}:{}",
        hex::encode(Sha256::digest(format!(
            "personal-western-rust-v1:{profile}:{}:{}:{}",
            now.date_naive(),
            voice.id,
            voice.model
        )))
    );
    if let Some(value) = s.core.store.get(&cache_key).await.map_err(Error::from)?
        && let Ok(draft) = serde_json::from_value(value)
    {
        return Ok((id, draft));
    }
    let engine = s.core.scorers.revised.clone();
    let Json(day) = sky::compute(s, move || {
        let chart = crate::ephemeris::chart(birth, lat, lon)?;
        crate::display::calendar::day(&engine, &chart, now, false)
    })
    .await?;
    let draft = build(&day, &profile, voice)?;
    s.core
        .store
        .put(&cache_key, json!(draft), 86400)
        .await
        .map_err(Error::from)?;
    Ok((id, draft))
}
/// The draft's public hex id as the 32-byte digest PostgreSQL stores.
fn cache_key(draft: &Draft) -> Result<Vec<u8>> {
    hex::decode(&draft.id)
        .ok()
        .filter(|key| key.len() == 32)
        .ok_or(Error::Unavailable.into())
}
async fn state(db: &Database, id: &str, draft: &Draft, voice: &Voice) -> Result<Value> {
    let row = sqlx::query("SELECT cache_key,status,attempts,lease_expires_at > now() AS leased FROM audio_briefings_v2 WHERE user_id=$1 AND briefing_date=$2")
        .bind(id).bind(draft.date).fetch_optional(&db.pool).await?;
    let status = if let Some(row) = row {
        let status: &str = row.try_get("status")?;
        if status == "ready" && row.try_get::<Vec<u8>, _>("cache_key")? == cache_key(draft)? {
            "ready"
        } else if status == "generating" && row.try_get::<bool, _>("leased")? {
            "generating"
        } else if row.try_get::<i32, _>("attempts")? >= MAX_ATTEMPTS {
            "limit_reached"
        } else if voice.key.expose_secret().is_empty() {
            "unavailable"
        } else {
            "available"
        }
    } else if voice.key.expose_secret().is_empty() {
        "unavailable"
    } else {
        "available"
    };
    let mut value = json!(draft);
    value["status"] = status.into();
    value["canGenerate"] = (status == "available").into();
    Ok(value)
}
fn response(value: Value) -> Response {
    let pending = value["status"] == "generating";
    let mut response = (
        if pending {
            StatusCode::ACCEPTED
        } else {
            StatusCode::OK
        },
        Json(json!({"success":true,"briefing":value})),
    )
        .into_response();
    response.headers_mut().insert(
        "vary",
        const { axum::http::HeaderValue::from_static("Authorization") },
    );
    if pending {
        response.headers_mut().insert(
            "retry-after",
            const { axum::http::HeaderValue::from_static("3") },
        );
    }
    response
}
async fn status(
    State(s): State<Platform>,
    h: HeaderMap,
    Extension(voice): Extension<Arc<Voice>>,
) -> Result<Response> {
    let (id, draft) = draft(&s, &h, &voice).await?;
    Ok(response(state(&s.db, &id, &draft, &voice).await?))
}
/// Claims today's narration for one generation. Older audio is not deleted
/// here: the background upkeep does that, in batches, away from requests.
async fn claim(db: &Database, id: &str, draft: &Draft, lease: &str) -> Result<bool> {
    Ok(sqlx::query("INSERT INTO audio_briefings_v2 (user_id,briefing_date,cache_key,transcript,status,attempts,lease_id,lease_expires_at) VALUES ($1,$2,$3,$4,'generating',1,$5::uuid,now()+interval '2 minutes') ON CONFLICT (user_id,briefing_date) DO UPDATE SET cache_key=EXCLUDED.cache_key,transcript=EXCLUDED.transcript,status='generating',attempts=audio_briefings_v2.attempts+1,lease_id=EXCLUDED.lease_id,lease_expires_at=EXCLUDED.lease_expires_at,audio=NULL WHERE audio_briefings_v2.attempts < $6 AND (audio_briefings_v2.status <> 'generating' OR audio_briefings_v2.lease_expires_at <= now()) AND (audio_briefings_v2.status <> 'ready' OR audio_briefings_v2.cache_key <> EXCLUDED.cache_key)")
        .bind(id).bind(draft.date).bind(cache_key(draft)?).bind(&draft.transcript).bind(lease).bind(MAX_ATTEMPTS).execute(&db.pool).await?.rows_affected() == 1)
}
async fn finish(
    db: &Database,
    id: &str,
    date: NaiveDate,
    lease: &str,
    audio: Option<Vec<u8>>,
) -> Result<bool> {
    Ok(sqlx::query("UPDATE audio_briefings_v2 SET status=$4,audio=$5 WHERE user_id=$1 AND briefing_date=$2 AND lease_id=$3::uuid AND status='generating'")
        .bind(id).bind(date).bind(lease).bind(if audio.is_some() { "ready" } else { "failed" }).bind(audio).execute(&db.pool).await?.rows_affected() == 1)
}
async fn generate(
    State(s): State<Platform>,
    h: HeaderMap,
    Extension(voice): Extension<Arc<Voice>>,
    body: Bytes,
) -> Result<Response> {
    let (id, draft) = draft(&s, &h, &voice).await?;
    if !body.is_empty() && serde_json::from_slice::<Value>(&body).ok() != Some(json!({})) {
        return Err(BriefingError(
            StatusCode::BAD_REQUEST,
            "Daily briefings use your saved analysis; custom text is not accepted.",
        ));
    }
    let value = state(&s.db, &id, &draft, &voice).await?;
    match value["status"].as_str() {
        Some("ready" | "generating") => return Ok(response(value)),
        Some("limit_reached") => {
            return Err(BriefingError(
                StatusCode::TOO_MANY_REQUESTS,
                "Your daily audio generation limit has been reached. Try again tomorrow.",
            ));
        }
        Some("unavailable") => {
            return Err(BriefingError(
                StatusCode::SERVICE_UNAVAILABLE,
                "Audio is not available yet. You can still read your briefing.",
            ));
        }
        _ => (),
    }
    let lease = uuid::Uuid::new_v4().to_string();
    if !claim(&s.db, &id, &draft, &lease).await? {
        return Ok(response(state(&s.db, &id, &draft, &voice).await?));
    }
    // Finish caching even when the browser disconnects during a paid request.
    tokio::spawn(async move {
        match synthesize(&s.http, &voice, &draft.transcript).await {
            Ok(audio) => {
                if !finish(&s.db, &id, draft.date, &lease, Some(audio)).await? {
                    return Err(BriefingError(
                        StatusCode::CONFLICT,
                        "Your briefing changed. Please reload it.",
                    ));
                }
            }
            Err(error) => {
                finish(&s.db, &id, draft.date, &lease, None).await?;
                return Err(error);
            }
        }
        Ok(response(state(&s.db, &id, &draft, &voice).await?))
    })
    .await
    .map_err(|_| Error::Unavailable)?
}
async fn synthesize(client: &reqwest::Client, voice: &Voice, text: &str) -> Result<Vec<u8>> {
    if voice.key.expose_secret().is_empty() || text.trim().is_empty() || text.chars().count() > 3500
    {
        return Err(provider_error());
    }
    let mut url = reqwest::Url::parse(&voice.endpoint).map_err(|_| provider_error())?;
    url.path_segments_mut()
        .map_err(|_| provider_error())?
        .pop_if_empty()
        .push(&voice.id);
    url.query_pairs_mut()
        .append_pair("output_format", "mp3_44100_128");
    // No retries, redirects, provider bodies or credentials in responses/logs.
    let mut res = client.post(url).timeout(Duration::from_secs(45))
        .header("xi-api-key", voice.key.expose_secret()).header("accept", "audio/mpeg")
        .json(&json!({"text":text,"model_id":voice.model,"voice_settings":{"stability":0.5,"similarity_boost":0.75}}))
        .send().await.map_err(|_| provider_error())?;
    if !res.status().is_success()
        || !res
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|s| s.to_ascii_lowercase().starts_with("audio/"))
        || res
            .content_length()
            .is_some_and(|len| len > MAX_AUDIO_BYTES as u64)
    {
        return Err(provider_error());
    }
    let mut audio = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| provider_error())? {
        if audio.len() + chunk.len() > MAX_AUDIO_BYTES {
            return Err(provider_error());
        }
        audio.extend_from_slice(&chunk);
    }
    if audio.is_empty() {
        return Err(provider_error());
    }
    Ok(audio)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AudioQuery {
    id: String,
}
async fn audio(
    State(s): State<Platform>,
    h: HeaderMap,
    Extension(voice): Extension<Arc<Voice>>,
    strict::Query(q): strict::Query<AudioQuery>,
) -> Result<Response> {
    let (id, draft) = draft(&s, &h, &voice).await?;
    if q.id != draft.id {
        return Err(BriefingError(
            StatusCode::NOT_FOUND,
            "This audio is no longer current. Reload your briefing.",
        ));
    }
    let audio: Option<Vec<u8>> = sqlx::query_scalar("SELECT audio FROM audio_briefings_v2 WHERE user_id=$1 AND briefing_date=$2 AND cache_key=$3 AND status='ready'")
        .bind(id).bind(draft.date).bind(cache_key(&draft)?).fetch_optional(&s.db.pool).await?.flatten();
    let audio = audio.ok_or(BriefingError(
        StatusCode::NOT_FOUND,
        "Audio has not been generated yet.",
    ))?;
    Ok((
        [
            ("content-type", "audio/mpeg"),
            ("vary", "Authorization"),
            ("cache-control", "private, no-store"),
            ("x-content-type-options", "nosniff"),
        ],
        audio,
    )
        .into_response())
}

#[cfg(test)]
mod tests;
