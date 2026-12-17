//! A membership bought in the iPhone app. The App Store takes the money; this
//! module is how the account becomes Pro or Markets, on the website as well,
//! and stays so while Apple keeps renewing.
//!
//! Two things arrive, each believed only because Apple signed it
//! (`signed.rs`): the purchase the app hands in once the member has paid, and
//! Apple's own notice of what happens later with no app open: a renewal, a
//! refund. Both carry the same signed record of one paid period, and the
//! membership is brought to what that record says. Nothing is granted on the
//! kind of a notice, or on anything the app says about itself.
use super::{Error, Platform, Result, access::Plan, billing, refused};
use crate::security::strict;
use axum::{
    Extension, Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::sync::Arc;
use uuid::Uuid;

mod signed;
mod spins;
use signed::Trust;
pub(in crate::platform) use spins::{SPIN_PROGRESS, SPIN_TABLES};

/// The app, and the two subscriptions it sells, as App Store Connect names
/// them. The iPhone app carries the same (`Plan` in its AstradiaKit package),
/// where the second is called Assets. They are one group: a member has one of
/// the two at a time, and moving from one to the other is a new period of the
/// same subscription.
const APP: &str = "xyz.astradia.app";
const PRO_MONTHLY: &str = "xyz.astradia.app.pro.monthly";
const MARKETS_MONTHLY: &str = "xyz.astradia.app.assets.monthly";
fn plan_sold(product: &str) -> Option<Plan> {
    match product {
        PRO_MONTHLY => Some(Plan::Pro),
        MARKETS_MONTHLY => Some(Plan::Markets),
        _ => None,
    }
}

/// One row for each App Store subscription: whose membership it pays for and
/// the newest period Apple has signed. A subscription keeps its original
/// transaction identifier through every renewal, and through a lapse and a
/// new start; the identifiers of the sandbox are a list of their own.
pub(super) const TABLE: &str = "CREATE TABLE IF NOT EXISTS apple_subscriptions (
 original_transaction_id VARCHAR(64) NOT NULL,
 environment VARCHAR(16) NOT NULL,
 user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 transaction_id VARCHAR(64) NOT NULL,
 purchased_at TIMESTAMPTZ NOT NULL,
 signed_at TIMESTAMPTZ NOT NULL,
 expires_at TIMESTAMPTZ NOT NULL,
 revoked_at TIMESTAMPTZ,
 updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
 PRIMARY KEY (original_transaction_id, environment)
)";

/// Which plan the newest period was of. Nullable, and read as Markets without
/// a word, like a payment (`access::Plan::named`).
pub(super) const PLAN_COLUMN: &str =
    "ALTER TABLE apple_subscriptions ADD COLUMN IF NOT EXISTS plan VARCHAR(16)";

pub(super) fn sandbox_app(jws: &str, now: DateTime<Utc>) -> bool {
    Trust::apple().sandbox_app(jws, now)
}

pub fn router() -> Router<Platform> {
    routes(Arc::new(Trust::apple()))
}
/// The routes, believing what `trust` vouches for: Apple's root, or in a test
/// the root of the test's own certificates.
fn routes(trust: Arc<Trust>) -> Router<Platform> {
    Router::new()
        .route("/api/apple/transactions", post(purchase))
        .route("/api/apple/notifications", post(notice))
        .route(
            "/api/arcana/sanctum/spins",
            axum::routing::get(spins::visit).post(spins::play),
        )
        .layer(Extension(trust))
}

/// What goes before an account's identifier in the digest its purchase token
/// is made of.
const TOKEN_LABEL: &str = "astradia-apple-account:";
/// The token the app has the App Store sign into a purchase, which says whose
/// it is: a UUID made of the SHA-256 digest of the account's identifier. The
/// app computes the same one (`ProSubscription.accountToken`), so no request
/// has to be made before the member can pay, and a token says nothing about
/// the account to anyone who reads it.
fn account_token(account: &str) -> Uuid {
    let digest = Sha256::new()
        .chain_update(TOKEN_LABEL)
        .chain_update(account)
        .finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    // The version and variant of a UUID made from a digest (RFC 9562, version 8).
    bytes[6] = (bytes[6] & 0x0F) | 0x80;
    bytes[8] = (bytes[8] & 0x3F) | 0x80;
    Uuid::from_bytes(bytes)
}

