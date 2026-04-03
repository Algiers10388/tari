// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-slashing/src/penalties.rs                 ║
// ║   Penalty Engine — maps SlashingCondition → concrete stake actions.    ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use serde::{Deserialize, Serialize};
use crate::conditions::{SlashingCondition, SlashingEvent};
use crate::error::SlashingError;

/// The outcome of applying a penalty to a validator's stake.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PenaltyOutcome {
    /// Amount of stake burned (sent to a provably-unspendable address).
    pub burned: u64,
    /// Whether the validator is permanently jailed.
    pub jailed: bool,
    /// Whether a network audit window is opened for the offender's entity.
    pub audit_triggered: bool,
    /// Remaining stake after penalty (0 if fully burned).
    pub remaining_stake: u64,
}

/// Applies Algiers slashing penalties according to the specification table:
///
/// | Condition        | Immediate Penalty | Network Consequence              |
/// |------------------|-------------------|----------------------------------|
/// | Double Signing   | Full Stake Burn   | Permanent Banishment (Jail)      |
/// | Cap Breach       | 50% Stake Burn    | Asset Freeze & Audit             |
/// | Liveness Failure | Gradual Bleed     | Node Removal after 48h           |
pub struct PenaltyEngine {
    /// Per-epoch bleed rate for liveness failures (basis points, 1/10000).
    /// Default: 100 bp = 1% per epoch.
    pub liveness_bleed_bps: u64,
}

impl Default for PenaltyEngine {
    fn default() -> Self {
        Self { liveness_bleed_bps: 100 }
    }
}

impl PenaltyEngine {
    /// Apply the penalty defined by `event` to a stake of `current_stake`.
    ///
    /// Returns `PenaltyOutcome` describing what was burned and the new state.
    pub fn apply(
        &self,
        event: &SlashingEvent,
        current_stake: u64,
    ) -> Result<PenaltyOutcome, SlashingError> {
        if current_stake == 0 {
            return Err(SlashingError::InsufficientStake);
        }

        let outcome = match &event.condition {
            // ── Double Signing — Absolute Slashing ────────────────────────
            // 100% of stake burned and validator permanently jailed.
            SlashingCondition::DoubleSigning => PenaltyOutcome {
                burned: current_stake,
                jailed: true,
                audit_triggered: false,
                remaining_stake: 0,
            },

            // ── Cap Breach — 50% + Audit ──────────────────────────────────
            // Half the stake is burned; the entity enters an audit window.
            SlashingCondition::CapBreach => {
                let burn = current_stake / 2;
                PenaltyOutcome {
                    burned: burn,
                    jailed: false,
                    audit_triggered: true,
                    remaining_stake: current_stake - burn,
                }
            }

            // ── Liveness Failure — Gradual Bleed ─────────────────────────
            // Each missed epoch bleeds `liveness_bleed_bps` of remaining stake.
            // Node is removed after accumulated bleed reaches 100%.
            SlashingCondition::LivenessFailure => {
                let bleed = (current_stake * self.liveness_bleed_bps)
                    .checked_div(10_000)
                    .ok_or(SlashingError::PenaltyOverflow)?;
                let bleed = bleed.max(1); // at least 1 atomic unit per epoch
                let remaining = current_stake.saturating_sub(bleed);
                let jailed = remaining == 0;
                PenaltyOutcome {
                    burned: bleed,
                    jailed,
                    audit_triggered: false,
                    remaining_stake: remaining,
                }
            }
        };

        Ok(outcome)
    }

    /// Convenience: compute total slash if `correlation_multiplier` correlated
    /// validators fail simultaneously (Ethereum-style 36-epoch window model).
    ///
    /// The multiplier is defined as:
    ///   multiplier = min(3, correlated_count / total_validators * 32)
    ///
    /// Applied to all individual burn amounts in the cluster.
    pub fn correlated_multiplier(correlated_count: u64, total_validators: u64) -> u64 {
        if total_validators == 0 {
            return 1;
        }
        let raw = (correlated_count * 32) / total_validators.max(1);
        raw.clamp(1, 3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conditions::SlashingCondition;

    fn dummy_event(condition: SlashingCondition) -> SlashingEvent {
        SlashingEvent::new([0u8; 32], condition, 1, [0u8; 32])
    }

    #[test]
    fn double_signing_burns_all() {
        let pe = PenaltyEngine::default();
        let out = pe.apply(&dummy_event(SlashingCondition::DoubleSigning), 10_000).unwrap();
        assert_eq!(out.burned, 10_000);
        assert_eq!(out.remaining_stake, 0);
        assert!(out.jailed);
    }

    #[test]
    fn cap_breach_burns_half() {
        let pe = PenaltyEngine::default();
        let out = pe.apply(&dummy_event(SlashingCondition::CapBreach), 10_000).unwrap();
        assert_eq!(out.burned, 5_000);
        assert_eq!(out.remaining_stake, 5_000);
        assert!(out.audit_triggered);
        assert!(!out.jailed);
    }

    #[test]
    fn liveness_bleeds_1pct() {
        let pe = PenaltyEngine::default(); // 100 bps = 1%
        let out = pe.apply(&dummy_event(SlashingCondition::LivenessFailure), 10_000).unwrap();
        assert_eq!(out.burned, 100);
        assert_eq!(out.remaining_stake, 9_900);
        assert!(!out.jailed);
    }

    #[test]
    fn correlation_multiplier_caps_at_3() {
        // If 50% of validators fail together → multiplier = min(3, 16) = 3
        assert_eq!(PenaltyEngine::correlated_multiplier(50, 100), 3);
        // If 1% fails → min(3, 0) = 1 (floored)
        assert_eq!(PenaltyEngine::correlated_multiplier(1, 100), 1);
    }
}
