# receipt-explorer

A chain of receipts is a record of what was decided: who acted, what they
did, the decision that came with it, when, and where. It is very good at
being a record. It is not good at being read.

`receipt-explorer` reads a chain. It folds the chain into the state of the
world at any tick, prints that state in plain language, and — when you have
two chains and they disagree — tells you the exact receipt where they first
parted company and which field differs.

## The one thing to know first

A receipt does not carry the thing it describes. It carries the *digest* of
it. So reading a chain needs the chain **and** the bodies it committed to.

This crate takes both, and refuses any body that does not hash to the digest
on its receipt. A body that is missing, or one that has been swapped after
the fact, is reported as a fault and the fault names the receipt. There is
no path from a reconstructed world back to a byte the chain does not name.

## Reconstruct, read, and compare

```rust
use receipt_explorer::{Payload, RunBuilder, Verdict};

let mut payload = Payload::new();
payload.cell_write(7, 42);
payload.memory_write(7, 3, 99);
payload.policy_eval(5, 7);

let mut builder = RunBuilder::new();
builder
    .push("scout", "move-cell", &payload.encode(), Verdict::Accept, 1, None)
    .unwrap();
let run = builder.build();

// The world at tick 0 is the fold of the first receipt, and nothing else.
let state = run.state_at(0).unwrap();
assert_eq!(state.cell(7).unwrap().value, 42);
assert_eq!(state.memory_slot(7, 3).unwrap().value, 99);

// And it can be said out loud.
let text = run.audit_text(0).unwrap();
assert!(text.contains("cell 7 = 42"));
assert!(text.contains("policy 5 was evaluated against cell 7"));

// Two runs that are the same have nothing to report, and the two ways of
// checking say so together.
let report = receipt_explorer::compare(&run, &run);
assert!(report.divergence.is_none());
assert!(report.agreement);
```

When two runs differ, the report names the receipt and the field:

```rust
use receipt_explorer::{Payload, RunBuilder, Verdict};

fn build(value: i64) -> receipt_explorer::Run {
    let mut payload = Payload::new();
    payload.cell_write(7, value);
    let mut builder = RunBuilder::new();
    builder
        .push("scout", "move-cell", &payload.encode(), Verdict::Accept, 1, None)
        .unwrap();
    builder.build()
}

let left = build(42);
let right = build(43);

let report = receipt_explorer::compare(&left, &right);
let divergence = report.divergence.expect("the runs differ");
assert_eq!(divergence.index, 0);
assert_eq!(divergence.field.name(), "payload.cell_value");

// The independent mechanism agrees about the index.
assert!(report.agreement);
assert_eq!(report.harness_index, Some(0));
```

## What it refuses

```rust
use receipt_explorer::{Payload, RunBuilder, Verdict, WorldError};

let mut payload = Payload::new();
payload.cell_write(7, 42);

let mut builder = RunBuilder::new();
builder
    .push("scout", "move-cell", &payload.encode(), Verdict::Accept, 1, None)
    .unwrap();
let run = builder.build();

// Swap the body for one the chain never committed to.
let mut tampered = run.clone();
tampered.replace_payload_bytes(0, vec![1, 2, 3]).unwrap();

match tampered.state_at(0) {
    Err(WorldError::PayloadDigestMismatch { index }) => assert_eq!(index, 0),
    other => panic!("expected a refused body, got {other:?}"),
}
```

The chain itself is checked too: edit a stored receipt in place and the
chain names the receipt you edited.

## A persisted image

A chain can be handed over as the bytes `Ledger::to_bytes` wrote. The
explorer decodes that image before it trusts anything in it. A decode
fault that belongs to a record names the exact index.

The anchor is not in the image. Without an anchor sidecar, a chain that
is only internally consistent is reported `OK-UNANCHORED`. With a matching
sidecar, it is reported anchored. A stored verdict is rendered only after
that check.

```rust
use receipt_explorer::{explore_image, Payload, RunBuilder, Verdict};

let mut payload = Payload::new();
payload.cell_write(7, 42);
let mut builder = RunBuilder::new();
builder
    .push("scout", "move-cell", &payload.encode(), Verdict::Accept, 1, None)
    .unwrap();
let run = builder.build();
let report = explore_image(&run.image());
assert_eq!(report.status, "OK-UNANCHORED");
assert!(report.render().contains("records 1/1"));
```

## What it is made of

No third-party crates. It is built from three published crates of ours:

- `receipt-ledger` 0.2.0 — the hash-chained ledger of receipts, the check
  that names the first bad record, and strict decode of a persisted image;
- `honest-core` — the closed vocabulary of decisions, so a refusal is
  always one of the known kinds;
- `determinism-harness` — the replay harness whose fingerprint comparison
  is the second, independent way of finding the first difference.

The payload encoding this crate reads is its own (`RXPL1`): a version tag,
a count, little-endian integers, no floating point anywhere. There is
exactly one byte string for any given set of records, so two readers that
agree on the vocabulary agree on the bytes.

## Using it

```toml
[dependencies]
receipt-explorer = "0.2.0"
```

Minimum supported Rust version: 1.70. Edition 2021. No unsafe code.

## Licence

MIT or Apache-2.0, at your option.