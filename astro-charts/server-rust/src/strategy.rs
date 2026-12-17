//! Strategies: how a reading of the engine becomes a decision.
//!
//! WITHHELD FROM THE PUBLIC SOURCE (see [`crate::withheld`]). What a price
//! trend is, which engine a strategy reads, how a reading becomes an action,
//! a risk tier and a size are not published. What is here is the shape of a
//! decision as the rest of the service stores and shows it, and the set of
//! engines the service shares.
use crate::{
    engine::{Engine, Mode},
    model::Strategy,
};
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Whether completed prices were there to decide with.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PriceStatus {
    Ready,
    Warmup,
    Unavailable,
}

/// The engines, built once at startup and never changed afterwards. Each is
/// shared, not owned: a handler that needs one for a blocking task takes it
/// with `scorers.revised.clone()`, which only counts a reference.
#[derive(Clone)]
pub struct Scorers {
    /// The standard engine.
    pub revised: Arc<Engine>,
    /// A CPU slot for trading work alone, beside the `cpu` slots every
    /// request shares (see `AppState::trading_permit`).
    pub(crate) trading_slot: Arc<tokio::sync::Semaphore>,
}
impl Scorers {
    pub fn new() -> Result<Self> {
        Ok(Self {
            revised: Arc::new(Engine::new(Mode::Standard)?),
            trading_slot: Arc::new(tokio::sync::Semaphore::new(1)),
        })
    }
    /// The decision of `strategy` for `coin` at `now`. Withheld.
    pub fn calculate(
        &self,
        _coin: &str,
        _strategy: Strategy,
        _now: DateTime<Utc>,
    ) -> Result<Decision> {
        Err(crate::withheld::error())
    }
}

/// What a page is shown of a reading. An explicit field list: no weight, sum
/// or calibration value is ever part of it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayScores {
    pub bullish: f64,
    pub bearish: f64,
    pub volatility: f64,
    pub direction: f64,
    pub outlook: String,
    #[serde(default)]
    pub natal_readings: Vec<NatalReading>,
    /// The slower reading in one word, when the engine gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NatalReading {
    pub indicator: String,
    pub description: String,
}

/// A decision as it is kept, recorded and handed out.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub strategy: Strategy,
    pub action: String,
    pub risk: String,
    pub confidence: f64,
    pub leverage: f64,
    pub target_exposure: Option<f64>,
    pub decision_at: i64,
    pub timestamp: i64,
    pub blocked: bool,
    pub scores: Option<DisplayScores>,
}
