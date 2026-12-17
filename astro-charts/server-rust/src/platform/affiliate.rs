use super::{Error, Platform, Result, access::Plan};
use crate::security::strict;
use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{Postgres, Transaction};
pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/affiliate/validate-code", post(validate))
        .route("/api/affiliate/record-sale", post(sale))
        .route("/api/affiliate/stats/{code}", get(stats))
        .route("/api/affiliate/admin/create", post(create))
        .route("/api/affiliate/admin/list", get(list))
        .route("/api/affiliate/admin/{id}", put(update))
        .route("/api/affiliate/admin/payout/{id}", post(payout))
}
pub fn admin(h: &HeaderMap) -> Result<()> {
    let key = std::env::var("ADMIN_API_KEY").map_err(|_| Error::Forbidden)?;
    let supplied = h
        .get("x-admin-key")
        .and_then(|v| v.to_str().ok())
        .ok_or(Error::Forbidden)?;
    if key.len() < 16 || !crate::security::secure_eq(&key, supplied) {
        return Err(Error::Forbidden);
    }
    Ok(())
}
pub async fn by_code(s: &Platform, code: &str) -> Result<Option<Value>> {
    if code.len() > 50 {
        return Err(Error::Invalid);
    }
    Ok(
        sqlx::query_scalar("SELECT to_jsonb(a) FROM affiliates a WHERE code=$1 AND active=true")
            .bind(code.to_uppercase())
            .fetch_optional(&s.db.pool)
            .await?,
    )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Code {
    code: String,
    /// What it would be used for. A page from before there were two plans
    /// names none: Markets.
    plan: Option<Plan>,
}
async fn validate(
    State(s): State<Platform>,
    strict::Json(b): strict::Json<Code>,
) -> Result<Json<Value>> {
    let Some(a) = by_code(&s, &b.code).await? else {
        return Ok(Json(json!({"valid":false,"error":"Invalid promo code"})));
    };
    let discount = a["discount_percent"].as_f64().ok_or(Error::Unavailable)?;
    let plan = b.plan.unwrap_or(Plan::Markets);
    let price = plan.dollars();
    let final_price = plan.discounted_dollars(discount);
    let amount = ((price - final_price) * 100.).round() / 100.;
    Ok(Json(
        json!({"valid":true,"code":a["code"],"discountPercent":discount,"originalPrice":price,"discountAmount":amount,"finalPrice":final_price}),
    ))
}
/// Called with the completed payment row locked in the caller's transaction.
/// Payment row locking serializes duplicate callbacks without a schema change.
pub async fn record(
    tx: &mut Transaction<'_, Postgres>,
    payment: &Value,
    code: &str,
) -> Result<Option<Value>> {
    let payment_id = payment["id"].as_str().ok_or(Error::Unavailable)?;
    let user_id = payment["user_id"].as_str().ok_or(Error::Unavailable)?;
    if let Some(row) = sqlx::query_scalar::<_, Value>(
        "SELECT to_jsonb(r) FROM referrals r WHERE payment_id=$1 LIMIT 1",
    )
    .bind(payment_id)
    .fetch_optional(&mut **tx)
    .await?
    {
        return Ok(Some(row));
    }
    let Some(a) = sqlx::query_scalar::<_, Value>(
        "SELECT to_jsonb(a) FROM affiliates a WHERE code=$1 AND active=true FOR UPDATE",
    )
    .bind(code.to_uppercase())
    .fetch_optional(&mut **tx)
    .await?
    else {
        return Ok(None);
    };
    let id = format!("ref_{}", uuid::Uuid::new_v4().simple());
    let affiliate_id = a["id"].as_str().ok_or(Error::Unavailable)?;
    // Payments predating list_price_cents were quoted at $7.99 for Pro
    // or $19.99 for Markets. Commission always uses the verified USD paid.
    let legacy_cents = match Plan::named(payment["plan"].as_str()) {
        Plan::Pro => 799,
        Plan::Markets => 1_999,
    };
    let commission = a["commission_percent"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or(Error::Unavailable)?;
    let row: Value = sqlx::query_scalar(
        "INSERT INTO referrals(id,affiliate_id,user_id,payment_id,original_amount,paid_amount,commission_amount,status)
         SELECT $1,$2,$3,id,COALESCE(list_price_cents,$6::int4)/100.0,amount,
                ROUND(amount*$5::int4::numeric/100,2),'confirmed'
         FROM payments WHERE id=$4 AND status='completed' RETURNING to_jsonb(referrals)",
    )
    .bind(&id)
    .bind(affiliate_id)
    .bind(user_id)
    .bind(payment_id)
    .bind(commission)
    .bind(legacy_cents)
    .fetch_one(&mut **tx)
    .await?;
    sqlx::query("UPDATE affiliates SET total_earnings=total_earnings+(SELECT commission_amount FROM referrals WHERE id=$1),pending_payout=pending_payout+(SELECT commission_amount FROM referrals WHERE id=$1),total_referrals=total_referrals+1 WHERE id=$2").bind(&id).bind(affiliate_id).execute(&mut **tx).await?;
    Ok(Some(row))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Sale {
    code: String,
    payment_id: String,
}
async fn sale(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Sale>,
) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    let mut tx = s.db.pool.begin().await?;
    let p:Value=sqlx::query_scalar("SELECT to_jsonb(p) FROM payments p WHERE (id=$1 OR external_id=$1) AND user_id=$2 AND status='completed' FOR UPDATE").bind(&b.payment_id).bind(&id).fetch_optional(&mut *tx).await?.ok_or(Error::Invalid)?;
    let row = record(&mut tx, &p, &b.code).await?.ok_or(Error::Invalid)?;
    sqlx::query("UPDATE users SET referred_by_code=$1 WHERE id=$2")
        .bind(b.code.to_uppercase())
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(
        json!({"success":true,"referralId":row["id"],"commission":{"affiliateCode":b.code.to_uppercase(),"amount":row["commission_amount"]}}),
    ))
}
async fn stats(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(code): Path<String>,
) -> Result<Json<Value>> {
    let a = by_code(&s, &code).await?.ok_or(Error::NotFound)?;
    admin(&h)?;
    let refs:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(r) FROM referrals r WHERE affiliate_id=$1 ORDER BY created_at DESC LIMIT 100").bind(a["id"].as_str().ok_or(Error::Unavailable)?).fetch_all(&s.db.pool).await?;
    Ok(Json(
        json!({"code":a["code"],"commissionPercent":a["commission_percent"],"discountPercent":a["discount_percent"],"totalEarnings":a["total_earnings"],"totalReferrals":a["total_referrals"],"pendingPayout":a["pending_payout"],"referrals":refs}),
    ))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Config {
    code: Option<String>,
    wallet_address: Option<String>,
    email: Option<String>,
    commission_percent: Option<i32>,
    discount_percent: Option<i32>,
    active: Option<bool>,
}
/// The codes the admin routes accept. Card checkout derives a coupon id from
/// the code (`billing::affiliate_coupon`), which has to cover all of these.
pub(super) fn valid_code(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= 50
        && code
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}
fn valid_config(b: &Config) -> Result<()> {
    if b.code.as_ref().is_some_and(|v| !valid_code(v))
        || b.wallet_address.as_ref().is_some_and(|v| v.len() > 255)
        || b.email.as_ref().is_some_and(|v| v.len() > 254)
        || b.commission_percent
            .is_some_and(|n| !(0..=100).contains(&n))
        || b.discount_percent.is_some_and(|n| !(0..=100).contains(&n))
    {
        return Err(Error::Invalid);
    }
    Ok(())
}
async fn create(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Config>,
) -> Result<Json<Value>> {
    admin(&h)?;
    valid_config(&b)?;
    let code = b.code.ok_or(Error::Invalid)?.to_uppercase();
    let id = format!("aff_{}", uuid::Uuid::new_v4().simple());
    let a:Value=sqlx::query_scalar("INSERT INTO affiliates(id,code,wallet_address,email,commission_percent,discount_percent) VALUES($1,$2,$3,$4,$5,$6) RETURNING to_jsonb(affiliates)").bind(id).bind(code).bind(b.wallet_address).bind(b.email).bind(b.commission_percent.unwrap_or(40)).bind(b.discount_percent.unwrap_or(10)).fetch_one(&s.db.pool).await?;
    Ok(Json(
        json!({"success":true,"affiliate":{"id":a["id"],"code":a["code"],"commissionPercent":a["commission_percent"],"discountPercent":a["discount_percent"],"walletAddress":a["wallet_address"],"email":a["email"]}}),
    ))
}
async fn list(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    admin(&h)?;
    let rows: Vec<Value> =
        sqlx::query_scalar("SELECT to_jsonb(a) FROM affiliates a ORDER BY created_at DESC")
            .fetch_all(&s.db.pool)
            .await?;
    Ok(Json(json!({"affiliates":rows})))
}
async fn update(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(id): Path<String>,
    strict::Json(b): strict::Json<Config>,
) -> Result<Json<Value>> {
    admin(&h)?;
    valid_config(&b)?;
    let a:Value=sqlx::query_scalar("UPDATE affiliates SET wallet_address=COALESCE($1,wallet_address),email=COALESCE($2,email),commission_percent=COALESCE($3,commission_percent),discount_percent=COALESCE($4,discount_percent),active=COALESCE($5,active) WHERE id=$6 RETURNING to_jsonb(affiliates)").bind(b.wallet_address).bind(b.email).bind(b.commission_percent).bind(b.discount_percent).bind(b.active).bind(id).fetch_optional(&s.db.pool).await?.ok_or(Error::NotFound)?;
    Ok(Json(json!({"success":true,"affiliate":a})))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Payout {
    amount: f64,
}
async fn payout(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(id): Path<String>,
    strict::Json(b): strict::Json<Payout>,
) -> Result<Json<Value>> {
    admin(&h)?;
    if !b.amount.is_finite() || b.amount <= 0. {
        return Err(Error::Invalid);
    }
    let mut tx = s.db.pool.begin().await?;
    let pending: Option<f64> =
        sqlx::query_scalar("SELECT pending_payout::float8 FROM affiliates WHERE id=$1 FOR UPDATE")
            .bind(&id)
            .fetch_optional(&mut *tx)
            .await?;
    let pending = pending.ok_or(Error::NotFound)?;
    if b.amount > pending + 0.001 {
        return Err(Error::Invalid);
    }
    // A partial payout reduces the balance but does not falsely mark every
    // referral paid. The settled rows are finalized when the balance reaches 0.
    sqlx::query(
        "UPDATE affiliates SET pending_payout=GREATEST(0,pending_payout-$1::float8) WHERE id=$2",
    )
    .bind(b.amount)
    .bind(&id)
    .execute(&mut *tx)
    .await?;
    if (b.amount - pending).abs() < 0.005 {
        sqlx::query("UPDATE referrals SET status='paid' WHERE affiliate_id=$1 AND status IN ('pending','confirmed')").bind(&id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({"success":true,"message":"Payout recorded"})))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The admin routes are called by hand with the admin key: what they
    /// read is accepted, and a field they do not read is refused.
    #[test]
    fn admin_requests_carry_only_what_is_read() {
        let config = json!({"code":"SPRING_26","walletAddress":"0x00000000000000000000000000000000000000aa","email":"partner@example.test","commissionPercent":40,"discountPercent":10,"active":true});
        let read: Config = serde_json::from_value(config.clone()).unwrap();
        assert!(valid_config(&read).is_ok());
        assert!(serde_json::from_value::<Config>(json!({})).is_ok());
        let mut extra = config;
        extra["payoutAddress"] = json!("0x00000000000000000000000000000000000000bb");
        assert!(serde_json::from_value::<Config>(extra).is_err());
        assert!(serde_json::from_value::<Payout>(json!({"amount":10.5})).is_ok());
        assert!(serde_json::from_value::<Payout>(json!({"amount":10.5,"note":"x"})).is_err());
    }
}