/// Apple's signed record of one paid period (`JWSTransactionDecodedPayload`),
/// as far as it is read. Apple adds fields as it pleases, so one that is not
/// read is ignored. Moments are milliseconds since 1970.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Transaction {
    bundle_id: String,
    product_id: String,
    environment: String,
    transaction_id: String,
    original_transaction_id: String,
    purchase_date: i64,
    expires_date: Option<i64>,
    signed_date: i64,
    revocation_date: Option<i64>,
    app_account_token: Option<String>,
}
/// One paid period of a subscription, known to be this app's.
#[derive(Debug, Clone, PartialEq)]
struct Period {
    plan: Plan,
    /// The subscription it is a period of.
    subscription: String,
    environment: String,
    transaction: String,
    purchased: DateTime<Utc>,
    signed: DateTime<Utc>,
    expires: DateTime<Utc>,
    /// When Apple refunded it or took it back, if it did.
    revoked: Option<DateTime<Utc>>,
    /// The purchase token, when the purchase was made in the app.
    account: Option<Uuid>,
}
/// Reads a signed record as a period of one of the plans. Anything else Apple
/// may sign for this developer (another app, another product, a record of
/// Xcode's own test store) is `Invalid`.
fn period(payload: &[u8]) -> Result<Period> {
    let t: Transaction = serde_json::from_slice(payload).map_err(|_| Error::Invalid)?;
    let plan = plan_sold(&t.product_id).ok_or(Error::Invalid)?;
    // App Review, like TestFlight, buys in the sandbox and must see the plan
    // switch on; a sandbox period ends by itself within the hour or the week.
    let known = t.bundle_id == APP && matches!(t.environment.as_str(), "Production" | "Sandbox");
    let identifier = |id: &str| {
        !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric())
    };
    if !known || !identifier(&t.transaction_id) || !identifier(&t.original_transaction_id) {
        return Err(Error::Invalid);
    }
    let moment = |milliseconds: i64| DateTime::from_timestamp_millis(milliseconds);
    let account = match t.app_account_token.as_deref() {
        None | Some("") => None,
        Some(token) => Some(Uuid::parse_str(token).map_err(|_| Error::Invalid)?),
    };
    Ok(Period {
        plan,
        subscription: t.original_transaction_id,
        environment: t.environment,
        transaction: t.transaction_id,
        purchased: moment(t.purchase_date).ok_or(Error::Invalid)?,
        signed: moment(t.signed_date).ok_or(Error::Invalid)?,
        expires: t.expires_date.and_then(moment).ok_or(Error::Invalid)?,
        revoked: match t.revocation_date {
            Some(at) => Some(moment(at).ok_or(Error::Invalid)?),
            None => None,
        },
        account,
    })
}

/// Who handed a period in.
#[derive(Clone, Copy)]
enum Sender<'a> {
    /// The app of this signed-in member.
    Member(&'a str),
    /// Apple, in a notice.
    Apple,
}
/// What became of a period.
#[derive(Debug, PartialEq, Eq)]
enum Applied {
    /// The subscription and its account are now as the period says.
    Current,
    /// Apple has since signed something newer about this subscription.
    Superseded,
    /// It names no account here: bought outside the app, and no member has
    /// handed it in yet.
    Unclaimed,
    /// It is another account's.
    OtherAccount,
}
impl Applied {
    fn word(&self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Superseded => "superseded",
            Self::Unclaimed => "unclaimed",
            Self::OtherAccount => "other-account",
        }
    }
}

/// The first of the two numbers of the advisory lock that makes work on one
/// subscription take turns; the second is a hash of its identifier.
const SUBSCRIPTION_LOCK: i32 = 0x4150_504C;

