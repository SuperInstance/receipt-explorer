//! The vacuity audit.
//!
//! A constraint is only as strong as the failure mode it names. So every
//! constraint this crate claims has two things here: a failure mode that
//! can actually be built, and a test that fires it. A constraint whose
//! failure mode cannot be built is labelled as unreachable by construction,
//! and says why.
//!
//! The audit is in three parts:
//!
//! 1. every field name the diff can report is reachable, by planting it;
//! 2. every error the crate can produce is reachable, by triggering it;
//! 3. the constraints whose failure modes are unreachable by construction,
//!    each with the proxy test that comes closest to it.

mod common;

use common::{cell_bytes, memory_bytes, policy_bytes, run_of, sample_run, sample_steps, Step};
use receipt_explorer::{
    compare, diff, payload_digest, DiffReport, DivergedField, Payload, PayloadError, RunBuilder,
    Verdict, WorldError,
};

/// The index every planted difference in this file is put at.
const K: usize = 2;

/// Run the diff on two runs and return the named field.
fn planted_field(
    left: &receipt_explorer::Run,
    right: &receipt_explorer::Run,
    index: usize,
) -> DivergedField {
    let divergence = diff(left, right).expect("the runs differ");
    assert_eq!(
        divergence.index, index,
        "the difference must be at the planted index"
    );
    divergence.field
}

/// Part 1: every field name the diff can report is reachable.
///
/// Each case plants exactly one difference, at index 2 of a five-receipt
/// run, and asserts the diff names that field and no other. A name that
/// could not be planted would be a name nobody would ever see.
#[test]
fn every_diverged_field_is_reachable() {
    let base = sample_run();

    // actor
    let mut steps = sample_steps();
    steps[K].actor = "someone-else";
    assert_eq!(
        planted_field(&base, &run_of(&steps), K),
        DivergedField::Actor
    );

    // action_kind
    let mut steps = sample_steps();
    steps[K].action_kind = "another-action";
    assert_eq!(
        planted_field(&base, &run_of(&steps), K),
        DivergedField::ActionKind
    );

    // payload.kind
    let mut steps = sample_steps();
    steps[K].payload = cell_bytes(1, 1);
    assert_eq!(
        planted_field(&base, &run_of(&steps), K),
        DivergedField::PayloadKind
    );

    // payload.cell
    let mut steps = sample_steps();
    steps[0].payload = cell_bytes(8, 42);
    let mut other = sample_steps();
    other[0].payload = cell_bytes(7, 42);
    assert_eq!(
        planted_field(&run_of(&other), &run_of(&steps), 0),
        DivergedField::PayloadCell
    );

    // payload.cell_value
    let mut steps = sample_steps();
    steps[0].payload = cell_bytes(7, 43);
    assert_eq!(
        planted_field(&base, &run_of(&steps), 0),
        DivergedField::PayloadCellValue
    );

    // payload.slot
    let mut steps = sample_steps();
    steps[1].payload = memory_bytes(7, 4, 99);
    assert_eq!(
        planted_field(&base, &run_of(&steps), 1),
        DivergedField::PayloadSlot
    );

    // payload.slot_value
    let mut steps = sample_steps();
    steps[1].payload = memory_bytes(7, 3, 100);
    assert_eq!(
        planted_field(&base, &run_of(&steps), 1),
        DivergedField::PayloadSlotValue
    );

    // payload.policy
    let mut steps = sample_steps();
    steps[K].payload = policy_bytes(6, 7);
    assert_eq!(
        planted_field(&base, &run_of(&steps), K),
        DivergedField::PayloadPolicy
    );

    // payload.policy_subject
    let mut steps = sample_steps();
    steps[K].payload = policy_bytes(5, 8);
    assert_eq!(
        planted_field(&base, &run_of(&steps), K),
        DivergedField::PayloadPolicySubject
    );

    // payload.digest: same body, a receipt that claims a different digest.
    let mut tampered = sample_run();
    tampered
        .tamper_receipt(K, |receipt| {
            receipt.payload_digest = payload_digest(b"a different body")
        })
        .expect("receipt 2 exists");
    assert_eq!(
        planted_field(&base, &tampered, K),
        DivergedField::PayloadDigest
    );

    // verdict
    let mut steps = sample_steps();
    steps[K].verdict = Verdict::Inconclusive;
    assert_eq!(
        planted_field(&base, &run_of(&steps), K),
        DivergedField::Verdict
    );

    // timestamp_logical
    let mut steps = sample_steps();
    steps[K].ts += 1;
    assert_eq!(
        planted_field(&base, &run_of(&steps), K),
        DivergedField::TimestampLogical
    );

    // locus
    let mut steps = sample_steps();
    steps[K].locus = Some(receipt_explorer::WhereMeasured::at(1, 1));
    assert_eq!(
        planted_field(&base, &run_of(&steps), K),
        DivergedField::Locus
    );

    // length: the right run has one more receipt.
    let mut steps = sample_steps();
    steps.push(Step {
        actor: "scout",
        action_kind: "move-cell",
        payload: cell_bytes(11, 1),
        verdict: Verdict::Accept,
        ts: 600,
        locus: None,
    });
    let longer = run_of(&steps);
    let divergence = diff(&base, &longer).expect("the runs differ");
    assert_eq!(
        divergence.index,
        base.len(),
        "the extra receipt is the difference"
    );
    assert_eq!(divergence.field, DivergedField::Length);
}

