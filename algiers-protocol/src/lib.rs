// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-protocol/src/lib.rs                       ║
// ║   Genesis Law Orchestrator — ties all three laws together.             ║
// ╚══════════════════════════════════════════════════════════════════════════╝

pub mod genesis;
pub mod consensus;
pub mod error;

pub use genesis::AlgiersGenesis;
pub use consensus::{AlgiersConsensus, StateTransition, TransitionResult};
pub use error::ProtocolError;
