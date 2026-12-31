//! The pre-registered kill, and the controls that could break it.
//!
//! The kill was written down before the implementation existed. It says:
//! two divergent runs must localize the FIRST differing receipt exactly —
//! the correct index, not off by one — and name the field that differs.
//!
//! Every control below is constructible and deterministic. None of them is a
//! claim about code that might work; each one builds two runs and checks
//! what the explorer says about them.

mod common;

use common::{cell_bytes, policy_bytes, run_of, sample_run, sample_run_with, sample_steps, Step};
use receipt_explorer::{compare, diff, DivergedField, Run, VerifyFault, WorldError};

/// Assert that the first difference between two runs is exactly at `k`,
/// that the named field is the one that was planted, and that the
/// independent replay harness agrees about the index.
fn assert_localized(left: &Run, right: &Run, k: usize, field: DivergedField) {
    let divergence = diff(left, right).expect("the two runs differ");
    assert_eq!(
        divergence.index, k,
        "the reported index must be the planted one, not a neighbour"
    );
    if k > 0 {
        assert_ne!(divergence.index, k - 1, "the index must not be one before");
    }
    if k + 1 < left.len() {
        assert_ne!(divergence.index, k + 1, "the index must not be one after");
    }
    assert_eq!(
        divergence.field, field,
        "the named field must be the planted one"
    );

    let report = compare(left, right);
    assert!(
        report.agreement,
        "the field diff and the independent harness must agree; harness said {:?}",
        report.harness_index
    );
    assert_eq!(report.harness_index, Some(k));
    assert_eq!(report.index(), Some(k));
    assert!(report.harness_error.is_none(), "the harness must have run");
}

/// Control 1: two identical runs report no divergence at all.
#[test]
fn identical_runs_report_no_divergence() {
    let left = sample_run();
    let right = sample_run();

    assert!(
        diff(&left, &right).is_none(),
        "identical runs must not differ"
    );

    let report = compare(&left, &right);
    assert!(report.divergence.is_none());
    assert!(
        report.agreement,
        "both mechanisms must agree there is no drift"
    );
    assert_eq!(report.harness_index, None);
    assert!(report.harness_error.is_none());
}

/// Control 2: a divergence planted at the first receipt is localized to 0.
#[test]
fn divergence_at_the_first_receipt_is_localized_to_zero() {
    let left = sample_run();
    let right = sample_run_with(
        0,
        Step {
            actor: "scout",
            action_kind: "move-cell",
            payload: cell_bytes(7, 43),
            verdict: receipt_explorer::Verdict::Accept,
            ts: 100,
            locus: None,
        },
    );
    assert_localized(&left, &right, 0, DivergedField::PayloadCellValue);
}

/// Control 2: a divergence planted at a middle receipt is localized to it.
#[test]
fn divergence_at_a_middle_receipt_is_localized_exactly() {
    let left = sample_run();
    let right = sample_run_with(
        2,
        Step {
            actor: "scribe",
            action_kind: "check-policy",
            payload: policy_bytes(6, 7),
            verdict: receipt_explorer::Verdict::Accept,
            ts: 300,
            locus: None,
        },
    );
    assert_localized(&left, &right, 2, DivergedField::PayloadPolicy);
}

/// Control 2: a divergence planted at the last receipt is localized to it.
#[test]
fn divergence_at_the_last_receipt_is_localized_exactly() {
    let left = sample_run();
    let right = sample_run_with(
        4,
        Step {
            actor: "scout",
            action_kind: "move-cell",
            payload: cell_bytes(7, 44),
            verdict: receipt_explorer::Verdict::Accept,
            ts: 500,
            locus: None,
        },
    );
    assert_localized(&left, &right, 4, DivergedField::PayloadCellValue);
}

/// Control 2: a divergence that changes nothing in the world is still
/// localized exactly. The timestamp is on the receipt, not in the payload,
/// so the world folds identically on both sides and only the event differs.
#[test]
fn divergence_in_a_non_world_field_is_localized_exactly() {
    for k in [0usize, 2, 4] {
        let left = sample_run();
        let mut steps = sample_steps();
        steps[k].ts += 1;
        let right = run_of(&steps);
        assert_localized(&left, &right, k, DivergedField::TimestampLogical);
    }
}

/// The divergence is reported once: the first differing receipt wins and no
/// later receipt can move the index.
#[test]
fn only_the_first_divergence_is_reported() {
    let left = sample_run();
    let mut steps = sample_steps();
    steps[1].ts += 1;
    steps[3].ts += 1;
    let right = run_of(&steps);

    let divergence = diff(&left, &right).expect("the runs differ");
    assert_eq!(divergence.index, 1);
    assert_eq!(divergence.field, DivergedField::TimestampLogical);

    let report = compare(&left, &right);
    assert_eq!(report.harness_index, Some(1));
    assert!(report.agreement);
}

