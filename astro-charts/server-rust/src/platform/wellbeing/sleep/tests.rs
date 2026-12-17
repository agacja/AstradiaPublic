use super::*;
use serde_json::json;

fn entry(date: &str, diary: serde_json::Value) -> Entry {
    let mut e = super::super::tests::entry();
    e.date = date.into();
    e.sleep_diary = Some(serde_json::from_value(diary).unwrap());
    e
}
fn read(e: &Entry, history: &[Entry]) -> String {
    let (a, b) = interpret(
        e,
        history,
        NaiveDate::parse_from_str(&e.date, "%Y-%m-%d").unwrap(),
        true,
    );
    serde_json::to_string(&(a, b)).unwrap()
}
#[test]
fn old_entries_and_unrecorded_values_remain_unknown() {
    let e = super::super::tests::entry();
    assert!(e.sleep_diary.is_none());
    assert!(
        interpret(&e, &[], NaiveDate::from_ymd_opt(2026, 1, 2).unwrap(), true)
            .0
            .is_empty()
    );
    let e = entry(
        "2026-11-17",
        json!({"caffeine":[],"alcohol":null,"awakeMinutes":0,"awakenings":0,"medicines":""}),
    );
    let text = read(&e, std::slice::from_ref(&e));
    assert!(text.contains("0 drinks"));
    assert!(!text.contains("Alcohol recorded today"));
    assert!(text.contains("Awakenings: 0"));
    assert!(text.contains("explicitly recorded no medicines"));
    assert!(super::super::validate(&e).is_ok());
}
#[test]
fn bounded_validation_accepts_all_fields_but_rejects_bad_times_and_scales() {
    let d = json!({"bedtime":"2026-11-16T23:00:00+01:00","outOfBed":"2026-11-17T07:00:00+01:00","hoursInBed":8,"fallAsleepMinutes":30,"awakenings":2,"awakeMinutes":45,"medicines":"private medicine notes","morningAlertness":3,"daytimeAlertness":1,"caffeine":[{"at":"2026-11-17T10:00:00+01:00","count":2}],"alcohol":[],"naps":[{"at":"2026-11-17T14:00:00+01:00","minutes":20}],"exercise":[{"at":null,"minutes":30}]});
    let e = entry("2026-11-17", d.clone());
    assert!(super::super::validate(&e).is_ok());
    for (key, value) in [
        ("morningAlertness", json!(4)),
        ("daytimeAlertness", json!(0)),
        ("fallAsleepMinutes", json!(1441)),
        ("awakenings", json!(101)),
        ("hoursInBed", json!(25)),
        ("medicines", json!("x".repeat(1001))),
        ("outOfBed", json!("2026-11-16T22:00:00+01:00")),
        ("bedtime", json!("bad")),
        (
            "caffeine",
            json!([{"at":"2026-11-16T10:00:00+01:00","count":1}]),
        ),
        ("naps", json!([{"at":null,"minutes":0}])),
    ] {
        let mut bad = d.clone();
        bad[key] = value;
        assert!(
            super::super::validate(&entry("2026-11-17", bad)).is_err(),
            "{key}"
        );
    }
    let mut unknown = d;
    unknown["diagnosis"] = json!("invented");
    assert!(serde_json::from_value::<SleepDiary>(unknown).is_err());
    let mut only = entry("2026-11-17", json!({"daytimeAlertness":2}));
    only.mood = None;
    only.energy = None;
    only.stress = None;
    only.sleep_hours = None;
    only.sleep_quality = None;
    only.notes.clear();
    only.habits.clear();
    assert!(super::super::validate(&only).is_ok());
}
#[test]
fn midnight_and_dst_offsets_produce_elapsed_sleep_without_inventing_health_scores() {
    let mut e = entry(
        "2026-10-25",
        json!({"bedtime":"2026-10-24T23:00:00+02:00","outOfBed":"2026-10-25T07:00:00+01:00","fallAsleepMinutes":30,"awakeMinutes":30}),
    );
    e.sleep_hours = None;
    let text = read(&e, &[e.clone()]);
    assert!(text.contains("9.00 hours in bed"));
    assert!(text.contains("estimate of 8.00 hours asleep"));
    assert!(text.contains("89%"));
    assert!(!text.contains("below normal"));
    e.sleep_diary.as_mut().unwrap().hours_in_bed = Some(7.);
    let text = read(&e, &[e.clone()]);
    assert!(text.contains("Review the sleep timings"));
    assert!(!text.contains("89%"));
    e.sleep_diary.as_mut().unwrap().hours_in_bed = None;
    e.sleep_hours = Some(12.);
    assert!(read(&e, &[e.clone()]).contains("withheld"));
    e.sleep_diary.as_mut().unwrap().fall_asleep_minutes = None;
    e.sleep_diary.as_mut().unwrap().awake_minutes = Some(600);
    assert!(read(&e, &[e.clone()]).contains("withheld"));
}
#[test]
fn zero_sleep_is_not_missing_and_impossible_awake_totals_are_withheld() {
    let mut e = entry(
        "2026-11-17",
        json!({"hoursInBed":8,"fallAsleepMinutes":480,"awakeMinutes":0}),
    );
    e.sleep_hours = Some(0.);
    assert!(read(&e, &[e.clone()]).contains("reported 0.00 hours asleep (0%"));
    e.sleep_diary.as_mut().unwrap().awake_minutes = Some(20);
    assert!(read(&e, &[e.clone()]).contains("withheld"));
}
#[test]
fn timing_matches_previous_day_events_and_excludes_later_events() {
    let mut morning = entry(
        "2026-11-17",
        json!({"bedtime":"2026-11-16T23:00:00+01:00","outOfBed":"2026-11-17T07:00:00+01:00","fallAsleepMinutes":40,"caffeine":[{"at":"2026-11-17T20:00:00+01:00","count":9}]}),
    );
    morning.sleep_hours = Some(6.);
    let prior = entry(
        "2026-11-16",
        json!({"caffeine":[{"at":"2026-11-16T20:00:00+01:00","count":2},{"at":null,"count":10}],"alcohol":[{"at":"2026-11-16T22:00:00+01:00","count":1}],"naps":[{"at":"2026-11-16T18:00:00+01:00","minutes":45}],"exercise":[{"at":"2026-11-16T22:00:00+01:00","minutes":30}]}),
    );
    let text = read(&morning, &[prior, morning.clone()]);
    assert!(text.contains("2 caffeinated drinks within eight"));
    assert!(!text.contains("9 caffeinated drinks within"));
    assert!(!text.contains("12 caffeinated drinks within"));
    assert!(text.contains("1 alcoholic drink in the three"));
    assert!(text.contains("A nap to reflect on"));
    assert!(text.contains("Exercise timing to consider"));
    assert!(!read(&morning, &[morning.clone()]).contains("Caffeine before this sleep"));
}
#[test]
fn alertness_scales_are_distinct_and_medicine_names_never_become_advice() {
    let e = entry(
        "2026-11-17",
        json!({"morningAlertness":3,"daytimeAlertness":3,"medicines":"private-name 99mg"}),
    );
    let text = read(&e, std::slice::from_ref(&e));
    assert!(text.contains("felt sleepy when"));
    assert!(text.contains("feeling fairly alert"));
    assert!(!text.contains("private-name"));
    assert!(!text.contains("dangerous machinery"));
    let e = entry("2026-11-17", json!({"daytimeAlertness":1}));
    assert!(read(&e, std::slice::from_ref(&e)).contains("avoid driving"));
}
#[test]
fn bedtime_variation_wraps_midnight_and_uses_enough_logged_days() {
    assert_eq!(clock_span(vec![23 * 60 + 30, 30, 23 * 60 + 45]), 60);
    let history: Vec<_> = [
        ("2026-11-15", "2026-11-14T23:30:00+01:00"),
        ("2026-11-16", "2026-11-16T00:30:00+01:00"),
        ("2026-11-17", "2026-11-16T23:45:00+01:00"),
    ]
    .into_iter()
    .map(|(date, bed)| entry(date, json!({"bedtime":bed,"fallAsleepMinutes":0})))
    .collect();
    let text = read(&history[2], &history);
    assert!(text.contains("span 1.0 hours"));
    assert!(text.contains("averages 0 minutes across 3"));
    assert!(!read(&history[2], &history[1..]).contains("Your bedtime rhythm"));
}
