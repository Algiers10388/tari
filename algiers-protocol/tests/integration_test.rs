// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — tests/integration_test.rs                        ║
// ║   End-to-end integration tests across all three Genesis Laws.         ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use algiers_protocol::{
    consensus::{AlgiersConsensus, StateTransition, TransitionResult},
    genesis::AlgiersGenesis,
};
use algiers_template::{
    ownership_cap::ComplianceBundle,
    range_proof::AlgiersRangeProof,
};
use algiers_slashing::conditions::{SlashingCondition, SlashingEvent};

/// Create a fresh genesis engine for each test at 18.4M XMR supply.
fn make_engine() -> AlgiersConsensus {
    let genesis = AlgiersGenesis::bootstrap(
        18_400_000_000_000u64,
        [0xCAu8; 32],
        "algiers-inttest",
        100,
        200,
    )
    .expect("genesis bootstrap");
    AlgiersConsensus::new(genesis)
}

// ─── Law 1: Ownership Cap ────────────────────────────────────────────────────

#[test]
fn law1_compliant_transfer_below_cap_accepted() {
    let mut eng = make_engine();
    let cap = eng.genesis.ownership_cap().unwrap();

    // balance = 5% of supply (well inside 10% cap)
    let balance = cap / 2;
    let proof = AlgiersRangeProof::generate(balance, cap, &[0x11u8; 32], 100).unwrap();
    let bundle = ComplianceBundle { recipient_proof: proof, epoch: 100 };

    let result = eng.process(StateTransition::Transfer {
        sender: [0u8; 32],
        recipient: [1u8; 32],
        compliance: bundle,
        epoch: 100,
    }).unwrap();

    assert!(
        matches!(result, TransitionResult::Accepted),
        "Expected Accepted, got {:?}", result
    );
}

#[test]
fn law1_exactly_at_cap_accepted() {
    let mut eng = make_engine();
    let cap = eng.genesis.ownership_cap().unwrap();

    let proof = AlgiersRangeProof::generate(cap, cap, &[0x22u8; 32], 100).unwrap();
    let bundle = ComplianceBundle { recipient_proof: proof, epoch: 100 };

    let result = eng.process(StateTransition::Transfer {
        sender: [0u8; 32],
        recipient: [1u8; 32],
        compliance: bundle,
        epoch: 100,
    }).unwrap();

    assert!(matches!(result, TransitionResult::Accepted));
}

#[test]
fn law1_over_cap_rejected_at_proof_generation() {
    let cap: u64 = 18_400_000_000_000u64 / 10;
    // Attempting to generate proof for balance > cap must fail
    let result = AlgiersRangeProof::generate(cap + 1, cap, &[0x33u8; 32], 100);
    assert!(result.is_err(), "Should have failed — balance exceeds cap");
}

#[test]
fn law1_stale_epoch_rejected() {
    let mut eng = make_engine();
    let cap = eng.genesis.ownership_cap().unwrap();

    // Proof from epoch 50, submitting at epoch 100 (stale by >1)
    let proof = AlgiersRangeProof::generate(cap / 2, cap, &[0x44u8; 32], 50).unwrap();
    let bundle = ComplianceBundle { recipient_proof: proof, epoch: 50 };

    let result = eng.process(StateTransition::Transfer {
        sender: [0u8; 32],
        recipient: [1u8; 32],
        compliance: bundle,
        epoch: 100,
    }).unwrap();

    assert!(
        matches!(result, TransitionResult::Rejected { .. }),
        "Expected Rejected for stale epoch, got {:?}", result
    );
}

// ─── Law 2: Infrastructure Cap ───────────────────────────────────────────────

#[test]
fn law2_validator_register_accepted() {
    let mut eng = make_engine();

    let result = eng.process(StateTransition::ValidatorRegister {
        public_key: [10u8; 32],
        entity_id: [0xAAu8; 32],
        deposit: 2000,
        shard_id: 0,
        epoch: 100,
    }).unwrap();

    assert!(
        matches!(result, TransitionResult::Accepted),
        "Expected Accepted, got {:?}", result
    );
}

