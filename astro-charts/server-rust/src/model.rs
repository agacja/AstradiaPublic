//! The types the service's own settings and account reads are written in.
//!
//! The types and values that belong to the trading worker (what it is sent
//! for an account, its limits, and how a risk tier becomes a size) are
//! WITHHELD FROM THE PUBLIC SOURCE (see [`crate::withheld`]).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Strategy {
    #[default]
    #[serde(rename = "revised")]
    Revised,
    #[serde(rename = "archived-daily-v1")]
    Archived,
    #[serde(rename = "website-backtest-v1")]
    Website,
}
impl Strategy {
    pub fn daily(self) -> bool {
        self != Self::Revised
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum Side {
    Long,
    Short,
}
impl Side {
    pub fn sign(self) -> f64 {
        if self == Self::Long { 1. } else { -1. }
    }
    pub fn buy(self) -> bool {
        self == Self::Long
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub coin: String,
    pub side: Side,
    pub size: f64,
    pub entry_price: f64,
    pub leverage: f64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sizing {
    pub budget: Option<f64>,
    pub default: Option<f64>,
    #[serde(default)]
    pub per_coin: BTreeMap<String, Option<f64>>,
}
impl Sizing {
    pub fn budget(&self) -> f64 {
        self.budget
            .filter(|v| v.is_finite() && *v > 0.)
            .unwrap_or(1.)
            .clamp(0.1, 1.)
    }
    pub fn allocation(&self, coin: &str) -> Option<f64> {
        self.per_coin
            .get(coin)
            .copied()
            .flatten()
            .or(self.default)
            .filter(|v| v.is_finite() && *v > 0.)
            .map(|v| v.clamp(0.02, 0.5))
    }
    pub fn key(&self, coin: &str) -> String {
        match self.allocation(coin) {
            Some(a) => format!("fixed-v1:{}:{a}", self.budget()),
            None => format!("auto:{}", self.budget()),
        }
    }
    pub fn validate(&self) -> bool {
        self.budget
            .is_none_or(|v| v.is_finite() && (0.1..=1.).contains(&v))
            && self
                .default
                .is_none_or(|v| v.is_finite() && (0.02..=0.5).contains(&v))
            && self.per_coin.len() <= 100
            && self.per_coin.iter().all(|(k, v)| {
                valid_coin(k) && v.is_none_or(|v| v.is_finite() && (0.02..=0.5).contains(&v))
            })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Selection {
    pub mode: Strategy,
    #[serde(default)]
    pub revision: String,
}
impl Default for Selection {
    fn default() -> Self {
        Self {
            mode: Strategy::Revised,
            revision: String::new(),
        }
    }
}
/// The most leverage any market lists (`maxLeverage` above this is refused).
pub const MAX_LEVERAGE: u32 = 100;
/// A leverage as the exchange's whole number: rounded like Math.round, and
/// kept within 0..=MAX_LEVERAGE, so a value from the exchange or a strategy
/// can never saturate the cast or wrap. Every value a market allows is
/// unchanged; callers that need at least 1 still say so.
pub fn whole_leverage(leverage: f64) -> u32 {
    let rounded = crate::ephemeris::round(leverage);
    if rounded >= 0. && rounded <= f64::from(MAX_LEVERAGE) {
        rounded as u32
    } else if rounded > f64::from(MAX_LEVERAGE) {
        MAX_LEVERAGE
    } else {
        0
    }
}
pub fn valid_coin(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'_' | b'-' | b'@'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leverage_is_a_whole_number_within_what_a_market_allows() {
        // Every leverage a market allows comes through as it was rounded before.
        for (leverage, whole) in [(1., 1), (2.4, 2), (2.5, 3), (3., 3), (50., 50), (100., 100)] {
            assert_eq!(whole_leverage(leverage), whole, "{leverage}");
        }
        // Below one stays below one, so callers that need at least one still
        // say so; nothing saturates or wraps at the far ends.
        assert_eq!(whole_leverage(0.3), 0);
        assert_eq!(whole_leverage(-5.), 0);
        assert_eq!(whole_leverage(f64::NAN), 0);
        assert_eq!(whole_leverage(f64::NEG_INFINITY), 0);
        assert_eq!(whole_leverage(100.6), MAX_LEVERAGE);
        assert_eq!(whole_leverage(1e12), MAX_LEVERAGE);
        assert_eq!(whole_leverage(f64::INFINITY), MAX_LEVERAGE);
    }
}
