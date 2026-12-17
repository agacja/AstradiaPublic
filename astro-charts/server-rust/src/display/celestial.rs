//! Astronomical facts shared by the native calendar and public sky endpoints.
use crate::ephemeris::{self as eph, Chart};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock};
pub const SYMBOLS: [&str; 10] = ["☉", "☽", "☿", "♀", "♂", "♃", "♄", "♅", "♆", "♇"];
pub const ASPECTS: [(&str, &str, f64, f64); 5] = [
    ("Conjunction", "☌", 0., 8.),
    ("Sextile", "⚹", 60., 6.),
    ("Square", "□", 90., 8.),
    ("Trine", "△", 120., 8.),
    ("Opposition", "☍", 180., 8.),
];
pub fn eclipse(at: DateTime<Utc>) -> anyhow::Result<Value> {
    let eclipses = eph::eclipses(at, 400.)?;
    let e = eclipses
        .iter()
        .min_by_key(|e| (e.date - at).num_milliseconds().abs())
        .ok_or_else(|| anyhow::anyhow!("no eclipse"))?;
    let proximity = (e.date - at).num_milliseconds() as f64 / 86400000.;
    let d = proximity.abs();
    let (impact, advice) = if d <= 3. {
        (
            "Eclipse within three days: an elevated turning-point window in the astrology model.",
            "Review exposure and reversal risk.",
        )
    } else if d <= 7. {
        (
            "Eclipse within seven days: the astrology model flags a volatility window.",
            "Review risk limits and open orders.",
        )
    } else if d <= 14. {
        (
            "Within the model's eclipse season.",
            "Review leverage and position risk.",
        )
    } else {
        (
            "Outside the model's eclipse season.",
            "No eclipse-season adjustment.",
        )
    };
    Ok(
        json!({"type":if d<=3.{e.kind.as_str()}else{"NONE"},"proximity":proximity,"nearestEclipse":e,"financialImpact":impact,"tradingAdvice":advice,"isEclipseSeason":d<=14.,"isBloodMoon":e.kind=="LUNAR"&&e.is_total&&d<=7.}),
    )
}
pub fn retrogrades(at: DateTime<Utc>) -> anyhow::Result<Vec<Value>> {
    let themes = [
        ("contracts, communication and orders", "clear communication"),
        ("value and relationships", "value flow"),
        ("action and momentum", "forward momentum"),
        ("growth and expansion", "expansion"),
        ("obligations and structure", "discipline"),
        ("innovation and disruption", "innovation"),
        ("narratives and idealism", "sentiment"),
        ("power and transformation", "structural change"),
    ];
    (2..10).map(|i|{let retro=eph::position(at,i)?.speed_longitude<0.;let p=eph::PLANETS[i];Ok(json!({"planet":p,"isRetrograde":retro,"financialImpact":format!("{p} {}: {}",if retro{"retrograde"}else{"direct"},if retro{themes[i-2].0}else{themes[i-2].1}),"tradingAdvice":if retro{"Review the related assumptions and risk limits."}else{"No retrograde adjustment."}}))}).collect()
}
pub fn nodes(at: DateTime<Utc>) -> anyhow::Result<Value> {
    const SYMBOLS: [&str; 12] = [
        "♈", "♉", "♊", "♋", "♌", "♍", "♎", "♏", "♐", "♑", "♒", "♓",
    ];
    let n = eph::true_node(at)?;
    let s = eph::norm(n + 180.);
    let pos = |lon: f64| json!({"longitude":lon,"sign":eph::sign(lon),"signSymbol":SYMBOLS[(lon/30.) as usize],"degree":(lon%30.).floor()});
    static TEXT: OnceLock<Value> = OnceLock::new();
    #[expect(
        clippy::expect_used,
        reason = "the text is embedded at compile time and the display parity tests parse it"
    )]
    let text = TEXT.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/global-text.json")).expect("node text")
    });
    Ok(
        json!({"northNode":pos(n),"southNode":pos(s),"financialMeaning":text["nodeMeanings"][eph::sign(n)]}),
    )
}
pub fn moon(sky: &BTreeMap<String, f64>) -> Value {
    let angle = eph::norm(sky["Moon"] - sky["Sun"]);
    let phase = if !(11.25..348.75).contains(&angle) {
        "NEW_MOON"
    } else if angle < 78.75 {
        "WAXING_CRESCENT"
    } else if angle < 101.25 {
        "FIRST_QUARTER"
    } else if angle < 168.75 {
        "WAXING_GIBBOUS"
    } else if angle < 191.25 {
        "FULL_MOON"
    } else if angle < 258.75 {
        "WANING_GIBBOUS"
    } else if angle < 281.25 {
        "LAST_QUARTER"
    } else {
        "WANING_CRESCENT"
    };
    // WITHHELD FROM THE PUBLIC SOURCE: the factor a phase carries in the model.
    json!({"phase":phase,"angle":angle,"illumination":eph::round((1.-angle.to_radians().cos())*50.),"moonSign":eph::sign(sky["Moon"])})
}
/// Callers pass charts from `eph::chart` or `Chart::validate`, which have all
/// ten planets; a planet a chart does not have makes no aspect.
pub fn synastry(a: &Chart, b: &Chart, label: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for p in eph::PLANETS {
        let Some(mine) = a.planet(p) else { continue };
        for n in eph::PLANETS {
            let Some(theirs) = b.planet(n) else { continue };
            let d = eph::wrap(a.longitude(p) - b.longitude(n)).abs();
            for (kind, symbol, angle, max) in ASPECTS {
                let orb = (d - angle).abs();
                if orb <= max {
                    let financial = ["Venus", "Jupiter", "Saturn", "Pluto", "Sun", "Moon"]
                        .contains(&p)
                        || ["Venus", "Jupiter", "Saturn", "Pluto", "Sun", "Moon"].contains(&n);
                    out.push((orb, json!({"yourPlanet":p,"yourPlanetSymbol":mine.symbol,"cryptoPlanet":n,"cryptoPlanetSymbol":theirs.symbol,"aspectType":kind,"aspectSymbol":symbol,"orb":orb,"isFinancial":financial,"interpretation":format!("Your {p} {} {label}'s {n} ({orb:.1}° orb).",kind.to_lowercase())})));
                    break;
                }
            }
        }
    }
    // Sorted by the orb each row shows; the sort is stable, as before.
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, row)| row).collect()
}
