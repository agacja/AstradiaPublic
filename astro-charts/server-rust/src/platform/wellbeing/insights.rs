//! Private interpretation rules. Only the rendered reading is serialized.
//! These are reflective heuristics, not a clinical instrument or NHLBI algorithm.
use super::Entry;
use crate::ephemeris as eph;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::Serialize;
use std::collections::BTreeMap;

const SLEEP_HABITS: &str =
    "https://www.nhlbi.nih.gov/health/sleep-deprivation/healthy-sleep-habits";
const SLEEP_AMOUNT: &str = "https://www.nhlbi.nih.gov/health/sleep/how-much-sleep";
const SLEEP_DIARY: &str = "https://www.nhlbi.nih.gov/resources/sleep-diary";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Reading {
    date: String,
    revision: String,
    generated_at: DateTime<Utc>,
    period_start: NaiveDate,
    period_end: NaiveDate,
    entry_count: usize,
    title: &'static str,
    summary: String,
    observations: Vec<Card>,
    sleep_observations: Vec<Card>,
    suggestions: Vec<Card>,
    prompt: &'static str,
    method: &'static str,
    pub astrology: Astrology,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Card {
    title: String,
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<&'static str>,
}
pub(super) fn card(
    title: impl Into<String>,
    text: impl Into<String>,
    source: Option<&'static str>,
) -> Card {
    Card {
        title: title.into(),
        text: text.into(),
        source,
    }
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Focus {
    Rest,
    Space,
    Support,
    Pace,
    Maintain,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Astrology {
    status: &'static str,
    explanation: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    zodiac: Option<String>,
    reflections: Vec<Card>,
}
impl Astrology {
    fn missing() -> Self {
        Self {
            status: "missing",
            explanation: "Save your birth details to add natal and current-transit reflections. Your journal reading is ready below.",
            at: None,
            zodiac: None,
            reflections: vec![],
        }
    }
    pub(super) fn unavailable() -> Self {
        Self {
            status: "unavailable",
            explanation: "Your chart context is temporarily unavailable. Your journal observations are still available; retry to add the astrology reflection.",
            ..Self::missing()
        }
    }
}

fn mean(entries: &[&Entry], metric: fn(&Entry) -> Option<f64>) -> Option<(f64, usize)> {
    let values: Vec<_> = entries.iter().filter_map(|e| metric(e)).collect();
    (!values.is_empty()).then(|| {
        (
            values.iter().sum::<f64>() / values.len() as f64,
            values.len(),
        )
    })
}

pub(super) fn interpret(
    entry: &Entry,
    history_records: &[Entry],
    end: NaiveDate,
    revision: String,
    now: DateTime<Utc>,
    birth: Option<DateTime<Utc>>,
) -> (Reading, Focus) {
    let start = end - Duration::days(13);
    // Filter again here so future entries and dates outside the window cannot
    // influence the pure engine, even when called outside the HTTP handler.
    let history: Vec<_> = history_records
        .iter()
        .filter_map(|e| {
            NaiveDate::parse_from_str(&e.date, "%Y-%m-%d")
                .ok()
                .filter(|d| *d >= start && *d <= end)
                .map(|d| (d, e))
        })
        .collect();
    let split = end - Duration::days(6);
    let recent: Vec<_> = history
        .iter()
        .filter(|(d, _)| *d >= split)
        .map(|(_, e)| *e)
        .collect();
    let previous: Vec<_> = history
        .iter()
        .filter(|(d, _)| *d < split)
        .map(|(_, e)| *e)
        .collect();
    let adult = birth.is_some_and(|b| end.years_since(b.date_naive()).is_some_and(|n| n >= 18));
    let short_sleep = adult && entry.sleep_hours.is_some_and(|h| h < 7.);
    let poor_sleep = entry.sleep_quality.is_some_and(|v| v <= 2);
    let stress = entry.stress.is_some_and(|v| v >= 4);
    let low_mood = entry.mood.is_some_and(|v| v <= 2);
    let low_energy = entry.energy.is_some_and(|v| v <= 2);
    let diary_needs_rest = entry.sleep_diary.as_ref().is_some_and(|d| {
        d.morning_alertness == Some(3)
            || d.daytime_alertness == Some(1)
            || d.fall_asleep_minutes.is_some_and(|v| v >= 30)
            || d.awake_minutes.is_some_and(|v| v >= 30)
    });
    let focus = if stress {
        Focus::Space
    } else if low_mood {
        Focus::Support
    } else if short_sleep || poor_sleep || diary_needs_rest {
        Focus::Rest
    } else if low_energy {
        Focus::Pace
    } else {
        Focus::Maintain
    };
    let (title, prompt) = match focus {
        Focus::Space => (
            "Make a little room for yourself",
            "Which demand could I make smaller, share, or postpone?",
        ),
        Focus::Support => (
            "Let support be part of the day",
            "What would feeling supported look like for me right now?",
        ),
        Focus::Rest => (
            "Give rest some space",
            "What could make winding down a little easier?",
        ),
        Focus::Pace => (
            "Choose a manageable pace",
            "What is one thing I can do within the energy I actually have?",
        ),
        Focus::Maintain => (
            "Notice what supports you",
            "What from this day would I like to repeat, and what would I change?",
        ),
    };
    let mut facts = Vec::new();
    if let Some(h) = entry.sleep_hours {
        facts.push(format!("{h} hours of sleep"));
    }
    for (label, value) in [
        ("sleep quality", entry.sleep_quality),
        ("mood", entry.mood),
        ("energy", entry.energy),
        ("stress", entry.stress),
    ] {
        if let Some(v) = value {
            facts.push(format!("{label} {v}/5"));
        }
    }
    let mut summary = if facts.is_empty()
        && entry
            .sleep_diary
            .as_ref()
            .is_some_and(super::sleep::SleepDiary::has_content)
    {
        format!(
            "You saved a sleep diary for {}. The observations below use the fields you recorded; missing details are left unknown.",
            entry.date
        )
    } else if facts.is_empty() {
        "You saved a check-in without ratings. Add any rating when you want observations about sleep or how you felt; your written notes remain valuable on their own.".into()
    } else {
        format!(
            "You recorded {}. These are your observations for {}, not a health score.",
            facts.join(", "),
            entry.date
        )
    };
    if (short_sleep || poor_sleep) && (stress || low_energy || low_mood) {
        summary.push_str(" Less restful sleep and a harder check-in appear together in this entry. One entry cannot tell us whether either caused the other.");
    }
    let mut observations = Vec::new();
    if short_sleep {
        observations.push(card("Sleep in context", "This entry is below the general 7–9 hour sleep range for adults. Individual needs and circumstances vary; one night does not establish a sleep problem.", Some(SLEEP_AMOUNT)));
    } else if entry.sleep_hours.is_some() && birth.is_none() {
        observations.push(card("Your own sleep needs", "Your age is not available, so this reading does not compare your sleep with an age-specific target. Sleep needs vary with age and circumstances.", Some(SLEEP_AMOUNT)));
    }
    if poor_sleep {
        observations.push(card("How sleep felt", "You rated sleep quality toward the less restful end of your scale. Hours slept and feeling rested can tell different parts of the story.", Some(SLEEP_DIARY)));
    }
    type Metric = (&'static str, &'static str, fn(&Entry) -> Option<f64>);
    let metrics: [Metric; 5] = [
        ("Sleep", "hours", |e| e.sleep_hours),
        ("Mood", "/5", |e| e.mood.map(f64::from)),
        ("Energy", "/5", |e| e.energy.map(f64::from)),
        ("Stress", "/5", |e| e.stress.map(f64::from)),
        ("Sleep quality", "/5", |e| e.sleep_quality.map(f64::from)),
    ];
    for (label, unit, metric) in metrics {
        if let Some((avg, count)) = mean(&recent, metric).filter(|(_, n)| *n >= 3) {
            let mut text = format!(
                "Your {label} average was {avg:.1} {unit} across {count} logged days from {split} to {end}."
            );
            if let Some((before, n)) = mean(&previous, metric).filter(|(_, n)| *n >= 3) {
                let change = avg - before;
                if change.abs() >= 0.5 {
                    text.push_str(&format!(" That is {:.1} {} {} than the previous seven-day window ({before:.1} across {n} logged days).", change.abs(), unit, if change > 0. { "higher" } else { "lower" }));
                } else {
                    text.push_str(&format!(" The previous seven-day average was similar ({before:.1} across {n} logged days)."));
                }
            }
            text.push_str(" Unlogged days are left out; these are descriptive averages, not a clinical trend.");
            observations.push(card(format!("{label} across your entries"), text, None));
        }
    }
    if observations.is_empty() {
        observations.push(card("A starting point", "There are not enough comparable ratings for a recent pattern yet. Keep checking in when it suits you; missing days do not count against you.", None));
    }
    let mut suggestions = Vec::new();
    if stress {
        suggestions.push(card("Reduce one demand", "As a reflection exercise, choose one non-urgent task to simplify or share. Leave a little space before taking on something new.", None));
    }
    if low_mood {
        suggestions.push(card("Consider a small connection", "If it feels right, tell someone you trust how your day has been. You do not have to turn a difficult check-in into a productivity task.", None));
    }
    if (short_sleep || poor_sleep)
        && entry
            .sleep_diary
            .as_ref()
            .is_none_or(|d| d.fall_asleep_minutes.is_none_or(|m| m < 30))
    {
        suggestions.push(card("Make room to wind down", "Try a realistic, consistent sleep and wake schedule and a quieter period before bed. Adapt this to your circumstances.", Some(SLEEP_HABITS)));
    }
    if low_energy {
        suggestions.push(card("Size the day to your energy", "Choose one manageable priority and allow a rest break. This is a planning prompt, not an explanation for low energy.", None));
    }
    if suggestions.is_empty() && !diary_needs_rest {
        suggestions.push(card("Keep something that helped", "Choose one part of the day you would like to repeat. A comfortable check-in is a chance to notice support, not a reason to take on more.", None));
    }
    if !entry.habits.is_empty() {
        let habits: Vec<_> = entry
            .habits
            .iter()
            .filter_map(|h| match h.as_str() {
                "movement" => Some("movement"),
                "outdoors" => Some("time outdoors"),
                "rest" => Some("a rest break"),
                "connection" => Some("connection"),
                "routine" => Some("a bedtime routine"),
                _ => None,
            })
            .collect();
        observations.push(card("What was part of your day", format!("You logged {}. Which, if any, felt helpful? Recording an activity does not establish that it changed your mood or sleep.", habits.join(", ")), None));
    }
    if (short_sleep || poor_sleep)
        && recent
            .iter()
            .filter(|e| {
                e.sleep_quality.is_some_and(|v| v <= 2)
                    || (adult && e.sleep_hours.is_some_and(|h| h < 7.))
            })
            .count()
            >= 3
    {
        suggestions.push(card("Keep a fuller sleep record", "Several recent entries describe short or less restful sleep. If sleep difficulties persist or affect daily life, consider discussing your diary with a healthcare professional. NHLBI’s diary also records daytime sleepiness and other context.", Some(SLEEP_DIARY)));
    }
    let (sleep_observations, sleep_advice) =
        super::sleep::interpret(entry, history_records, end, adult);
    suggestions.extend(sleep_advice);
    (
        Reading {
            date: entry.date.clone(),
            revision,
            generated_at: now,
            period_start: start,
            period_end: end,
            entry_count: history.len(),
            title,
            summary,
            observations,
            sleep_observations,
            suggestions,
            prompt,
            method: "This reading uses your saved ratings, sleep diary, activities and up to 14 days of entries. The diary fields follow NHLBI’s recording form; Astradia’s interpretation rules are not an NHLBI algorithm or a validated clinical assessment. Timed activities are compared only with sleep periods that follow them. Missing fields are not treated as zero. Medicine notes are preserved without drug or interaction analysis. Written notes are kept in your journal but are not analysed for meaning. Suggestions are general wellbeing prompts, not diagnoses. Astrology is a separate symbolic reflection and is not used to infer health needs.",
            astrology: Astrology::missing(),
        },
        focus,
    )
}

fn shifted(longitude: f64, at: DateTime<Utc>, sidereal: bool) -> f64 {
    eph::norm(
        longitude
            - if sidereal {
                23.85667 + (50.2877 / 3600.) * ((eph::jd(at) - 2451545.) / 365.25)
            } else {
                0.
            },
    )
}
fn sign_prompt(sign: &str) -> &'static str {
    match sign {
        "Aries" => "What would a manageable first step look like?",
        "Taurus" => "Which familiar routine helps you feel settled?",
        "Gemini" => "What interests you, and when do you need a break from information?",
        "Cancer" => "Which people or places help you feel supported?",
        "Leo" => "What do you enjoy without needing to be good at it?",
        "Virgo" => "Which small routine helps, and which has become an obligation?",
        "Libra" => "Where could you name your own preference more clearly?",
        "Scorpio" => "What are you ready to share, and what would you like to keep private?",
        "Sagittarius" => "What brings perspective when a day feels narrow?",
        "Capricorn" => "Which responsibility could you share or simplify?",
        "Aquarius" => "Which routine fits you, even if it looks different for someone else?",
        _ => "What helps you distinguish your needs from the demands around you?",
    }
}
pub(super) fn astrology(
    born: DateTime<Utc>,
    at: DateTime<Utc>,
    zodiac: &str,
    focus: Focus,
) -> anyhow::Result<Astrology> {
    let natal = eph::charting(|| eph::sky(born))?;
    let current = eph::charting(|| eph::sky(at))?;
    Ok(chart_reflection(&natal, &current, born, at, zodiac, focus))
}
fn chart_reflection(
    natal: &BTreeMap<String, f64>,
    current: &BTreeMap<String, f64>,
    born: DateTime<Utc>,
    at: DateTime<Utc>,
    zodiac: &str,
    focus: Focus,
) -> Astrology {
    let mut reflections = Vec::new();
    let sidereal = zodiac == "vedic";
    let bridge = match focus {
        Focus::Rest => "As you reflect on rest,",
        Focus::Space => "Alongside your stress check-in,",
        Focus::Support => "As you reflect on support,",
        Focus::Pace => "As you consider a manageable pace,",
        Focus::Maintain => "As you notice what supports you,",
    };
    for planet in ["Moon", "Sun"] {
        if let Some(lon) = natal.get(planet) {
            let sign = eph::sign(shifted(*lon, born, sidereal));
            reflections.push(card(format!("Natal {planet} in {sign}"), format!("{bridge} this placement offers an optional symbolic question: {} Your recorded experience comes first.", sign_prompt(sign)), None));
        }
    }
    let preferred = match focus {
        Focus::Rest | Focus::Support => "Moon",
        Focus::Space => "Mercury",
        Focus::Pace => "Mars",
        Focus::Maintain => "Sun",
    };
    let mut contacts = Vec::new();
    for (transit, lon) in current {
        for target in ["Sun", "Moon", "Mercury", "Venus", "Mars"] {
            let Some(n) = natal.get(target) else { continue };
            let delta = eph::wrap(shifted(*lon, at, sidereal) - shifted(*n, born, sidereal)).abs();
            for (kind, angle) in [
                ("conjunct", 0.),
                ("sextile", 60.),
                ("square", 90.),
                ("trine", 120.),
                ("opposite", 180.),
            ] {
                let orb = (delta - angle).abs();
                if orb <= 3. {
                    contacts.push((target != preferred, orb, transit, target, kind));
                }
            }
        }
    }
    contacts.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then(a.2.cmp(b.2))
            .then(a.3.cmp(b.3))
    });
    if let Some((_, orb, transit, target, kind)) = contacts.first() {
        let theme = match transit.as_str() {
            "Saturn" => "boundaries and manageable commitments",
            "Mars" => "effort and a pause before acting",
            "Venus" => "comfort and connection",
            "Mercury" => "attention and communication",
            "Jupiter" => "perspective and room to grow",
            "Uranus" => "flexibility and a change of routine",
            "Neptune" => "imagination and room for quiet",
            "Pluto" => "change and what you choose to keep",
            "Moon" => "comfort and emotional needs",
            _ => "intention and where you put your attention",
        };
        reflections.push(card(format!("Current {transit} {kind} natal {target}"), format!("{bridge} use this contact as a prompt about {theme}. What fits your actual circumstances? The contact is {orb:.1}° from exact; it does not explain your sleep, mood or health."), None));
    } else {
        reflections.push(card("Room for your own story", "No close current contacts to your personal planets were found for this reflection. That says nothing about your health or how you should feel.", None));
    }
    Astrology {
        status: "available",
        explanation: "Natal placements use your saved birth details. Transits are current when this reading is opened, even for a past journal entry; the entry’s original sky snapshot stays saved separately.",
        at: Some(at),
        zodiac: Some(zodiac.into()),
        reflections,
    }
}

#[cfg(test)]
mod tests;
