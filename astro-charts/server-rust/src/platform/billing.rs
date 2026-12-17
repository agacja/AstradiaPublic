//! Provider credentials stay in this module; webhooks are verified before any
//! database write and payment row locks make completion idempotent.
use super::{Error, Platform, Result, User, access::Plan, affiliate, refused};
use crate::{flight, security::strict};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Sha256, Sha512};
use std::{future::Future, sync::LazyLock, time::Duration};
pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/stripe/create-checkout", post(checkout))
        .route("/api/stripe/upgrade", post(upgrade))
        .route("/api/stripe/webhook", post(stripe_webhook))
        .route("/api/stripe/subscription-status", get(subscription))
        .route("/api/nowpayments/create-payment", post(invoice))
        .route("/api/nowpayments/reconcile", post(reconcile))
        .route(
            "/api/nowpayments/payment-status/{invoiceId}",
            get(payment_status),
        )
        .route("/api/nowpayments/webhook", post(now_webhook))
        .route("/api/nowpayments/currencies", get(currencies))
}
fn secret(name: &str) -> Result<SecretString> {
    std::env::var(name)
        .ok()
        .filter(|s| !s.is_empty())
        .map(Into::into)
        .ok_or(Error::Unavailable)
}
fn origin() -> Result<String> {
    let raw = std::env::var("FRONTEND_URL").unwrap_or_else(|_| "https://astradia.xyz".into());
    checkout_origin(&raw)
}
fn checkout_origin(raw: &str) -> Result<String> {
    let url = crate::security::backend_url(raw, false)?;
    // An old deployment copied this template value into FRONTEND_URL. Paid
    // invoices then notified Vercel's placeholder instead of our webhook.
    if url.host_str() == Some("your-app.vercel.app") {
        return Ok("https://astradia.xyz".into());
    }
    Ok(url.as_str().trim_end_matches('/').into())
}
fn text_id(v: &Value) -> Option<String> {
    v.as_str()
        .map(str::to_owned)
        .or_else(|| v.as_u64().map(|n| n.to_string()))
}
fn valid_provider_id(s: &str) -> bool {
    !s.is_empty() && s.len() < 255 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
/// The Stripe coupon for an affiliate code's discount, as its id and the name
/// the customer sees, or `None` for a code that takes nothing off: Stripe
/// refuses a coupon of 0%, and such a code needs none.
///
/// For a code of letters, digits and underscores the id is what it always was,
/// so the coupons that exist are found again. A code with any other character
/// (the admin routes accept `-`) is spelled in hex under a prefix no such
/// plain id can start with. Every code so has one id, always one Stripe and
/// the request path accept, and no two codes share one. Stripe takes at most
/// 40 characters of name, so a long code is cut short there.
fn affiliate_coupon(code: &str, discount: i64) -> Option<(String, String)> {
    if !(1..=100).contains(&discount) {
        return None;
    }
    let plain = !code.is_empty() && code.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
    let id = if plain {
        format!("AFFILIATE_{code}_{discount}")
    } else {
        format!("AFFILIATEX_{}_{discount}", hex::encode_upper(code))
    };
    let ending = format!(" - {discount}% off");
    let room = COUPON_NAME_LIMIT - ending.len();
    let name = code.chars().take(room).chain(ending.chars()).collect();
    Some((id, name))
}
/// The longest coupon name Stripe accepts, in characters.
const COUPON_NAME_LIMIT: usize = 40;
fn active(u: &User) -> bool {
    if u.text("subscription_status") != "active" {
        return false;
    }
    let expiry = u.text("subscription_expires_at");
    expiry.is_empty() || super::db::timestamp(expiry).is_some_and(|d| d > Utc::now())
}
/// How many days before its end an active membership may be paid for again in
/// crypto. The website shows its "Renew now" banner for these same last days
/// (`isExpiringSoon` in the frontend's auth context); keep the two in step.
const RENEWAL_WINDOW_DAYS: i64 = 3;
/// Why an account may not start a crypto payment for a month of `plan` at
/// `now`, if it may not: a stable code for the page and a sentence for the
/// member.
///
/// A crypto month is added to the time a membership still has, so a member in
/// the last days pays early and loses nothing. Earlier than that a second
/// payment is far more likely a mistake than a wish. What counts is the time
/// left of the plan that is paid for: a member with Pro may pay for Markets at
/// any time, and keeps the Pro time that is left for afterwards. A membership
/// paid by card or through the App Store is charged again by that subscription
/// whatever is paid here, and one without an end date has nothing to renew.
fn crypto_payment_refusal(
    u: &User,
    plan: Plan,
    now: DateTime<Utc>,
) -> Option<(&'static str, String)> {
    let date = |key: &str| super::db::timestamp(u.text(key));
    let expires = date("subscription_expires_at");
    // Until when the member has what is paid for already.
    let until = match (u.plan_at(now)?, plan) {
        (Plan::Pro, Plan::Markets) => Some(now),
        (Plan::Markets, Plan::Markets) => date("markets_until").or(expires),
        (_, Plan::Pro) => expires,
    };
    let Some(until) = until else {
        return Some((
            "MEMBERSHIP_HAS_NO_END",
            "Your membership has no end date, so there is nothing to renew.".into(),
        ));
    };
    match u.text("subscription_provider") {
        "stripe" => Some((
            "MEMBERSHIP_PAID_BY_CARD",
            "Your membership is active and paid by card. You can pay with crypto once it has ended."
                .into(),
        )),
        "apple" => Some((
            "MEMBERSHIP_PAID_IN_APP_STORE",
            "Your membership is active and renews through the App Store. You can pay with crypto once it has ended."
                .into(),
        )),
        _ if until - now > chrono::Duration::days(RENEWAL_WINDOW_DAYS) => Some((
            "RENEWAL_TOO_EARLY",
            format!(
                "Your membership is active until {}. You can renew it during its last {RENEWAL_WINDOW_DAYS} days; the month you pay for is added to the time you have left.",
                until.format("%-d %B %Y")
            ),
        )),
        _ => None,
    }
}
async fn stripe(
    s: &Platform,
    path: &str,
    form: Option<Vec<(String, String)>>,
    idempotency: Option<&str>,
) -> Result<Value> {
    match stripe_answer(s, path, form, idempotency).await? {
        (StatusCode::OK, answer) => Ok(answer),
        _ => Err(Error::Unavailable),
    }
}
/// Asks Stripe, and tells the one refusal a member can act on apart from a
/// failure: 402, a card that was not charged.
async fn stripe_answer(
    s: &Platform,
    path: &str,
    form: Option<Vec<(String, String)>>,
    idempotency: Option<&str>,
) -> Result<(StatusCode, Value)> {
    let key = secret("STRIPE_SECRET_KEY")?;
    let url = format!("https://api.stripe.com/v1/{path}");
    let mut request = if let Some(form) = form {
        s.http.post(url).form(&form)
    } else {
        s.http.get(url)
    };
    request = request
        .bearer_auth(key.expose_secret())
        .header("stripe-version", "2024-06-20");
    if let Some(id) = idempotency {
        request = request.header("idempotency-key", id)
    }
    let r = request.send().await.map_err(|_| Error::Unavailable)?;
    if r.status() == StatusCode::PAYMENT_REQUIRED {
        return Ok((StatusCode::PAYMENT_REQUIRED, Value::Null));
    }
    if !r.status().is_success() {
        return Err(Error::Unavailable);
    }
    let answer = crate::exchange::bounded_json(r, 262144)
        .await
        .map_err(|_| Error::Unavailable)?;
    Ok((StatusCode::OK, answer))
}
async fn nowpayments(s: &Platform, path: &str, body: Option<Value>) -> Result<Value> {
    let key = secret("NOWPAYMENTS_API_KEY")?;
    let url = format!("https://api.nowpayments.io/v1/{path}");
    let request = if let Some(body) = body {
        s.http.post(url).json(&body)
    } else {
        s.http.get(url)
    };
    let r = request
        .header("x-api-key", key.expose_secret())
        .send()
        .await
        .map_err(|_| Error::Unavailable)?;
    if !r.status().is_success() {
        return Err(Error::Unavailable);
    }
    crate::exchange::bounded_json(r, 262144)
        .await
        .map_err(|_| Error::Unavailable)
}
impl Plan {
    /// What a month costs, in cents.
    pub(super) fn cents(self) -> u32 {
        match self {
            Self::Pro => 1_199,
            Self::Markets => 1_999,
        }
    }
    pub(super) fn dollars(self) -> f64 {
        f64::from(self.cents()) / 100.
    }
    /// The introductory amount shown on the page and sent to checkout.
    pub(super) fn discounted_dollars(self, percent: f64) -> f64 {
        (f64::from(self.cents()) * (100. - percent) / 100.).round() / 100.
    }
}
/// What is asked for at a checkout.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Order {
    promo_code: Option<String>,
    /// A page from before there were two plans names none: it shows the price
    /// of Markets.
    plan: Option<Plan>,
    /// Regular price displayed to the member, in USD cents before any code.
    /// This can only veto an outdated quote. The server sets the price.
    expected_price_cents: Option<u32>,
}
impl Order {
    fn plan(&self) -> Plan {
        self.plan.unwrap_or(Plan::Markets)
    }
    fn stale_price(&self) -> bool {
        match self.expected_price_cents {
            Some(cents) => cents != self.plan().cents(),
            // Old Pro pages show $7.99. Older Markets pages still show $19.99.
            None => self.plan() == Plan::Pro,
        }
    }
}
fn price_changed() -> Response {
    refused(
        StatusCode::CONFLICT,
        "PRICE_CHANGED",
        "Refresh to see the current price before continuing.",
    )
}
async fn price(s: &Platform, plan: Plan, promo: Option<&str>) -> Result<(f64, Option<Value>)> {
    let affiliate = if let Some(c) = promo {
        affiliate::by_code(s, c).await?
    } else {
        None
    };
    let discount = affiliate
        .as_ref()
        .and_then(|a| a["discount_percent"].as_f64())
        .unwrap_or(0.);
    if !(0.0..=100.).contains(&discount) {
        return Err(Error::Invalid);
    }
    Ok((plan.discounted_dollars(discount), affiliate))
}
async fn save_payment(
    s: &Platform,
    id: &str,
    provider: &str,
    plan: Plan,
    amount: f64,
    external: &str,
    code: Option<&str>,
) -> Result<()> {
    let mut tx = s.db.pool.begin().await?;
    sqlx::query("INSERT INTO payments(id,user_id,provider,amount,currency,status,external_id,plan,list_price_cents) VALUES($1,$2,$3,$4::float8,'USD','pending',$5,$6,$7)")
        .bind(format!("pay_{}", uuid::Uuid::new_v4().simple()))
        .bind(id)
        .bind(provider)
        .bind(amount)
        .bind(external)
        .bind(plan.name())
        .bind(plan.cents().cast_signed())
        .execute(&mut *tx)
        .await?;
    if let Some(code) = code {
        sqlx::query("UPDATE users SET referred_by_code=$1 WHERE id=$2")
            .bind(code)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}
/// Checkouts or invoices one account may start per minute, across both
/// providers. Each one creates objects at the provider and a payment row.
const CHECKOUT_REQUESTS_PER_MINUTE: u32 = 5;
/// Keep the original lookup key on the old Stripe price so existing
/// subscriptions keep renewing at $7.99 and remain recognizable as Pro.
const LEGACY_PRO_PRICE: &str = "astradia_pro_monthly";
const PRO_PRICE: &str = "astradia_pro_monthly_usd_1199";
/// Whether a price at Stripe is what a month of `plan` costs.
fn is_price_of(price: &Value, plan: Plan) -> bool {
    price["active"] == true
        && price["currency"] == "usd"
        && price["unit_amount"] == plan.cents()
        && price["recurring"]["interval"] == "month"
        && price["recurring"]["interval_count"] == 1
}
/// How long the price found at Stripe is used before it is looked up again.
const PRICE_REUSE: Duration = Duration::from_secs(600);
/// Pro's price as it was last found. Checkouts that come together, or within
/// `PRICE_REUSE`, cost Stripe one request, and it is made there once.
static PRO_AT_STRIPE: LazyLock<flight::Cached<(), String, Error>> =
    LazyLock::new(|| flight::Cached::new(PRICE_REUSE, 1));
/// The card price of a plan, as Stripe knows it. Markets is the price there
/// always was, and is set for the deployment. Pro's is found under its name,
/// and made the first time a member wants to pay it; one that costs anything
/// else is never used.
async fn card_price(s: &Platform, plan: Plan) -> Result<String> {
    match plan {
        Plan::Markets => std::env::var("STRIPE_PRICE_ID")
            .ok()
            .filter(|id| valid_provider_id(id))
            .ok_or(Error::Unavailable),
        Plan::Pro => PRO_AT_STRIPE.get((), || pro_at_stripe(s)).await,
    }
}
async fn pro_at_stripe(s: &Platform) -> Result<String> {
    let path = format!("prices?lookup_keys[]={PRO_PRICE}&active=true&limit=1");
    let mut price = stripe(s, &path, None, None).await?["data"][0].take();
    if price.is_null() {
        price = stripe(
            s,
            "prices",
            Some(vec![
                ("currency".into(), "usd".into()),
                ("unit_amount".into(), Plan::Pro.cents().to_string()),
                ("recurring[interval]".into(), "month".into()),
                ("lookup_key".into(), PRO_PRICE.into()),
                ("product_data[name]".into(), "Astradia Pro".into()),
            ]),
            Some(&format!("price-{PRO_PRICE}")),
        )
        .await?;
    }
    price["id"]
        .as_str()
        .filter(|id| {
            valid_provider_id(id)
                && price["lookup_key"] == PRO_PRICE
                && is_price_of(&price, Plan::Pro)
        })
        .map(str::to_owned)
        .ok_or(Error::Unavailable)
}
async fn checkout(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Order>,
) -> Result<Response> {
    let id = s.user_id(&h)?;
    let plan = b.plan();
    s.core
        .auth
        .scoped_quota("checkout", &id, CHECKOUT_REQUESTS_PER_MINUTE)?;
    if b.stale_price() {
        return Ok(price_changed());
    }
    let u = s.db.user(&id).await?.ok_or(Error::NotFound)?;
    if active(&u) {
        return Err(Error::MembershipActive);
    }
    let (final_price, affiliate) = price(&s, plan, b.promo_code.as_deref()).await?;
    let code = affiliate.as_ref().and_then(|a| a["code"].as_str());
    let mut coupon = None;
    if let Some(a) = &affiliate {
        let code = a["code"].as_str().ok_or(Error::Unavailable)?;
        let discount = a["discount_percent"].as_i64().ok_or(Error::Unavailable)?;
        if let Some((coupon_id, name)) = affiliate_coupon(code, discount) {
            // The id becomes part of a request path.
            if !valid_provider_id(&coupon_id) {
                return Err(Error::Invalid);
            }
            if stripe(&s, &format!("coupons/{coupon_id}"), None, None)
                .await
                .is_err()
            {
                stripe(
                    &s,
                    "coupons",
                    Some(vec![
                        ("id".into(), coupon_id.clone()),
                        ("percent_off".into(), discount.to_string()),
                        ("duration".into(), "once".into()),
                        ("name".into(), name),
                    ]),
                    Some(&coupon_id),
                )
                .await?;
            }
            coupon = Some(coupon_id);
        }
    }
    let customer = if u.text("stripe_customer_id").is_empty() {
        let c = stripe(
            &s,
            "customers",
            Some(vec![
                ("email".into(), u.text("email").into()),
                ("metadata[userId]".into(), id.clone()),
            ]),
            Some(&format!("customer-{id}")),
        )
        .await?;
        let cid = c["id"].as_str().ok_or(Error::Unavailable)?.to_owned();
        sqlx::query("UPDATE users SET stripe_customer_id=$1 WHERE id=$2")
            .bind(&cid)
            .bind(&id)
            .execute(&s.db.pool)
            .await?;
        cid
    } else {
        u.text("stripe_customer_id").into()
    };
    let origin = origin()?;
    let price_id = card_price(&s, plan).await?;
    let mut fields = vec![
        ("customer".into(), customer),
        ("payment_method_types[0]".into(), "card".into()),
        ("line_items[0][price]".into(), price_id),
        ("line_items[0][quantity]".into(), "1".into()),
        ("mode".into(), "subscription".into()),
        (
            "success_url".into(),
            format!("{origin}?payment=success&session_id={{CHECKOUT_SESSION_ID}}"),
        ),
        ("cancel_url".into(), format!("{origin}?payment=cancelled")),
        ("metadata[userId]".into(), id.clone()),
        ("metadata[affiliateCode]".into(), code.unwrap_or("").into()),
        ("subscription_data[metadata][userId]".into(), id.clone()),
        (
            "subscription_data[metadata][affiliateCode]".into(),
            code.unwrap_or("").into(),
        ),
    ];
    if let Some(c) = coupon {
        fields.push(("discounts[0][coupon]".into(), c));
    }
    let session = stripe(
        &s,
        "checkout/sessions",
        Some(fields),
        Some(&uuid::Uuid::new_v4().to_string()),
    )
    .await?;
    let external = session["id"].as_str().ok_or(Error::Unavailable)?;
    save_payment(&s, &id, "stripe", plan, final_price, external, code).await?;
    Ok(Json(
        json!({"success":true,"checkoutUrl":session["url"],"sessionId":external,"appliedPromo":code.map(|code|json!({"code":code,"originalPrice":plan.dollars(),"finalPrice":final_price}))}),
    )
    .into_response())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Upgrade {}
/// A member who pays for Pro by card moves to Markets: the same subscription
/// at Stripe, on the price of Markets from now on. Stripe charges the card the
/// difference for the days left of the month at once. A card that is not
/// charged leaves everything as it was.
async fn upgrade(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(Upgrade {}): strict::Json<Upgrade>,
) -> Result<Response> {
    let id = s.user_id(&h)?;
    s.core
        .auth
        .scoped_quota("checkout", &id, CHECKOUT_REQUESTS_PER_MINUTE)?;
    let u = s.db.user(&id).await?.ok_or(Error::NotFound)?;
    let subscription: Option<String> =
        sqlx::query_scalar("SELECT stripe_subscription_id FROM users WHERE id=$1")
            .bind(&id)
            .fetch_one(&s.db.pool)
            .await?;
    let refusal = || {
        refused(
            StatusCode::CONFLICT,
            "NOTHING_TO_UPGRADE",
            "Only a Pro membership paid by card can be changed to Markets here.",
        )
    };
    let Some(subscription) = subscription.filter(|subscription| {
        valid_provider_id(subscription)
            && u.plan_at(Utc::now()) == Some(Plan::Pro)
            && u.text("subscription_provider") == "stripe"
    }) else {
        return Ok(refusal());
    };
    let path = format!("subscriptions/{subscription}");
    let current = stripe(&s, &path, None, None).await?;
    let item = current["items"]["data"][0]["id"]
        .as_str()
        .filter(|item| valid_provider_id(item));
    let (Some(item), StripeState::Active(_, Plan::Pro)) = (item, stripe_state(&current)?) else {
        // Stripe is ahead of what is stored here: it is brought up to date.
        apply_stripe_state(&s, &id, &subscription, stripe_state(&current)?).await?;
        return Ok(refusal());
    };
    let fields = vec![
        ("items[0][id]".into(), item.to_owned()),
        (
            "items[0][price]".into(),
            card_price(&s, Plan::Markets).await?,
        ),
        ("proration_behavior".into(), "always_invoice".into()),
        // The change is made if the card is charged, and only then.
        ("payment_behavior".into(), "error_if_incomplete".into()),
    ];
    let key = uuid::Uuid::new_v4().to_string();
    let changed = match stripe_answer(&s, &path, Some(fields), Some(&key)).await? {
        (StatusCode::OK, changed) => changed,
        _ => {
            return Ok(refused(
                StatusCode::PAYMENT_REQUIRED,
                "CARD_NOT_CHARGED",
                "Your card was not charged, so nothing has changed. Your bank may want you to confirm the payment, or the card may have expired.",
            ));
        }
    };
    apply_stripe_state(&s, &id, &subscription, stripe_state(&changed)?).await?;
    Ok(Json(json!({"success":true})).into_response())
}
async fn invoice(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Order>,
) -> Result<Response> {
    let id = s.user_id(&h)?;
    let plan = b.plan();
    s.core
        .auth
        .scoped_quota("checkout", &id, CHECKOUT_REQUESTS_PER_MINUTE)?;
    if b.stale_price() {
        return Ok(price_changed());
    }
    let u = s.db.user(&id).await?.ok_or(Error::NotFound)?;
    if let Some((code, message)) = crypto_payment_refusal(&u, plan, Utc::now()) {
        return Ok(refused(StatusCode::CONFLICT, code, &message));
    }
    let (amount, affiliate) = price(&s, plan, b.promo_code.as_deref()).await?;
    let code = affiliate.as_ref().and_then(|a| a["code"].as_str());
    let origin = origin()?;
    let order_id = format!("order_{}", uuid::Uuid::new_v4().simple());
    let response=nowpayments(&s,"invoice",Some(json!({"price_amount":amount,"price_currency":"usd","order_id":order_id,"order_description":format!("Astradia {plan}, one month"),"ipn_callback_url":format!("{origin}/api/nowpayments/webhook"),"success_url":format!("{origin}?payment=success&provider=nowpayments"),"cancel_url":format!("{origin}?payment=cancelled")}))).await?;
    let external = text_id(&response["id"]).ok_or(Error::Unavailable)?;
    save_payment(&s, &id, "nowpayments", plan, amount, &external, code).await?;
    s.core
        .store
        .put(
            &format!("invoice-affiliate:{external}"),
            json!({"code":code}),
            0,
        )
        .await?;
    sqlx::query("UPDATE users SET nowpayments_order_id=$1 WHERE id=$2")
        .bind(order_id)
        .bind(id)
        .execute(&s.db.pool)
        .await?;
    Ok(Json(
        json!({"success":true,"paymentId":response["id"],"checkoutUrl":response["invoice_url"],"appliedPromo":code.map(|code|json!({"code":code,"originalPrice":plan.dollars(),"finalPrice":amount}))}),
    )
    .into_response())
}
async fn subscription(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    let u = s.db.user(&id).await?.ok_or(Error::NotFound)?;
    Ok(Json(
        json!({"success":true,"status":u.data["subscription_status"],"expiresAt":u.data["subscription_expires_at"],"provider":u.data["subscription_provider"],"plan":u.plan_at(Utc::now()).map(Plan::name)}),
    ))
}
async fn payment_status(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(external): Path<String>,
) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    let p:Value=sqlx::query_scalar("SELECT to_jsonb(p) FROM payments p WHERE external_id=$1 AND provider='nowpayments' AND user_id=$2").bind(external).bind(id).fetch_optional(&s.db.pool).await?.ok_or(Error::NotFound)?;
    Ok(Json(
        json!({"success":true,"status":if p["status"]=="completed"{"finished"}else if p["status"]=="failed"{"failed"}else{"waiting"},"payment":null}),
    ))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReconcilePayment {
    payment_id: String,
}
async fn reconcile(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(body): strict::Json<ReconcilePayment>,
) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    s.core.auth.scoped_quota("payment-recovery", &id, 5)?;
    let payment = now_id(&Value::String(body.payment_id)).ok_or(Error::Invalid)?;
    let provider = &s;
    reconcile_payment(&s, &id, &payment, |payment| async move {
        nowpayments(provider, &format!("payment/{payment}"), None).await
    })
    .await
}

/// Recover missed callbacks using provider state and the invoice's original
/// owner. A payment ID or a matching email alone never grants access.
async fn reconcile_payment<F, Fut>(
    s: &Platform,
    user: &str,
    payment: &str,
    lookup: F,
) -> Result<Json<Value>>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Result<Value>>,
{
    let current = lookup(payment.to_owned()).await?;
    if now_id(&current["payment_id"]).as_deref() != Some(payment) {
        return Err(Error::Invalid);
    }
    let invoice = now_id(&current["invoice_id"]).ok_or(Error::Invalid)?;
    let owns_invoice: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM payments WHERE external_id=$1 AND provider='nowpayments' AND user_id=$2)")
        .bind(&invoice).bind(user).fetch_one(&s.db.pool).await?;
    if !owns_invoice {
        return Err(Error::NotFound);
    }
    let result = apply_now_event(s, &current, |_| async { Err(Error::Invalid) }).await;
    // An affiliate retry can fail after the subscription has already committed.
    // Read the authoritative invoice so the customer still receives success.
    match result {
        Ok(_) | Err(Error::Unavailable) => {}
        Err(error) => return Err(error),
    }
    let status: String = sqlx::query_scalar("SELECT status FROM payments WHERE external_id=$1 AND provider='nowpayments' AND user_id=$2")
        .bind(&invoice).bind(user).fetch_one(&s.db.pool).await?;
    if status != "completed" {
        let _ = result?;
    }
    let member = s.db.membership(user).await?.ok_or(Error::NotFound)?;
    Ok(Json(
        json!({"success":true,"status":status,"subscriptionActive":member.has_subscription_at(Utc::now()),"expiresAt":member.data["subscription_expires_at"]}),
    ))
}
async fn currencies(State(s): State<Platform>) -> Result<Json<Value>> {
    let key = "nowpayments-currencies";
    if let Some(v) = s.core.store.get(key).await? {
        return Ok(Json(v));
    }
    let r = nowpayments(&s, "currencies", None).await?;
    let value = json!({"success":true,"currencies":r["currencies"]});
    s.core.store.put(key, value.clone(), 3600).await?;
    Ok(Json(value))
}
pub fn verify_stripe(body: &[u8], header: &str, secret: &[u8], now: i64) -> bool {
    let fields: Vec<_> = header
        .split(',')
        .filter_map(|v| v.split_once('='))
        .collect();
    let ts: Vec<_> = fields.iter().filter(|(k, _)| *k == "t").collect();
    if ts.len() != 1 || secret.is_empty() {
        return false;
    }
    let Ok(time) = ts[0].1.parse::<i64>() else {
        return false;
    };
    if now.abs_diff(time) > 300 {
        return false;
    }
    #[expect(
        clippy::expect_used,
        reason = "HMAC takes a key of any length, so new_from_slice cannot fail"
    )]
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("HMAC accepts arbitrary length");
    mac.update(ts[0].1.as_bytes());
    mac.update(b".");
    mac.update(body);
    fields
        .iter()
        .filter(|(k, _)| *k == "v1")
        .any(|(_, sig)| hex::decode(sig).is_ok_and(|sig| mac.clone().verify_slice(&sig).is_ok()))
}
pub fn verify_now(body: &Value, signature: &str, secret: &[u8]) -> bool {
    if secret.is_empty() {
        return false;
    }
    let Ok(canonical) = serde_json_canonicalizer::to_vec(body) else {
        return false;
    };
    let Ok(signature) = hex::decode(signature) else {
        return false;
    };
    #[expect(
        clippy::expect_used,
        reason = "HMAC takes a key of any length, so new_from_slice cannot fail"
    )]
    let mut mac = Hmac::<Sha512>::new_from_slice(secret).expect("HMAC accepts arbitrary length");
    mac.update(&canonical);
    mac.verify_slice(&signature).is_ok()
}
fn end_time(subscription: &Value) -> Result<DateTime<Utc>> {
    let end = subscription["current_period_end"]
        .as_i64()
        .or_else(|| {
            subscription["items"]["data"].as_array().and_then(|a| {
                a.iter()
                    .filter_map(|i| i["current_period_end"].as_i64())
                    .min()
            })
        })
        .ok_or(Error::Unavailable)?;
    DateTime::from_timestamp(end, 0).ok_or(Error::Invalid)
}
async fn stripe_webhook(
    State(s): State<Platform>,
    h: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>> {
    let key = secret("STRIPE_WEBHOOK_SECRET")?;
    let header = h
        .get("stripe-signature")
        .and_then(|h| h.to_str().ok())
        .ok_or(Error::Unauthorized)?;
    if !verify_stripe(
        &body,
        header,
        key.expose_secret().as_bytes(),
        Utc::now().timestamp(),
    ) {
        return Err(Error::Unauthorized);
    }
    let event: Value = serde_json::from_slice(&body).map_err(|_| Error::Invalid)?;
    let object = &event["data"]["object"];
    let kind = event["type"].as_str().ok_or(Error::Invalid)?;
    if kind == "checkout.session.completed" || kind == "checkout.session.async_payment_succeeded" {
        if object["payment_status"] != "paid" && object["payment_status"] != "no_payment_required" {
            return Ok(Json(json!({"received":true})));
        }
        let subscription_id = object["subscription"]
            .as_str()
            .filter(|v| valid_provider_id(v))
            .ok_or(Error::Invalid)?;
        let current = stripe(&s, &format!("subscriptions/{subscription_id}"), None, None).await?;
        if !matches!(current["status"].as_str(), Some("active" | "trialing")) {
            return Ok(Json(json!({"received":true})));
        }
        let end = end_time(&current)?;
        let plan = plan_at_stripe(&current);
        let external = object["id"].as_str().ok_or(Error::Invalid)?;
        let id = object["metadata"]["userId"]
            .as_str()
            .ok_or(Error::Invalid)?;
        let code = object["metadata"]["affiliateCode"]
            .as_str()
            .filter(|c| !c.is_empty());
        complete_checkout(&s, external, id, subscription_id, end, plan, code).await?;
    } else if [
        "customer.subscription.updated",
        "customer.subscription.deleted",
    ]
    .contains(&kind)
    {
        let subscription_id = object["id"]
            .as_str()
            .filter(|v| valid_provider_id(v))
            .ok_or(Error::Invalid)?;
        let id = object["metadata"]["userId"]
            .as_str()
            .ok_or(Error::Invalid)?;
        // Fetch current provider state so delayed callbacks cannot roll a renewal
        // back to an older expiration date.
        let current = stripe(&s, &format!("subscriptions/{subscription_id}"), None, None).await?;
        apply_stripe_state(&s, id, subscription_id, stripe_state(&current)?).await?;
    }
    Ok(Json(json!({"received":true})))
}
/// Completes a paid Stripe checkout exactly once: the payment row lock makes
/// repeated or concurrent callbacks idempotent.
async fn complete_checkout(
    s: &Platform,
    external: &str,
    id: &str,
    subscription_id: &str,
    end: DateTime<Utc>,
    plan: Plan,
    code: Option<&str>,
) -> Result<()> {
    let mut tx = s.db.pool.begin().await?;
    let p:Value=sqlx::query_scalar("SELECT to_jsonb(p) FROM payments p WHERE external_id=$1 AND user_id=$2 AND provider='stripe' FOR UPDATE").bind(external).bind(id).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
    if p["status"] != "completed" {
        sqlx::query(
            "UPDATE payments SET status='completed',completed_at=CURRENT_TIMESTAMP WHERE id=$1",
        )
        .bind(p["id"].as_str())
        .execute(&mut *tx)
        .await?;
        sqlx::query(&format!("UPDATE users SET subscription_status='active',subscription_provider='stripe',stripe_subscription_id=$2,subscription_expires_at={PAID_UNTIL},markets_until={} WHERE id=$3", markets_paid_until(plan))).bind(end.naive_utc()).bind(subscription_id).bind(id).execute(&mut *tx).await?;
        if let Some(code) = code {
            affiliate::record(&mut tx, &p, code).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}
/// A membership's expiry only counts while it is active. A period a provider
/// reports as paid (a card subscription's, an App Store subscription's) never
/// shortens an active membership (one already paid in crypto to a later date)
/// and never ends a lifetime one. For a lapsed account the stored date is not
/// time owed, so the new period replaces it. `$1` is the period end.
pub(super) const PAID_UNTIL: &str = "CASE WHEN subscription_status='active' AND subscription_expires_at IS NULL THEN NULL WHEN subscription_status='active' THEN GREATEST(subscription_expires_at,$1) ELSE $1 END";
/// A paid month is added to what an active membership still has left, so a
/// second payment is never swallowed; a lapsed one starts from now, and a
/// lifetime membership stays one.
const NOW_MONTH: &str = "CASE WHEN subscription_status='active' AND subscription_expires_at IS NULL THEN NULL WHEN subscription_status='active' THEN GREATEST(subscription_expires_at,CURRENT_TIMESTAMP)+INTERVAL '1 month' ELSE CURRENT_TIMESTAMP+INTERVAL '1 month' END";
/// How long a membership is a Markets one (`access::Plan`) once a period of
/// `plan` that ends at `$1` is paid: the second date that goes with
/// [`PAID_UNTIL`]. Both read the row as it was.
///
/// A period of Markets makes all of a membership it reaches the end of a
/// Markets one, and else reaches as far as it goes itself. A period of Pro
/// takes nothing away: what was Markets stays so until it would have ended,
/// and only the time Pro adds is Pro.
pub(super) fn markets_paid_until(plan: Plan) -> &'static str {
    match plan {
        Plan::Markets => {
            "CASE WHEN subscription_status IS DISTINCT FROM 'active' OR markets_until IS NULL OR $1>=subscription_expires_at THEN NULL ELSE GREATEST(markets_until,$1) END"
        }
        Plan::Pro => {
            "CASE WHEN subscription_status IS DISTINCT FROM 'active' THEN 'epoch' WHEN subscription_expires_at IS NULL OR subscription_expires_at>=$1 THEN markets_until ELSE COALESCE(markets_until,subscription_expires_at) END"
        }
    }
}
/// The same for a month that is added: what goes with [`NOW_MONTH`]. A month
/// of Markets starts now for a member who has Pro, or follows on the Markets
/// time there is; the Pro time there was comes after it.
fn markets_month(plan: Plan) -> &'static str {
    match plan {
        Plan::Markets => {
            "CASE WHEN subscription_status IS DISTINCT FROM 'active' OR markets_until IS NULL OR (subscription_expires_at IS NOT NULL AND GREATEST(markets_until,CURRENT_TIMESTAMP)>=subscription_expires_at) THEN NULL ELSE GREATEST(markets_until,CURRENT_TIMESTAMP)+INTERVAL '1 month' END"
        }
        Plan::Pro => {
            "CASE WHEN subscription_status IS DISTINCT FROM 'active' THEN 'epoch' WHEN subscription_expires_at IS NULL THEN markets_until ELSE COALESCE(markets_until,subscription_expires_at) END"
        }
    }
}
/// The plan a subscription at Stripe pays for, by its price. One that is not
/// Pro's is the price there was before there were two plans, whichever of its
/// versions: Markets.
fn plan_at_stripe(subscription: &Value) -> Plan {
    let pro = subscription["items"]["data"]
        .as_array()
        .is_some_and(|items| {
            !items.is_empty()
                && items.iter().all(|item| {
                    matches!(
                        item["price"]["lookup_key"].as_str(),
                        Some(PRO_PRICE | LEGACY_PRO_PRICE)
                    )
                })
        });
    if pro { Plan::Pro } else { Plan::Markets }
}
#[derive(Debug, PartialEq)]
enum StripeState {
    Active(DateTime<Utc>, Plan),
    Ended(&'static str),
}
fn stripe_state(subscription: &Value) -> Result<StripeState> {
    Ok(match subscription["status"].as_str() {
        Some("active") => {
            StripeState::Active(end_time(subscription)?, plan_at_stripe(subscription))
        }
        Some("canceled") => StripeState::Ended("cancelled"),
        _ => StripeState::Ended("expired"),
    })
}
/// Applies the provider's current state of one Stripe subscription. Renewals
/// only ever extend. The end of a Stripe subscription takes access away only
/// from a membership Stripe is still the provider of: a member who has since
/// paid another way keeps what they paid for, and no stored expiry is cut.
async fn apply_stripe_state(
    s: &Platform,
    id: &str,
    subscription_id: &str,
    state: StripeState,
) -> Result<()> {
    match state {
        StripeState::Active(end, plan) => {
            sqlx::query(&format!("UPDATE users SET subscription_provider=CASE WHEN subscription_status='active' THEN subscription_provider ELSE 'stripe' END,subscription_expires_at={PAID_UNTIL},markets_until={},subscription_status='active' WHERE id=$2 AND stripe_subscription_id=$3", markets_paid_until(plan))).bind(end.naive_utc()).bind(id).bind(subscription_id).execute(&s.db.pool).await?;
        }
        StripeState::Ended(status) => {
            sqlx::query("UPDATE users SET subscription_status=$1 WHERE id=$2 AND stripe_subscription_id=$3 AND subscription_provider='stripe'").bind(status).bind(id).bind(subscription_id).execute(&s.db.pool).await?;
        }
    }
    Ok(())
}
/// Ends a card subscription at Stripe at once, so an account that is being
/// deleted is never billed again. One that has ended already, or that Stripe
/// does not know, needs nothing. Any other answer, or none, is an error: the
/// account is then kept, and the member can try again.
pub(super) async fn end_card_subscription(s: &Platform, subscription_id: &str) -> Result<()> {
    // Ids are checked before they are stored; one that is not an id names no
    // subscription that could be billed.
    if !valid_provider_id(subscription_id) {
        return Ok(());
    }
    let key = secret("STRIPE_SECRET_KEY")?;
    let url = format!("https://api.stripe.com/v1/subscriptions/{subscription_id}");
    let read = s
        .http
        .get(&url)
        .bearer_auth(key.expose_secret())
        .header("stripe-version", "2024-06-20")
        .send()
        .await
        .map_err(|_| Error::Unavailable)?;
    if read.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(());
    }
    if !read.status().is_success() {
        return Err(Error::Unavailable);
    }
    let current = crate::exchange::bounded_json(read, 262144)
        .await
        .map_err(|_| Error::Unavailable)?;
    if matches!(
        current["status"].as_str(),
        Some("canceled" | "incomplete_expired")
    ) {
        return Ok(());
    }
    let ended = s
        .http
        .delete(&url)
        .bearer_auth(key.expose_secret())
        .header("stripe-version", "2024-06-20")
        .header(
            "idempotency-key",
            format!("account-deleted-{subscription_id}"),
        )
        .send()
        .await
        .map_err(|_| Error::Unavailable)?;
    if !ended.status().is_success() {
        return Err(Error::Unavailable);
    }
    Ok(())
}
async fn now_webhook(
    State(s): State<Platform>,
    h: HeaderMap,
    Json(event): Json<Value>,
) -> Result<Json<Value>> {
    let key = secret("NOWPAYMENTS_IPN_SECRET")?;
    let sig = h
        .get("x-nowpayments-sig")
        .and_then(|v| v.to_str().ok())
        .ok_or(Error::Unauthorized)?;
    if !verify_now(&event, sig, key.expose_secret().as_bytes()) {
        return Err(Error::Unauthorized);
    }
    let provider = &s;
    apply_now_event(&s, &event, |payment| async move {
        nowpayments(provider, &format!("payment/{payment}"), None).await
    })
    .await
}

fn now_id(value: &Value) -> Option<String> {
    text_id(value)
        .filter(|id| !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|id| id.parse::<u64>().ok())
        .filter(|id| *id > 0)
        .map(|id| id.to_string())
}

/// Payment IDs and invoice IDs are different namespaces. Resolve an omitted
/// invoice through the authenticated provider API, never through another
/// customer's similarly numbered invoice or the user's latest checkout.
async fn now_invoice<F, Fut>(event: &Value, lookup: F) -> Result<String>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Result<Value>>,
{
    if !event["invoice_id"].is_null() {
        return now_id(&event["invoice_id"]).ok_or(Error::Invalid);
    }
    let payment = now_id(&event["payment_id"]).ok_or(Error::Invalid)?;
    let current = lookup(payment.clone()).await?;
    if now_id(&current["payment_id"]).as_ref() != Some(&payment)
        || event["order_id"]
            .as_str()
            .is_some_and(|order| current["order_id"].as_str() != Some(order))
    {
        return Err(Error::Invalid);
    }
    now_id(&current["invoice_id"]).ok_or(Error::Invalid)
}

/// The least share of the requested amount that counts as the payment having
/// arrived. The provider marks a payment finished once it covers the share
/// set in the account's "payment covering" setting, which exists because
/// exchanges and wallets take their fee out of what the payer sends. That
/// verdict is accepted down to this share and no further, so a setting left
/// too low cannot give a month away for a fraction of its price.
const MIN_PAID_SHARE: f64 = 0.95;
/// Whether a NOWPayments notice reports the requested amount received.
///
/// A notice names what the payer was asked for (`pay_amount`) and what has
/// arrived (`actually_paid`), both in the currency paid in; `price_amount` is
/// only the price this service quoted. Like is compared with like, and what
/// arrived must be at least [`MIN_PAID_SHARE`] of what was asked for.
///
/// A further deposit to the address of an earlier payment is a payment of its
/// own, linked by `parent_payment_id`. It is converted at the rate of its own
/// day and marked finished or partially paid by an account setting, so it
/// does not say that the invoice is covered, and it never grants anything.
fn received_in_full(event: &Value) -> bool {
    if !event["parent_payment_id"].is_null() {
        return false;
    }
    let amount = |name: &str| {
        crate::exchange::number(&event[name])
            .ok()
            .filter(|amount| *amount > 0.)
    };
    matches!(
        (amount("pay_amount"), amount("actually_paid")),
        (Some(asked), Some(paid)) if paid >= asked * MIN_PAID_SHARE
    )
}

/// Called only with a verified webhook or an authenticated provider response.
/// The lookup is passed in
/// so regression tests can exercise provider responses without live payments.
///
/// A month is granted for `finished` alone, the one status that says the
/// money has settled: `confirmed` still comes before `partially_paid`. It is
/// granted only if the notice shows the whole requested amount received; a
/// short payment stays ungranted exactly like a partially paid one.
async fn apply_now_event<F, Fut>(s: &Platform, event: &Value, lookup: F) -> Result<Json<Value>>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Result<Value>>,
{
    let invoice = now_invoice(event, lookup).await?;
    let status = event["payment_status"].as_str().ok_or(Error::Invalid)?;
    let finished = status == "finished";
    let mut tx = s.db.pool.begin().await?;
    let p:Value=sqlx::query_scalar("SELECT to_jsonb(p) FROM payments p WHERE external_id=$1 AND provider='nowpayments' FOR UPDATE").bind(&invoice).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
    let id = p["user_id"].as_str().ok_or(Error::Unavailable)?;
    let mut paid = p["status"] == "completed";
    if finished && !paid {
        if received_in_full(event) {
            let amount = event["price_amount"].as_f64().ok_or(Error::Invalid)?;
            let expected = p["amount"].as_f64().ok_or(Error::Unavailable)?;
            if !event["price_currency"]
                .as_str()
                .is_some_and(|c| c.eq_ignore_ascii_case("usd"))
                || (amount - expected).abs() > 0.01
            {
                return Err(Error::Invalid);
            }
            sqlx::query(
                "UPDATE payments SET status='completed',completed_at=CURRENT_TIMESTAMP WHERE id=$1",
            )
            .bind(p["id"].as_str())
            .execute(&mut *tx)
            .await?;
            let plan = Plan::named(p["plan"].as_str());
            sqlx::query(&format!("UPDATE users SET subscription_status='active',subscription_provider='nowpayments',subscription_expires_at={NOW_MONTH},markets_until={} WHERE id=$1", markets_month(plan))).bind(id).execute(&mut *tx).await?;
            paid = true;
        } else {
            // Left pending for a person to settle. No amount, id or address
            // is logged.
            tracing::warn!(
                target: "astradia::billing",
                error_code = "nowpayments_finished_short",
                "A finished crypto payment did not show the whole amount received; no membership was granted"
            );
        }
    } else if ["failed", "refunded", "expired"].contains(&status) && !paid {
        sqlx::query("UPDATE payments SET status='failed' WHERE id=$1")
            .bind(p["id"].as_str())
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    // A finished payment and its access grant are committed atomically before
    // optional affiliate bookkeeping. If that bookkeeping is unavailable, the
    // provider retries; completed callbacks retry it without renewing twice.
    if finished && paid && record_now_affiliate(s, &invoice).await.is_err() {
        tracing::warn!(
            target: "astradia::billing",
            error_code = "nowpayments_affiliate_retry",
            "Subscription activated; affiliate bookkeeping requires retry"
        );
        return Err(Error::Unavailable);
    }
    Ok(Json(json!({"received":true})))
}

async fn record_now_affiliate(s: &Platform, invoice: &str) -> Result<()> {
    let context = s
        .core
        .store
        .get(&format!("invoice-affiliate:{invoice}"))
        .await?;
    let mut tx = s.db.pool.begin().await?;
    let p: Value = sqlx::query_scalar("SELECT to_jsonb(p) FROM payments p WHERE external_id=$1 AND provider='nowpayments' AND status='completed' FOR UPDATE")
        .bind(invoice).fetch_one(&mut *tx).await?;
    let id = p["user_id"].as_str().ok_or(Error::Unavailable)?;
    let code: Option<String> = if let Some(context) = context {
        context["code"].as_str().map(str::to_owned)
    } else {
        sqlx::query_scalar("SELECT referred_by_code FROM users WHERE id=$1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?
    };
    if let Some(code) = code {
        affiliate::record(&mut tx, &p, &code).await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod renewal_tests;
#[cfg(test)]
mod tests {
    use super::*;
    /// CryptoPaymentRecovery sends the payment id and nothing else.
    #[test]
    fn a_payment_recovery_carries_the_payment_id_only() {
        let read: ReconcilePayment =
            serde_json::from_value(json!({"paymentId":"5524759814"})).unwrap();
        assert_eq!(read.payment_id, "5524759814");
        let extra = json!({"paymentId":"5524759814","orderId":"order_1"});
        assert!(serde_json::from_value::<ReconcilePayment>(extra).is_err());
    }
    #[test]
    fn stripe_requires_exact_bytes_and_fresh_timestamp() {
        let body = br#"{"id":"evt_test"}"#;
        let mut mac = Hmac::<Sha256>::new_from_slice(b"test-secret").unwrap();
        mac.update(b"1000.");
        mac.update(body);
        let header = format!("t=1000,v1={}", hex::encode(mac.finalize().into_bytes()));
        assert!(verify_stripe(body, &header, b"test-secret", 1001));
        assert!(!verify_stripe(body, &header, b"test-secret", 1301));
        assert!(!verify_stripe(b"different", &header, b"test-secret", 1001));
        assert!(!verify_stripe(body, &header, b"", 1001));
    }
    #[tokio::test]
    async fn checkout_creation_is_limited_per_account_across_providers() {
        use crate::platform::tests::{call, platform};
        use axum::http::StatusCode;
        let s = platform();
        let session = |user: &str| {
            format!(
                "Bearer {}",
                s.core.auth.issue_session(user, "m@example.test").unwrap()
            )
        };
        let (member, other) = (session("member"), session("other"));
        let app = crate::platform::router(s);
        let start = |path: &'static str, bearer: String| {
            let app = app.clone();
            async move {
                call(&app, "POST", path, ("authorization", &bearer), json!({}))
                    .await
                    .0
            }
        };
        // No database exists here, so an admitted request fails later with 503;
        // a refused one never gets that far.
        for n in 0..CHECKOUT_REQUESTS_PER_MINUTE {
            let path = if n % 2 == 0 {
                "/api/stripe/create-checkout"
            } else {
                "/api/nowpayments/create-payment"
            };
            assert_eq!(
                start(path, member.clone()).await,
                StatusCode::SERVICE_UNAVAILABLE,
                "{n}"
            );
        }
        for path in [
            "/api/stripe/create-checkout",
            "/api/nowpayments/create-payment",
        ] {
            assert_eq!(
                start(path, member.clone()).await,
                StatusCode::TOO_MANY_REQUESTS
            );
        }
        assert_eq!(
            start("/api/stripe/create-checkout", other).await,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }
    #[test]
    fn every_affiliate_code_has_a_coupon_stripe_accepts_or_needs_none() {
        // A plain code keeps the coupon it always had.
        assert_eq!(
            affiliate_coupon("PARTNER", 10),
            Some(("AFFILIATE_PARTNER_10".into(), "PARTNER - 10% off".into()))
        );
        assert_eq!(affiliate_coupon("A_1", 100).unwrap().0, "AFFILIATE_A_1_100");
        // Nothing off needs no coupon, and Stripe would refuse one.
        for discount in [0, -5, 101] {
            assert_eq!(affiliate_coupon("PARTNER", discount), None, "{discount}");
        }
        // Every code the admin routes accept, at every discount, gets an id
        // that is valid for Stripe and for a request path, and a name that fits.
        let longest = format!("{}-{}", "A".repeat(24), "B".repeat(25));
        let codes = [
            "MY-CODE", "MY_CODE", "MYCODE", "-", "A-", "-A", "2D", &longest,
        ];
        for code in codes {
            assert!(affiliate::valid_code(code), "{code}");
            for discount in [1, 10, 100] {
                let (id, name) = affiliate_coupon(code, discount).unwrap();
                assert!(valid_provider_id(&id), "{id}");
                assert!(name.chars().count() <= COUPON_NAME_LIMIT, "{name}");
                assert!(name.ends_with(&format!(" - {discount}% off")), "{name}");
                // The same code and discount always name the same coupon.
                assert_eq!(affiliate_coupon(code, discount).unwrap().0, id);
            }
        }
        // No two codes share a coupon.
        let ids: std::collections::BTreeSet<_> = codes
            .iter()
            .map(|code| affiliate_coupon(code, 10).unwrap().0)
            .collect();
        assert_eq!(ids.len(), codes.len());
        // The hyphen used to make the whole card checkout fail with 400.
        assert_eq!(
            affiliate_coupon("MY-CODE", 10).unwrap(),
            (
                "AFFILIATEX_4D592D434F4445_10".into(),
                "MY-CODE - 10% off".into()
            )
        );
    }
    fn member(status: &str, provider: &str, expires: Option<DateTime<Utc>>) -> User {
        User {
            data: json!({"subscription_status":status,"subscription_provider":provider,
                "subscription_expires_at":expires.map(|at| at.naive_utc())}),
        }
    }
    #[test]
    fn a_crypto_membership_can_be_paid_again_only_in_its_last_days() {
        let now: DateTime<Utc> = "2026-11-20T12:00:00Z".parse().unwrap();
        let ends = |days: i64, minutes: i64| {
            Some(now + chrono::Duration::days(days) + chrono::Duration::minutes(minutes))
        };
        let code = |u: User| crypto_payment_refusal(&u, Plan::Markets, now).map(|(code, _)| code);
        // The banner's window: the last three days, to the minute.
        for (expires, refused) in [
            (ends(0, 1), None),
            (ends(2, 0), None),
            (ends(3, 0), None),
            (ends(3, 1), Some("RENEWAL_TOO_EARLY")),
            (ends(20, 0), Some("RENEWAL_TOO_EARLY")),
        ] {
            assert_eq!(
                code(member("active", "nowpayments", expires)),
                refused,
                "{expires:?}"
            );
        }
        // Whoever is not a member right now may always pay.
        for (status, expires) in [
            ("none", None),
            ("expired", ends(20, 0)),
            ("cancelled", ends(20, 0)),
            ("active", ends(-1, 0)),
        ] {
            for provider in ["nowpayments", "stripe", "apple"] {
                assert_eq!(
                    code(member(status, provider, expires)),
                    None,
                    "{status} {provider}"
                );
            }
        }
        // A card subscription charges again by itself, even in the last days,
        // and so does one of the App Store.
        for expires in [ends(2, 0), ends(20, 0)] {
            assert_eq!(
                code(member("active", "stripe", expires)),
                Some("MEMBERSHIP_PAID_BY_CARD")
            );
            assert_eq!(
                code(member("active", "apple", expires)),
                Some("MEMBERSHIP_PAID_IN_APP_STORE")
            );
        }
        assert_eq!(
            code(member("active", "nowpayments", None)),
            Some("MEMBERSHIP_HAS_NO_END")
        );
        // The member is told until when, and when to come back.
        let (_, message) = crypto_payment_refusal(
            &member("active", "nowpayments", ends(20, 0)),
            Plan::Markets,
            now,
        )
        .unwrap();
        assert!(message.contains("10 December 2026"), "{message}");
        assert!(message.contains("last 3 days"), "{message}");
    }
    #[test]
    fn what_counts_is_the_time_left_of_the_plan_that_is_paid_for() {
        let now: DateTime<Utc> = "2026-12-01T12:00:00Z".parse().unwrap();
        let on = |days: i64| Some(now + chrono::Duration::days(days));
        let code = |provider: &str, expires, markets: Option<DateTime<Utc>>, plan| {
            let mut u = member("active", provider, expires);
            u.data["markets_until"] = json!(markets.map(|at| at.naive_utc()));
            crypto_payment_refusal(&u, plan, now).map(|(code, _)| code)
        };
        let epoch = DateTime::from_timestamp(0, 0);
        let early = Some("RENEWAL_TOO_EARLY");
        for (expires, markets, pro, with_markets) in [
            // Pro, with twenty days left: Markets can be had at once.
            (on(20), epoch, early, None),
            (on(2), epoch, None, None),
            // Markets for another ten days, then Pro for ten.
            (on(20), on(10), early, early),
            (on(20), on(2), early, None),
            (on(20), on(-2), early, None),
            // Markets throughout, as every membership from before.
            (on(20), None, early, early),
            (on(2), None, None, None),
            // Lapsed.
            (on(-1), None, None, None),
            (on(-1), epoch, None, None),
            // Pro without an end, with and without some Markets time.
            (None, epoch, Some("MEMBERSHIP_HAS_NO_END"), None),
            (None, on(10), Some("MEMBERSHIP_HAS_NO_END"), early),
        ] {
            assert_eq!(
                code("nowpayments", expires, markets, Plan::Pro),
                pro,
                "Pro {expires:?} {markets:?}"
            );
            assert_eq!(
                code("nowpayments", expires, markets, Plan::Markets),
                with_markets,
                "Markets {expires:?} {markets:?}"
            );
        }
        // A Pro membership paid by card or in the App Store is changed there.
        for (provider, code_there) in [
            ("stripe", "MEMBERSHIP_PAID_BY_CARD"),
            ("apple", "MEMBERSHIP_PAID_IN_APP_STORE"),
        ] {
            for plan in [Plan::Pro, Plan::Markets] {
                assert_eq!(
                    code(provider, on(20), epoch, plan),
                    Some(code_there),
                    "{plan}"
                );
            }
        }
    }
    #[test]
    fn a_checkout_is_for_markets_unless_it_says_pro() {
        let order = |body: Value| serde_json::from_value::<Order>(body);
        assert_eq!(order(json!({})).unwrap().plan(), Plan::Markets);
        assert_eq!(
            order(json!({"promoCode":"PARTNER"})).unwrap().plan(),
            Plan::Markets
        );
        assert_eq!(order(json!({"plan":"pro"})).unwrap().plan(), Plan::Pro);
        assert_eq!(
            order(json!({"plan":"markets"})).unwrap().plan(),
            Plan::Markets
        );
        for body in [
            json!({"plan":"free"}),
            json!({"plan":"Pro"}),
            json!({"plan":"pro","price":1}),
        ] {
            assert!(order(body.clone()).is_err(), "{body}");
        }
        assert_eq!((Plan::Pro.cents(), Plan::Markets.cents()), (1_199, 1_999));
        assert_eq!(
            (Plan::Pro.dollars(), Plan::Markets.dollars()),
            (11.99, 19.99)
        );
    }
    #[tokio::test]
    async fn stale_prices_are_refused_before_contacting_either_provider() {
        use crate::platform::tests::{call, platform};
        for path in [
            "/api/stripe/create-checkout",
            "/api/nowpayments/create-payment",
        ] {
            let s = platform();
            let bearer = format!(
                "Bearer {}",
                s.core
                    .auth
                    .issue_session("member", "m@example.test")
                    .unwrap()
            );
            let app = crate::platform::router(s);
            for body in [
                json!({"plan":"pro"}),
                json!({"plan":"pro", "expectedPriceCents":799, "promoCode":"EXAMPLE"}),
                json!({"plan":"markets", "expectedPriceCents":1199}),
            ] {
                let (status, error) =
                    call(&app, "POST", path, ("authorization", &bearer), body).await;
                assert_eq!(status, StatusCode::CONFLICT);
                assert_eq!(error["code"], "PRICE_CHANGED");
            }
            // Current prices pass this guard and reach the stubbed-out database.
            for body in [
                json!({"plan":"pro", "expectedPriceCents":1199, "promoCode":"EXAMPLE"}),
                json!({"plan":"markets", "expectedPriceCents":1999}),
            ] {
                assert_eq!(
                    call(&app, "POST", path, ("authorization", &bearer), body)
                        .await
                        .0,
                    StatusCode::SERVICE_UNAVAILABLE
                );
            }
        }
    }
    #[test]
    fn checkout_and_promo_validation_round_the_same_monthly_price() {
        assert_eq!(Plan::Pro.discounted_dollars(20.), 9.59);
        assert_eq!(Plan::Pro.discounted_dollars(50.), 6.);
        assert_eq!(Plan::Markets.discounted_dollars(20.), 15.99);
        assert_eq!(Plan::Markets.discounted_dollars(50.), 10.);
    }
    #[test]
    fn a_card_price_is_used_only_if_it_is_the_price_of_the_plan() {
        let price = json!({"id":"price_1","active":true,"currency":"usd","unit_amount":1199,
            "lookup_key":PRO_PRICE,"recurring":{"interval":"month","interval_count":1}});
        assert!(is_price_of(&price, Plan::Pro));
        assert!(!is_price_of(&price, Plan::Markets));
        for (field, value) in [
            ("active", json!(false)),
            ("currency", json!("eur")),
            ("unit_amount", json!(799)),
            ("unit_amount", json!(99)),
            ("unit_amount", json!(null)),
            ("recurring", json!({"interval":"year","interval_count":1})),
            ("recurring", json!({"interval":"month","interval_count":2})),
            ("recurring", json!(null)),
        ] {
            let mut other = price.clone();
            other[field] = value.clone();
            assert!(!is_price_of(&other, Plan::Pro), "{field} {value}");
        }
        assert!(!is_price_of(&Value::Null, Plan::Pro));
    }
    #[test]
    fn a_card_subscription_is_of_the_plan_whose_price_it_pays() {
        let paying = |keys: &[Option<&str>]| {
            let items: Vec<Value> = keys
                .iter()
                .map(|key| json!({"id":"si_1","price":{"id":"price_1","lookup_key":key}}))
                .collect();
            plan_at_stripe(&json!({"items":{"data":items}}))
        };
        assert_ne!(PRO_PRICE, "astradia_pro_monthly");
        assert_eq!(paying(&[Some("astradia_pro_monthly")]), Plan::Pro);
        assert_eq!(paying(&[Some(PRO_PRICE)]), Plan::Pro);
        // The price from before, whichever of its versions.
        assert_eq!(paying(&[None]), Plan::Markets);
        assert_eq!(paying(&[Some("another")]), Plan::Markets);
        assert_eq!(paying(&[Some(PRO_PRICE), None]), Plan::Markets);
        assert_eq!(paying(&[]), Plan::Markets);
        assert_eq!(plan_at_stripe(&json!({})), Plan::Markets);
    }
    /// The two checkout routes on a real database. An over-long promo code is
    /// refused with 400 after the membership check and before any provider is
    /// asked, so it shows which accounts got past the check.
    #[tokio::test]
    async fn crypto_checkout_opens_in_the_last_days_and_card_checkout_stays_closed() {
        use crate::platform::tests::{call, database, drop_database, platform_on};
        let Some(db) = database().await else {
            return;
        };
        for (id, status, provider, expires) in [
            ("early", "active", "nowpayments", "now()+interval '20 days'"),
            ("due", "active", "nowpayments", "now()+interval '2 days'"),
            ("card", "active", "stripe", "now()+interval '2 days'"),
            ("lifetime", "active", "nowpayments", "NULL"),
            (
                "lapsed",
                "expired",
                "nowpayments",
                "now()-interval '2 days'",
            ),
        ] {
            sqlx::query(&format!("INSERT INTO users(id,email,password_hash,subscription_status,subscription_provider,subscription_expires_at) VALUES($1,$1||'@example.test','x',$2,$3,{expires})"))
                .bind(id)
                .bind(status)
                .bind(provider)
                .execute(&db.pool)
                .await
                .unwrap();
        }
        let (s, _) = platform_on(db.clone());
        let auth = s.core.auth.clone();
        let app = crate::platform::router(s);
        let start = |path: &'static str, id: &'static str| {
            let bearer = format!(
                "Bearer {}",
                auth.issue_session(id, "m@example.test").unwrap()
            );
            let app = app.clone();
            async move {
                let promo = json!({"promoCode":"X".repeat(51)});
                let (status, body) =
                    call(&app, "POST", path, ("authorization", &bearer), promo).await;
                (status, body["code"].as_str().map(str::to_owned))
            }
        };
        let crypto = "/api/nowpayments/create-payment";
        for (id, status, code) in [
            ("due", StatusCode::BAD_REQUEST, None),
            ("early", StatusCode::CONFLICT, Some("RENEWAL_TOO_EARLY")),
            (
                "card",
                StatusCode::CONFLICT,
                Some("MEMBERSHIP_PAID_BY_CARD"),
            ),
            (
                "lifetime",
                StatusCode::CONFLICT,
                Some("MEMBERSHIP_HAS_NO_END"),
            ),
            ("lapsed", StatusCode::BAD_REQUEST, None),
        ] {
            assert_eq!(
                start(crypto, id).await,
                (status, code.map(str::to_owned)),
                "{id}"
            );
        }
        // A card subscription renews by itself: no second one while active.
        let card = "/api/stripe/create-checkout";
        for id in ["early", "due", "card", "lifetime"] {
            assert_eq!(start(card, id).await.0, StatusCode::CONFLICT, "{id}");
        }
        assert_eq!(start(card, "lapsed").await.0, StatusCode::BAD_REQUEST);
        drop_database(db).await;
    }
    #[test]
    fn stripe_status_maps_to_a_period_or_an_ending_without_a_date() {
        let end = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        assert_eq!(
            stripe_state(&json!({"status":"active","current_period_end":1_800_000_000})).unwrap(),
            StripeState::Active(end, Plan::Markets)
        );
        assert_eq!(
            stripe_state(
                &json!({"status":"active","items":{"data":[{"current_period_end":1_800_000_000}]}})
            )
            .unwrap(),
            StripeState::Active(end, Plan::Markets)
        );
        assert_eq!(
            stripe_state(
                &json!({"status":"active","current_period_end":1_800_000_000,
                "items":{"data":[{"price":{"lookup_key":PRO_PRICE}}]}})
            )
            .unwrap(),
            StripeState::Active(end, Plan::Pro)
        );
        assert!(stripe_state(&json!({"status":"active"})).is_err());
        // An ending never needs (or applies) a date.
        assert_eq!(
            stripe_state(&json!({"status":"canceled"})).unwrap(),
            StripeState::Ended("cancelled")
        );
        for status in ["past_due", "unpaid", "incomplete_expired", "paused"] {
            assert_eq!(
                stripe_state(&json!({"status":status})).unwrap(),
                StripeState::Ended("expired"),
                "{status}"
            );
        }
    }
    #[test]
    fn now_signature_is_order_independent_and_fails_closed() {
        let a = json!({"z":1,"a":{"d":2,"b":3}});
        let mut mac = Hmac::<Sha512>::new_from_slice(b"test-secret").unwrap();
        mac.update(br#"{"a":{"b":3,"d":2},"z":1}"#);
        let sig = hex::encode(mac.finalize().into_bytes());
        assert!(verify_now(&a, &sig, b"test-secret"));
        assert!(!verify_now(&json!({"z":2}), &sig, b"test-secret"));
        assert!(!verify_now(&a, &sig, b""));
    }
}
