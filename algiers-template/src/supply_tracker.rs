// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-template/src/supply_tracker.rs            ║
// ║   Tracks the public total supply used by the 10% cap calculation.      ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use serde::{Deserialize, Serialize};
use crate::error::AlgiersTemplateError;
use crate::OWNERSHIP_CAP_PCT;

/// Publicly-committed total supply value stored on the base layer.
/// This is NOT secret — every node can verify the supply independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplyTracker {
    /// Total circulating supply in atomic units (piconero for XMR,
    /// µTari for XTM).  Updated each block epoch from the base-layer
    /// consensus state.
    pub total_supply: u64,

    /// The epoch (block height) at which `total_supply` was last read.
    /// Proofs are only valid for the epoch in which they were generated.
    pub epoch: u64,
}

impl SupplyTracker {
    /// Construct a new tracker with a known supply at a given epoch.
    pub fn new(total_supply: u64, epoch: u64) -> Result<Self, AlgiersTemplateError> {
        if total_supply == 0 {
            return Err(AlgiersTemplateError::ZeroTotalSupply);
        }
        Ok(Self { total_supply, epoch })
    }

    /// Compute the absolute maximum balance any single account/UTXO
    /// may hold, enforcing the 10% Genesis Law.
    ///
    /// Returns an error only if overflow would occur (supply > u64::MAX / 10,
    /// which is impossible in practice for both XMR and XTM supplies).
    pub fn ownership_cap(&self) -> Result<u64, AlgiersTemplateError> {
        self.total_supply
            .checked_mul(OWNERSHIP_CAP_PCT)
            .and_then(|v| v.checked_div(100))
            .ok_or(AlgiersTemplateError::ArithmeticOverflow)
    }

    /// Returns true when `balance` is within the allowed cap.
    /// This is the PUBLIC check — the private check is done via ZK proof.
    pub fn is_within_cap(&self, balance: u64) -> Result<bool, AlgiersTemplateError> {
        Ok(balance <= self.ownership_cap()?)
    }

    /// Epoch advance — called when the base layer emits a new supply
    /// commitment.  Validators must not accept proofs referencing stale
    /// epochs beyond the `max_epoch_lag` window.
    pub fn advance(&mut self, new_supply: u64, new_epoch: u64) -> Result<(), AlgiersTemplateError> {
        if new_supply == 0 {
            return Err(AlgiersTemplateError::ZeroTotalSupply);
        }
        self.total_supply = new_supply;
        self.epoch = new_epoch;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_pct_cap_correct() {
        let tracker = SupplyTracker::new(18_400_000_000_000u64, 1).unwrap();
        let cap = tracker.ownership_cap().unwrap();
        assert_eq!(cap, 1_840_000_000_000u64); // exactly 10%
    }

    #[test]
    fn boundary_conditions() {
        let tracker = SupplyTracker::new(100, 1).unwrap();
        assert!(tracker.is_within_cap(10).unwrap());  // exactly at cap
        assert!(!tracker.is_within_cap(11).unwrap()); // one over
    }

    #[test]
    fn zero_supply_rejected() {
        assert!(SupplyTracker::new(0, 1).is_err());
    }
}
