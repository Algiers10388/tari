// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-slashing/src/correlation.rs               ║
// ║   Correlated Malfeasance Tracker                                       ║
// ║   Detects when multiple nodes of the same linked entity fail together. ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use algiers_validator::registry::{EntityId, PublicKey};

/// How many recent epochs to consider when evaluating correlated failure.
/// Analogous to Ethereum's 36-day (~8192 epoch) correlation window.
const CORRELATION_WINDOW_EPOCHS: u64 = 8_192;

/// A recorded failure for one node within the correlation window.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct FailureRecord {
    pub key: PublicKey,
    pub epoch: u64,
}

/// Tracks recent failures per entity and triggers the Correlation Multiplier
/// from the Algiers penalty specification.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct CorrelationTracker {
    /// entity_id → list of failure records within the tracking window
    failures: HashMap<EntityId, Vec<FailureRecord>>,
    /// Total active validators at last update (needed for multiplier calc).
    pub total_validators: u64,
}

impl CorrelationTracker {
    pub fn new(total_validators: u64) -> Self {
        Self {
            failures: HashMap::new(),
            total_validators,
        }
    }

    /// Record a failure event for a node belonging to `entity_id` at `epoch`.
    pub fn record_failure(
        &mut self,
        entity_id: EntityId,
        key: PublicKey,
        epoch: u64,
    ) {
        let records = self.failures.entry(entity_id).or_default();
        records.push(FailureRecord { key, epoch });
        // Prune records outside the correlation window
        let cutoff = epoch.saturating_sub(CORRELATION_WINDOW_EPOCHS);
        records.retain(|r| r.epoch >= cutoff);
    }

    /// Returns the number of correlated failures for an entity in the window.
    pub fn correlated_count(&self, entity_id: &EntityId, current_epoch: u64) -> u64 {
        let cutoff = current_epoch.saturating_sub(CORRELATION_WINDOW_EPOCHS);
        self.failures
            .get(entity_id)
            .map(|recs| recs.iter().filter(|r| r.epoch >= cutoff).count() as u64)
            .unwrap_or(0)
    }

    /// Compute the penalty multiplier for `entity_id` given recent failures.
    ///
    /// Returns a value in [1, 3] per the Algiers specification.
    pub fn multiplier(&self, entity_id: &EntityId, current_epoch: u64) -> u64 {
        let count = self.correlated_count(entity_id, current_epoch);
        crate::penalties::PenaltyEngine::correlated_multiplier(count, self.total_validators)
    }

    /// Returns true if this entity is considered a correlated-failure cluster
    /// (≥ 2 nodes failed within the window).
    pub fn is_cluster(&self, entity_id: &EntityId, current_epoch: u64) -> bool {
        self.correlated_count(entity_id, current_epoch) >= 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::penalties::PenaltyEngine;

    fn eid() -> EntityId { [0xBBu8; 32] }
    fn pk(n: u8) -> PublicKey { [n; 32] }

    #[test]
    fn single_failure_not_a_cluster() {
        let mut ct = CorrelationTracker::new(100);
        ct.record_failure(eid(), pk(1), 500);
        assert!(!ct.is_cluster(&eid(), 500));
    }

    #[test]
    fn two_failures_is_a_cluster() {
        let mut ct = CorrelationTracker::new(100);
        ct.record_failure(eid(), pk(1), 500);
        ct.record_failure(eid(), pk(2), 501);
        assert!(ct.is_cluster(&eid(), 501));
    }

    #[test]
    fn old_failures_pruned() {
        let mut ct = CorrelationTracker::new(100);
        ct.record_failure(eid(), pk(1), 100);
        ct.record_failure(eid(), pk(2), 101);
        // Advance epoch well beyond the window
        let future_epoch = 100 + CORRELATION_WINDOW_EPOCHS + 1000;
        assert!(!ct.is_cluster(&eid(), future_epoch));
    }
}
