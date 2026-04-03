// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-slashing/src/error.rs                     ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use thiserror::Error;

#[derive(Debug, Error)]
pub enum SlashingError {
    #[error("Validator not found in registry")]
    ValidatorNotFound,

    #[error("Penalty arithmetic overflow")]
    PenaltyOverflow,

    #[error("Evidence already processed for this epoch")]
    DuplicateEvidence,

    #[error("Insufficient stake balance to apply penalty")]
    InsufficientStake,
}
