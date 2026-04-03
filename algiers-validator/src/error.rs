// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-validator/src/error.rs                    ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ValidatorError {
    #[error("Registration denied: entity already controls {current}% of the network (cap: {cap}%)")]
    NodeCapExceeded { current: u64, cap: u64 },

    #[error("Shard committee cap violated: operator would hold {pct}% of shard {shard_id}")]
    ShardCapViolated { shard_id: u64, pct: u64 },

    #[error("Unknown validator public key")]
    UnknownValidator,

    #[error("Insufficient registration deposit: required {required}, provided {provided}")]
    InsufficientDeposit { required: u64, provided: u64 },

    #[error("Entity linkage cycle detected — Sybil cluster suspected")]
    SybilCycleDetected,

    #[error("Arithmetic overflow in fee schedule calculation")]
    FeeOverflow,
}
