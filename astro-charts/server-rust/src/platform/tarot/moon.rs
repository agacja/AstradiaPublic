//! When the Moon is full or new: the days on which its spreads are open.
//!
//! A full or a new Moon is a moment, and the days around it are kept as the
//! Moon's own: a day and a half before it and a day and a half after, three
//! days in all, which is about how long the Moon looks full to the eye.
use crate::ephemeris as eph;
use chrono::{DateTime, Duration, SubsecRound, Timelike, Utc};
use serde::Serialize;
use std::sync::{Mutex, PoisonError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    New,
    Full,
}

impl Phase {
    /// How far the Moon is ahead of the Sun, in degrees.
    fn angle(self) -> f64 {
        match self {
            Self::New => 0.,
            Self::Full => 180.,
        }
    }
}

/// How long before and after the exact moment a spread is open.
fn half() -> Duration {
    Duration::hours(36)
}

/// The days of one full or new Moon: the one now, or the next.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub open: bool,
    pub opens_at: DateTime<Utc>,
    pub exact_at: DateTime<Utc>,
    pub closes_at: DateTime<Utc>,
    /// The sign the Moon is in at the exact moment.
    pub sign: &'static str,
}

/// The moment, to the second, and the Moon's sign of the first phase at or
/// after `after`.
fn next(phase: Phase, after: DateTime<Utc>) -> anyhow::Result<(DateTime<Utc>, &'static str)> {
    let (at, longitude) = eph::moon_phase(after, phase.angle())?;
    Ok((at.trunc_subsecs(0), eph::sign(longitude)))
}

/// The window that is open at `now`, or the next to open.
fn find(phase: Phase, now: DateTime<Utc>) -> anyhow::Result<Window> {
    let (exact, sign) = next(phase, now - half())?;
    Ok(Window {
        open: exact - half() <= now && now <= exact + half(),
        opens_at: exact - half(),
        exact_at: exact,
        closes_at: exact + half(),
        sign,
    })
}

/// The last windows found, and the hour they were found for.
static FOUND: Mutex<Option<(DateTime<Utc>, Window, Window)>> = Mutex::new(None);

/// The new Moon's window and the full Moon's at `now`. They are searched for
/// at most once an hour, and again if one closed within it. The search waits
/// for the astronomy library's lock, so it is for a blocking thread.
pub fn windows(now: DateTime<Utc>) -> anyhow::Result<(Window, Window)> {
    let hour = now
        .with_minute(0)
        .and_then(|t| t.with_second(0))
        .and_then(|t| t.with_nanosecond(0))
        .unwrap_or(now);
    let kept = *FOUND.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((of, new, full)) = kept
        && of == hour
        && now <= new.closes_at
        && now <= full.closes_at
    {
        let at = |w: Window| Window {
            open: w.opens_at <= now && now <= w.closes_at,
            ..w
        };
        return Ok((at(new), at(full)));
    }
    let found = (find(Phase::New, now)?, find(Phase::Full, now)?);
    *FOUND.lock().unwrap_or_else(PoisonError::into_inner) = Some((hour, found.0, found.1));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
    }

    /// The almanac's moments: full Moons of January, March and December 2026
    /// and new Moons of January and August 2026 (the solar eclipse of the 12th).
    #[test]
    fn the_phases_fall_when_the_almanac_says() {
        for (phase, after, expected) in [
            (Phase::Full, at(2026, 1, 1, 0, 0), at(2026, 1, 3, 10, 3)),
            (Phase::Full, at(2026, 2, 20, 0, 0), at(2026, 3, 3, 11, 38)),
            (Phase::Full, at(2026, 12, 10, 0, 0), at(2026, 12, 24, 1, 28)),
            (Phase::New, at(2026, 1, 10, 0, 0), at(2026, 1, 18, 19, 52)),
            (Phase::New, at(2026, 8, 1, 0, 0), at(2026, 8, 12, 17, 37)),
            (Phase::New, at(2026, 12, 1, 0, 0), at(2026, 12, 9, 0, 52)),
        ] {
            let (found, _) = next(phase, after).unwrap();
            let off = (found - expected).num_seconds().abs();
            assert!(off <= 120, "{phase:?} {expected}: {found}");
        }
    }

    #[test]
    fn the_moon_is_opposite_the_sun_when_full_and_with_it_when_new() {
        // Late December: the Sun in Capricorn, so a full Moon is in Cancer.
        assert_eq!(
            next(Phase::Full, at(2026, 12, 20, 0, 0)).unwrap().1,
            "Cancer"
        );
        // Early December: the Sun and the new Moon in Sagittarius.
        assert_eq!(
            next(Phase::New, at(2026, 12, 1, 0, 0)).unwrap().1,
            "Sagittarius"
        );
    }

    #[test]
    fn a_window_is_open_for_three_days_around_the_moment() {
        let exact = find(Phase::Full, at(2026, 12, 20, 0, 0)).unwrap().exact_at;
        for (hours, open) in [
            (-37, false),
            (-35, true),
            (0, true),
            (35, true),
            (37, false),
        ] {
            let window = find(Phase::Full, exact + Duration::hours(hours)).unwrap();
            assert_eq!(window.open, open, "{hours} hours from the full Moon");
            assert_eq!(window.closes_at - window.opens_at, Duration::hours(72));
            if hours == 37 {
                // Closed, and the next one is a month away.
                let wait = window.exact_at - exact;
                assert!((29..=30).contains(&wait.num_days()), "{wait}");
            } else {
                assert!((window.exact_at - exact).num_seconds().abs() <= 1);
            }
        }
    }

    #[test]
    fn what_is_kept_for_the_hour_says_what_a_fresh_search_says() {
        let mut now = at(2026, 12, 7, 0, 0);
        while now < at(2026, 12, 27, 0, 0) {
            let (new, full) = windows(now).unwrap();
            assert_eq!(new.open, find(Phase::New, now).unwrap().open, "{now}");
            assert_eq!(full.open, find(Phase::Full, now).unwrap().open, "{now}");
            assert!(now <= new.closes_at && now <= full.closes_at, "{now}");
            now += Duration::minutes(17);
        }
    }
}
