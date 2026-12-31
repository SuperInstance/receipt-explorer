//! Reconstruction: the world at a tick, and what it says.
//!
//! The claim being checked is that the world at tick `t` is the fold of the
//! receipts from the start of the chain up to `t`, and of nothing else.

mod common;

use common::{run_of, sample_run, sample_steps};
use receipt_explorer::{WorldError, DEFAULT_SEED};

#[test]
fn the_world_at_a_tick_is_the_fold_of_the_prefix() {
    let run = sample_run();

    let tick0 = run.state_at(0).unwrap();
    assert_eq!(tick0.tick(), 0);
    assert_eq!(tick0.cell(7).unwrap().value, 42);
    assert_eq!(tick0.cell(7).unwrap().writes, 1);
    assert_eq!(tick0.memory_slot(7, 3), None);
    assert_eq!(tick0.policies().len(), 0);

    let tick1 = run.state_at(1).unwrap();
    assert_eq!(tick1.cell(7).unwrap().value, 42);
    assert_eq!(tick1.memory_slot(7, 3).unwrap().value, 99);
    assert_eq!(tick1.writes().len(), 1);
    assert_eq!(tick1.writes()[0].tick, 1);
    assert_eq!(tick1.policies().len(), 0);

    let tick2 = run.state_at(2).unwrap();
    assert_eq!(tick2.policies().len(), 1);
    assert_eq!(tick2.policies()[0].policy, 5);
    assert_eq!(tick2.policies()[0].subject_cell, 7);
    assert_eq!(tick2.policies()[0].tick, 2);

    let tick3 = run.state_at(3).unwrap();
    assert_eq!(tick3.cell(9).unwrap().value, -1);

    let tick4 = run.state_at(4).unwrap();
    assert_eq!(tick4.cell(7).unwrap().value, 43);
    assert_eq!(tick4.cell(7).unwrap().writes, 2);
}

#[test]
fn a_tick_past_the_end_is_refused() {
    let run = sample_run();
    match run.state_at(run.len() as u64) {
        Err(WorldError::TickOutOfRange { tick, len }) => {
            assert_eq!(tick, run.len() as u64);
            assert_eq!(len, run.len());
        }
        other => panic!("expected a tick out of range, got {other:?}"),
    }
}

#[test]
fn the_world_can_be_read_out_loud() {
    let run = sample_run();
    let lines = run.audit_at(2).expect("the tick is inside the run");
    let text = lines.join("\n");

    assert!(text.contains("tick 0: scout performed move-cell (ACCEPT)"));
    assert!(text.contains("tick 0: cell 7 was set to 42"));
    assert!(text.contains("tick 1: cell 7 memory slot 3 was set to 99"));
    assert!(text.contains("tick 2: policy 5 was evaluated against cell 7"));
    assert!(text.contains("state at tick 2:"));
    assert!(text.contains("cell 7 = 42 (written 1 time)"));
    assert!(text.contains("cell 7 memory slot 3 = 99"));
    assert!(text.contains("at tick 2 policy 5 was evaluated against cell 7"));
}

#[test]
fn a_refusal_is_read_as_a_refusal() {
    let run = sample_run();
    let text = run.audit_text(3).expect("the tick is inside the run");
    assert!(text.contains("scribe performed check-policy (REFUSE-STALE)"));
}

#[test]
fn the_state_at_a_tick_does_not_depend_on_the_run_after_it() {
    let prefix = sample_run();
    let mut steps = sample_steps();
    steps.push(common::Step {
        actor: "scout",
        action_kind: "move-cell",
        payload: common::cell_bytes(7, 777),
        verdict: receipt_explorer::Verdict::Accept,
        ts: 600,
        locus: None,
    });
    let longer = run_of(&steps);

    for tick in 0u64..prefix.len() as u64 {
        assert_eq!(
            prefix.state_at(tick).unwrap().canonical_bytes(),
            longer.state_at(tick).unwrap().canonical_bytes()
        );
    }
}

#[test]
fn the_world_state_agrees_with_the_replay_harness() {
    let run = sample_run();
    let state = run.state_at(4).unwrap();
    let trace = run.trace(DEFAULT_SEED).expect("the run replays");
    assert_eq!(
        state.fingerprint(),
        trace.final_fp,
        "the explorer and the harness must fold the same world"
    );
    assert_eq!(trace.len(), run.len());
}

#[test]
fn the_world_state_of_a_prefix_replays_to_the_same_fingerprint() {
    let steps = sample_steps();
    let prefix = run_of(&steps[..3]);
    let state = prefix.state_at(2).unwrap();
    let trace = prefix.trace(DEFAULT_SEED).expect("the prefix replays");
    assert_eq!(state.fingerprint(), trace.final_fp);
}
