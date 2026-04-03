// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-slashing/src/conditions.rs                ║
// ║   Defines the three primary slashing conditions from the Algiers spec. ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use serde::{Deserialize, Serialize};
use algiers_validator::registry::PublicKey;

/// Classification of a slashable offence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlashingCondition {
    /// Validator signed two conflicting block proposals for the same height.
    /// → Penalty: Full Stake Burn + Permanent Jail
    DoubleSigning,

    /// Validator included a Tx with an invalid ZK-range proof or is part of
    /// a Sybil cluster breaching the 10% infrastructure cap.
    /// → Penalty: 50% Stake Burn + Asset Freeze & Audit window
    CapBreach,

    /// Validator has been offline / non-responsive for > 48 hours.
    /// → Penalty: Gradual stake bleed until voluntary exit or removal
    LivenessFailure,
}

/// A submitted slashing event — analogous to an Ethereum attester slashing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlashingEvent {
    /// The offending validator's public key.
    pub offender: PublicKey,

    /// Which rule was broken.
    pub condition: SlashingCondition,

    /// Block height / epoch at which the offence was observed.
    pub epoch: u64,

    /// Cryptographic evidence hash (e.g. double-signed block headers).
    /// Not verified here — assumed pre-checked by Cerberus consensus layer.
    pub evidence_hash: [u8; 32],
}

impl SlashingEvent {
    pub fn new(
        offender: PublicKey,
        condition: SlashingCondition,
        epoch: u64,
        evidence_hash: [u8; 32],
    ) -> Self {
        Self { offender, condition, epoch, evidence_hash }
    }
}