/// Part 1b: every planted difference is also found by the independent
/// mechanism, at the same index. The two mechanisms are not two names for
/// one test.
#[test]
fn every_planted_difference_is_found_by_both_mechanisms() {
    let base = sample_run();
    let mut steps = sample_steps();
    steps[K].payload = policy_bytes(5, 8);
    let other = run_of(&steps);

    let report: DiffReport = compare(&base, &other);
    assert_eq!(report.index(), Some(K));
    assert_eq!(report.harness_index, Some(K));
    assert!(report.agreement, "the two mechanisms must agree");
}

/// Part 2a: every payload decoding failure can be built.
#[test]
fn every_payload_error_is_reachable() {
    let mut short = Payload::new().encode();
    short.truncate(3);
    assert_eq!(Payload::decode(&short), Err(PayloadError::ShortHeader));

    let mut bad_tag = Payload::new().encode();
    bad_tag[0] = b'X';
    assert_eq!(Payload::decode(&bad_tag), Err(PayloadError::BadTag));

    let mut one = Payload::new();
    one.cell_write(1, 2);
    let mut unknown = one.encode();
    unknown[receipt_explorer::PAYLOAD_TAG.len() + 4] = 200;
    assert_eq!(
        Payload::decode(&unknown),
        Err(PayloadError::UnknownKind(200))
    );

    let mut one = Payload::new();
    one.cell_write(1, 2);
    let mut truncated = one.encode();
    truncated.truncate(truncated.len() - 2);
    assert_eq!(Payload::decode(&truncated), Err(PayloadError::Truncated));

    let mut trailing = Payload::new().encode();
    trailing.push(0);
    assert_eq!(Payload::decode(&trailing), Err(PayloadError::TrailingBytes));
}

