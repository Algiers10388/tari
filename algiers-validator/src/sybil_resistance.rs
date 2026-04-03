// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-validator/src/sybil_resistance.rs         ║
// ║   Exponential fee schedule — cost to register additional nodes scales  ║
// ║   steeply as an entity's share approaches the 10% ceiling.             ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use serde::{Deserialize, Serialize};
use crate::error::ValidatorError;
use crate::NODE_CAP_PCT;

/// Configuration for the exponential registration fee schedule.
///
/// Fee model:
///   base_deposit × multiplier^(entity_share_pct / step_pct)
///
/// Example with defaults (base=1000, multiplier=2, step=2):
///   0% share →  1 000 (base rate)
///   2% share →  2 000
///   4% share →  4 000
///   6% share →  8 000
///   8% share → 16 000
///  10% share → cap reached → registration denied
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeeSchedule {
    /// Minimum deposit required for an entity's first node (atomic units).
    pub base_deposit: u64,

    /// Doubling multiplier applied each `step_pct` percentage points.
    pub multiplier: u64,

    /// Percentage-point step at which the multiplier is applied.
    pub step_pct: u64,
}

impl Default for FeeSchedule {
    fn default() -> Self {
        Self {
            base_deposit: 1_000,
            multiplier: 2,
            step_pct: 2,
        }
    }
}

impl FeeSchedule {
    /// Compute the required deposit for the *next* node an entity wants to
    /// register, given how many active nodes it already has and the current
    /// total active validator count.
    ///
    /// Returns `Err(FeeOverflow)` only if the arithmetic would wrap u64,
    /// which in practice means the entity is already at the cap and the
    /// registration will be rejected by the registry before deposit check.
    pub fn required_deposit(
        &self,
        entity_active: u64,
        total_active: u64,
    ) -> Result<u64, ValidatorError> {
        if total_active == 0 {
            return Ok(self.base_deposit);
        }

        // Current % share of the entity
        let share_pct = entity_active * 100 / total_active;

        // How many doubling steps have we crossed?
        let steps = share_pct / self.step_pct.max(1);

        // 2^steps — use checked_pow to guard against overflow
        let factor = self.multiplier.checked_pow(steps as u32)
            .ok_or(ValidatorError::FeeOverflow)?;

        self.base_deposit
            .checked_mul(factor)
            .ok_or(ValidatorError::FeeOverflow)
    }

    /// Returns the percentage share at which an entity is barred from
    /// further registration (i.e. the NODE_CAP_PCT ceiling).
    pub fn hard_cap_pct(&self) -> u64 {
        NODE_CAP_PCT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fee_doubles_each_step() {
        let fs = FeeSchedule::default(); // base=1000, multiplier=2, step=2
        // 0 nodes out of 100 → 0% share → 0 steps → base
        assert_eq!(fs.required_deposit(0, 100).unwrap(), 1_000);
        // 2 nodes out of 100 → 2% → 1 step → 2 000
        assert_eq!(fs.required_deposit(2, 100).unwrap(), 2_000);
        // 4 nodes out of 100 → 4% → 2 steps → 4 000
        assert_eq!(fs.required_deposit(4, 100).unwrap(), 4_000);
        // 8 nodes out of 100 → 8% → 4 steps → 16 000
        assert_eq!(fs.required_deposit(8, 100).unwrap(), 16_000);
    }
}
