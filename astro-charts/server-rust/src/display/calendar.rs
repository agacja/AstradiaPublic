//! The personal calendar.
//!
//! WITHHELD FROM THE PUBLIC SOURCE (see [`crate::withheld`]): how a day of a
//! birth chart is read and scored. The two helpers other modules share are
//! here as they are.
use crate::{engine::Engine, ephemeris::Chart};
use chrono::{DateTime, Months, NaiveDate, Utc};
use serde_json::Value;

pub fn ordinal(h: usize) -> String {
    format!(
        "{h}{}",
        match h {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    )
}
/// The reading of one day of a birth chart. Withheld.
pub fn day(
    _engine: &Engine,
    _chart: &Chart,
    _at: DateTime<Utc>,
    _kab: bool,
) -> anyhow::Result<Value> {
    Err(crate::withheld::error())
}
pub fn bounds(year: i32, month: u32) -> Option<(NaiveDate, NaiveDate)> {
    let first = NaiveDate::from_ymd_opt(year, month, 1)?;
    let next = first.checked_add_months(Months::new(1))?;
    Some((first, next.pred_opt()?))
}