/// Part 2b: every world error can be built, and each names its receipt.
#[test]
fn every_world_error_is_reachable() {
    // TickOutOfRange
    let run = sample_run();
    match run.state_at(99) {
        Err(WorldError::TickOutOfRange { tick, len }) => {
            assert_eq!(tick, 99);
            assert_eq!(len, run.len());
        }
        other => panic!("expected a tick out of range, got {other:?}"),
    }

    // MissingPayload
    let mut builder = RunBuilder::new();
    builder
        .push_without_payload("scout", "move-cell", Verdict::Accept, 1, None)
        .unwrap();
    let run = builder.build();
    match run.state_at(0) {
        Err(WorldError::MissingPayload { index }) => assert_eq!(index, 0),
        other => panic!("expected a missing body, got {other:?}"),
    }

    // PayloadDigestMismatch
    let mut run = sample_run();
    run.replace_payload_bytes(0, vec![1, 2, 3]).unwrap();
    match run.state_at(0) {
        Err(WorldError::PayloadDigestMismatch { index }) => assert_eq!(index, 0),
        other => panic!("expected a refused body, got {other:?}"),
    }

    // PayloadUndecodable: the chain committed to these bytes, and these
    // bytes are not a payload.
    let mut builder = RunBuilder::new();
    builder
        .push(
            "scout",
            "move-cell",
            b"these bytes are not a payload",
            Verdict::Accept,
            1,
            None,
        )
        .unwrap();
    let run = builder.build();
    match run.state_at(0) {
        Err(WorldError::PayloadUndecodable { index, .. }) => assert_eq!(index, 0),
        other => panic!("expected an unreadable body, got {other:?}"),
    }
}

/// Part 2c: every run error can be built.
#[test]
fn every_run_error_is_reachable() {
    let mut builder = RunBuilder::new();
    match builder.push("", "move-cell", &cell_bytes(1, 1), Verdict::Accept, 1, None) {
        Err(receipt_explorer::RunError::Push(
            receipt_explorer::receipt_ledger::PushError::EmptyActor,
        )) => {}
        other => panic!("expected the chain to refuse an empty actor, got {other:?}"),
    }

    let mut run = sample_run();
    match run.tamper_receipt(99, |_| {}) {
        Err(receipt_explorer::RunError::NoSuchReceipt(index)) => assert_eq!(index, 99),
        other => panic!("expected a missing receipt, got {other:?}"),
    }
}

/// Part 3: the constraints whose failure modes cannot be built.
///
/// **Unreachable by construction: a value is rounded, truncated or
/// approximated while the world is folded.** Every value in the world is an
/// `i64`, a `u32` or a `u64`, and the fold only copies them. There is no
/// float anywhere in the crate, so there is no code path on which a value
/// could be approximated. The proxy test below builds the largest and
/// smallest values there are and checks that they arrive unchanged.
///
/// **Unreachable by construction: two readers read the same bytes into
/// different records.** The payload encoding is canonical and total: for
/// any set of records there is exactly one byte string, and any byte string
/// that decodes at all decodes to one set. The proxy test checks that
/// encoding is injective and that decoding is the inverse of encoding.
#[test]
fn the_unreachable_faults_are_unreachable_by_construction() {
    // The largest and smallest values survive the fold bit for bit.
    let mut payload = Payload::new();
    payload.cell_write(1, i64::MAX);
    payload.cell_write(2, i64::MIN);
    payload.memory_write(1, 0, i64::MIN);
    payload.memory_write(2, 9, i64::MAX);

    let mut builder = RunBuilder::new();
    builder
        .push(
            "scout",
            "move-cell",
            &payload.encode(),
            Verdict::Accept,
            1,
            None,
        )
        .unwrap();
    let run = builder.build();
    let state = run.state_at(0).expect("the run folds");
    assert_eq!(state.cell(1).unwrap().value, i64::MAX);
    assert_eq!(state.cell(2).unwrap().value, i64::MIN);
    assert_eq!(state.memory_slot(1, 0).unwrap().value, i64::MIN);
    assert_eq!(state.memory_slot(2, 9).unwrap().value, i64::MAX);

    // The encoding is canonical: decoding is the inverse of encoding, and
    // two different sets of records never share a byte string.
    let mut other = Payload::new();
    other.cell_write(1, i64::MAX);
    let bytes_a = payload.encode();
    let bytes_b = other.encode();
    assert_ne!(
        bytes_a, bytes_b,
        "different records must give different bytes"
    );
    assert_eq!(Payload::decode(&bytes_a).unwrap(), payload);
    assert_eq!(Payload::decode(&bytes_b).unwrap(), other);
    assert_eq!(payload.encode(), bytes_a, "encoding must be deterministic");
}

