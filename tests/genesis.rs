//! The scope of the diff: receipts are compared, the prehistory is not.
//!
//! The genesis is the chain's prehistory. It is not a receipt, so the
//! receipt-level diff does not see it. Two runs can carry byte-identical
//! receipts over different genesis bytes and still be different chains, and
//! a forensic tool that said "no divergence" without saying so would be a
//! trap. These tests pin that scope.

mod common;

use common::{cell_bytes, sample_steps};
use receipt_explorer::{compare, diff, RunBuilder, Verdict};

/// A run built over a declared genesis.
fn run_over(genesis: &[u8]) -> receipt_explorer::Run {
    let mut builder = RunBuilder::with_genesis(genesis);
    builder
        .push(
            "scout",
            "move-cell",
            &cell_bytes(7, 42),
            Verdict::Accept,
            100,
            None,
        )
        .unwrap();
    builder.build()
}

#[test]
fn runs_over_different_genesis_are_different_chains() {
    let left = run_over(b"genesis-a");
    let right = run_over(b"genesis-b");

    // The receipts are identical, so the receipt-level diff finds nothing.
    assert!(diff(&left, &right).is_none());

    // The report must not let that read as "the same run".
    let report = compare(&left, &right);
    assert!(
        !report.same_chain,
        "the chains must be reported as different"
    );
    assert!(!report.identical());
    assert_ne!(left.root(), right.root());
}

#[test]
fn runs_over_the_same_genesis_are_the_same_chain() {
    let left = run_over(b"genesis-a");
    let right = run_over(b"genesis-a");

    let report = compare(&left, &right);
    assert!(report.same_chain);
    assert!(report.identical());
    assert!(report.divergence.is_none());
}

#[test]
fn the_two_runs_in_the_other_tests_share_a_genesis() {
    let steps = sample_steps();
    let mut builder = RunBuilder::new();
    for step in &steps {
        builder
            .push(
                step.actor,
                step.action_kind,
                &step.payload,
                step.verdict,
                step.ts,
                step.locus,
            )
            .unwrap();
    }
    let run = builder.build();
    let other = common::sample_run();
    assert!(compare(&run, &other).same_chain);
    assert!(compare(&run, &other).identical());
}
