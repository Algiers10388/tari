// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-protocol/src/consensus.rs                 ║
// ║   The consensus integration layer — processes every StateTransition    ║
// ║   and enforces ALL three Algiers laws in one validation pass.          ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use serde::{Deserialize, Serialize};
use algiers_template::ownership_cap::ComplianceBundle;
use algiers_validator::registry::PublicKey;
use algiers_slashing::conditions::SlashingEvent;
use crate::{error::ProtocolError, genesis::AlgiersGenesis};

/// A state transition submitted to the Algiers consensus layer.
/// This wraps both normal transactions and validator lifecycle events.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StateTransition {
    /// A normal token transfer — must include a Law 1 compliance bundle.
    Transfer {
        sender: PublicKey,
        recipient: PublicKey,
        compliance: ComplianceBundle,
        epoch: u64,
    },

    /// A validator registration request.
    ValidatorRegister {
        public_key: PublicKey,
        entity_id: [u8; 32],
        deposit: u64,
        shard_id: u64,
        epoch: u64,
    },

    /// Evidence submission for slashing (double-sign, cap breach, liveness).
    SlashingReport {
        event: SlashingEvent,
        current_stake: u64,
        epoch: u64,
    },

    /// Base-layer epoch advance (emitted by merge-mining proxy).
    EpochAdvance {
        new_supply: u64,
        new_epoch: u64,
    },
}

/// The result returned by the consensus engine for each state transition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransitionResult {
    /// All laws satisfied — transaction is included in the next shard block.
    Accepted,
    /// The transition violates one or more Algiers laws.
    Rejected { reason: String },
    /// A slashing penalty was applied — includes how much was burned.
    Slashed { burned: u64, jailed: bool },
}

/// The Algiers Consensus Engine.
///
/// In production this is invoked by every Cerberus validator node during
/// the block-proposal and block-validation phases.  The engine is
/// deterministic: given the same genesis state and the same sequence of
/// transitions, every honest node produces the same result.
pub struct AlgiersConsensus {
    pub genesis: AlgiersGenesis,
}

impl AlgiersConsensus {
    pub fn new(genesis: AlgiersGenesis) -> Self {
        Self { genesis }
    }

