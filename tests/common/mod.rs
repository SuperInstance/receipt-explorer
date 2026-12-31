//! Shared fixtures for the integration tests.
//!
//! One fixed run, built the same way every time, so that every test in
//! this crate is talking about the same receipts.

#![allow(dead_code)]

use receipt_explorer::{Payload, Refusal, Run, RunBuilder, Verdict, WhereMeasured};

/// One receipt to be put on the chain.
#[derive(Clone, Debug)]
pub struct Step {
    /// Who acted.
    pub actor: &'static str,
    /// What kind of action it was.
    pub action_kind: &'static str,
    /// The canonical bytes of the payload body.
    pub payload: Vec<u8>,
    /// The decision that came with it.
    pub verdict: Verdict,
    /// The logical timestamp.
    pub ts: u64,
    /// Where it was measured.
    pub locus: Option<WhereMeasured>,
}

/// The canonical bytes of a cell-write payload.
pub fn cell_bytes(cell: u32, value: i64) -> Vec<u8> {
    let mut payload = Payload::new();
    payload.cell_write(cell, value);
    payload.encode()
}

/// The canonical bytes of a memory-write payload.
pub fn memory_bytes(cell: u32, slot: u32, value: i64) -> Vec<u8> {
    let mut payload = Payload::new();
    payload.memory_write(cell, slot, value);
    payload.encode()
}

/// The canonical bytes of a policy-evaluation payload.
pub fn policy_bytes(policy: u32, subject_cell: u32) -> Vec<u8> {
    let mut payload = Payload::new();
    payload.policy_eval(policy, subject_cell);
    payload.encode()
}

/// The fixed sample run: five receipts, three kinds of payload.
pub fn sample_steps() -> Vec<Step> {
    vec![
        Step {
            actor: "scout",
            action_kind: "move-cell",
            payload: cell_bytes(7, 42),
            verdict: Verdict::Accept,
            ts: 100,
            locus: None,
        },
        Step {
            actor: "scout",
            action_kind: "write-memory",
            payload: memory_bytes(7, 3, 99),
            verdict: Verdict::Accept,
            ts: 200,
            locus: None,
        },
        Step {
            actor: "scribe",
            action_kind: "check-policy",
            payload: policy_bytes(5, 7),
            verdict: Verdict::Accept,
            ts: 300,
            locus: None,
        },
        Step {
            actor: "scribe",
            action_kind: "check-policy",
            payload: cell_bytes(9, -1),
            verdict: Verdict::refuse(Refusal::Stale),
            ts: 400,
            locus: Some(WhereMeasured::at(2, 40)),
        },
        Step {
            actor: "scout",
            action_kind: "move-cell",
            payload: cell_bytes(7, 43),
            verdict: Verdict::Accept,
            ts: 500,
            locus: None,
        },
    ]
}

/// A run built from a list of steps.
pub fn run_of(steps: &[Step]) -> Run {
    let mut builder = RunBuilder::new();
    for step in steps {
        builder
            .push(
                step.actor,
                step.action_kind,
                &step.payload,
                step.verdict,
                step.ts,
                step.locus,
            )
            .expect("the chain accepts the receipt");
    }
    builder.build()
}

/// The fixed sample run.
pub fn sample_run() -> Run {
    run_of(&sample_steps())
}

/// The sample run with the step at `index` replaced.
pub fn sample_run_with(index: usize, step: Step) -> Run {
    let mut steps = sample_steps();
    steps[index] = step;
    run_of(&steps)
}

/// The sample run with the first `count` steps only.
pub fn sample_run_prefix(count: usize) -> Run {
    let steps = sample_steps();
    run_of(&steps[..count])
}
