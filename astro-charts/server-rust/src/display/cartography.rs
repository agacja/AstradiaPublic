//! Natal-chart-specific line readings. These are symbolic model outputs.
use crate::{
    display::{calendar::ordinal, life_themes},
    ephemeris::{self as eph, Chart},
};
use serde_json::{Value, json};
use std::sync::OnceLock;
#[expect(
    clippy::expect_used,
    reason = "the text is embedded at compile time and the display parity tests parse it"
)]
fn data() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/cartography-text.json"))
            .expect("cartography text")
    })
}
fn string(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn has(v: &Value, s: &str) -> bool {
    v.as_array().is_some_and(|a| a.iter().any(|v| v == s))
}
fn level(s: f64) -> &'static str {
    if s >= 50. {
        "high"
    } else if s >= 30. {
        "moderate"
    } else if s >= 15. {
        "low"
    } else {
        "none"
    }
}
/// The sign dignity of planet `p` in `sign`: domicile, exalted, detriment,
/// fall or neutral.
pub(super) fn dignity(p: &str, sign: &str) -> &'static str {
    let d = data();
    if has(&d["PLANET_RULERS"][p], sign) {
        "domicile"
    } else if d["DIGNITIES"][p]["exaltation"] == sign {
        "exalted"
    } else if has(&d["DIGNITIES"][p]["detriment"], sign) {
        "detriment"
    } else if d["DIGNITIES"][p]["fall"] == sign {
        "fall"
    } else {
        "neutral"
    }
}
/// The houses whose cusp is in a sign planet `p` rules.
pub(super) fn ruled_houses(chart: &Chart, p: &str) -> Vec<usize> {
    let d = data();
    chart
        .houses
        .iter()
        .filter(|v| has(&d["PLANET_RULERS"][p], string(&v["sign"])))
        .filter_map(|v| v["number"].as_u64())
        .map(|v| v as usize)
        .collect()
}
/// The reading of planet `p` on one angle line. Every chart from
/// `eph::chart` or `Chart::validate` has all ten planets; for a name it does
/// not have, the reading is null.
pub fn interpretation(chart: &Chart, p: &str, line: &str) -> Value {
    let d = data();
    let Some(n) = chart.planet(p) else {
        return Value::Null;
    };
    let sign = n.sign.as_str();
    let h = n.house;
    let retro = n.retrograde;
    let dignity = dignity(p, sign);
    let element = string(&d["elements"][sign]);
    let traits = string(&d["ELEMENT_TRAITS"][element]);
    let theme = &d["HOUSE_THEMES"][h.to_string()];
    let ctx = &d["lineContexts"][line];
    let aspects = chart
        .aspects
        .iter()
        .filter(|a| a.planet1 == p || a.planet2 == p)
        .collect::<Vec<_>>();
    let hard = aspects
        .iter()
        .copied()
        .filter(|a| ["Square", "Opposition"].contains(&a.kind.as_str()))
        .collect::<Vec<_>>();
    let soft = aspects
        .iter()
        .copied()
        .filter(|a| ["Trine", "Sextile", "Conjunction"].contains(&a.kind.as_str()))
        .collect::<Vec<_>>();
    let partner = |a: &eph::Aspect| {
        if a.planet1 == p {
            a.planet2.clone()
        } else {
            a.planet1.clone()
        }
    };
    let hp = hard
        .iter()
        .take(2)
        .map(|a| partner(a))
        .collect::<Vec<_>>()
        .join(" and ");
    let sp = soft
        .iter()
        .take(2)
        .map(|a| partner(a))
        .collect::<Vec<_>>()
        .join(" and ");
    let strength = if ["domicile", "exalted"].contains(&dignity) {
        "very strong"
    } else if ["detriment", "fall"].contains(&dignity) {
        "weak"
    } else if aspects
        .iter()
        .any(|a| ["Conjunction", "Trine"].contains(&a.kind.as_str()))
    {
        "strong"
    } else {
        "moderate"
    };
    let ruled = ruled_houses(chart, p);
    let mut reading = match dignity {
        "domicile" => format!(
            "Your {p} is in its home sign of {sign}, making this line exceptionally powerful for you. The energy flows naturally and effortlessly."
        ),
        "exalted" => format!(
            "Your {p} is exalted in {sign}, giving this line extraordinary strength. You operate at peak potential in locations along this line."
        ),
        "detriment" => format!(
            "Your {p} is in detriment in {sign}, meaning this line's energy requires more conscious effort to harness. The challenges are real but contain hidden gifts if you work with them."
        ),
        "fall" => format!(
            "Your {p} is in its fall in {sign}, so this line carries extra challenges. The energy here doesn't come naturally — expect to earn every benefit through deliberate effort."
        ),
        _ => format!("Your {p} in {sign} brings a {traits} quality to this line."),
    };
    if retro {
        reading += &format!(
            " Since your natal {p} is retrograde, the energy of this line is internalized — you experience it more in your inner world than in external circumstances. Others may not see this influence as clearly as you feel it."
        );
    }
    reading += &format!(
        " In your natal chart, {p} sits in the {} house of {}, which colors this line with themes of {}.",
        ordinal(h),
        string(&theme["area"]),
        string(&theme["cartography"])
    );
    if !ruled.is_empty() {
        let desc = ruled
            .iter()
            .map(|h| {
                format!(
                    "{} ({})",
                    ordinal(*h),
                    string(&d["HOUSE_THEMES"][h.to_string()]["area"])
                )
            })
            .collect::<Vec<_>>()
            .join(" and ");
        reading += &format!(
            " As ruler of your {desc} house{}, this {p} {line} line also activates those life areas wherever it crosses.",
            if ruled.len() > 1 { "s" } else { "" }
        );
    }
    if !hard.is_empty() && !soft.is_empty() {
        reading += &format!(
            " Your natal {p} has both supportive aspects ({sp}) and challenging ones ({hp}), creating both opportunity and tension."
        );
    } else if !soft.is_empty() {
        reading += &format!(" Your natal {p} is supported by {sp}.");
    } else if !hard.is_empty() {
        reading += &format!(" Your natal {p} carries tension from {hp}.");
    }
    reading += &format!(
        "\n\nAlong your {p} {line} line, this energy {}. Because your {p} is {traits} in {sign}, you bring a distinctly {}-element approach to {} in these locations.",
        string(&ctx["verb"]),
        element.to_lowercase(),
        string(&ctx["area"])
    );
    let mut keywords = vec![format!("{p} in {sign}"), format!("{} house", ordinal(h))];
    if dignity != "neutral" {
        keywords.push(dignity.into())
    }
    if retro {
        keywords.push("retrograde".into())
    }
    if let Some(a) = aspects.first() {
        keywords.push(format!("{} {}", a.kind.to_lowercase(), partner(a)))
    }
    let mut caution = String::new();
    if ["detriment", "fall"].contains(&dignity) {
        caution += &format!(
            "{p} in {sign} doesn't operate at full strength, so expect extra effort needed. "
        );
    }
    if retro {
        caution += &format!(
            "Retrograde {p} means delays and internal processing before external results manifest. "
        );
    }
    if !hard.is_empty() {
        caution += &format!(
            "Tension from {hp} creates friction — watch for conflicts related to those planetary themes."
        );
    }
    if caution.is_empty() {
        caution =
            "Overall favorable, but don't overextend. Even positive energy needs balance.".into();
    }
    let personal = format!(
        "{}. With your natal {p} at {}° {sign}{} in the {} house, this line activates themes of {}.{}{}",
        string(&d["strengthDescriptions"][strength]),
        n.degree,
        if retro { " retrograde" } else { "" },
        ordinal(h),
        string(&d["lineAreaDescriptions"][line]),
        if !soft.is_empty() {
            format!(" Supporting contacts: {sp}.")
        } else {
            String::new()
        },
        if !hard.is_empty() {
            format!(" Challenging contacts: {hp}.")
        } else {
            String::new()
        }
    );
    let risk = &d["BASE_RISKS"][line][p];
    let (mut health, mut finance) = (
        risk["health"].as_f64().unwrap_or(10.),
        risk["finance"].as_f64().unwrap_or(10.),
    );
    let mult = match dignity {
        "domicile" => 0.5,
        "exalted" => 0.55,
        "detriment" => 1.4,
        "fall" => 1.5,
        _ => 1.,
    };
    health = eph::round(health * mult);
    finance = eph::round(finance * mult);
    let malefic = ["Saturn", "Mars", "Pluto", "Neptune", "Uranus"].contains(&p);
    if retro && malefic {
        health = eph::round(health * 1.2);
        finance = eph::round(finance * 1.1);
    }
    if !hard.is_empty() {
        let m = 1. + hard.len() as f64 * 0.15;
        health = eph::round(health * m);
        finance = eph::round(finance * m);
    }
    if !soft.is_empty() && hard.is_empty() {
        let m = (1. - soft.len() as f64 * 0.12).max(0.5);
        health = eph::round(health * m);
        finance = eph::round(finance * m);
    }
    if [6, 8, 12].contains(&h) {
        health = eph::round(health * 1.2)
    }
    if [2, 8].contains(&h) {
        finance = eph::round(finance * 1.2)
    }
    json!({"title":format!("{p} {}",match line{"MC"=>"Midheaven","IC"=>"Imum Coeli","ASC"=>"Ascendant",_=>"Descendant"}),"keywords":keywords.join(", "),"interpretation":reading,"bestFor":d["bestForMap"][line][h.to_string()],"caution":caution.trim(),"personalNote":personal,"strength":strength,"healthRisk":{"level":level(health),"warning":if health>=15.{format!("Symbolic astrology theme: {}. This score is not a medical risk assessment.",string(&risk["healthBase"]))}else{String::new()}},"financeRisk":{"level":level(finance),"warning":if finance>=15.{format!("Symbolic astrology theme: {}.",string(&risk["financeBase"]))}else{String::new()}},"themes":life_themes::line_themes(chart,p,line)})
}
pub fn all(chart: &Chart) -> Value {
    let mut readings = json!({});
    for line in ["MC", "IC", "ASC", "DSC"] {
        readings[line] = json!({});
        for p in eph::PLANETS {
            readings[line][p] = interpretation(chart, p, line);
        }
    }
    let (sun, moon) = (chart.planet("Sun"), chart.planet("Moon"));
    json!({"success":true,"interpretations":readings,"crossings":life_themes::crossings(chart),"chartSummary":{"sun":{"sign":sun.map(|n|&n.sign),"house":sun.map(|n|n.house)},"moon":{"sign":moon.map(|n|&n.sign),"house":moon.map(|n|n.house)},"ascendantSign":eph::sign(chart.ascendant),"midheavenSign":eph::sign(chart.midheaven)}})
}