    /// Process a single state transition.
    ///
    /// This is the single mandatory gate that ALL Cerberus state changes
    /// must pass through.  It enforces the Genesis Laws in order:
    ///   1. Law 1 — ZK Ownership Cap
    ///   2. Law 2 — Infrastructure Cap
    ///   3. Slashing (if evidence is submitted)
    pub fn process(
        &mut self,
        transition: StateTransition,
    ) -> Result<TransitionResult, ProtocolError> {
        match transition {
            // ── Transfer: enforce Law 1 ───────────────────────────────────
            StateTransition::Transfer { compliance, epoch, .. } => {
                match self.genesis.ownership_law.verify_transaction_compliance(
                    &compliance,
                    epoch,
                ) {
                    Ok(true) => Ok(TransitionResult::Accepted),
                    Ok(false) => Ok(TransitionResult::Rejected {
                        reason: "ZK range proof failed Law 1 ownership cap check".into(),
                    }),
                    Err(e) => Ok(TransitionResult::Rejected {
                        reason: format!("Law 1 error: {}", e),
                    }),
                }
            }

            // ── Validator Register: enforce Law 2 ─────────────────────────
            StateTransition::ValidatorRegister {
                public_key,
                entity_id,
                deposit,
                shard_id,
                epoch,
            } => {
                // Registry cap check
                let reg_result = self.genesis.validator_registry.register(
                    public_key,
                    entity_id,
                    deposit,
                    epoch,
                    &self.genesis.fee_schedule,
                );
                if let Err(e) = reg_result {
                    return Ok(TransitionResult::Rejected {
                        reason: format!("Law 2 registry: {}", e),
                    });
                }

                // Shard committee cap check
                let shard_result = self.genesis.shard_committee.try_assign(shard_id, entity_id)
                    .map_err(|e| ProtocolError::InfrastructureCapViolation(e.to_string()))?;

                use algiers_validator::ShardConstraintResult;
                match shard_result {
                    ShardConstraintResult::Assigned => Ok(TransitionResult::Accepted),
                    ShardConstraintResult::Rejected { operator_pct } => {
                        Ok(TransitionResult::Rejected {
                            reason: format!(
                                "Law 2 shard cap: operator would hold {}% of shard {}",
                                operator_pct, shard_id
                            ),
                        })
                    }
                }
            }

            // ── Slashing Report ───────────────────────────────────────────
            StateTransition::SlashingReport { event, current_stake, epoch } => {
                // Record into correlation tracker
                let entity_id = self
                    .genesis
                    .validator_registry
                    .get_node(&event.offender)
                    .map(|n| n.entity_id)
                    .unwrap_or([0u8; 32]);

                self.genesis.correlation_tracker.record_failure(
                    entity_id,
                    event.offender,
                    epoch,
                );

                // Compute base penalty
                let outcome = self.genesis.penalty_engine.apply(&event, current_stake)
                    .map_err(|e| ProtocolError::SlashingError(e.to_string()))?;

                // Apply correlation multiplier if this is a cluster event
                let multiplier = self.genesis.correlation_tracker.multiplier(&entity_id, epoch);
                let final_burn = outcome.burned.saturating_mul(multiplier);

                // Jail the node if warranted
                if outcome.jailed {
                    let _ = self.genesis.validator_registry.jail(&event.offender);
                }

                Ok(TransitionResult::Slashed {
                    burned: final_burn,
                    jailed: outcome.jailed,
                })
            }

            // ── Epoch Advance ─────────────────────────────────────────────
            StateTransition::EpochAdvance { new_supply, new_epoch } => {
                self.genesis.advance_epoch(new_supply, new_epoch)?;
                Ok(TransitionResult::Accepted)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use algiers_template::range_proof::AlgiersRangeProof;
    use algiers_slashing::conditions::SlashingCondition;

    fn bootstrap() -> AlgiersConsensus {
        let genesis = AlgiersGenesis::bootstrap(
            18_400_000_000_000u64,
            [0u8; 32],
            "algiers-testnet-1",
            100,
            1000,
        ).unwrap();
        AlgiersConsensus::new(genesis)
    }

    #[test]
    fn compliant_transfer_accepted() {
        let mut eng = bootstrap();
        let cap = eng.genesis.ownership_cap().unwrap();
        let proof = AlgiersRangeProof::generate(
            cap / 2,
            cap,
            &[0xABu8; 32],
            100,
        ).unwrap();
        let bundle = algiers_template::ownership_cap::ComplianceBundle {
            recipient_proof: proof,
            epoch: 100,
        };
        let result = eng.process(StateTransition::Transfer {
            sender: [1u8; 32],
            recipient: [2u8; 32],
            compliance: bundle,
            epoch: 100,
        }).unwrap();
        assert!(matches!(result, TransitionResult::Accepted));
    }

    #[test]
    fn double_sign_causes_full_burn() {
        let mut eng = bootstrap();
        let event = SlashingEvent::new(
            [1u8; 32],
            SlashingCondition::DoubleSigning,
            100,
            [0u8; 32],
        );
        let result = eng.process(StateTransition::SlashingReport {
            event,
            current_stake: 50_000,
            epoch: 100,
        }).unwrap();
        assert!(matches!(result, TransitionResult::Slashed { burned: 50_000, jailed: true }));
    }

    #[test]
    fn epoch_advance_accepted() {
        let mut eng = bootstrap();
        let result = eng.process(StateTransition::EpochAdvance {
            new_supply: 18_500_000_000_000u64,
            new_epoch: 101,
        }).unwrap();
        assert!(matches!(result, TransitionResult::Accepted));
        // Cap should have updated
        let new_cap = eng.genesis.ownership_cap().unwrap();
        assert_eq!(new_cap, 1_850_000_000_000u64);
    }
}