/// Brings a subscription, and the membership it pays for, to what one signed
/// period says.
///
/// Whose it is: a purchase made in the app carries the buyer's token, and the
/// period is that account's whoever hands it in, so a member handing in
/// another's is refused. A period without a token (one started again from the
/// App Store's own subscription page) belongs to the account the subscription
/// already pays for, or else to the member who hands it in first.
///
/// Which period counts: Apple signs each period when it is bought and again
/// when it is refunded, and both the app and Apple may bring any of them at
/// any time, in any order. Only one that is not older than what is stored
/// changes anything, so a renewal is never undone by a late copy of the month
/// before, nor a refund by the record signed before it.
async fn apply(
    s: &Platform,
    period: &Period,
    sender: Sender<'_>,
    now: DateTime<Utc>,
) -> Result<Applied> {
    let mut tx = s.db.pool.begin().await?;
    // The app and Apple's notice bring a new period within the same second.
    sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
        .bind(SUBSCRIPTION_LOCK)
        .bind(&period.subscription)
        .execute(&mut *tx)
        .await?;
    let stored = sqlx::query("SELECT user_id,purchased_at,signed_at FROM apple_subscriptions WHERE original_transaction_id=$1 AND environment=$2")
        .bind(&period.subscription)
        .bind(&period.environment)
        .fetch_optional(&mut *tx)
        .await?;
    let holder: Option<String> = stored
        .as_ref()
        .map(|row| row.try_get("user_id"))
        .transpose()?;
    let account = match (sender, period.account) {
        (Sender::Member(member), Some(token)) if token == account_token(member) => {
            Some(member.to_owned())
        }
        (Sender::Member(_), Some(_)) => return Ok(Applied::OtherAccount),
        (Sender::Member(member), None) => match holder {
            Some(holder) if holder != member => return Ok(Applied::OtherAccount),
            _ => Some(member.to_owned()),
        },
        (Sender::Apple, Some(token)) => match holder {
            Some(holder) if token == account_token(&holder) => Some(holder),
            _ => account_named(&mut tx, token).await?,
        },
        (Sender::Apple, None) => holder,
    };
    let Some(account) = account else {
        return Ok(Applied::Unclaimed);
    };
    if let Some(row) = &stored {
        let newest: (DateTime<Utc>, DateTime<Utc>) =
            (row.try_get("purchased_at")?, row.try_get("signed_at")?);
        if (period.purchased, period.signed) < newest {
            return Ok(Applied::Superseded);
        }
    }
    sqlx::query("INSERT INTO apple_subscriptions(original_transaction_id,environment,user_id,transaction_id,purchased_at,signed_at,expires_at,revoked_at,plan) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT (original_transaction_id,environment) DO UPDATE SET user_id=EXCLUDED.user_id,transaction_id=EXCLUDED.transaction_id,purchased_at=EXCLUDED.purchased_at,signed_at=EXCLUDED.signed_at,expires_at=EXCLUDED.expires_at,revoked_at=EXCLUDED.revoked_at,plan=EXCLUDED.plan,updated_at=now()")
        .bind(&period.subscription)
        .bind(&period.environment)
        .bind(&account)
        .bind(&period.transaction)
        .bind(period.purchased)
        .bind(period.signed)
        .bind(period.expires)
        .bind(period.revoked)
        .bind(period.plan.name())
        .execute(&mut *tx)
        .await?;
    if period.revoked.is_some() {
        // The money went back, so the time it paid for is not owed. Only a
        // membership the App Store still provides is touched: a member who
        // has since paid another way keeps what they paid for. It ends,
        // unless another App Store subscription of the account is still paid
        // (a second Apple account in the household), and then it runs as far
        // as that one is, and is of its plan.
        sqlx::query("UPDATE users SET subscription_status=CASE WHEN paid.until IS NULL THEN 'expired' ELSE subscription_status END,subscription_expires_at=COALESCE(paid.until,subscription_expires_at),markets_until=CASE WHEN paid.until IS NULL THEN markets_until WHEN paid.markets IS NULL THEN 'epoch' WHEN paid.markets>=paid.until THEN NULL ELSE paid.markets END FROM (SELECT max(expires_at) AT TIME ZONE 'UTC' AS until,(max(expires_at) FILTER (WHERE plan IS DISTINCT FROM 'pro')) AT TIME ZONE 'UTC' AS markets FROM apple_subscriptions WHERE user_id=$1 AND revoked_at IS NULL AND expires_at>$2) paid WHERE id=$1 AND subscription_provider='apple'")
            .bind(&account)
            .bind(now)
            .execute(&mut *tx)
            .await?;
    } else if period.expires > now {
        // The App Store becomes the provider when its period is what the
        // membership now runs to. A membership already paid further another
        // way, or without an end, stays as it is.
        sqlx::query(&format!("UPDATE users SET subscription_provider=CASE WHEN subscription_status='active' AND (subscription_expires_at IS NULL OR subscription_expires_at>=$1) THEN subscription_provider ELSE 'apple' END,subscription_expires_at={},markets_until={},subscription_status='active' WHERE id=$2", billing::PAID_UNTIL, billing::markets_paid_until(period.plan)))
            .bind(period.expires.naive_utc())
            .bind(&account)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Applied::Current)
}
/// The account a purchase token names, if there is one. A token is a digest
/// and cannot be turned back into the identifier, so the database computes
/// the digest of every account's and returns those that begin like the
/// token: its first six bytes, which the UUID's version leaves as they were.
/// Reached only when Apple's notice of a purchase comes before the app has
/// handed that purchase in.
async fn account_named(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    token: Uuid,
) -> Result<Option<String>> {
    let candidates: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM users WHERE left(encode(sha256(convert_to($1||id,'UTF8')),'hex'),12)=$2",
    )
    .bind(TOKEN_LABEL)
    .bind(hex::encode(&token.as_bytes()[..6]))
    .fetch_all(&mut **tx)
    .await?;
    Ok(candidates
        .into_iter()
        .find(|account| account_token(account) == token))
}