/// Control 3: a receipt edited in place is localized exactly, by the chain
/// verifier and by the explorer.
#[test]
fn a_tampered_middle_receipt_is_localized_exactly() {
    let good = sample_run();
    let mut tampered = sample_run();
    tampered
        .tamper_receipt(2, |receipt| receipt.timestamp_logical = 999)
        .expect("receipt 2 exists");

    match tampered.verify() {
        Err(VerifyFault::Record { index, .. }) => {
            assert_eq!(index, 2, "the chain verifier must name the edited receipt")
        }
        other => panic!("the chain must reject the edited receipt, got {other:?}"),
    }

    let divergence = diff(&good, &tampered).expect("the runs differ");
    assert_eq!(divergence.index, 2);
    assert_eq!(divergence.field, DivergedField::TimestampLogical);

    let report = compare(&good, &tampered);
    assert_eq!(report.harness_index, Some(2));
    assert!(report.agreement);
}

/// Control 4: the state at tick t is the fold of the receipts up to t, and
/// nothing else. A run truncated to its first t + 1 receipts folds to the
/// same state.
#[test]
fn reconstruction_at_a_tick_equals_the_fold_of_the_prefix() {
    let full = sample_run();
    for tick in 0u64..full.len() as u64 {
        let prefix = {
            let steps = sample_steps();
            run_of(&steps[..=tick as usize])
        };
        let whole = full.state_at(tick).expect("the tick is inside the run");
        let part = prefix
            .state_at(tick)
            .expect("the tick is inside the prefix");
        assert_eq!(
            whole.canonical_bytes(),
            part.canonical_bytes(),
            "the state at tick {tick} must not depend on anything after it"
        );
        assert_eq!(whole.fingerprint(), part.fingerprint());
    }
}

/// Control 5: reconstruction is deterministic. Two independent builds of the
/// same run agree byte for byte, in every output the explorer produces.
#[test]
fn reconstruction_is_deterministic_across_two_builds() {
    let left = sample_run();
    let right = sample_run();

    assert_eq!(left.audit_text(4).unwrap(), right.audit_text(4).unwrap());
    assert_eq!(left.audit_at(2).unwrap(), right.audit_at(2).unwrap());
    assert_eq!(
        left.state_at(4).unwrap().fingerprint(),
        right.state_at(4).unwrap().fingerprint()
    );
    assert_eq!(left.event_log().to_bytes(), right.event_log().to_bytes());
    assert_eq!(
        left.default_trace().unwrap(),
        right.default_trace().unwrap()
    );
    assert_eq!(left.root(), right.root());
}

/// Control 6: a body that does not hash to the digest on its receipt is
/// refused rather than folded in.
#[test]
fn a_body_that_does_not_match_the_chain_is_refused() {
    let mut run = sample_run();
    run.replace_payload_bytes(1, vec![9, 9, 9])
        .expect("receipt 1 exists");

    match run.state_at(1) {
        Err(WorldError::PayloadDigestMismatch { index }) => assert_eq!(index, 1),
        other => panic!("expected a refused body, got {other:?}"),
    }
    assert!(!run.fully_attested());
}

/// Control 6: a receipt with no body at all is refused rather than guessed.
#[test]
fn a_receipt_with_no_body_is_refused() {
    let mut builder = receipt_explorer::RunBuilder::new();
    builder
        .push(
            "scout",
            "move-cell",
            &cell_bytes(7, 42),
            receipt_explorer::Verdict::Accept,
            1,
            None,
        )
        .unwrap();
    builder
        .push_without_payload(
            "scout",
            "move-cell",
            receipt_explorer::Verdict::Accept,
            2,
            None,
        )
        .unwrap();
    let run = builder.build();

    match run.state_at(1) {
        Err(WorldError::MissingPayload { index }) => assert_eq!(index, 1),
        other => panic!("expected a missing body, got {other:?}"),
    }
    assert!(!run.fully_attested());
}

/// Control 6: the state at tick t is unchanged by anything recorded after
/// tick t. Two runs that share a prefix have the same state at the end of
/// that prefix.
#[test]
fn the_state_at_a_tick_is_unchanged_by_later_receipts() {
    let prefix = sample_run();
    let mut steps = sample_steps();
    steps.push(Step {
        actor: "scout",
        action_kind: "move-cell",
        payload: cell_bytes(7, 999),
        verdict: receipt_explorer::Verdict::Accept,
        ts: 600,
        locus: None,
    });
    steps.push(Step {
        actor: "scout",
        action_kind: "move-cell",
        payload: cell_bytes(8, 999),
        verdict: receipt_explorer::Verdict::Accept,
        ts: 700,
        locus: None,
    });
    let longer = run_of(&steps);

    assert_eq!(
        prefix.state_at(4).unwrap().canonical_bytes(),
        longer.state_at(4).unwrap().canonical_bytes()
    );
    assert_ne!(
        prefix.state_at(4).unwrap().canonical_bytes(),
        longer.state_at(5).unwrap().canonical_bytes()
    );
}
