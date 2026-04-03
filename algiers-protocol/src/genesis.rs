// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-protocol/src/genesis.rs                   ║
// ║   Genesis Law registration — the immutable seed of the sidechain.     ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use serde::{Deserialize, Serialize};
use algiers_template::AlgiersLaw;
use algiers_validator::{ValidatorRegistry, FeeSchedule, ShardCommittee};
use algiers_slashing::{CorrelationTracker, PenaltyEngine};
use crate::error::ProtocolError;

/// The complete genesis state of the Algiers Protocol.
///
/// Once deployed on the Tari base layer, the fields `ownership_law`,
/// `fee_schedule`, and `penalty_engine` are **immutable** — changing them
/// requires 100% network consensus (Hard-Coded Immutability rule from spec).
#[derive(Debug, Serialize, Deserialize)]
pub struct AlgiersGenesis {
    // ── Law 1: Ownership Cap ──────────────────────────────────────────────
    pub ownership_law: AlgiersLaw,

    // ── Law 2: Validator Infrastructure ──────────────────────────────────
    pub validator_registry: ValidatorRegistry,
    pub shard_committee: ShardCommittee,
    pub fee_schedule: FeeSchedule,

    // ── Slashing Engine ───────────────────────────────────────────────────
    pub penalty_engine: PenaltyEngine,
    pub correlation_tracker: CorrelationTracker,

    // ── Metadata ──────────────────────────────────────────────────────────
    /// Hash of the genesis block on the Minotari base layer.
    pub genesis_block_hash: [u8; 32],
    /// Human-readable chain identifier.
    pub chain_id: String,
    /// Epoch at which the Algiers laws became active.
    pub activation_epoch: u64,
}

impl AlgiersGenesis {
    /// Bootstrap the Algiers Protocol at genesis.
    ///
    /// `initial_supply` — total XTR-A minted at genesis (from XMR/XTM burns).
    /// `genesis_block_hash` — the base-layer block this sidechain anchors to.
    pub fn bootstrap(
        initial_supply: u64,
        genesis_block_hash: [u8; 32],
        chain_id: impl Into<String>,
        activation_epoch: u64,
        total_expected_validators: u64,
    ) -> Result<Self, ProtocolError> {
        let ownership_law = AlgiersLaw::new(initial_supply, activation_epoch)
            .map_err(|e| ProtocolError::OwnershipCapViolation(e.to_string()))?;

        Ok(Self {
            ownership_law,
            validator_registry: ValidatorRegistry::new(),
            shard_committee: ShardCommittee::new(),
            fee_schedule: FeeSchedule::default(),
            penalty_engine: PenaltyEngine::default(),
            correlation_tracker: CorrelationTracker::new(total_expected_validators),
            genesis_block_hash,
            chain_id: chain_id.into(),
            activation_epoch,
        })
    }

    /// Current ownership cap in atomic units.
    pub fn ownership_cap(&self) -> Result<u64, ProtocolError> {
        self.ownership_law
            .current_cap()
            .map_err(|e| ProtocolError::OwnershipCapViolation(e.to_string()))
    }

    /// Advance the epoch — called once per base-layer block.
    pub fn advance_epoch(
        &mut self,
        new_supply: u64,
        new_epoch: u64,
    ) -> Result<(), ProtocolError> {
        self.ownership_law
            .advance_epoch(new_supply, new_epoch)
            .map_err(|e| ProtocolError::OwnershipCapViolation(e.to_string()))
    }
}
