use super::*;

fn entry(date: &str) -> Entry {
    let mut e = super::super::tests::entry();
    e.date = date.into();
    e
}
fn output(e: &Entry, history: &[Entry], birth: Option<DateTime<Utc>>) -> Reading {
    let day = NaiveDate::parse_from_str(&e.date, "%Y-%m-%d").unwrap();
    interpret(
        e,
        history,
        day,
        "saved-revision".into(),
        day.and_hms_opt(12, 0, 0).unwrap().and_utc(),
        birth,
    )
    .0
}
fn adult() -> DateTime<Utc> {
    "1990-01-01T12:00:00Z".parse().unwrap()
}

#[test]
fn zero_sleep_missing_values_and_notes_are_not_invented() {
    let mut e = entry("2026-11-17");
    e.sleep_hours = Some(0.);
    e.mood = None;
    e.energy = Some(1);
    e.stress = None;
    e.sleep_quality = None;
    let r = output(&e, &[e.clone()], Some(adult()));
    assert!(r.summary.contains("0 hours of sleep"));
    assert!(!r.summary.contains("mood "));
    assert!(r.summary.contains("cannot tell us"));
    assert!(!serde_json::to_string(&r).unwrap().contains(&e.notes));
    e.sleep_hours = None;
    e.energy = None;
    e.habits.clear();
    let r = output(&e, &[e.clone()], None);
    assert!(r.summary.contains("without ratings"));
    assert!(
        !r.observations
            .iter()
            .any(|c| c.title.contains("across your entries"))
    );
}

#[test]
fn windows_cross_month_and_year_exclude_future_and_keep_missing_days_out() {
    let mut history = Vec::new();
    for date in [
        "2025-12-25",
        "2025-12-26",
        "2025-12-29",
        "2026-01-01",
        "2026-01-02",
        "2026-01-05",
    ] {
        let mut e = entry(date);
        e.sleep_hours = Some(if date.starts_with("2025") { 8. } else { 6. });
        history.push(e);
    }
    let mut missing = entry("2026-01-03");
    missing.sleep_hours = None;
    history.push(missing);
    history.push(entry("2026-01-06"));
    history.push(entry("2025-12-22"));
    let r = output(&entry("2026-01-05"), &history, Some(adult()));
    assert_eq!(r.entry_count, 7);
    assert_eq!(r.period_start.to_string(), "2025-12-23");
    let sleep = r
        .observations
        .iter()
        .find(|c| c.title == "Sleep across your entries")
        .unwrap();
    assert!(sleep.text.contains("6.0 hours across 3"), "{}", sleep.text);
    assert!(sleep.text.contains("2.0 hours lower"));
    assert!(sleep.text.contains("8.0 across 3"));
}

#[test]
fn insufficient_history_never_claims_a_trend_and_adult_targets_need_known_age() {
    let mut e = entry("2026-11-17");
    e.sleep_hours = Some(5.);
    let minor = "2015-01-01T00:00:00Z".parse().unwrap();
    for birth in [None, Some(minor)] {
        let r = output(&e, &[e.clone()], birth);
        assert!(!r.observations.iter().any(|c| c.title == "Sleep in context"));
        assert!(
            !r.observations
                .iter()
                .any(|c| c.title.ends_with("across your entries"))
        );
    }
    assert!(
        output(&e, &[e.clone()], Some(adult()))
            .observations
            .iter()
            .any(|c| c.title == "Sleep in context")
    );
}

#[test]
fn repeated_sleep_difficulty_uses_logged_observations_without_diagnosis() {
    let history: Vec<_> = ["2026-11-15", "2026-11-16", "2026-11-17"]
        .into_iter()
        .map(|date| {
            let mut e = entry(date);
            e.sleep_quality = Some(1);
            e
        })
        .collect();
    let r = output(&history[2], &history, Some(adult()));
    assert!(r.suggestions.iter().any(|c| c.source == Some(SLEEP_DIARY)));
    assert_eq!(r.astrology.status, "missing");
}

#[test]
fn chart_reflection_uses_real_positions_and_zodiac_not_journal_sky_strings() {
    let natal = BTreeMap::from([("Sun".into(), 1.), ("Moon".into(), 100.)]);
    let sky = BTreeMap::from([("Saturn".into(), 191.)]);
    let at = "2026-11-26T12:00:00Z".parse().unwrap();
    let tropical = chart_reflection(&natal, &sky, adult(), at, "western", Focus::Rest);
    assert!(
        tropical
            .reflections
            .iter()
            .any(|c| c.title == "Natal Sun in Aries")
    );
    assert!(
        tropical
            .reflections
            .iter()
            .any(|c| c.title == "Current Saturn square natal Moon")
    );
    let sidereal = chart_reflection(&natal, &sky, adult(), at, "vedic", Focus::Rest);
    assert!(
        sidereal
            .reflections
            .iter()
            .any(|c| c.title == "Natal Sun in Pisces")
    );
    assert_eq!(tropical.at, Some(at));
    let serialized = serde_json::to_value(tropical).unwrap();
    assert!(serialized.get("focus").is_none());
    assert!(serialized.get("contacts").is_none());
}
