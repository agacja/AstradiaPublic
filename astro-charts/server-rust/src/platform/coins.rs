//! Custom coins. A member keeps a private set of charts for coins the platform
//! does not list. Only that member's readings and that member's bot use them.
//!
//! The registry every member used to share is frozen: its entries keep working
//! for whoever relied on them, nothing is added to it, and a member's own
//! chart for a symbol always comes first.
use super::{Error, Platform, Result, refused, settings};
use crate::{ephemeris, security::strict, state};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Coins one member can keep at a time.
pub const MAX_COINS: usize = 20;
/// New or changed charts one member can save in a calendar month. Every saved
/// chart can be scored, so this bounds how many charts of a member's own
/// choosing the engine reads for them. Saving the same chart again, renaming a
/// coin and copying a chart the frozen registry already holds do not count.
pub const CHART_SAVES_PER_MONTH: u64 = 25;
const FROZEN: &str = "customassets";
const NAME_BYTES: usize = 120;

pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/bot-internal/custom-asset", post(save))
        .route("/api/bot-internal/custom-assets", get(list))
        .route("/api/bot-internal/custom-asset/{symbol}", delete(remove))
}
fn own_key(member: &str) -> String {
    format!("customcoins:{member}")
}

/// A chart as a member saved it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Saved {
    birth_date: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    name: Option<String>,
}

/// A custom coin's chart, ready to score.
#[derive(Clone, Debug, PartialEq)]
pub struct Custom {
    pub birth: DateTime<Utc>,
    pub latitude: f64,
    pub longitude: f64,
}
impl Custom {
    /// An entry that does not hold a usable chart is no chart at all, so one
    /// damaged entry never fails the other coins of an account.
    fn parse(entry: &Value) -> Option<Self> {
        let birth = super::charts::date(entry["birthDate"].as_str()?).ok()?;
        let latitude = entry["latitude"].as_f64().unwrap_or(0.);
        let longitude = entry["longitude"].as_f64().unwrap_or(0.);
        if !(-90.0..=90.).contains(&latitude) || !(-180.0..=180.).contains(&longitude) {
            return None;
        }
        Some(Self {
            birth,
            latitude,
            longitude,
        })
    }
    fn same_chart(&self, other: &Self) -> bool {
        self.birth == other.birth
            && self.latitude == other.latitude
            && self.longitude == other.longitude
    }
    pub fn chart(&self) -> anyhow::Result<ephemeris::Chart> {
        ephemeris::chart(self.birth, self.latitude, self.longitude)
    }
    /// Identifies everything about this chart that changes a score. Shared
    /// results for a custom coin are stored under it, so one member's chart
    /// never answers for another member's coin of the same name.
    pub fn fingerprint(&self) -> String {
        let digest = Sha256::digest(format!(
            "{}|{}|{}",
            self.birth.timestamp_millis(),
            self.latitude.to_bits(),
            self.longitude.to_bits(),
        ));
        hex::encode(&digest[..12])
    }
}

