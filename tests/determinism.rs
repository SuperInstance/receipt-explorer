//! Determinism: the same run always gives the same bytes.
//!
//! Two builds of the same run are compared in every output the explorer
//! produces — the audit text, the world-state fingerprint, the event log
//! and the replay trace. If any of them differs between two builds, the
//! explorer is not a forensic tool, it is a coin toss.

mod common;

use common::sample_run;
use receipt_explorer::DEFAULT_SEED;

#[test]
fn two_builds_give_byte_identical_audit_text() {
    let left = sample_run();
    let right = sample_run();
    for tick in 0u64..left.len() as u64 {
        assert_eq!(
            left.audit_at(tick).unwrap(),
            right.audit_at(tick).unwrap(),
            "the audit text at tick {tick} must be identical"
        );
        assert_eq!(
            left.audit_text(tick).unwrap(),
            right.audit_text(tick).unwrap()
        );
    }
}

#[test]
fn two_builds_give_byte_identical_world_states() {
    let left = sample_run();
    let right = sample_run();
    for tick in 0u64..left.len() as u64 {
        assert_eq!(
            left.state_at(tick).unwrap().canonical_bytes(),
            right.state_at(tick).unwrap().canonical_bytes()
        );
        assert_eq!(
            left.state_at(tick).unwrap().fingerprint(),
            right.state_at(tick).unwrap().fingerprint()
        );
    }
}

#[test]
fn two_builds_give_byte_identical_event_logs() {
    let left = sample_run();
    let right = sample_run();
    assert_eq!(left.event_log().to_bytes(), right.event_log().to_bytes());
    assert_eq!(left.event_log().digest(), right.event_log().digest());
}

#[test]
fn two_builds_give_byte_identical_replay_traces() {
    let left = sample_run();
    let right = sample_run();
    assert_eq!(
        left.trace(DEFAULT_SEED).unwrap(),
        right.trace(DEFAULT_SEED).unwrap()
    );
    assert_eq!(left.root(), right.root());
    assert_eq!(left.anchor(), right.anchor());
}

#[test]
fn replaying_the_same_log_twice_gives_the_same_trace() {
    let run = sample_run();
    let log = run.event_log();
    let first = receipt_explorer::determinism_harness::Harness::new(
        receipt_explorer::ExplorerMachine::new(),
    )
    .run(DEFAULT_SEED, &log)
    .unwrap();
    let second = receipt_explorer::determinism_harness::Harness::new(
        receipt_explorer::ExplorerMachine::new(),
    )
    .run(DEFAULT_SEED, &log)
    .unwrap();
    assert_eq!(first, second);
    assert_eq!(first.steps.len(), run.len());
}

#[test]
fn the_default_seed_is_fixed() {
    assert_eq!(DEFAULT_SEED, receipt_explorer::DEFAULT_SEED);
    let run = sample_run();
    let a = run.trace(DEFAULT_SEED).unwrap();
    let b = run.trace(DEFAULT_SEED + 1).unwrap();
    assert_eq!(a.steps.len(), b.steps.len());
    assert_ne!(a.seed, b.seed);
}
