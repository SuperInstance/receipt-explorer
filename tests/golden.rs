//! Goldens: the bytes this crate produces, pinned.
//!
//! These values were taken from a real run of the sample receipts and
//! pasted here unchanged. If any of them moves, something in the fold, the
//! encoding or the rendering changed, and the change should be a decision
//! rather than an accident.
//!
//! The pins are checked twice: once against the run, and once against a
//! second, independently built run. A pin that only the first build
//! satisfies would not be a pin.

mod common;

use common::{cell_bytes, sample_run};
use receipt_explorer::DEFAULT_SEED;

/// The audit text of the sample run at tick 4.
const AUDIT_AT_4: &str = "\
tick 0: scout performed move-cell (ACCEPT)
tick 0: cell 7 was set to 42
tick 1: scout performed write-memory (ACCEPT)
tick 1: cell 7 memory slot 3 was set to 99
tick 2: scribe performed check-policy (ACCEPT)
tick 2: policy 5 was evaluated against cell 7
tick 3: scribe performed check-policy (REFUSE-STALE)
tick 3: cell 9 was set to -1
tick 4: scout performed move-cell (ACCEPT)
tick 4: cell 7 was set to 43
state at tick 4:
  cell 7 = 43 (written 2 times)
  cell 9 = -1 (written 1 time)
  cell 7 memory slot 3 = 99
  at tick 1 cell 7 memory slot 3 was set to 99
  at tick 2 policy 5 was evaluated against cell 7";

/// The fingerprint of the world at tick 0.
const STATE_FP_TICK_0: &str = "9a00416a22c107d8e3f88419e357d0dd6fdf36ea88dbbb2fdedcf9aa8d8a3ddc";

/// The fingerprint of the world at tick 4.
const STATE_FP_TICK_4: &str = "2fc6ec7ff43cc68b65b7279567bb3e1b8ef0cdf3f3a087cb1920d95a58f3ddb7";

/// The canonical bytes of the world at tick 4.
const STATE_BYTES_TICK_4: &str = "57535441544531040000000000000002000000070000002b00000000000000020000000000000009000000ffffffffffffffff01000000000000000100000007000000030000006300000000000000010000000100000000000000070000000300000063000000000000000100000002000000000000000500000007000000";

/// The chain head of the sample run.
const ROOT: &str = "ea2638353f759c4c7f8e0b5d7f30bec386c0471f30c851452351d58a3b45cd63";

/// The digest of the canonical event log of the sample run.
const LOG_DIGEST: &str = "80e2e83d3b15bb8056355a220520aee7ef48b3cd662f07a3a62e6dbb59ba172a";

/// The canonical bytes of a one-record payload.
const PAYLOAD_ENCODING: &str = "5258504c310100000001070000002a00000000000000";

/// Hexadecimal, lower case.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn the_audit_text_is_pinned() {
    let run = sample_run();
    assert_eq!(run.audit_text(4).unwrap(), AUDIT_AT_4);
}

#[test]
fn the_world_state_is_pinned() {
    let run = sample_run();
    assert_eq!(
        hex(&run.state_at(0).unwrap().fingerprint()),
        STATE_FP_TICK_0
    );
    assert_eq!(
        hex(&run.state_at(4).unwrap().fingerprint()),
        STATE_FP_TICK_4
    );
    assert_eq!(
        hex(&run.state_at(4).unwrap().canonical_bytes()),
        STATE_BYTES_TICK_4
    );
}

#[test]
fn the_chain_and_the_log_are_pinned() {
    let run = sample_run();
    assert_eq!(hex(&run.root()), ROOT);
    assert_eq!(hex(&run.event_log().digest()), LOG_DIGEST);
    assert_eq!(
        hex(&run.trace(DEFAULT_SEED).unwrap().final_fp),
        STATE_FP_TICK_4,
        "the replay must end at the same world the explorer folds"
    );
}

#[test]
fn the_payload_encoding_is_pinned() {
    assert_eq!(hex(&cell_bytes(7, 42)), PAYLOAD_ENCODING);
}

/// The pins are pins of a *run*, not of one lucky build: a second build
/// gives the same bytes.
#[test]
fn two_builds_give_the_same_pinned_bytes() {
    let first = sample_run();
    let second = sample_run();

    assert_eq!(first.audit_text(4).unwrap(), AUDIT_AT_4);
    assert_eq!(second.audit_text(4).unwrap(), AUDIT_AT_4);
    assert_eq!(hex(&first.root()), ROOT);
    assert_eq!(hex(&second.root()), ROOT);
    assert_eq!(hex(&first.event_log().digest()), LOG_DIGEST);
    assert_eq!(hex(&second.event_log().digest()), LOG_DIGEST);
    assert_eq!(
        hex(&first.state_at(4).unwrap().canonical_bytes()),
        STATE_BYTES_TICK_4
    );
    assert_eq!(
        hex(&second.state_at(4).unwrap().canonical_bytes()),
        STATE_BYTES_TICK_4
    );
}