/// What the app sends once the App Store reports a purchase: the record as
/// Apple signed it (`Transaction.jwsRepresentation` in StoreKit).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Purchase {
    signed_transaction: String,
}
/// The app hands in a purchase. The answer says whether the account has a
/// membership now, and which. The app keeps a purchase until it is answered with that, or told that
/// it is another account's, and hands it in again at its next start: so one
/// refused as unconfirmed is not lost if the fault was this service's.
async fn purchase(
    State(s): State<Platform>,
    Extension(trust): Extension<Arc<Trust>>,
    h: HeaderMap,
    strict::Json(body): strict::Json<Purchase>,
) -> Result<Response> {
    let id = s.user_id(&h)?;
    let now = Utc::now();
    let read = trust
        .open(&body.signed_transaction, now)
        .map_err(signed::Refused::code)
        .and_then(|payload| period(&payload).map_err(|_| "apple_record_not_ours"));
    let period = match read {
        Ok(period) => period,
        Err(error_code) => {
            tracing::warn!(
                target: "astradia::apple",
                error_code,
                "A purchase handed in by the app is not a period of a plan signed by the App Store"
            );
            return Ok(refused(
                StatusCode::UNPROCESSABLE_ENTITY,
                "APPLE_PURCHASE_NOT_CONFIRMED",
                "This purchase could not be confirmed with the App Store. Nothing was changed on your account.",
            ));
        }
    };
    // A session can outlive its account.
    s.db.membership(&id).await?.ok_or(Error::Unauthorized)?;
    if apply(&s, &period, Sender::Member(&id), now).await? == Applied::OtherAccount {
        return Ok(refused(
            StatusCode::CONFLICT,
            "APPLE_PURCHASE_OTHER_ACCOUNT",
            "This App Store subscription belongs to another Astradia account. Sign in to that account to use it.",
        ));
    }
    let member = s.db.membership(&id).await?.ok_or(Error::Unauthorized)?;
    Ok(Json(json!({
        "success": true,
        "subscriptionActive": member.has_subscription_at(now),
        "plan": member.plan_at(now).map(Plan::name),
        "expiresAt": member.data["subscription_expires_at"],
    }))
    .into_response())
}

/// An App Store Server Notification, version 2: one signed payload.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Notice {
    signed_payload: String,
}
/// What Apple signs in one (`responseBodyV2DecodedPayload`), as far as it is
/// read: its kind, for the log, and the record of the period it is about.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Notification {
    notification_type: String,
    data: Option<NotificationData>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotificationData {
    bundle_id: Option<String>,
    environment: Option<String>,
    signed_transaction_info: Option<String>,
}
/// Apple reports a renewal, a refund or any other change. Whatever the kind,
/// the signed period inside is applied like one the app hands in. Apple sends
/// a notice again, for days, until it is answered 200: a notice that cannot be
/// believed is answered 401, and one that could not be stored 503.
async fn notice(
    State(s): State<Platform>,
    Extension(trust): Extension<Arc<Trust>>,
    strict::Json(body): strict::Json<Notice>,
) -> Result<Json<Value>> {
    let now = Utc::now();
    let payload = trust
        .open(&body.signed_payload, now)
        .map_err(|_| Error::Unauthorized)?;
    let notification: Notification =
        serde_json::from_slice(&payload).map_err(|_| Error::Invalid)?;
    let outcome = match notification
        .data
        .as_ref()
        .and_then(|data| Some((data, data.signed_transaction_info.as_deref()?)))
    {
        // A test notice, or one about the app as a whole.
        None => "nothing-to-apply",
        Some((data, record)) => {
            let payload = trust.open(record, now).map_err(|_| Error::Unauthorized)?;
            match period(&payload) {
                Ok(period) => apply(&s, &period, Sender::Apple, now).await?.word(),
                Err(_) => {
                    spins::notify(&s, &notification.notification_type, data, &payload).await?
                }
            }
        }
    };
    tracing::info!(
        target: "astradia::apple",
        notice = %notification.notification_type,
        outcome,
        "An App Store notice was read"
    );
    Ok(Json(json!({"received": true})))
}

#[cfg(test)]
mod tests;
