# PRE-REGISTRATION — receipt-explorer 0.2.0

Frozen: 2027-01-01T02:27:06Z, before any crate test of this 0.2.0 battery
ran, before persisted-image exploration was implemented, and before any
decode of a receipt-explorer image was executed by this crate.

The 0.1.0 kill text in `RESULTS.md` stays frozen and is not re-tuned.
Existing tests, goldens, verdict phrasing, and render output for in-memory
inputs stay byte-identical.

Two-number law: every rate prints its denominator.

## Scope frozen here

- A persisted RLDG v1 image is decoded with receipt-ledger 0.2.0
  `Ledger::from_bytes`, or `Ledger::from_bytes_with_genesis` when the
  caller supplies genesis bytes.
- A strict decode fault that is tied to a record names the exact 0-based
  index in the explorer output.
- An RLAN anchor sidecar is optional. Without a sidecar, a consistent
  chain is reported `OK-UNANCHORED`, never as a plain OK. With a matching
  sidecar, the chain is reported anchored. With a sidecar that does not
  match, the chain is refused.
- Existing in-memory `audit_text`, `audit_at`, verdict phrases, and pinned
  goldens stay byte-identical.
- A stored receipt verdict is not rendered as truth until the image has
  been decoded and the chain re-derived. A refused image does not render
  a stored verdict as a successful check.

## Fixture

The five-receipt sample run from `tests/common/mod.rs`, built over the
receipt-ledger default genesis. The persisted image is that run's
`Ledger::to_bytes`. The anchor sidecar is `anchor_to_bytes` of that run's
anchor.

## 0.1.0 suite

The existing tests are not edited. After the 0.2.0 change they must still
pass 59/59: 11 unit, 6 determinism, 3 genesis, 5 golden, 12 kill,
7 reconstruct, 11 vacuity, 4 doctest.

The pinned audit text at tick 4, the tick-0 and tick-4 fingerprints, the
chain head, and the event-log digest stay the values already frozen in
`tests/golden.rs`.

## New plants

| ID | Plant | Expected |
|---|---|---|
| P1 | Decode the sample image with `Ledger::from_bytes` and explore it with no sidecar | status `OK-UNANCHORED`; records `5/5`; root equals the in-memory sample root |
| P2 | Explore the same image with the matching RLAN sidecar | status anchored; records `5/5` |
| P3 | For each record index k in 0..5, XOR `0x01` into the first byte of that record's stored head, then explore | refused; explorer output names record k |
| P4 | Seeded flip campaign. Seed `0xE7010001`. 64 steps. Each step advances a xorshift64 generator, chooses `byte = next % image_len`, chooses a non-zero bit `1 << (next % 8)`, and XORs that bit into a copy of the sample image. Explore each copy. | every flip is refused, or decodes to a root different from the sample root. Report `refused/flips` and `accepted_as_original/flips`. Kill if `accepted_as_original` is not 0 |
| P5 | Consistently rewrite the sample: rebuild it with receipt 2 timestamp `301`, export the new image | without the original sidecar, status `OK-UNANCHORED`; with the original sidecar, refused |
| P6 | Explore the P3 tampered image at record 2 and ask for a verdict render | refused; the output does not render a stored verdict as a successful check |
| P7 | Explore the clean sample image and render verdicts only after decode and chain verify | each rendered verdict is the re-derived receipt verdict; the sample's stored phrases `ACCEPT` and `REFUSE-STALE` appear only on that checked path |
| P8 | In-memory sample `audit_text(4)` | byte-identical to the golden already pinned in `tests/golden.rs` |

## Kill

The kill fires if any of the following holds. Kill text is frozen before
the run.

1. The 0.1.0 suite does not re-fire 59/59, or an in-memory golden or
   verdict phrase changes.
2. A P3 tampered persisted image is accepted, or the refusal does not
   name the exact record index.
3. The seeded flip campaign accepts any flip as the original chain, or
   the campaign does not print its denominator.
4. The consistently rewritten image fails to report `OK-UNANCHORED`
   without the original anchor, or is accepted with the original anchor.
5. A refused image renders a stored verdict as a successful check.
6. This kill text or the expected-verdict table is edited after the first
   measurement.

If the kill fires, the negative is the deliverable. The crate is not
retuned and re-scored under this preregistration.

## MSRV lock procedure

Declared MSRV is 1.70. The gate is `cargo +1.70.0 test --locked`.

If cargo 1.70 cannot read the lockfile because the lock version is newer
than that cargo understands:

1. Record the sha256 of `Cargo.lock`.
2. Move `Cargo.lock` aside to `Cargo.lock.msrv-aside`.
3. Run `cargo +1.70.0 test`.
4. Move `Cargo.lock.msrv-aside` back to `Cargo.lock`.
5. Recompute the sha256 and require it equals the recorded digest.

The aside copy is restored byte-identical. It is not deleted.

The lockfile written for this crate is generated with cargo 1.70 so the
lock stays version 3.

## What this registration does not measure

- Payload bodies inside the RLDG image. The image carries digests. Bodies
  stay caller-supplied, as in 0.1.0.
- Alignment-aware diffing.
- A signature over the image or the sidecar.
