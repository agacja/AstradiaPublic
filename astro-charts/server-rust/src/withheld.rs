//! Where the public source stops.
//!
//! Astradia's signal engine, the strategies that turn its readings into
//! decisions, and the trading worker that acts on them are not published.
//! The modules that hold them are still here, with the types and function
//! signatures the rest of the service uses, so that the published code
//! compiles and can be read in its place. Their bodies are not: a function
//! that would score a chart, decide a signal, plan an order or send one
//! answers with [`error`] (or the nearest equivalent of its return type), and
//! a route that would serve such a result answers with [`response`].
//!
//! Nothing in this crate computes a trading signal.
use axum::{Json, http::StatusCode, response::IntoResponse};
use serde_json::json;

/// What every withheld function says.
pub const NOTICE: &str = "This part of Astradia is not included in the public source";

/// The error a withheld calculation returns.
pub fn error() -> anyhow::Error {
    anyhow::anyhow!(NOTICE)
}

/// The answer of a route whose handler is withheld.
pub async fn response() -> impl IntoResponse {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({"success":false,"error":NOTICE})),
    )
}
