//! Market indicators read from the sky.
//!
//! WITHHELD FROM THE PUBLIC SOURCE (see [`crate::withheld`]). The route a
//! page calls is still routed, and answers that it is not part of the public
//! source.
use super::Platform;
use axum::{Router, routing::post};
pub fn router() -> Router<Platform> {
    Router::new().route(
        "/api/astrology/neptune-bubble",
        post(crate::withheld::response),
    )
}