/// The custom charts one member's scores may use.
#[cfg_attr(test, derive(Deserialize))]
pub struct Registry {
    #[cfg_attr(test, serde(default))]
    own: Value,
    #[cfg_attr(test, serde(default))]
    frozen: Value,
}
impl Registry {
    pub async fn load(s: &Platform, member: &str) -> Result<Self> {
        Ok(Self {
            own: s
                .core
                .store
                .get(&own_key(member))
                .await?
                .unwrap_or(Value::Null),
            frozen: s.core.store.get(FROZEN).await?.unwrap_or(Value::Null),
        })
    }
    /// For work that only involves listed assets.
    pub fn empty() -> Self {
        Self {
            own: Value::Null,
            frozen: Value::Null,
        }
    }
    /// What the frozen registry holds for a symbol the platform lists. It is
    /// the same for every member, as a listed asset's result must be.
    pub fn listed(&self, coin: &str) -> Option<Custom> {
        Custom::parse(&self.frozen[coin])
    }
    /// The chart of a coin the platform does not list.
    pub fn chart(&self, coin: &str) -> Option<Custom> {
        let frozen = Custom::parse(&self.frozen[coin]);
        Custom::parse(&self.own[coin]).or(frozen)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    symbol: String,
    birth_date: String,
    latitude: Option<f64>,
    longitude: Option<f64>,
    name: Option<String>,
}
fn valid_symbol(symbol: &str) -> bool {
    (2..=12).contains(&symbol.len())
        && symbol.bytes().all(|c| c.is_ascii_alphanumeric())
        && symbol != "PERSONAL"
}
enum Outcome {
    Saved,
    Full,
    OutOfSaves,
    InUse,
}
async fn save(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Request>,
) -> Result<Response> {
    let id = s.user_id(&h)?;
    let symbol = b.symbol.to_uppercase();
    if !valid_symbol(&symbol) {
        return Err(Error::Invalid);
    }
    if s.core.scorers.revised.asset_symbols().contains(&symbol) {
        return Ok(Json(
            json!({"success":true,"note":"Canonical asset — already fully supported"}),
        )
        .into_response());
    }
    let birth = super::charts::date(&b.birth_date)?;
    let saved = Saved {
        birth_date: birth.to_rfc3339_opts(SecondsFormat::Millis, true),
        latitude: b.latitude.unwrap_or(0.),
        longitude: b.longitude.unwrap_or(0.),
        name: b.name,
    };
    if !(-90.0..=90.).contains(&saved.latitude)
        || !(-180.0..=180.).contains(&saved.longitude)
        || saved.name.as_ref().is_some_and(|n| n.len() > NAME_BYTES)
    {
        return Err(Error::Invalid);
    }
    let lease = state::Lease::acquire(
        s.core.store.clone(),
        format!("{}:lock", own_key(&id)),
        15000,
    )
    .await?
    .ok_or(Error::Unavailable)?;
    let outcome = store(&s, &id, &symbol, saved).await;
    lease.release().await?;
    Ok(match outcome? {
        Outcome::Saved => Json(json!({"success":true,"symbol":symbol})).into_response(),
        Outcome::Full => refused(
            StatusCode::CONFLICT,
            "COIN_LIMIT",
            &format!("You can keep up to {MAX_COINS} custom coins. Remove one to add another."),
        ),
        Outcome::InUse => refused(
            StatusCode::CONFLICT,
            "COIN_IN_USE",
            "Turn the bot off for this coin before changing its chart.",
        ),
        Outcome::OutOfSaves => refused(
            StatusCode::TOO_MANY_REQUESTS,
            "CHART_CHANGE_LIMIT",
            "You have changed custom coin charts too many times this month. Try again next month.",
        ),
    })
}
/// What a page may say about each of a member's own coins beside its signal,
/// by symbol: the name they gave it and the day its chart is cast for. Only
/// that member is ever told. An entry without a usable chart is left out.
pub async fn own_about(s: &Platform, id: &str) -> Result<BTreeMap<String, Value>> {
    Ok(named(own(s, id).await?))
}
fn named(coins: BTreeMap<String, Saved>) -> BTreeMap<String, Value> {
    coins
        .into_iter()
        .filter_map(|(symbol, saved)| {
            let born = super::charts::date(&saved.birth_date).ok()?;
            let name = saved
                .name
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or(&symbol)
                .to_owned();
            let about = json!({"name":name,"kind":"custom","born":format!("Your chart, {}", born.format("%-d %b %Y"))});
            Some((symbol, about))
        })
        .collect()
}
async fn own(s: &Platform, id: &str) -> Result<BTreeMap<String, Saved>> {
    Ok(state::read(s.core.store.as_ref(), &own_key(id))
        .await?
        .unwrap_or_default())
}
async fn store(s: &Platform, id: &str, symbol: &str, saved: Saved) -> Result<Outcome> {
    let mut coins = own(s, id).await?;
    let chart = |saved: &Saved| {
        serde_json::to_value(saved)
            .ok()
            .and_then(|v| Custom::parse(&v))
    };
    let new = chart(&saved).ok_or(Error::Invalid)?;
    let current = coins.get(symbol);
    if current.is_some_and(|c| *c == saved) {
        return Ok(Outcome::Saved);
    }
    let frozen = s.core.store.get(FROZEN).await?.unwrap_or(Value::Null);
    let frozen = Custom::parse(&frozen[symbol]);
    let own_chart = current.and_then(chart);
    // The chart this member's scores for the symbol come from today: their
    // own, or the frozen one while they have none.
    let in_use = own_chart.as_ref().or(frozen.as_ref());
    let rescored = in_use.is_some_and(|old| !old.same_chart(&new));
    if rescored {
        // A position the bot holds was opened on the chart in use. Putting
        // another chart under it would close or reverse it on signals the
        // member never saw, so the coin is switched off first.
        let account = s.db.user(id).await?.ok_or(Error::Unauthorized)?;
        let flags = settings::flags(s, id).await?;
        if settings::effective(&account, &flags)
            .iter()
            .any(|coin| coin == symbol)
        {
            return Ok(Outcome::InUse);
        }
    }
    if current.is_none() && coins.len() >= MAX_COINS {
        return Ok(Outcome::Full);
    }
    let changed = own_chart.is_none_or(|old| !old.same_chart(&new));
    if changed && !frozen.is_some_and(|f| f.same_chart(&new)) {
        let key = format!("customcoinsaves:{id}:{}", Utc::now().format("%Y-%m"));
        let used = s
            .core
            .store
            .get(&key)
            .await?
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        if used >= CHART_SAVES_PER_MONTH {
            return Ok(Outcome::OutOfSaves);
        }
        s.core.store.put(&key, json!(used + 1), 32 * 86_400).await?;
    }
    coins.insert(symbol.to_owned(), saved);
    state::write(s.core.store.as_ref(), &own_key(id), &coins, 0).await?;
    Ok(Outcome::Saved)
}
/// A member's own coins, exactly as they saved them.
async fn list(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    let coins: Vec<_> = own(&s, &id)
        .await?
        .into_iter()
        .map(|(symbol, c)| json!({"symbol":symbol,"name":c.name,"birthDate":c.birth_date,"latitude":c.latitude,"longitude":c.longitude}))
        .collect();
    Ok(Json(
        json!({"success":true,"coins":coins,"limit":MAX_COINS}),
    ))
}
async fn remove(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(symbol): Path<String>,
) -> Result<Response> {
    let id = s.user_id(&h)?;
    let symbol = symbol.to_uppercase();
    if !valid_symbol(&symbol) {
        return Err(Error::Invalid);
    }
    let lease = state::Lease::acquire(
        s.core.store.clone(),
        format!("{}:lock", own_key(&id)),
        15000,
    )
    .await?
    .ok_or(Error::Unavailable)?;
    let result = async {
        let mut coins = own(&s, &id).await?;
        if !coins.contains_key(&symbol) {
            return Ok(Json(json!({"success":true,"symbol":symbol})).into_response());
        }
        // Removing the chart of a coin the bot is trading would leave its
        // position without signals. The member switches the coin off first.
        let account = s.db.user(&id).await?.ok_or(Error::Unauthorized)?;
        let flags = settings::flags(&s, &id).await?;
        if settings::effective(&account, &flags).contains(&symbol) {
            return Ok(refused(
                StatusCode::CONFLICT,
                "COIN_IN_USE",
                "Turn the bot off for this coin before removing it.",
            ));
        }
        coins.remove(&symbol);
        state::write(s.core.store.as_ref(), &own_key(&id), &coins, 0).await?;
        Ok(Json(json!({"success":true,"symbol":symbol})).into_response())
    }
    .await;
    lease.release().await?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(date: &str, latitude: f64) -> Value {
        json!({"birthDate":date,"latitude":latitude,"longitude":-74.0})
    }

    #[test]
    fn a_members_own_chart_comes_before_the_frozen_one() {
        let registry = Registry {
            own: json!({"AAA":entry("2021-01-01T00:00:00.000Z",10.)}),
            frozen: json!({"AAA":entry("2019-05-05T00:00:00.000Z",20.),"BBB":entry("2018-02-02T00:00:00.000Z",30.)}),
        };
        assert_eq!(registry.chart("AAA").unwrap().latitude, 10.);
        assert_eq!(registry.chart("BBB").unwrap().latitude, 30.);
        assert!(registry.chart("CCC").is_none());
        assert!(Registry::empty().chart("AAA").is_none());
        // A listed asset never reads a member's own entry.
        assert_eq!(registry.listed("AAA").unwrap().latitude, 20.);
        let own_only = Registry {
            own: json!({"AAA":entry("2021-01-01T00:00:00.000Z",10.)}),
            frozen: Value::Null,
        };
        assert!(own_only.listed("AAA").is_none());
    }

    #[test]
    fn charts_that_score_differently_never_share_a_fingerprint() {
        let base = Custom::parse(&entry("2021-01-01T00:00:00.000Z", 10.)).unwrap();
        let mut prints = vec![base.fingerprint()];
        for other in [
            entry("2021-01-01T00:00:01.000Z", 10.),
            entry("2021-01-01T00:00:00.000Z", 10.000001),
            json!({"birthDate":"2021-01-01T00:00:00.000Z","latitude":10.,"longitude":-74.000001}),
        ] {
            prints.push(Custom::parse(&other).unwrap().fingerprint());
        }
        let unique: std::collections::BTreeSet<_> = prints.iter().collect();
        assert_eq!(unique.len(), prints.len());
        assert_eq!(
            base.fingerprint(),
            Custom::parse(&entry("2021-01-01", 10.))
                .unwrap()
                .fingerprint()
        );
    }

    #[test]
    fn a_members_own_coins_are_named_as_they_saved_them() {
        let saved = |date: &str, name: Option<&str>| Saved {
            birth_date: date.into(),
            latitude: 0.,
            longitude: 0.,
            name: name.map(str::to_owned),
        };
        let about = named(BTreeMap::from([
            (
                "PEPE".to_owned(),
                saved("2023-04-14T12:00:00.000Z", Some(" Pepe ")),
            ),
            ("WIF".to_owned(), saved("2023-11-20", None)),
            ("AAA".to_owned(), saved("2021-01-01T00:00:00Z", Some("  "))),
            ("BAD".to_owned(), saved("not a date", Some("Broken"))),
        ]));
        assert_eq!(
            about["PEPE"],
            json!({"name":"Pepe","kind":"custom","born":"Your chart, 14 Apr 2023"})
        );
        // A coin saved without a name goes by its symbol.
        assert_eq!(about["WIF"]["name"], "WIF");
        assert_eq!(about["WIF"]["born"], "Your chart, 20 Nov 2023");
        assert_eq!(about["AAA"]["name"], "AAA");
        // A coin whose chart cannot be read is not listed.
        assert!(!about.contains_key("BAD"));
    }

    #[test]
    fn a_damaged_entry_is_no_chart() {
        for bad in [
            json!(null),
            json!({}),
            json!({"birthDate":"not a date"}),
            json!({"birthDate":"2021-01-01T00:00:00Z","latitude":91.}),
            json!({"birthDate":"2021-01-01T00:00:00Z","longitude":181.}),
            json!({"birthDate":"1500-01-01T00:00:00Z"}),
        ] {
            assert!(Custom::parse(&bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn symbols_are_short_plain_and_never_the_personal_reading() {
        for good in ["AB", "AVAX", "PEPE2", "ABCDEFGHIJKL"] {
            assert!(valid_symbol(good), "{good}");
        }
        for bad in ["A", "ABCDEFGHIJKLM", "AB-C", "xyz:GOLD", "PERSONAL", ""] {
            assert!(!valid_symbol(bad), "{bad}");
        }
    }
}
