//! Client order ids.
//!
//! Every order the service sends carries an id of sixteen random bytes, so
//! that an order whose outcome is unknown can be looked up again instead of
//! being sent twice.

#[derive(Clone)]
pub struct OrderIds;

impl OrderIds {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self)
    }
    /// For tests, where no order reaches the exchange.
    pub fn unlinked() -> Self {
        Self
    }
    /// A fresh id: `0x` and 32 hex digits.
    pub fn next(&self) -> String {
        format!("0x{}", uuid::Uuid::new_v4().simple())
    }
}
