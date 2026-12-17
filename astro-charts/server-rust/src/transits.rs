//! The planets' noon positions over a stretch of days.
//!
//! A reading that follows a planet along its path needs more than one
//! moment: this module keeps a grid of noon positions and hands out the
//! stretch of it around a given day.
//!
//! What the signal engine reads off the same grid is WITHHELD FROM THE PUBLIC
//! SOURCE (see [`crate::withheld`]).
//!
//! The grid is kept for the life of the process and grows one day at a time,
//! so each day is asked of the astronomy service once.
use crate::ephemeris::{self as eph, norm};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use std::{
    collections::BTreeMap,
    sync::{Mutex, OnceLock},
};

const DAY_MS: i64 = 86_400_000;
/// Days kept before the day asked for.
pub(crate) const BEFORE: i64 = 15;
/// Days kept after it.
pub(crate) const AFTER: i64 = 181;
/// The grid is emptied before it would pass this many days (about 270 years).
const GRID_CAPACITY: usize = 100_000;

/// The ten planets at 12:00 UTC of one day.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Day {
    pub lon: [f64; 10],
    pub speed: [f64; 10],
}
type Grid = Mutex<BTreeMap<i64, Day>>;
static GRID: OnceLock<Grid> = OnceLock::new();

/// The stretch of the grid around one moment.
pub(crate) struct Window {
    first: i64,
    days: Vec<Day>,
}

/// The grid around `at`, fetching only the days this process has not seen.
pub(crate) fn window(at: DateTime<Utc>) -> Result<Window> {
    let at_ms = at.timestamp_millis();
    let today = at_ms.div_euclid(DAY_MS);
    let (from, to) = (today - BEFORE, today + AFTER);
    let grid = GRID.get_or_init(|| Mutex::new(BTreeMap::new()));
    let unavailable = || anyhow::anyhow!("transit grid unavailable");
    // Copy what is already known, then ask for the rest with no lock held:
    // other callers keep working while this one waits for the service.
    let mut known: BTreeMap<i64, Day> = {
        let mut held = grid.lock().map_err(|_| unavailable())?;
        if held.len() >= GRID_CAPACITY {
            held.clear();
        }
        held.range(from..=to).map(|(d, v)| (*d, *v)).collect()
    };
    for day in from..=to {
        if known.contains_key(&day) {
            continue;
        }
        // Another caller may have fetched this day since the copy was taken;
        // when a process starts, several ask for the same new grid at once.
        if let Some(found) = grid.lock().map_err(|_| unavailable())?.get(&day).copied() {
            known.insert(day, found);
            continue;
        }
        let noon = DateTime::from_timestamp_millis(day * DAY_MS + DAY_MS / 2)
            .context("day outside the timestamp range")?;
        let (planets, _) = eph::snapshot(noon)?;
        let value = Day {
            lon: planets.map(|p| norm(p.longitude)),
            speed: planets.map(|p| p.speed_longitude),
        };
        known.insert(day, value);
        grid.lock().map_err(|_| unavailable())?.insert(day, value);
    }
    Ok(Window {
        first: from,
        days: known.into_values().collect(),
    })
}

impl Window {
    /// The noons of the window, each with its moment in milliseconds.
    pub(crate) fn noons(&self) -> impl Iterator<Item = (i64, Day)> + '_ {
        (self.first..)
            .zip(&self.days)
            .map(|(day, at)| (day * DAY_MS + DAY_MS / 2, *at))
    }
}
