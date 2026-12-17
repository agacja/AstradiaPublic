//! Native chart endpoints. Browser responses use explicit DTOs.
//!
//! The scoring endpoints that live beside them in the private source, and
//! the chart of a listed asset (which the engine holds), are WITHHELD FROM THE
//! PUBLIC SOURCE (see [`crate::withheld`]): the routes a page calls are still
//! routed, and answer that they are not part of it.
use super::{Error, Platform, Result};
use crate::{
    ephemeris::{self as eph, Chart},
    security::strict,
};
use axum::{
    Json, Router,
    extract::State,
    http::HeaderMap,
    routing::{get, post},
};
use chrono::{DateTime, Datelike, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::OnceLock;
pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/astrology/natal-chart", post(natal))
        .route("/api/astrology/assets/crypto", get(assets))
        .route(
            "/api/astrology/assets/{symbol}/wheel",
            get(crate::withheld::response),
        )
        .route("/api/astrology/transits", post(transits))
        .route("/api/astrology/transits-to-houses", post(transits))
        .route(
            "/api/analysis/natal-transit-score",
            post(crate::withheld::response),
        )
        .route(
            "/api/analysis/natal-transit-scores-batch",
            post(crate::withheld::response),
        )
        .route(
            "/api/analysis/kabbalah-scores",
            post(crate::withheld::response),
        )
}
#[expect(
    clippy::expect_used,
    reason = "the data is embedded at compile time and the parity tests parse it"
)]
pub fn assets_data() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/assets.json")).expect("compiled asset data")
    })
}
/// What a page may say about a listed asset beside its signal: its name, the
/// kind of market it is, one line on when and where it was born (the day and
/// the place, as any history of the market gives them) and the exchange's
/// market of it where that is not its own symbol. `None` for a member's own
/// coin.
pub fn about(symbol: &str) -> Option<Value> {
    let a = &assets_data()[symbol];
    let kind = a["kind"].as_str()?;
    // The day as the place of birth counted it, where that is not the day in UTC.
    let born = date(a["civilDate"].as_str().or(a["birthDate"].as_str())?)
        .ok()?
        .format("%-d %b %Y");
    let event = a["event"].as_str().unwrap_or(if kind == "crypto" {
        "Born"
    } else {
        "First traded"
    });
    // A company's chart is cast for its headquarters, though its shares first
    // traded at an exchange somewhere else.
    let line = match a["place"].as_str() {
        Some(seat) if a["locationConfidence"] == "headquarters" => {
            format!("{event} {born}, based in {seat}")
        }
        Some(place) => format!("{event} {born} in {place}"),
        None => format!("{event} {born}"),
    };
    let mut about = json!({"name":a["name"],"kind":kind,"born":line});
    // Where its price is read, for a page's price chart.
    if let Some(market) = a["market"].as_str() {
        about["market"] = market.into();
    }
    Some(about)
}
pub fn date(raw: &str) -> Result<DateTime<Utc>> {
    let raw = if raw.len() == 10 {
        format!("{raw}T00:00:00Z")
    } else {
        raw.to_owned()
    };
    let at = DateTime::parse_from_rfc3339(&raw)
        .map_err(|_| Error::Invalid)?
        .with_timezone(&Utc);
    if !(1800..=2100).contains(&at.year()) {
        return Err(Error::Invalid);
    }
    Ok(at)
}
pub(super) fn coordinates(lat: f64, lon: f64) -> Result<()> {
    if !(-90.0..=90.).contains(&lat) || !(-180.0..=180.).contains(&lon) {
        Err(Error::Invalid)
    } else {
        Ok(())
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Birth {
    birth_date: String,
    latitude: f64,
    longitude: f64,
}
async fn natal(
    State(s): State<Platform>,
    strict::Json(b): strict::Json<Birth>,
) -> Result<Json<Value>> {
    let at = date(&b.birth_date)?;
    coordinates(b.latitude, b.longitude)?;
    let period = super::totems::from_birth(&b.birth_date)?;
    let permit = s
        .core
        .cpu
        .clone()
        .try_acquire_owned()
        .map_err(|_| Error::Unavailable)?;
    let chart = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        eph::charting(|| eph::chart(at, b.latitude, b.longitude))
    })
    .await
    .map_err(|_| Error::Unavailable)?
    .map_err(|_| Error::Unavailable)?;
    let totem = period.map(super::totems::card);
    Ok(Json(
        json!({"success":true,"chart":chart,"birthTotem":totem}),
    ))
}
async fn assets() -> Json<Value> {
    Json(
        json!({"success":true,"assets":assets_data().as_object().into_iter().flatten().filter(|(_,a)|a["kind"]=="crypto").map(|(symbol,a)|json!({"symbol":symbol,"name":a["name"],"birthDate":a["birthDate"]})).collect::<Vec<_>>()}),
    )
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Transit {
    #[serde(deserialize_with = "crate::api::chart_input")]
    natal_chart: Chart,
    transit_date: Option<String>,
}
async fn transits(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Transit>,
) -> Result<Json<Value>> {
    s.user_id(&h)?;
    b.natal_chart.validate().map_err(|_| Error::Invalid)?;
    let at = b
        .transit_date
        .as_deref()
        .map(date)
        .transpose()?
        .unwrap_or_else(Utc::now);
    let permit = s.core.cpu_permit().await.ok_or(Error::Unavailable)?;
    let rows = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        passing(&b.natal_chart, at)
    })
    .await
    .map_err(|_| Error::Unavailable)?
    .map_err(|_| Error::Unavailable)?;
    Ok(Json(json!({"success":true,"transits":rows})))
}
/// One aspect from a planet in the sky to a planet of a birth chart.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ToNatal {
    pub natal_planet: &'static str,
    natal_symbol: String,
    pub aspect_type: &'static str,
    aspect_symbol: &'static str,
    /// Degrees from exact, to a hundredth.
    pub orb: f64,
    pub is_applying: bool,
}
/// A planet of the sky at one moment, with its aspects to a birth chart,
/// tightest first.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Passing {
    pub planet: &'static str,
    symbol: String,
    current_sign: String,
    sign_symbol: String,
    current_degree: f64,
    house_transit: usize,
    retrograde: bool,
    pub aspects_to_natal: Vec<ToNatal>,
}
impl Passing {
    /// Real longitude already calculated for the shared transit response.
    pub(super) fn longitude(&self) -> Option<f64> {
        let sign = eph::SIGNS
            .iter()
            .position(|name| *name == self.current_sign)?;
        self.current_degree
            .is_finite()
            .then_some(30. * sign as f64 + self.current_degree)
    }
}
/// The aspects this service counts from the sky to a chart, each with its
/// widest orb in degrees.
pub(super) const TRANSIT_ASPECTS: [(&str, &str, f64, f64); 5] = [
    ("Conjunction", "☌", 0., 8.),
    ("Sextile", "⚹", 60., 6.),
    ("Square", "□", 90., 8.),
    ("Trine", "△", 120., 8.),
    ("Opposition", "☍", 180., 8.),
];
/// The sky's transits to a birth chart at one moment: the one calculation
/// behind the transit routes and behind the sky of an Arcana Journey
/// adventure (`arcana.rs`), which must never count its own.
pub(super) fn passing(natal: &Chart, at: DateTime<Utc>) -> anyhow::Result<Vec<Passing>> {
    let sky = eph::chart(at, 0., 0.)?;
    let mut rows = Vec::with_capacity(eph::PLANETS.len());
    for (i, name) in eph::PLANETS.into_iter().enumerate() {
        let t = sky
            .planet(name)
            .ok_or_else(|| anyhow::anyhow!("sky chart without {name}"))?;
        let speed = eph::position(at, i)?.speed_longitude;
        let mut aspects = Vec::new();
        for n in eph::PLANETS {
            let born = natal
                .planet(n)
                .ok_or_else(|| anyhow::anyhow!("natal chart without {n}"))?;
            let d = eph::wrap(t.longitude - born.longitude).abs();
            for (kind, symbol, a, max) in TRANSIT_ASPECTS {
                let orb = (d - a).abs();
                if orb <= max {
                    aspects.push(ToNatal {
                        natal_planet: n,
                        natal_symbol: born.symbol.clone(),
                        aspect_type: kind,
                        aspect_symbol: symbol,
                        orb: eph::round(orb * 100.) / 100.,
                        is_applying: (eph::wrap(t.longitude + speed / 24. - born.longitude).abs()
                            - a)
                            .abs()
                            < orb,
                    });
                }
            }
        }
        aspects.sort_by(|a, b| a.orb.total_cmp(&b.orb));
        rows.push(Passing {
            planet: name,
            symbol: t.symbol.clone(),
            current_sign: t.sign.clone(),
            sign_symbol: t.sign_symbol.clone(),
            current_degree: t.degree,
            house_transit: natal.house(t.longitude),
            retrograde: t.retrograde,
            aspects_to_natal: aspects,
        });
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listed_asset_is_named_with_its_kind_and_its_birth() {
        let line = |symbol| about(symbol).map(|a| a["born"].as_str().unwrap_or("").to_owned());
        // A crypto asset is born; a market first traded or launched somewhere.
        assert_eq!(line("BTC").as_deref(), Some("Born 3 Jan 2009"));
        assert_eq!(
            line("GOLD").as_deref(),
            Some("First traded 31 Dec 1974 in New York")
        );
        assert_eq!(
            line("SP500").as_deref(),
            Some("Launched 4 Mar 1957 in New York")
        );
        assert_eq!(
            line("NASDAQ").as_deref(),
            Some("First traded 8 Feb 1971 in New York")
        );
        // The New York afternoon of Palantir's listing and the morning of
        // Anthropic's are the same calendar day in UTC.
        assert_eq!(
            line("PLTR").as_deref(),
            Some("First traded 30 Sep 2020, based in Denver")
        );
        assert_eq!(
            line("ANT").as_deref(),
            Some("First traded 19 Nov 2026, based in San Francisco")
        );
        // A company's chart is cast for its headquarters, wherever its shares
        // first traded. The Nikkei was first published on a summer-time day.
        assert_eq!(
            line("NVDA").as_deref(),
            Some("First traded 22 Jan 1999, based in Santa Clara")
        );
        assert_eq!(
            line("SPCX").as_deref(),
            Some("First traded 12 Jun 2026, based in Starbase, Texas")
        );
        assert_eq!(
            line("NIKKEI").as_deref(),
            Some("First published 7 Sep 1950 in Tokyo")
        );
        let anthropic = about("ANT").unwrap_or_default();
        assert_eq!(
            (anthropic["name"].as_str(), anthropic["kind"].as_str()),
            (Some("Anthropic"), Some("stock"))
        );
        // A member's own coin is not listed.
        assert_eq!(about("PEPE"), None);
    }
}
