// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-template/src/lib.rs                        ║
// ║   Law 1: 10% Ownership Cap                                              ║
// ║   Author : Brian Algiers  © 2026  S.I.Mon.Sys.  All rights reserved.   ║
// ╚══════════════════════════════════════════════════════════════════════════╝

pub mod ownership_cap;
pub mod range_proof;
pub mod supply_tracker;
pub mod error;

pub use ownership_cap::AlgiersLaw;
pub use range_proof::{AlgiersRangeProof, RangeProofResult};
pub use supply_tracker::SupplyTracker;
pub use error::AlgiersTemplateError;

/// The enforced ownership cap expressed as an integer percentage.
/// Hard-coded to 10 — this value **cannot** be changed without a
/// unanimous network hard-fork (Genesis Law immutability).
pub const OWNERSHIP_CAP_PCT: u64 = 10;

/// Scale factor used when expressing ratio calculations as fixed-point
/// integers to avoid floating-point in consensus-critical code.
pub const SCALE: u64 = 1_000_000;
