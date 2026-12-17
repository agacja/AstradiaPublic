//! NHLBI diary fields and private, descriptive sleep interpretation.
//! No diagnosis, medication assessment, or clinically validated score.
use super::{
    Entry, JournalError, Result,
    insights::{Card, card},
};
use axum::http::StatusCode;
use chrono::{DateTime, Duration, FixedOffset, NaiveDate, Timelike};
use serde::{Deserialize, Serialize};

const HABITS: &str = "https://www.nhlbi.nih.gov/health/sleep-deprivation/healthy-sleep-habits";
const DIARY: &str = "https://www.nhlbi.nih.gov/resources/sleep-diary";
const REVIEW: &str = "https://www.nhlbi.nih.gov/health/insomnia/diagnosis";
const ALERTNESS: &str = "https://www.nhlbi.nih.gov/health/sleep-deprivation/health-effects";

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SleepDiary {
    pub bedtime: Option<String>,
    pub out_of_bed: Option<String>,
    pub hours_in_bed: Option<f64>,
    pub fall_asleep_minutes: Option<u16>,
    pub awakenings: Option<u16>,
    pub awake_minutes: Option<u16>,
    /// None = unrecorded; empty string = explicitly no medicines.
    pub medicines: Option<String>,
    /// NHLBI: 1 alert, 2 alert but a little tired, 3 sleepy.
    pub morning_alertness: Option<u8>,
    /// NHLBI: 1 struggling to stay awake, 2 tired, 3 fairly alert, 4 alert.
    pub daytime_alertness: Option<u8>,
    /// None = unrecorded; [] = explicitly none. Never infer zero from omission.
    pub caffeine: Option<Vec<Drink>>,
    pub alcohol: Option<Vec<Drink>>,
    pub naps: Option<Vec<Activity>>,
    pub exercise: Option<Vec<Activity>>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Drink {
    pub at: Option<String>,
    pub count: f64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Activity {
    pub at: Option<String>,
    pub minutes: u16,
}

fn invalid(message: &'static str) -> JournalError {
    JournalError(StatusCode::BAD_REQUEST, message)
}
fn instant(raw: &str) -> Option<DateTime<FixedOffset>> {
    if raw.len() > 35 {
        return None;
    }
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .filter(|t| t.offset().local_minus_utc().abs() <= 14 * 3600)
}
fn optional_time(raw: &Option<String>) -> Result<Option<DateTime<FixedOffset>>> {
    raw.as_deref()
        .map(|s| {
            instant(s).ok_or(invalid(
                "Use a valid date, time and UTC offset for each sleep diary time.",
            ))
        })
        .transpose()
}
impl SleepDiary {
    pub(super) fn has_content(&self) -> bool {
        self.bedtime.is_some()
            || self.out_of_bed.is_some()
            || self.hours_in_bed.is_some()
            || self.fall_asleep_minutes.is_some()
            || self.awakenings.is_some()
            || self.awake_minutes.is_some()
            || self.medicines.is_some()
            || self.morning_alertness.is_some()
            || self.daytime_alertness.is_some()
            || self.caffeine.is_some()
            || self.alcohol.is_some()
            || self.naps.is_some()
            || self.exercise.is_some()
    }
    pub(super) fn validate(&self, date: NaiveDate) -> Result<()> {
        let bed = optional_time(&self.bedtime)?;
        let wake = optional_time(&self.out_of_bed)?;
        if bed.is_some_and(|t| t.date_naive() < date - Duration::days(1) || t.date_naive() > date)
            || wake.is_some_and(|t| t.date_naive() != date)
            || bed
                .zip(wake)
                .is_some_and(|(b, w)| (w - b).num_seconds() < 0 || (w - b).num_seconds() > 86400)
        {
            return Err(invalid(
                "Record sleep ending on this entry date. Bedtime must be on this date or the previous day, before getting up, with at most 24 hours in bed.",
            ));
        }
        if self
            .hours_in_bed
            .is_some_and(|v| !v.is_finite() || !(0.0..=24.0).contains(&v))
            || [self.fall_asleep_minutes, self.awake_minutes]
                .into_iter()
                .flatten()
                .any(|v| v > 1440)
            || self.awakenings.is_some_and(|v| v > 100)
            || self
                .morning_alertness
                .is_some_and(|v| !(1..=3).contains(&v))
            || self
                .daytime_alertness
                .is_some_and(|v| !(1..=4).contains(&v))
            || self
                .medicines
                .as_ref()
                .is_some_and(|v| v.chars().count() > 1000)
        {
            return Err(invalid(
                "Check the sleep diary durations, alertness choices and medicine notes (up to 1,000 characters).",
            ));
        }
        for list in [&self.caffeine, &self.alcohol].into_iter().flatten() {
            if list.len() > 12
                || list
                    .iter()
                    .any(|d| !d.count.is_finite() || !(0.25..=50.).contains(&d.count))
            {
                return Err(invalid(
                    "Use up to 12 drink records per category, with 0.25 to 50 drinks in each record.",
                ));
            }
            for drink in list {
                event_date(&drink.at, date)?;
            }
        }
        for list in [&self.naps, &self.exercise].into_iter().flatten() {
            if list.len() > 12
                || list.iter().any(|a| a.minutes == 0 || a.minutes > 1440)
                || list.iter().map(|a| u32::from(a.minutes)).sum::<u32>() > 1440
            {
                return Err(invalid(
                    "Use up to 12 activity records per category, with positive durations totaling at most 1,440 minutes per day.",
                ));
            }
            for activity in list {
                event_date(&activity.at, date)?;
            }
        }
        Ok(())
    }
    fn clock_hours(&self) -> Option<f64> {
        let bed = instant(self.bedtime.as_deref()?)?;
        let wake = instant(self.out_of_bed.as_deref()?)?;
        let hours = (wake - bed).num_seconds() as f64 / 3600.;
        (0.0..=24.0).contains(&hours).then_some(hours)
    }
}
fn event_date(raw: &Option<String>, date: NaiveDate) -> Result<()> {
    if optional_time(raw)?.is_some_and(|t| t.date_naive() != date) {
        return Err(invalid(
            "Log daytime drinks, naps and exercise on their own calendar date.",
        ));
    }
    Ok(())
}

pub(super) fn interpret(
    entry: &Entry,
    history: &[Entry],
    end: NaiveDate,
    adult: bool,
) -> (Vec<Card>, Vec<Card>) {
    let Some(d) = &entry.sleep_diary else {
        return (vec![], vec![]);
    };
    if !d.has_content() {
        return (vec![], vec![]);
    }
    let mut observations = Vec::new();
    let mut advice = Vec::new();
    let clock = d.clock_hours();
    let bed_hours = d.hours_in_bed.or(clock);
    let mismatch = clock
        .zip(d.hours_in_bed)
        .is_some_and(|(a, b)| (a - b).abs() > 0.25);
    let awake = d
        .fall_asleep_minutes
        .zip(d.awake_minutes)
        .map(|(a, b)| f64::from(a) + f64::from(b));
    // Known awake minutes are a lower bound even if one duration is missing.
    // Both durations are still required to derive an asleep estimate below.
    let known_awake: f64 = [d.fall_asleep_minutes, d.awake_minutes]
        .into_iter()
        .flatten()
        .map(f64::from)
        .sum();
    let impossible = bed_hours.is_some_and(|b| {
        entry.sleep_hours.is_some_and(|s| s > b)
            || known_awake > b * 60.
            || entry
                .sleep_hours
                .is_some_and(|s| s + known_awake / 60. > b + 0.25)
    });
    if mismatch || impossible {
        observations.push(card("Review the sleep timings", "Your recorded hours and timings do not line up. Check time in bed, hours asleep and awake minutes. Sleep estimates are withheld until the records agree; daylight-saving offsets are included in elapsed time.", None));
    } else if let Some(b) = bed_hours {
        let mut text = format!(
            "You recorded {b:.2} hours in bed{}.",
            if d.hours_in_bed.is_none() {
                " from bedtime to getting up"
            } else {
                ""
            }
        );
        let asleep = entry.sleep_hours.or_else(|| awake.map(|a| b - a / 60.));
        if let Some(s) = asleep.filter(|s| *s >= 0.) {
            text.push_str(&format!(" {} {s:.2} hours asleep", if entry.sleep_hours.is_some() { "You reported" } else { "Subtracting your recorded time to fall asleep and awake minutes gives an estimate of" }));
            if b > 0. {
                text.push_str(&format!(" ({:.0}% of time in bed)", 100. * s / b));
            }
            text.push_str(". This is a diary estimate, not a clinical sleep-efficiency score.");
        } else {
            text.push_str(" Time in bed is not the same as time asleep. Record hours slept or both awake durations to add an estimate.");
        }
        observations.push(card("Time in bed and time asleep", text, None));
    } else if d.bedtime.is_some() || d.out_of_bed.is_some() {
        observations.push(card("Complete the sleep window", "One end of the sleep period is missing. Add both bedtime and getting-up time, or record hours in bed, to compare time in bed with sleep.", None));
    }
    if let Some(m) = d.fall_asleep_minutes {
        observations.push(card("Settling into sleep", format!("You recorded {m} minutes to fall asleep. This describes this sleep period; it does not establish insomnia."), Some(DIARY)));
        if m >= 30 {
            advice.push(card("Leave space to wind down", "A quiet period before bed may help you wind down. If difficulty falling asleep persists or affects daily life, discuss your diary with a healthcare professional.", Some(HABITS)));
        }
    }
    if d.awakenings.is_some() || d.awake_minutes.is_some() {
        let count = d
            .awakenings
            .map(|n| n.to_string())
            .unwrap_or_else(|| "not recorded".into());
        let minutes = d
            .awake_minutes
            .map(|n| n.to_string())
            .unwrap_or_else(|| "not recorded".into());
        observations.push(card("Wakefulness during the sleep period", format!("Awakenings: {count}. Minutes awake after first falling asleep: {minutes}. This diary cannot identify why you woke up."), Some(DIARY)));
    }
    if let Some(v) = d.morning_alertness {
        let label = match v {
            1 => "alert",
            2 => "alert but a little tired",
            _ => "sleepy",
        };
        observations.push(card("How waking felt", format!("You felt {label} when you got up. Morning alertness is separate from daytime sleepiness and from hours slept."), None));
    }
    if let Some(v) = d.daytime_alertness {
        let label = match v {
            1 => "struggling to stay awake for much of the day",
            2 => "somewhat tired",
            3 => "fairly alert",
            _ => "alert",
        };
        observations.push(card("Alertness during the day", format!("You recorded feeling {label}. This rating describes the daytime of {}, after the morning sleep record.", entry.date), None));
        if v == 1 {
            advice.insert(0, card("Take daytime sleepiness seriously", "If you are struggling to stay awake, avoid driving or operating dangerous machinery. If this continues or interferes with daily activities, seek medical advice.", Some(ALERTNESS)));
        }
    }
    if let Some(m) = &d.medicines {
        observations.push(card("Medicine context", if m.is_empty() { "You explicitly recorded no medicines for this sleep period." } else { "Your medicine notes are saved with this entry. This reading does not identify medicines, check interactions, or recommend dose changes. Ask a clinician or pharmacist if you suspect a medicine affects your sleep." }, Some(DIARY)));
    }
    // Current-day activity totals are separate from the preceding sleep window.
    for (label, drinks) in [("Caffeine", &d.caffeine), ("Alcohol", &d.alcohol)] {
        if let Some(drinks) = drinks {
            let count: f64 = drinks.iter().map(|r| r.count).sum();
            let untimed = drinks.iter().filter(|r| r.at.is_none()).count();
            let unit = if count == 1. { "drink" } else { "drinks" };
            let timing = if untimed == 0 {
                String::new()
            } else {
                format!(" Records without a time: {untimed}.")
            };
            observations.push(card(format!("{label} recorded today"), format!("You logged {count} {unit} on {}.{timing} Drink sizes and strengths vary; counts do not measure caffeine dose or alcohol units. Events after bedtime are not used to explain the preceding sleep period.", entry.date), None));
        }
    }
    for (label, activities) in [("Naps", &d.naps), ("Exercise", &d.exercise)] {
        if let Some(activities) = activities {
            let minutes: u32 = activities.iter().map(|r| u32::from(r.minutes)).sum();
            let unit = if activities.len() == 1 {
                "session"
            } else {
                "sessions"
            };
            observations.push(card(format!("{label} recorded today"), format!("You logged {} {unit} totaling {minutes} minutes on {}. These are recorded activities, not proof of a sleep effect.", activities.len(), entry.date), None));
        }
    }
    // Use absolute timestamps across dates (including the previous diary), never
    // the same-day evening event against an already completed morning sleep.
    if let Some(bed) = d.bedtime.as_deref().and_then(instant) {
        let before = |raw: &Option<String>, minutes: i64| {
            raw.as_deref()
                .and_then(instant)
                .is_some_and(|t| t <= bed && t >= bed - Duration::minutes(minutes))
        };
        let prior: Vec<_> = history
            .iter()
            .filter_map(|e| e.sleep_diary.as_ref())
            .collect();
        let caffeine: f64 = prior
            .iter()
            .flat_map(|d| d.caffeine.iter().flatten())
            .filter(|r| before(&r.at, 480))
            .map(|r| r.count)
            .sum();
        let alcohol: f64 = prior
            .iter()
            .flat_map(|d| d.alcohol.iter().flatten())
            .filter(|r| before(&r.at, 180))
            .map(|r| r.count)
            .sum();
        if caffeine > 0. {
            let unit = if caffeine == 1. { "drink" } else { "drinks" };
            advice.push(card("Caffeine before this sleep", format!("Your diary includes {caffeine} caffeinated {unit} within eight hours before this bedtime. Caffeine can affect sleep for up to eight hours; consider earlier timing. This does not prove it affected this night."), Some(HABITS)));
        }
        if alcohol > 0. {
            let unit = if alcohol == 1. { "drink" } else { "drinks" };
            advice.push(card("Alcohol before this sleep", format!("Your diary includes {alcohol} alcoholic {unit} in the three hours before this bedtime. NHLBI advises avoiding alcohol before bed. This timing window is descriptive, not a safety limit or a diagnosis."), Some(HABITS)));
        }
        let late_nap = prior.iter().flat_map(|d| d.naps.iter().flatten()).any(|r| {
            r.minutes > 20
                && r.at.as_deref().and_then(instant).is_some_and(|t| {
                    let finish = t + Duration::minutes(i64::from(r.minutes));
                    finish <= bed && finish > bed - Duration::hours(6)
                })
        });
        if adult && late_nap && d.fall_asleep_minutes.is_some_and(|m| m >= 30) {
            advice.push(card("A nap to reflect on", "You logged a nap longer than 20 minutes ending within six hours before this sleep and some time settling to sleep. NHLBI suggests shorter or earlier naps for adults who have difficulty falling asleep. Shift-work needs can differ; this is not evidence that the nap caused the difficulty.", Some(HABITS)));
        }
        let close_exercise = prior
            .iter()
            .flat_map(|d| d.exercise.iter().flatten())
            .any(|r| {
                r.at.as_deref().and_then(instant).is_some_and(|t| {
                    let finish = t + Duration::minutes(i64::from(r.minutes));
                    finish <= bed && finish > bed - Duration::hours(1)
                })
            });
        if close_exercise {
            advice.push(card("Exercise timing to consider", "An exercise session ended within an hour before this sleep. NHLBI advises avoiding intense exercise close to bed; this diary does not record intensity, so it cannot tell whether your session affected sleep.", Some(HABITS)));
        }
    }
    let recent: Vec<_> = history
        .iter()
        .filter(|e| {
            NaiveDate::parse_from_str(&e.date, "%Y-%m-%d")
                .ok()
                .is_some_and(|day| day <= end && day > end - Duration::days(7))
        })
        .filter_map(|e| e.sleep_diary.as_ref())
        .collect();
    for (title, values) in [
        (
            "Time to fall asleep across entries",
            recent
                .iter()
                .filter_map(|d| d.fall_asleep_minutes)
                .collect::<Vec<_>>(),
        ),
        (
            "Awake minutes across entries",
            recent
                .iter()
                .filter_map(|d| d.awake_minutes)
                .collect::<Vec<_>>(),
        ),
    ] {
        if values.len() >= 3 {
            let avg = values.iter().map(|v| f64::from(*v)).sum::<f64>() / values.len() as f64;
            observations.push(card(title, format!("The seven-day window ending {end} averages {avg:.0} minutes across {} recorded days. Missing values are excluded. This is a description of your entries, not a diagnosis.", values.len()),None));
        }
    }
    let times: Vec<_> = recent
        .iter()
        .filter_map(|d| d.bedtime.as_deref().and_then(instant))
        .map(|t| t.hour() * 60 + t.minute())
        .collect();
    if times.len() >= 3 {
        let span = clock_span(times.clone());
        observations.push(card("Your bedtime rhythm", format!("Across {} logged sleep periods in this seven-day window, your local bedtimes span {:.1} hours, accounting for midnight. This reflects recorded clock times; travel and shift work can change the picture.",times.len(),f64::from(span)/60.),None));
        if span > 60 {
            advice.push(card("A routine that fits your life", "Where practical, try consistent sleep and wake times. Adapt routines to work, care responsibilities and your own circumstances.",Some(HABITS)));
        }
    }
    if recent
        .iter()
        .filter(|d| {
            d.fall_asleep_minutes.is_some_and(|m| m >= 30)
                || d.awake_minutes.is_some_and(|m| m >= 30)
                || d.daytime_alertness == Some(1)
        })
        .count()
        >= 3
    {
        advice.push(card("Bring the pattern to a conversation", "Several recent entries describe difficulty settling, time awake or marked daytime sleepiness. If this persists or affects daily activities, bring your diary to a healthcare professional. These entries alone cannot establish a sleep disorder.", Some(REVIEW)));
    }
    (observations, advice)
}

fn clock_span(mut times: Vec<u32>) -> u32 {
    times.sort_unstable();
    let Some(first) = times.first() else {
        return 0;
    };
    let Some(last) = times.last() else {
        return 0;
    };
    let gap = times
        .windows(2)
        .map(|w| w[1] - w[0])
        .chain(std::iter::once(first + 1440 - last))
        .max()
        .unwrap_or(1440);
    1440 - gap
}

#[cfg(test)]
mod tests;
