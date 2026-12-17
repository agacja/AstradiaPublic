//! The weighted market analysis.
//!
//! WITHHELD FROM THE PUBLIC SOURCE (see [`crate::withheld`]). The routes a
//! page calls are still routed, and answer that they are not part of the
//! public source.
use super::Platform;
use axum::{Router, routing::post};
pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/analysis/calculate", post(crate::withheld::response))
        .route(
            "/api/analysis/trump-market-impact",
            post(crate::withheld::response),
        )
}
