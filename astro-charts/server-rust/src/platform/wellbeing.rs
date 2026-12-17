//! Private, encrypted daily journals. The caller's verified identity owns every query.
use super::{Error, Platform};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::{Duration, NaiveDate, Utc};
use secrecy::ExposeSecret;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;

pub(super) mod hermetic;
mod insights;
mod sleep;

pub(super) const TABLE: &str = "CREATE TABLE IF NOT EXISTS wellbeing_journal (
 user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 entry_date DATE NOT NULL,
 payload BYTEA NOT NULL,
 revision VARCHAR(36) NOT NULL,
 updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
 PRIMARY KEY (user_id, entry_date)
)";

#[derive(Debug)]
struct JournalError(StatusCode, &'static str);
type Result<T> = std::result::Result<T, JournalError>;
impl IntoResponse for JournalError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"success": false, "error": self.1}))).into_response()
    }
}
impl From<Error> for JournalError {
    fn from(e: Error) -> Self {
        match e {
            Error::Unauthorized => Self(
                StatusCode::UNAUTHORIZED,
                "Please sign in to open your journal.",
            ),
            Error::SubscriptionRequired(_) => Self(
                StatusCode::PAYMENT_REQUIRED,
                "Wellbeing is included with Astradia Pro.",
            ),
            _ => unavailable(),
        }
    }
}
impl From<sqlx::Error> for JournalError {
    fn from(_: sqlx::Error) -> Self {
        unavailable()
    }
}
fn unavailable() -> JournalError {
    JournalError(
        StatusCode::SERVICE_UNAVAILABLE,
        "Your journal could not be loaded or saved. Please try again.",
    )
}
fn invalid() -> JournalError {
    JournalError(
        StatusCode::BAD_REQUEST,
        "Check the date, ratings and length of your entry.",
    )
}
fn conflict() -> JournalError {
    JournalError(
        StatusCode::CONFLICT,
        "This entry changed on another device. Copy any unsaved text, then reload the journal before editing.",
    )
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    date: String,
    time_zone: String,
    mood: Option<u8>,
    energy: Option<u8>,
    stress: Option<u8>,
    sleep_hours: Option<f64>,
    sleep_quality: Option<u8>,
    #[serde(default)]
    sleep_diary: Option<sleep::SleepDiary>,
    habits: Vec<String>,
    notes: String,
    prompt: String,
    sky: Sky,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Sky {
    phase: String,
    illumination: f64,
    zodiac: String,
    aspects: Vec<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    owner: String,
    entry: Entry,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    entry: Entry,
    revision: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delete {
    revision: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Month {
    month: String,
}

fn day(value: &str) -> Result<NaiveDate> {
    let date = NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| invalid())?;
    if value != date.format("%Y-%m-%d").to_string()
        || !("1900-01-01"..="2100-12-31").contains(&value)
    {
        return Err(invalid());
    }
    Ok(date)
}
fn validate(entry: &Entry) -> Result<NaiveDate> {
    let date = day(&entry.date)?;
    if let Some(diary) = &entry.sleep_diary {
        diary.validate(date)?;
    }
    if date > Utc::now().date_naive() + Duration::days(1)
        || [entry.mood, entry.energy, entry.stress, entry.sleep_quality]
            .iter()
            .flatten()
            .any(|v| !(1..=5).contains(v))
        || entry
            .sleep_hours
            .is_some_and(|v| !v.is_finite() || !(0.0..=24.0).contains(&v))
        || entry.time_zone.is_empty()
        || entry.time_zone.len() > 100
        || entry.notes.chars().count() > 5000
        || entry.prompt.chars().count() > 500
        || entry.habits.len() > 5
        || entry.habits.iter().any(|v| {
            !["movement", "outdoors", "rest", "connection", "routine"].contains(&v.as_str())
        })
        || entry.sky.phase.len() > 40
        || !entry.sky.illumination.is_finite()
        || !(0.0..=100.0).contains(&entry.sky.illumination)
        || !["western", "vedic"].contains(&entry.sky.zodiac.as_str())
        || entry.sky.aspects.len() > 5
        || entry.sky.aspects.iter().any(|s| s.len() > 200)
        || (entry.mood.is_none()
            && entry.energy.is_none()
            && entry.stress.is_none()
            && entry.sleep_hours.is_none()
            && entry.sleep_quality.is_none()
            && !entry
                .sleep_diary
                .as_ref()
                .is_some_and(sleep::SleepDiary::has_content)
            && entry.habits.is_empty()
            && entry.notes.trim().is_empty())
    {
        return Err(invalid());
    }
    Ok(date)
}

pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/wellbeing/entries", get(list))
        .route("/api/wellbeing/export", get(export))
        .route("/api/wellbeing/entries/{date}/reading", get(reading))
        .route(
            "/api/wellbeing/entries/{date}",
            axum::routing::put(save).delete(remove),
        )
        .merge(hermetic::router())
}

fn open(s: &Platform, owner: &str, row: &sqlx::postgres::PgRow) -> Result<Value> {
    let entry = decrypt_entry(s, owner, row)?;
    Ok(
        json!({"entry": entry, "revision": row.try_get::<String,_>("revision")?, "updatedAt": row.try_get::<chrono::DateTime<Utc>,_>("updated_at")?}),
    )
}
fn decrypt_entry(s: &Platform, owner: &str, row: &sqlx::postgres::PgRow) -> Result<Entry> {
    let payload: Vec<u8> = row.try_get("payload")?;
    let plain = s.vault.decrypt(&payload).map_err(|_| unavailable())?;
    let envelope: Envelope =
        serde_json::from_str(plain.expose_secret()).map_err(|_| unavailable())?;
    let date: NaiveDate = row.try_get("entry_date")?;
    // Bind encrypted content to its account and day, in addition to query scoping.
    if envelope.owner != owner || envelope.entry.date != date.to_string() {
        return Err(unavailable());
    }
    Ok(envelope.entry)
}

// Interpret only persisted, owner-scoped data. No client-supplied ratings,
// natal positions, rule names, thresholds, or arbitrary transit moments.
async fn reading(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(date): Path<String>,
) -> Result<Json<Value>> {
    s.require_subscription(&h).await?;
    let owner = s.user_id(&h)?;
    let end = day(&date)?;
    let rows = sqlx::query("SELECT entry_date,payload,revision FROM wellbeing_journal WHERE user_id=$1 AND entry_date BETWEEN $2 AND $3 ORDER BY entry_date DESC")
        .bind(&owner).bind(end - Duration::days(13)).bind(end)
        .fetch_all(&s.db.pool).await?;
    let selected = rows
        .iter()
        .find(|r| r.try_get::<NaiveDate, _>("entry_date").ok() == Some(end))
        .ok_or(JournalError(
            StatusCode::NOT_FOUND,
            "Save an entry for this date to see your reading.",
        ))?;
    let revision: String = selected.try_get("revision")?;
    let entries = rows
        .iter()
        .map(|r| decrypt_entry(&s, &owner, r))
        .collect::<Result<Vec<_>>>()?;
    let entry = entries
        .iter()
        .find(|e| e.date == date)
        .ok_or_else(unavailable)?;
    let account = s.db.user(&owner).await?.ok_or(Error::Unauthorized)?;
    let birth = super::signals::parse_birth(&account);
    let now = Utc::now();
    let (mut output, focus) =
        insights::interpret(entry, &entries, end, revision, now, birth.map(|b| b.0));
    if let Some((born, _, _)) = birth {
        // Coalesce ephemeris snapshots within a minute; bound blocking work with
        // the same CPU semaphore as other authenticated astronomy endpoints.
        let at = chrono::DateTime::from_timestamp(now.timestamp() / 60 * 60, 0)
            .ok_or_else(unavailable)?;
        let zodiac = entry.sky.zodiac.clone();
        if let Ok(permit) = s.core.cpu.clone().try_acquire_owned() {
            let context = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                insights::astrology(born, at, &zodiac, focus)
            })
            .await;
            output.astrology = match context {
                Ok(Ok(context)) => context,
                _ => insights::Astrology::unavailable(),
            };
        } else {
            output.astrology = insights::Astrology::unavailable();
        }
    }
    Ok(Json(json!({"success":true,"reading":output})))
}
async fn list(
    State(s): State<Platform>,
    h: HeaderMap,
    Query(q): Query<Month>,
) -> Result<Json<Value>> {
    s.require_subscription(&h).await?;
    let owner = s.user_id(&h)?;
    let first = day(&format!("{}-01", q.month))?;
    let rows = sqlx::query("SELECT entry_date,payload,revision,updated_at FROM wellbeing_journal WHERE user_id=$1 AND entry_date >= $2 AND entry_date < $2 + interval '1 month' ORDER BY entry_date DESC")
        .bind(&owner).bind(first).fetch_all(&s.db.pool).await?;
    let entries = rows
        .iter()
        .map(|row| open(&s, &owner, row))
        .collect::<Result<Vec<_>>>()?;
    Ok(Json(json!({"success": true, "entries": entries})))
}
async fn save(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(date): Path<String>,
    Json(body): Json<Save>,
) -> Result<Json<Value>> {
    s.require_subscription(&h).await?;
    let owner = s.user_id(&h)?;
    let parsed = validate(&body.entry)?;
    if body.entry.date != date {
        return Err(invalid());
    }
    if body
        .revision
        .as_ref()
        .is_some_and(|r| uuid::Uuid::parse_str(r).is_err())
    {
        return Err(invalid());
    }
    let text = serde_json::to_string(&Envelope {
        owner: owner.clone(),
        entry: body.entry,
    })
    .map_err(|_| invalid())?;
    let cipher = s.vault.encrypt(&text.into()).map_err(|_| unavailable())?;
    let revision = uuid::Uuid::new_v4().to_string();
    let row = if let Some(previous) = body.revision {
        sqlx::query("UPDATE wellbeing_journal SET payload=$3,revision=$4,updated_at=now() WHERE user_id=$1 AND entry_date=$2 AND revision=$5 RETURNING entry_date,payload,revision,updated_at")
            .bind(&owner).bind(parsed).bind(cipher).bind(revision).bind(previous).fetch_optional(&s.db.pool).await?
    } else {
        sqlx::query("INSERT INTO wellbeing_journal(user_id,entry_date,payload,revision) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING RETURNING entry_date,payload,revision,updated_at")
            .bind(&owner).bind(parsed).bind(cipher).bind(revision).fetch_optional(&s.db.pool).await?
    }.ok_or_else(conflict)?;
    Ok(Json(
        json!({"success": true, "saved": open(&s, &owner, &row)?}),
    ))
}
// Data ownership controls remain available after a subscription ends.
async fn export(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let owner = s.user_id(&h)?;
    let rows = sqlx::query("SELECT entry_date,payload,revision,updated_at FROM wellbeing_journal WHERE user_id=$1 ORDER BY entry_date DESC")
        .bind(&owner).fetch_all(&s.db.pool).await?;
    let entries = rows
        .iter()
        .map(|row| open(&s, &owner, row))
        .collect::<Result<Vec<_>>>()?;
    let hermetic = hermetic::export(&s, &owner).await?;
    Ok(Json(
        json!({"success": true, "entries": entries, "hermetic": hermetic}),
    ))
}
async fn remove(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(date): Path<String>,
    Json(body): Json<Delete>,
) -> Result<Json<Value>> {
    let owner = s.user_id(&h)?;
    let parsed = day(&date)?;
    if uuid::Uuid::parse_str(&body.revision).is_err() {
        return Err(invalid());
    }
    let result = sqlx::query(
        "DELETE FROM wellbeing_journal WHERE user_id=$1 AND entry_date=$2 AND revision=$3",
    )
    .bind(owner)
    .bind(parsed)
    .bind(body.revision)
    .execute(&s.db.pool)
    .await?;
    if result.rows_affected() != 1 {
        return Err(conflict());
    }
    Ok(Json(json!({"success": true})))
}

#[cfg(test)]
mod tests;
