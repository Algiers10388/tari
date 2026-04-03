// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-template/src/ownership_cap.rs             ║
// ║   Tari DAN Template  —  the "Genesis Law" smart contract               ║
// ║   Invoked on EVERY state transition by the Cerberus engine.            ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use serde::{Deserialize, Serialize};
use crate::{
    error::AlgiersTemplateError,
    range_proof::{AlgiersRangeProof, RangeProofResult},
    supply_tracker::SupplyTracker,
    OWNERSHIP_CAP_PCT,
};

/// The on-chain state stored by the Algiers template.
/// Registered once at genesis; immutable without 100% consensus hard-fork.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlgiersLaw {
    /// Real-time supply tracker (updated each epoch from base-layer).
    pub supply: SupplyTracker,

    /// Maximum ownership ratio as an integer percentage.
    /// Genesis-hardcoded to 10.  Changing this requires unanimous
    /// network hard-fork — no governance vote can override it.
    pub max_ownership_pct: u64,

    /// Total number of compliance checks performed since genesis.
    pub checks_performed: u64,

    /// Total number of violations caught (for on-chain audit trail).
    pub violations_caught: u64,
}

/// A single transaction's compliance evidence bundle.
/// Submitted by the sender alongside the normal transaction data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceBundle {
    /// ZK range proof that the recipient's post-tx balance ≤ cap.
    pub recipient_proof: AlgiersRangeProof,
    /// The epoch for which this bundle is valid.
    pub epoch: u64,
}

impl AlgiersLaw {
    // ── Constructor (called once at template deployment / genesis) ─────────

    pub fn new(total_supply: u64, genesis_epoch: u64) -> Result<Self, AlgiersTemplateError> {
        Ok(Self {
            supply: SupplyTracker::new(total_supply, genesis_epoch)?,
            max_ownership_pct: OWNERSHIP_CAP_PCT,
            checks_performed: 0,
            violations_caught: 0,
        })
    }

    // ── Core validation entry-point (called by Cerberus on every tx) ───────

    /// Verify that a transaction is compliant with the Algiers 10% Law.
    ///
    /// The validator:
    ///   1. Recomputes the ownership cap from current supply.
    ///   2. Checks proof epoch freshness (must match current epoch ± 1).
    ///   3. Verifies the Bulletproofs+ range proof.
    ///   4. Returns `Ok(true)` if compliant, `Err(...)` if not.
    ///
    /// Validators NEVER learn the actual balance of the recipient —
    /// they only receive a True/False from the ZK circuit.
    pub fn verify_transaction_compliance(
        &mut self,
        bundle: &ComplianceBundle,
        current_epoch: u64,
    ) -> Result<bool, AlgiersTemplateError> {
        self.checks_performed += 1;

        // ── 1. Epoch freshness check ──────────────────────────────────────
        // Accept proofs from the current epoch or the immediately preceding
        // one (to tolerate minor propagation delays).
        let min_epoch = current_epoch.saturating_sub(1);
        if bundle.epoch < min_epoch || bundle.epoch > current_epoch {
            self.violations_caught += 1;
            return Ok(false); // Stale or future proof
        }

        // ── 2. Recompute cap from public supply ───────────────────────────
        let cap = self.supply.ownership_cap()?;

        // ── 3. Confirm proof's declared upper_bound matches our computed cap
        if bundle.recipient_proof.upper_bound != cap {
            self.violations_caught += 1;
            return Err(AlgiersTemplateError::RangeProofInvalid);
        }

        // ── 4. Bulletproofs+ verification ─────────────────────────────────
        // The verifier sees only the commitment and a True/False.
        match bundle.recipient_proof.verify()? {
            RangeProofResult::Valid => Ok(true),
            RangeProofResult::Invalid => {
                self.violations_caught += 1;
                Err(AlgiersTemplateError::OwnershipCapViolation)
            }
        }
    }

    // ── Epoch advance (called by base-layer oracle each block epoch) ───────

    /// Update the tracked supply value.  Validators who refuse to advance
    /// their epoch will produce stale proofs that other validators reject.
    pub fn advance_epoch(
        &mut self,
        new_supply: u64,
        new_epoch: u64,
    ) -> Result<(), AlgiersTemplateError> {
        self.supply.advance(new_supply, new_epoch)
    }

    // ── State inspection helpers ───────────────────────────────────────────

    /// Current maximum balance any account may hold (in atomic units).
    pub fn current_cap(&self) -> Result<u64, AlgiersTemplateError> {
        self.supply.ownership_cap()
    }

    /// Compliance statistics for on-chain audit.
    pub fn audit_stats(&self) -> AuditStats {
        AuditStats {
            checks: self.checks_performed,
            violations: self.violations_caught,
            current_cap_pct: self.max_ownership_pct,
            current_epoch: self.supply.epoch,
        }
    }
}

/// On-chain statistics emitted by the template for transparency.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditStats {
    pub checks: u64,
    pub violations: u64,
    pub current_cap_pct: u64,
    pub current_epoch: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::range_proof::AlgiersRangeProof;

    fn make_law() -> AlgiersLaw {
        AlgiersLaw::new(18_400_000_000_000u64, 100).unwrap()
    }

    fn dummy_blinding() -> [u8; 32] {
        [0xABu8; 32]
    }

    #[test]
    fn compliant_tx_passes() {
        let mut law = make_law();
        let cap = law.current_cap().unwrap();
        let balance = cap / 2; // 5% — safely under cap
        let proof =
            AlgiersRangeProof::generate(balance, cap, &dummy_blinding(), 100).unwrap();
        let bundle = ComplianceBundle { recipient_proof: proof, epoch: 100 };
        assert!(law.verify_transaction_compliance(&bundle, 100).unwrap());
        assert_eq!(law.checks_performed, 1);
        assert_eq!(law.violations_caught, 0);
    }

    #[test]
    fn stale_epoch_rejected() {
        let mut law = make_law();
        let cap = law.current_cap().unwrap();
        let proof = AlgiersRangeProof::generate(1000, cap, &dummy_blinding(), 50).unwrap();
        let bundle = ComplianceBundle { recipient_proof: proof, epoch: 50 };
        // Current epoch is 100 — epoch 50 is too old
        let result = law.verify_transaction_compliance(&bundle, 100).unwrap();
        assert!(!result);
        assert_eq!(law.violations_caught, 1);
    }

    #[test]
    fn wrong_cap_in_proof_rejected() {
        let mut law = make_law();
        let fake_cap = 999_999_999_999u64; // not the real cap
        let proof = AlgiersRangeProof::generate(100, fake_cap, &dummy_blinding(), 100).unwrap();
        let bundle = ComplianceBundle { recipient_proof: proof, epoch: 100 };
        assert!(law.verify_transaction_compliance(&bundle, 100).is_err());
    }
}