#[test]
fn law2_entity_capped_at_10_pct() {
    let mut eng = make_engine();
    let entity_id = [0xBBu8; 32];

    // Register 20 nodes for one entity (10% of 200 = 20).
    // The 20th node should still be accepted (exactly 10%), 
    // but the 21st should be rejected.
    for i in 0u8..20 {
        let mut pk = [0u8; 32];
        pk[0] = i;
        let r = eng.process(StateTransition::ValidatorRegister {
            public_key: pk,
            entity_id,
            deposit: 100_000,
            shard_id: i as u64 % 4,
            epoch: 100,
        }).unwrap();
        assert!(
            matches!(r, TransitionResult::Accepted),
            "Node {} should have been accepted, got {:?}", i, r
        );
    }

    // 21st node — should exceed the 10% cap
    let mut pk21 = [0u8; 32];
    pk21[0] = 20;
    let r21 = eng.process(StateTransition::ValidatorRegister {
        public_key: pk21,
        entity_id,
        deposit: 1_000_000,
        shard_id: 0,
        epoch: 100,
    }).unwrap();
    assert!(
        matches!(r21, TransitionResult::Rejected { .. }),
        "21st node should be rejected, got {:?}", r21
    );
}

// ─── Slashing ────────────────────────────────────────────────────────────────

#[test]
fn slashing_double_sign_full_burn() {
    let mut eng = make_engine();
    let event = SlashingEvent::new(
        [5u8; 32],
        SlashingCondition::DoubleSigning,
        100,
        [0xFFu8; 32],
    );

    let result = eng.process(StateTransition::SlashingReport {
        event,
        current_stake: 100_000,
        epoch: 100,
    }).unwrap();

    match result {
        TransitionResult::Slashed { burned, jailed } => {
            assert_eq!(burned, 100_000, "DoubleSigning must burn 100%");
            assert!(jailed, "DoubleSigning must jail");
        }
        other => panic!("Expected Slashed, got {:?}", other),
    }
}

#[test]
fn slashing_cap_breach_half_burn_and_audit() {
    let mut eng = make_engine();
    let event = SlashingEvent::new(
        [6u8; 32],
        SlashingCondition::CapBreach,
        100,
        [0xEEu8; 32],
    );

    let result = eng.process(StateTransition::SlashingReport {
        event,
        current_stake: 80_000,
        epoch: 100,
    }).unwrap();

    match result {
        TransitionResult::Slashed { burned, jailed: false } => {
            // 50% of 80_000 = 40_000
            assert_eq!(burned, 40_000, "CapBreach must burn 50%");
        }
        other => panic!("Expected non-jailed slash for cap breach, got {:?}", other),
    }
}

#[test]
fn slashing_liveness_bleeds_1pct() {
    let mut eng = make_engine();
    let event = SlashingEvent::new(
        [7u8; 32],
        SlashingCondition::LivenessFailure,
        100,
        [0xDDu8; 32],
    );

    let result = eng.process(StateTransition::SlashingReport {
        event,
        current_stake: 10_000,
        epoch: 100,
    }).unwrap();

    match result {
        TransitionResult::Slashed { burned, .. } => {
            // 1% of 10_000 = 100
            assert_eq!(burned, 100, "LivenessFailure bleeds 1%");
        }
        other => panic!("Expected Slashed for liveness failure, got {:?}", other),
    }
}

// ─── Epoch Advance ───────────────────────────────────────────────────────────

#[test]
fn epoch_advance_updates_cap() {
    let mut eng = make_engine();
    let old_cap = eng.genesis.ownership_cap().unwrap();

    // Advance epoch with a slightly higher supply (simulate block reward)
    let new_supply = 18_500_000_000_000u64;
    let result = eng.process(StateTransition::EpochAdvance {
        new_supply,
        new_epoch: 101,
    }).unwrap();
    assert!(matches!(result, TransitionResult::Accepted));

    let new_cap = eng.genesis.ownership_cap().unwrap();
    assert_eq!(new_cap, new_supply / 10);
    assert!(new_cap > old_cap, "Cap should grow with supply");
}
