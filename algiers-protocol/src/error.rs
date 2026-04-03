// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-protocol/src/error.rs                     ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("Law 1 violation — ownership cap exceeded: {0}")]
    OwnershipCapViolation(String),

    #[error("Law 2 violation — infrastructure cap exceeded: {0}")]
    InfrastructureCapViolation(String),

    #[error("Slashing execution error: {0}")]
    SlashingError(String),

    #[error("Genesis has not been initialised")]
    GenesisNotInitialised,

    #[error("State transition serialisation error: {0}")]
    SerialisationError(String),
}
