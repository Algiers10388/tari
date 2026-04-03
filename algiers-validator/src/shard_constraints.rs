// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-validator/src/shard_constraints.rs        ║
// ║   Cerberus shard-committee enforcement: no single operator may hold    ║
// ║   more than 10% of a shard's committee seats.                          ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use crate::{error::ValidatorError, registry::EntityId, SHARD_CAP_PCT};

pub type ShardId = u64;
pub type NodeSlot = u32;

/// Result of attempting to assign a node to a shard committee.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShardConstraintResult {
    Assigned,
    Rejected { operator_pct: u64 },
}

/// Tracks the composition of each shard committee.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ShardCommittee {
    /// Maps shard_id → (entity_id → seat count)
    committee: HashMap<ShardId, HashMap<EntityId, NodeSlot>>,
    /// Maps shard_id → total seats filled
    totals: HashMap<ShardId, NodeSlot>,
}

impl ShardCommittee {
    pub fn new() -> Self {
        Self::default()
    }

    // ── Assignment ────────────────────────────────────────────────────────

    /// Attempt to seat `entity_id` in `shard_id`.
    ///
    /// Rejected if the entity would then exceed SHARD_CAP_PCT of the
    /// committee's total seats.
    pub fn try_assign(
        &mut self,
        shard_id: ShardId,
        entity_id: EntityId,
    ) -> Result<ShardConstraintResult, ValidatorError> {
        let total = *self.totals.get(&shard_id).unwrap_or(&0) + 1;
        let entity_seats = self
            .committee
            .get(&shard_id)
            .and_then(|m| m.get(&entity_id))
            .copied()
            .unwrap_or(0) + 1;

        // Check cap: entity would hold (entity_seats / total) * 100 percent
        let pct = (entity_seats as u64) * 100 / (total as u64).max(1);
        if pct > SHARD_CAP_PCT {
            return Ok(ShardConstraintResult::Rejected { operator_pct: pct });
        }

        // Commit the assignment
        *self.totals.entry(shard_id).or_insert(0) += 1;
        *self.committee
            .entry(shard_id)
            .or_default()
            .entry(entity_id)
            .or_insert(0) += 1;

        Ok(ShardConstraintResult::Assigned)
    }

    /// Remove a node from a shard committee (called on jail/deregister).
    pub fn remove(
        &mut self,
        shard_id: ShardId,
        entity_id: &EntityId,
    ) {
        if let Some(shard) = self.committee.get_mut(&shard_id) {
            if let Some(seats) = shard.get_mut(entity_id) {
                if *seats > 0 {
                    *seats -= 1;
                    *self.totals.entry(shard_id).or_insert(1) -= 1;
                }
            }
        }
    }

    /// Inspect the current share % of an entity in a shard.
    pub fn entity_shard_pct(&self, shard_id: ShardId, entity_id: &EntityId) -> u64 {
        let total = *self.totals.get(&shard_id).unwrap_or(&0) as u64;
        if total == 0 {
            return 0;
        }
        let seats = self
            .committee
            .get(&shard_id)
            .and_then(|m| m.get(entity_id))
            .copied()
            .unwrap_or(0) as u64;
        seats * 100 / total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eid(n: u8) -> EntityId { [n; 32] }

    #[test]
    fn single_entity_capped_per_shard() {
        let mut sc = ShardCommittee::new();
        // Fill 9 seats with 9 different entities
        for i in 1u8..=9 {
            assert_eq!(sc.try_assign(0, eid(i)).unwrap(), ShardConstraintResult::Assigned);
        }
        // Entity 0xFF now has 1 seat out of 10 = 10% — at cap.
        assert_eq!(sc.try_assign(0, eid(0xFF)).unwrap(), ShardConstraintResult::Assigned);
        // Second seat for 0xFF would be 2/11 ≈ 18% → rejected.
        let r = sc.try_assign(0, eid(0xFF)).unwrap();
        assert!(matches!(r, ShardConstraintResult::Rejected { .. }));
    }
}
