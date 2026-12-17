//! The signal engine.
//!
//! WITHHELD FROM THE PUBLIC SOURCE (see [`crate::withheld`]). The engine reads
//! an asset's chart against the sky and scores it. How it does that, and the
//! tables it reads, are not published. What is here keeps the names the rest
//! of the service uses: an engine can be built and shared, it lists no assets,
//! and every score it is asked for is refused.
use crate::ephemeris::Chart;
use anyhow::Result;
use chrono::{DateTime, Utc};

/// The version label a page shows beside a signal.
pub const SCORING_VERSION: &str = "western-2026-09-18-r3";

/// Which of the engine's rule sets an instance reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Standard,
}

/// Shared through `Arc` (see `strategy::Scorers`) and read through `&self`.
pub struct Engine {
    pub mode: Mode,
}

/// What a caller may ask the engine to take into account. The options
/// themselves are withheld.
#[derive(Default)]
pub struct Options<'a> {
    pub trend: Option<&'a str>,
    pub user_chart: Option<&'a Chart>,
}

/// One reading. The published services only ever pass it on.
#[derive(Clone, Debug)]
pub struct Signal {
    pub action: String,
    pub risk: String,
    pub confidence: f64,
}

impl Engine {
    pub fn new(mode: Mode) -> Result<Self> {
        Ok(Self { mode })
    }
    /// The version a browser is told this engine scores with.
    pub fn scoring_version(&self) -> &'static str {
        SCORING_VERSION
    }
    /// The chart an asset is read from. Withheld.
    pub fn asset_chart(&self, _symbol: &str) -> Result<Chart> {
        Err(crate::withheld::error())
    }
    /// The assets the engine has a chart for: none in the public source.
    pub fn asset_symbols(&self) -> Vec<String> {
        Vec::new()
    }
    /// Scores a chart at a moment. Withheld.
    pub fn score_chart(
        &self,
        _coin: &str,
        _chart: &Chart,
        _at: DateTime<Utc>,
        _options: Options<'_>,
    ) -> Result<Signal> {
        Err(crate::withheld::error())
    }
}
