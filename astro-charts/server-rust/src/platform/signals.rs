//! The signal provider: one server-side source of signals for the cards a
//! page shows and for the trading worker.
//!
//! WITHHELD FROM THE PUBLIC SOURCE (see [`crate::withheld`]): how a signal is
//! decided, cached and handed out. The route a page reads its signals from is
//! still routed, and answers that it is not part of the public source. How a
//! saved birth is read, which every personal reading shares, is here as it is.
use super::{Platform, User};
use axum::{Router, routing::get};
use chrono::{DateTime, NaiveDateTime, Utc};
pub fn router() -> Router<Platform> {
    Router::new().route(
        "/api/bot-internal/my-signals",
        get(crate::withheld::response),
    )
}
pub fn parse_birth(u: &User) -> Option<(DateTime<Utc>, f64, f64)> {
    let at = NaiveDateTime::parse_from_str(
        &format!(
            "{}T{}",
            u.text("birth_date"),
            if u.text("birth_time").is_empty() {
                "12:00"
            } else {
                u.text("birth_time")
            }
        ),
        "%Y-%m-%dT%H:%M",
    )
    .ok()?
    .and_utc();
    let n = |name: &str| {
        u.data[name]
            .as_f64()
            .or_else(|| u.text(name).parse().ok())
            .unwrap_or(0.)
    };
    let offset = n("birth_timezone_offset");
    let offset = if offset.abs() > 14. {
        -offset / 60.
    } else {
        offset
    };
    if offset.abs() > 14.
        || !(-90.0..=90.).contains(&n("birth_latitude"))
        || !(-180.0..=180.).contains(&n("birth_longitude"))
    {
        return None;
    }
    Some((
        at - chrono::Duration::minutes((offset * 60.).round() as i64),
        n("birth_latitude"),
        n("birth_longitude"),
    ))
}