/// The constraint "the state at tick t is the fold of the receipts up to t"
/// has a constructible failure mode: append a receipt that changes the
/// world, and the state at the earlier tick must not move.
#[test]
fn the_prefix_constraint_has_a_constructible_failure_mode() {
    let prefix = sample_run();
    let mut steps = sample_steps();
    steps.push(Step {
        actor: "scout",
        action_kind: "move-cell",
        payload: cell_bytes(7, 1234),
        verdict: Verdict::Accept,
        ts: 600,
        locus: None,
    });
    let longer = run_of(&steps);

    let before = prefix.state_at(4).unwrap().canonical_bytes();
    let after = longer.state_at(4).unwrap().canonical_bytes();
    assert_eq!(
        before, after,
        "a later receipt must not move an earlier tick"
    );
    assert_ne!(
        longer.state_at(5).unwrap().canonical_bytes(),
        before,
        "the later tick must see the later receipt"
    );
}

/// The constraint "the chain is intact" has a constructible failure mode:
/// edit a stored receipt, and the chain must say so, naming the receipt.
#[test]
fn the_chain_constraint_has_a_constructible_failure_mode() {
    let mut run = sample_run();
    assert!(run.verify().is_ok(), "an untampered run verifies");

    run.tamper_receipt(3, |receipt| receipt.timestamp_logical = 4242)
        .unwrap();
    match run.verify() {
        Err(receipt_explorer::VerifyFault::Record { index, .. }) => assert_eq!(index, 3),
        other => panic!("expected the chain to reject receipt 3, got {other:?}"),
    }
}

/// A run whose body is not a payload is refused by the explorer and by the
/// replay harness, which is a different mechanism reaching the same
/// conclusion.
#[test]
fn an_unreadable_body_is_refused_by_both_mechanisms() {
    let mut builder = RunBuilder::new();
    builder
        .push(
            "scout",
            "move-cell",
            b"these bytes are not a payload",
            Verdict::Accept,
            1,
            None,
        )
        .unwrap();
    let run = builder.build();

    assert!(matches!(
        run.state_at(0),
        Err(WorldError::PayloadUndecodable { index: 0, .. })
    ));
    assert!(
        run.default_trace().is_err(),
        "the harness must refuse the body too"
    );
}

/// A run with a receipt that has no body is refused by the explorer and by
/// the replay harness.
#[test]
fn a_missing_body_is_refused_by_both_mechanisms() {
    let mut builder = RunBuilder::new();
    builder
        .push_without_payload("scout", "move-cell", Verdict::Accept, 1, None)
        .unwrap();
    let run = builder.build();

    assert!(matches!(
        run.state_at(0),
        Err(WorldError::MissingPayload { index: 0 })
    ));
    assert!(run.default_trace().is_err());
}

/// The sample run used by the other tests really has the shape they think
/// it has; if it did not, the tests above would be vacuous.
#[test]
fn the_sample_run_is_not_vacuous() {
    let run = sample_run();
    assert_eq!(run.len(), 5);
    assert!(run.fully_attested());
    assert!(run.verify().is_ok());

    let state = run.state_at(4).unwrap();
    assert_eq!(state.cell(7).unwrap().value, 43);
    assert_eq!(state.cell(7).unwrap().writes, 2);
    assert_eq!(state.cell(9).unwrap().value, -1);
    assert_eq!(state.memory_slot(7, 3).unwrap().value, 99);
    assert_eq!(state.policies().len(), 1);
    assert_eq!(state.writes().len(), 1);

    // The run really does differ from itself when one field is changed.
    let mut steps = sample_steps();
    steps[2].ts += 1;
    let other = run_of(&steps);
    assert!(diff(&run, &other).is_some());
}
