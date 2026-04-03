// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-slashing/src/lib.rs                       ║
// ╚══════════════════════════════════════════════════════════════════════════╝

pub mod conditions;
pub mod penalties;
pub mod correlation;
pub mod error;

pub use conditions::{SlashingEvent, SlashingCondition};
pub use penalties::{PenaltyEngine, PenaltyOutcome};
pub use correlation::CorrelationTracker;
pub use error::SlashingError;
