// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-template/src/error.rs                     ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AlgiersTemplateError {
    #[error("Ownership cap violation: new balance would exceed 10% of total supply")]
    OwnershipCapViolation,

    #[error("Range proof verification failed: commitment does not satisfy 0 ≤ B ≤ cap")]
    RangeProofInvalid,

    #[error("Supply value is zero — cannot compute 10% threshold")]
    ZeroTotalSupply,

    #[error("Commitment serialisation error: {0}")]
    CommitmentSerialisation(String),

    #[error("Proof generation error: {0}")]
    ProofGeneration(String),

    #[error("Arithmetic overflow when computing ownership cap")]
    ArithmeticOverflow,
}
