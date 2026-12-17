//! Forecasts: what the signals of the coming days will be.
//!
//! WITHHELD FROM THE PUBLIC SOURCE (see [`crate::withheld`]). The routes a
//! page calls are still routed, and answer that they are not part of the
//! public source.
use super::Platform;
use axum::{
    Router,
    routing::{get, post},
};
pub fn router() -> Router<Platform> {
    Router::new()
        .route(
            "/api/bot-internal/future-transits",
            get(crate::withheld::response),
        )
        .route(
            "/api/bot-internal/recalc-predictions",
            post(crate::withheld::response),
        )
}
