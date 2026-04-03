// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-validator/src/lib.rs                      ║
// ║   Law 2: 10% Validator Node Infrastructure Cap                         ║
// ╚══════════════════════════════════════════════════════════════════════════╝

pub mod registry;
pub mod sybil_resistance;
pub mod shard_constraints;
pub mod error;

pub use registry::{ValidatorRegistry, ValidatorNode, RegistrationStatus};
pub use sybil_resistance::FeeSchedule;
pub use shard_constraints::{ShardCommittee, ShardConstraintResult};
pub use error::ValidatorError;

/// Hard cap: a single linked entity may not control more than this
/// percentage of the active validator set.  Genesis Law — immutable.
pub const NODE_CAP_PCT: u64 = 10;

/// Maximum share of any *shard committee* a single operator may hold.
pub const SHARD_CAP_PCT: u64 = 10;
