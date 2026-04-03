// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-validator/src/registry.rs                 ║
// ║   Validator Node registration, linked-entity tracking, and cap check.  ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use crate::{error::ValidatorError, NODE_CAP_PCT};

/// A 32-byte public key identifying a validator node.
pub type PublicKey = [u8; 32];

/// An opaque entity ID that links multiple public keys to the same operator.
/// Derived from the registration deposit address (hashed on-chain).
pub type EntityId = [u8; 32];

/// Current registration state of a validator node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegistrationStatus {
    Active,
    Jailed,
    Deregistered,
}

/// On-chain record for a single validator node.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidatorNode {
    pub public_key: PublicKey,
    pub entity_id: EntityId,
    pub deposit: u64,
    pub status: RegistrationStatus,
    pub registered_at_epoch: u64,
}

/// The base-layer Validator Node Registry.
///
/// Invariants enforced by this struct:
///   - No single `EntityId` may be associated with > 10% of active nodes.
///   - Registration deposits scale exponentially as an entity approaches
///     the cap (see `sybil_resistance::FeeSchedule`).
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ValidatorRegistry {
    /// All known nodes indexed by public key.
    nodes: HashMap<PublicKey, ValidatorNode>,

    /// Maps each EntityId to the list of public keys it controls.
    entity_index: HashMap<EntityId, Vec<PublicKey>>,
}

impl ValidatorRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    // ── Registration ──────────────────────────────────────────────────────

    /// Attempt to register a new validator node.
    ///
    /// Steps:
    ///   1. Count how many active nodes `entity_id` currently controls.
    ///   2. Compute what percentage that would become after registration.
    ///   3. Reject if > 10%.
    ///   4. Verify the deposit meets the escalating fee schedule.
    ///   5. Insert the node record.
    pub fn register(
        &mut self,
        public_key: PublicKey,
        entity_id: EntityId,
        deposit: u64,
        epoch: u64,
        fee_schedule: &crate::FeeSchedule,
    ) -> Result<(), ValidatorError> {
        let total_active = self.active_count();
        let entity_active = self.entity_active_count(&entity_id);

        // ── Cap check ─────────────────────────────────────────────────────
        // After registration the entity would have (entity_active + 1) nodes.
        // The new total would be (total_active + 1).
        // Percentage = (entity_active + 1) * 100 / (total_active + 1)
        let new_entity_count = entity_active + 1;
        let new_total = total_active + 1;
        let new_pct = new_entity_count * 100 / new_total.max(1);

        if new_pct > NODE_CAP_PCT {
            return Err(ValidatorError::NodeCapExceeded {
                current: new_pct,
                cap: NODE_CAP_PCT,
            });
        }

        // ── Fee check ─────────────────────────────────────────────────────
        let required = fee_schedule.required_deposit(entity_active, total_active)?;
        if deposit < required {
            return Err(ValidatorError::InsufficientDeposit { required, provided: deposit });
        }

        // ── Insert ────────────────────────────────────────────────────────
        let node = ValidatorNode {
            public_key,
            entity_id,
            deposit,
            status: RegistrationStatus::Active,
            registered_at_epoch: epoch,
        };
        self.nodes.insert(public_key, node);
        self.entity_index
            .entry(entity_id)
            .or_default()
            .push(public_key);

        Ok(())
    }

    // ── Jailing (used by slashing module) ─────────────────────────────────

    /// Jail a node — it remains in the registry (for audit) but is excluded
    /// from all active validator counts and shard assignments.
    pub fn jail(&mut self, public_key: &PublicKey) -> Result<(), ValidatorError> {
        let node = self.nodes.get_mut(public_key)
            .ok_or(ValidatorError::UnknownValidator)?;
        node.status = RegistrationStatus::Jailed;
        Ok(())
    }

    /// Permanently remove a node after slashing deposit confiscation.
    pub fn deregister(&mut self, public_key: &PublicKey) -> Result<u64, ValidatorError> {
        let node = self.nodes.get_mut(public_key)
            .ok_or(ValidatorError::UnknownValidator)?;
        let deposit = node.deposit;
        node.deposit = 0;
        node.status = RegistrationStatus::Deregistered;
        Ok(deposit)
    }

    // ── Queries ───────────────────────────────────────────────────────────

    pub fn active_count(&self) -> u64 {
        self.nodes.values()
            .filter(|n| n.status == RegistrationStatus::Active)
            .count() as u64
    }

    pub fn entity_active_count(&self, entity_id: &EntityId) -> u64 {
        self.entity_index
            .get(entity_id)
            .map(|keys| {
                keys.iter()
                    .filter(|k| {
                        self.nodes.get(k)
                            .map(|n| n.status == RegistrationStatus::Active)
                            .unwrap_or(false)
                    })
                    .count() as u64
            })
            .unwrap_or(0)
    }

    pub fn entity_share_pct(&self, entity_id: &EntityId) -> u64 {
        let total = self.active_count();
        if total == 0 {
            return 0;
        }
        self.entity_active_count(entity_id) * 100 / total
    }

    pub fn get_node(&self, public_key: &PublicKey) -> Option<&ValidatorNode> {
        self.nodes.get(public_key)
    }

    /// Returns all active nodes controlled by a given entity — used by
    /// the slashing module for Sybil-cluster confiscation.
    pub fn entity_nodes(&self, entity_id: &EntityId) -> Vec<&ValidatorNode> {
        self.entity_index
            .get(entity_id)
            .map(|keys| {
                keys.iter()
                    .filter_map(|k| self.nodes.get(k))
                    .filter(|n| n.status == RegistrationStatus::Active)
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sybil_resistance::FeeSchedule;

    fn pk(n: u8) -> PublicKey { [n; 32] }
    fn eid(n: u8) -> EntityId { [n; 32] }
    fn fee() -> FeeSchedule { FeeSchedule::default() }

    #[test]
    fn single_entity_capped_at_10pct() {
        let mut reg = ValidatorRegistry::new();
        // Register 9 nodes from different entities to create a base of 9 active
        for i in 1u8..=9 {
            reg.register(pk(i), eid(i), 0, 1, &fee()).unwrap();
        }
        // Register the first node from entity 0xFF
        reg.register(pk(0xA0), eid(0xFF), 0, 1, &fee()).unwrap();
        // Now 10 active nodes; entity 0xFF has 1 = 10% — exactly at cap.
        // Trying to add a second node for 0xFF would be 2/11 ≈ 18% → denied.
        let result = reg.register(pk(0xA1), eid(0xFF), 0, 1, &fee());
        assert!(matches!(result, Err(ValidatorError::NodeCapExceeded { .. })));
    }

    #[test]
    fn jail_excludes_from_active_count() {
        let mut reg = ValidatorRegistry::new();
        reg.register(pk(1), eid(1), 100, 1, &fee()).unwrap();
        assert_eq!(reg.active_count(), 1);
        reg.jail(&pk(1)).unwrap();
        assert_eq!(reg.active_count(), 0);
    }
}
