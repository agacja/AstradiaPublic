//! How a member's chart fits each listed asset.
//!
//! WITHHELD FROM THE PUBLIC SOURCE (see [`crate::withheld`]). The routes a
//! page calls are still routed, and answer that they are not part of the
//! public source.
use super::Platform;
use axum::{Router, routing::get};
pub fn router() -> Router<Platform> {
    Router::new()
        .route(
            "/api/analysis/chart-comparison",
            get(crate::withheld::response),
        )
        .route(
            "/api/analysis/chart-comparison/{symbol}",
            get(crate::withheld::response),
        )
}
