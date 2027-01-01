# receipt-explorer 0.1.0 — Stage 1 RESULTS

PRE-REGISTRATION NOTE: the kill below was written into this file BEFORE any
implementation compiled and BEFORE any test was run. It is never re-tuned.
Measured sections are appended after the fact and labelled `[measured]`; the
kill statement itself is frozen.

## The pre-registered kill (FROZEN — written before testing)

**Kill:** two divergent runs must localize the FIRST differing receipt
EXACTLY — the correct index (not off-by-one, not k-1, not k+1) and the NAME
of the diverging field.

**Negative controls (constructible, deterministic):**

1. **identical runs** — two runs built from the same receipts and the same
   payload bytes must report NO divergence at all.
2. **a divergence planted at receipt k** must be localized to exactly k.
   The controls plant it at the first receipt (k=0), a middle receipt, and
   the last receipt, and each time assert the reported index is k and not
   k-1 or k+1.
3. **a tampered middle receipt** must be localized exactly: a run whose
   stored receipt k was altered in place must be reported by the chain
   verifier at exactly k, and by the explorer at exactly k.
4. **reconstruction at tick t equals the fold of receipts [0..t]** — the
   state at tick t of a full run must be byte-identical to the state at tick
   t of a run truncated to its first t+1 receipts, and no receipt after t may
   influence it.
5. **reconstruction is deterministic** — two independent builds of the same
   run produce byte-identical audit text, byte-identical world-state
   fingerprints and byte-identical replay logs.
6. **a reconstructed state never reads out-of-band data** — bytes that the
   chain does not commit to are refused rather than folded in: a payload
   book entry whose bytes do not hash to the receipt's digest is refused, a
   receipt with no payload at all is refused, and the state at tick t is
   unchanged by anything recorded after tick t.

**Required outcome (the kill fires):**

- `diff(left, right)` returns `Some(Divergence)` with
  `divergence.index == k` — the position of the first differing receipt on
  the chain — and `divergence.field` naming WHICH field diverged
  (`actor`, `action_kind`, `payload.kind`, `payload.cell`,
  `payload.cell_value`, `payload.slot`, `payload.slot_value`,
  `payload.policy`, `payload.policy_subject`, `payload.digest`,
  `verdict`, `timestamp_logical`, `locus`, `length`).
- `diff(left, left)` returns `None`.
- The divergence is reported ONCE: the first differing receipt wins, and no
  later receipt can move the reported index.
- A second, independent mechanism agrees: the replay harness's own
  fingerprint comparison (determinism-harness) reports the SAME step index
  as the explorer's field-level diff, for every planted divergence.

**Failure condition (kill does NOT fire):** any run where the reported index
is off by one, where the reported field is wrong or unnamed, where identical
runs report a divergence, or where the explorer and the independent harness
disagree about the index. Any of those means the explorer cannot be trusted
to say WHERE a run went wrong, which is the only reason it exists.

## Composition (as declared before implementation)

- `receipt-ledger 0.1.0` (by version): `Ledger`/`Receipt`/`Entry`,
  the domain-separated SHA-256 chain, `payload_sha256`, `Hlc`,
  `digest_hex`, `Ledger::verify` (first bad record by exact index) and
  `Ledger::anchor`. The chain mechanism is theirs; this crate adds the
  time-travel reader on top, not a new chain.
- `honest-core 0.1.2` (by version): the closed `Verdict`/`Refusal`
  vocabulary and `Cert`/`Value`, `WhereMeasured`, `Sha256`/`Digest`.
  A refusal is always one of the ten closed kinds; the explorer never
  invents a decision.
- `determinism-harness 0.1.1` (by version): the canonical event log, the
  `Step` machine trait, `Harness` and `replay_compare` — the independent
  first-divergence comparator the explorer's own diff is checked against.
- Zero third-party dependencies beyond our own crates.
  `forbid(unsafe_code)`, `warn(missing_docs)`, MSRV 1.70, edition 2021,
  `publish = false` at the build session; subsequently published on crates.io (max 0.2.0 at this prose correction).

## Name availability

`receipt-explorer` verified FREE on crates.io at build time (2026-12-30:
`crates.io/api/v1/crates/receipt-explorer` -> HTTP 404). Subsequently published on crates.io (max 0.2.0 at this prose correction).

---

# MEASURED — everything below was run after the kill was frozen

Toolchain on the box: `cargo 1.99.1` / `rustc 1.99.1` (default stable),
`cargo 1.70.0`, `cargo 1.101.0`. All runs used a private scratch
directory (`.research-cache/rnd/.receipt-explorer-scratch`) as `TMPDIR`,
because the box's `/tmp` was full and belongs to other sessions.

## 1. The kill: DID IT FIRE? `[measured]`

**YES. The kill fired.** Every clause of the pre-registered outcome holds.

| Pre-registered requirement | Result | Where |
|---|---|---|
| `diff(left, right)` returns `Some(Divergence)` with `divergence.index == k` | holds for k = 0, 2, 4 (first, middle, last) | `tests/kill.rs` — `divergence_at_the_first_receipt_is_localized_to_zero`, `divergence_at_a_middle_receipt_is_localized_exactly`, `divergence_at_the_last_receipt_is_localized_exactly` |
| the index is not `k-1` and not `k+1` | asserted explicitly for every planted k | `tests/kill.rs` — `assert_localized` |
| `divergence.field` names the diverging field | `payload.cell_value` (k=0, k=4), `payload.policy` (k=2), `timestamp_logical` (world-preserving case) | same |
| `diff(left, left)` returns `None` | holds | `tests/kill.rs` — `identical_runs_report_no_divergence` |
| the divergence is reported ONCE; a later receipt cannot move the index | two differences planted at 1 and 3 → index 1 | `tests/kill.rs` — `only_the_first_divergence_is_reported` |
| a second, independent mechanism agrees on the index | the replay harness reports the same index for every planted divergence | `tests/kill.rs` — `assert_localized`; `tests/vacuity.rs` — `every_planted_difference_is_found_by_both_mechanisms` |

Measured divergences, exactly:

- planted at index **0** (cell 7 written 42 → 43): reported index **0**,
  field **`payload.cell_value`**, harness index **0**.
- planted at index **2** (policy 5 evaluated against cell 7 → policy 6):
  reported index **2**, field **`payload.policy`**, harness index **2**.
- planted at index **4** (cell 7 written 43 → 44): reported index **4**,
  field **`payload.cell_value`**, harness index **4**.
- planted at index **2** (timestamp only — the world folds identically):
  reported index **2**, field **`timestamp_logical`**, harness index **2**
  with cause *event*, because the receipt's canonical row is part of the
  event.

The failure condition did **not** occur: no off-by-one, no unnamed field,
no divergence reported between identical runs, and the two mechanisms never
disagreed about the index.

The kill was not re-tuned. The field vocabulary is exactly the fourteen
names written in the frozen section, and the index convention is the
chain's own zero-based receipt position.

## 2. The negative controls, one by one `[proved]`

| # | Control | Result | Test |
|---|---|---|---|
| 1 | identical runs report no divergence | `diff` → `None`; `compare` → `divergence: None`, `agreement: true`, `harness_index: None`, `harness_error: None` | `kill.rs::identical_runs_report_no_divergence` |
| 2 | a divergence planted at k is localized to exactly k | index == k, and explicitly != k-1 and != k+1, for k = 0, 2, 4 | `kill.rs` — three `divergence_at_*` tests plus `assert_localized` |
| 2 | the first difference wins | differences at 1 and 3 → index 1 | `kill.rs::only_the_first_divergence_is_reported` |
| 3 | a tampered middle receipt is localized exactly | the chain verifier reports `VerifyFault::Record { index: 2 }` and the explorer reports index 2, field `timestamp_logical` | `kill.rs::a_tampered_middle_receipt_is_localized_exactly` |
| 4 | the state at tick t is the fold of receipts [0..t] | for every tick, the state of the full run is byte-identical to the state of the run truncated to t+1 receipts | `kill.rs::reconstruction_at_a_tick_equals_the_fold_of_the_prefix` |
| 5 | reconstruction is deterministic | two independent builds: byte-identical audit text, byte-identical world-state fingerprints, byte-identical event logs, identical replay traces, identical chain root | `kill.rs::reconstruction_is_deterministic_across_two_builds`; `determinism.rs` — five tests |
| 6 | a reconstructed state never reads out-of-band data | a body that does not hash to the receipt's digest is refused (`PayloadDigestMismatch { index: 1 }`); a receipt with no body is refused (`MissingPayload { index: 1 }`); the state at tick 4 is unchanged by two later receipts | `kill.rs` — `a_body_that_does_not_match_the_chain_is_refused`, `a_receipt_with_no_body_is_refused`, `the_state_at_a_tick_is_unchanged_by_later_receipts` |

## 3. The gates `[measured]`

| Gate | Command | Result |
|---|---|---|
| Tests, stable | `cargo test` | **59 passed, 0 failed** (11 unit + 6 determinism + 3 genesis + 5 golden + 12 kill + 7 reconstruct + 11 vacuity + 4 doctest) |
| Tests, MSRV | `cargo +1.70.0 test` | **59 passed, 0 failed** |
| Cargo.lock discipline | `sha256sum Cargo.lock` before → move aside → `cargo +1.70.0 test` → restore | before `fc8fed2827c662419759e3f564429f55610252243a9a5fd2b70401b827a8ab14`, after `fc8fed2827c662419759e3f564429f55610252243a9a5fd2b70401b827a8ab14`, `cmp` reports **identical**. The lockfile that cargo 1.70.0 regenerated was also byte-identical to the original. |
| Lint, stable | `cargo clippy --all-targets -- -D warnings` | **clean**, exit 0, zero warnings |
| Lint, CI drift | `cargo +1.101.0 clippy --all-targets -- -D warnings` | **clean**, exit 0, zero warnings |
| Format | `cargo fmt --check` | **clean**, exit 0, no diff |

Toolchains: `cargo 1.99.1` / `rustc 1.99.1` (stable), `cargo 1.70.0`,
`cargo 1.101.0`.

## 4. Goldens `[measured]`

Pinned from a real run of the five-receipt sample, then checked against a
second, independently built run (`tests/golden.rs`):

- the audit text at tick 4, verbatim;
- the world-state fingerprint at tick 0 —
  `9a00416a22c107d8e3f88419e357d0dd6fdf36ea88dbbb2fdedcf9aa8d8a3ddc`;
- the world-state fingerprint at tick 4 —
  `2fc6ec7ff43cc68b65b7279567bb3e1b8ef0cdf3f3a087cb1920d95a58f3ddb7`;
- the canonical world-state bytes at tick 4;
- the chain head —
  `ea2638353f759c4c7f8e0b5d7f30bec386c0471f30c851452351d58a3b45cd63`;
- the event-log digest —
  `80e2e83d3b15bb8056355a220520aee7ef48b3cd662f07a3a62e6dbb59ba172a`;
- the payload encoding of one cell write —
  `5258504c310100000001070000002a00000000000000`.

The replay harness's final fingerprint equals the explorer's fingerprint of
the state at the last tick (`2fc6ec…`), which is the cross-check that the
two mechanisms are computing one thing. `[proved]`

## 5. The vacuity audit `[proved]`

Every constraint the crate claims has a constructible failure mode and a
test that fires it.

| Constraint | Failure mode | Constructible? | Firing test |
|---|---|---|---|
| The chain is intact | a stored receipt edited in place | yes | `vacuity.rs::the_chain_constraint_has_a_constructible_failure_mode` |
| A body must be attested to the chain | body swapped after the fact | yes | `kill.rs::a_body_that_does_not_match_the_chain_is_refused` |
| A body must be present | receipt with no body attached | yes | `kill.rs::a_receipt_with_no_body_is_refused` |
| A body must be readable | body committed to by the chain but not a payload | yes | `vacuity.rs::every_world_error_is_reachable` |
| The payload encoding is canonical | five distinct decode failures | yes | `vacuity.rs::every_payload_error_is_reachable` (all five) |
| The first divergence is exact | a difference planted at k must be found at k and at no neighbour | yes | `kill.rs` — the `assert_localized` family |
| The field vocabulary is complete | every one of the fourteen names planted in turn | yes | `vacuity.rs::every_diverged_field_is_reachable` |
| Reconstruction is deterministic | two builds compared byte for byte | yes | `determinism.rs` — five tests |
| The state at tick t does not depend on later receipts | a later receipt changes the world | yes | `vacuity.rs::the_prefix_constraint_has_a_constructible_failure_mode` |
| The chain's prehistory binds | same receipts over different genesis | yes | `genesis.rs` — three tests |
| No value is rounded or approximated during the fold | — | **declared unreachable by construction**: every value in the world is an `i64`, `u32` or `u64`, there is no float in the crate, and the fold only copies values. Proxy test: `i64::MAX` and `i64::MIN` survive the fold bit for bit. | `vacuity.rs::the_unreachable_faults_are_unreachable_by_construction` |
| Two readers cannot read the same bytes differently | — | **declared unreachable by construction**: the payload encoding is canonical and total — one byte string per set of records, and every byte string that decodes decodes to one set. Proxy test: encoding is injective and decoding inverts encoding. | same test |

Every error variant in the crate is reachable and fired: 4 `WorldError`,
5 `PayloadError`, 2 `RunError`. Every one of the 14 `DivergedField` names
is planted and named correctly. No name in the vocabulary is decoration.

## 6. Composition `[measured]`

Composed **by version**, from real published crates, not mapped without
depending:

| Crate | Version | Why by version is right |
|---|---|---|
| `receipt-ledger` | 0.1.0 | the chain mechanism is theirs; this crate adds the reader on top, not a new chain |
| `honest-core` | 0.1.2 | the closed decision vocabulary, so a refusal is always one of the known kinds |
| `determinism-harness` | 0.1.1 | published on crates.io with `rust-version = "1.70"` and zero dependencies, so it is composable by version; it supplies the independent first-divergence comparator |

`determinism-harness` was checked on crates.io with a `User-Agent` header
before the decision was made. It **is** published, so the "compose by
version" branch applies and the "map without depending" branch does not.

Zero third-party dependencies. `forbid(unsafe_code)`, `warn(missing_docs)`,
MSRV 1.70, edition 2021, `publish = false` at that session; subsequently published on crates.io (max 0.2.0 at this prose correction).

## 7. Name `[measured]`

`receipt-explorer` was checked against crates.io with a `User-Agent`
header, before and after the build:

```
GET https://crates.io/api/v1/crates/receipt-explorer   ->  HTTP 404
```

The dated HTTP 404 stays. Subsequently published on crates.io (max 0.2.0 at this prose correction).

HTTP 404 is crates.io's answer for a name that does not exist, so the name
is **free**. Checked twice, on 2026-12-30 and again at the end of this
build.

## 8. What this crate does not claim `[unverified]`

- That the payload vocabulary `RXPL1` is the vocabulary the rest of the
  family should use. It is this crate's own, stipulated, canonical.
- That a receipt-level diff is the right unit for a journal that can
  insert records. It is positional, by design; see `DISCOVERY.md` §3.
- That the digest binding is the strongest binding available. A hash says
  "these are the bytes"; it does not say "these bytes are the effect".
  See `DISCOVERY.md` §5.
- That the two mechanisms can disagree in some case not planted here. Every
  planted case agrees; that is evidence, not proof.

---

# receipt-explorer 0.2.0 — persisted-image exploration

The 0.1.0 kill text above stays frozen. This section records the 0.2.0
battery. Kill text for 0.2.0 lives in `PRE-REGISTRATION-0.2.0.md` and was
not edited after the first measurement.

## 0. Pre-registration

`PRE-REGISTRATION-0.2.0.md` sha256
`e5a7a01b595dbe6632ac035de91054c7879dfca7a0d561160e6d19fd2fdbedc9`,
frozen 2027-01-01T02:27:06Z before any crate test of this battery ran.
Hash re-checked after the run: unchanged. Kill text was not re-tuned.

## 1. Gates `[measured]`

| gate | result |
|---|---|
| `cargo test --locked` stable 1.99.1 | **69/69** passed (11 unit, 6 determinism, 3 genesis, 5 golden, 12 kill, 9 persist, 7 reconstruct, 11 vacuity, 5 doctest) |
| 0.1.0 suite re-fire | **59/59** (11 unit, 6 determinism, 3 genesis, 5 golden, 12 kill, 7 reconstruct, 11 vacuity, 4 original doctests) |
| `cargo +1.70.0 test --locked` | **69/69** passed, same split |
| `cargo +1.101.0 clippy --all-targets --locked -- -D warnings` | clean |
| `cargo fmt --check` | clean |
| `#![forbid(unsafe_code)]` | present |
| third-party crates | 0; tree is receipt-ledger 0.2.0, honest-core 0.1.2, determinism-harness 0.1.1, weight-journal 0.1.2 |

The lockfile is version 3, generated with cargo 1.70. `cargo +1.70.0 test
--locked` read it. The pre-registered lock-aside procedure was not used.
Lock sha256 after the MSRV run:
`fe9a3a81c1f655c7b3cfd459a90177c2781189e7e94909bda41064a364bfcad1`.

Caret pins on honest-core would have been able to select a later 0.1.x.
The measured manifest uses exact pins `receipt-ledger =0.2.0`,
`honest-core =0.1.2`, `determinism-harness =0.1.1`.

Existing 0.1.0 sources `src/diff.rs`, `src/payload.rs`, `src/replay.rs`,
`src/world.rs`, and the 0.1.0 test files are byte-identical to the
published 0.1.0 tarball. `src/run.rs` gained `image`, `anchor_sidecar`,
and crate-private `from_parts`. Existing `audit_text`, verdict phrases,
and goldens stayed byte-identical.

## 2. Plants `[measured]`

Fixture: the five-receipt sample from `tests/common/mod.rs`, default
genesis. Image is `Run::image()`. Sidecar is `Run::anchor_sidecar()`.

| ID | observed |
|---|---|
| P1 | `chain OK-UNANCHORED; records 5/5; internally consistent; no anchor was supplied`. Decoded run root equals the in-memory sample root. `audit_text(4)` equals the in-memory audit text. |
| P2 | `chain ANCHORED; records 5/5; chain matches the supplied anchor` |
| P3 | named/planted **5/5**. Each head flip refused and named that record. Record 2 render: `chain REFUSED; records 0/0; persisted image refused: record 2 stored head does not match the chain` then `record 2` |
| P4 | seed `0xE7010001`, 64 flips. refused/flips **64/64**. accepted_as_original/flips **0/64** |
| P5 | rewrite with receipt 2 timestamp 301. Without the original sidecar: `OK-UNANCHORED`, records 5/5. With the original sidecar: `REFUSED`, `end of log does not match the anchor: FinalHead` |
| P6 | tampered record 2 refused: `persisted image refused: record 2 stored head does not match the chain`. No `checked verdict` line |
| P7 | clean image, bodies supplied: `receipt 0: checked verdict ACCEPT` through `receipt 4: checked verdict ACCEPT`, with `receipt 3: checked verdict REFUSE-STALE`. A swapped body at receipt 1 refused and named index 1 |
| P8 | in-memory `audit_text(4)` still contains `ACCEPT` and `REFUSE-STALE`. The pinned golden in `tests/golden.rs` re-fired byte-identical |

P1 render, verbatim:

```text
chain OK-UNANCHORED; records 5/5; internally consistent; no anchor was supplied
```

P5 with the original sidecar, verbatim:

```text
chain REFUSED; records 0/0; persisted chain refused: end of log does not match the anchor: FinalHead
```

The refusal prints `records 0/0` because decode of the rewritten image
succeeds and the later anchor check fails before a checked count is
reported. The denominator is still printed.

## 3. Kill status

| kill | observed |
|---|---|
| 1. 0.1.0 suite not 59/59, or an in-memory golden or verdict phrase changes | **NOT TRIGGERED** (59/59; goldens held) |
| 2. P3 tampered image accepted, or refusal does not name the exact index | **NOT TRIGGERED** (named/planted 5/5) |
| 3. seeded flip accepted as the original chain, or denominator not printed | **NOT TRIGGERED** (accepted_as_original/flips 0/64; refused/flips 64/64) |
| 4. rewritten image fails to report `OK-UNANCHORED` without the original anchor, or is accepted with it | **NOT TRIGGERED** |
| 5. refused image renders a stored verdict as a successful check | **NOT TRIGGERED** |
| 6. kill text or expected-verdict table edited after the first measurement | **NOT TRIGGERED** |

## 4. What stayed `[design]`

- Payload bodies inside the RLDG image. The image carries digests. Bodies
  stay caller-supplied.
- Recovering genesis from the image. Genesis is not in the RLDG image or
  the RLAN sidecar. The default path uses receipt-ledger default genesis.
  A caller with other genesis bytes uses the `*_with_genesis` entry points.
- A signature over the image or the sidecar.
- Alignment-aware diffing.
- In-memory `Run::verify()` still returns the ledger outcome. The 0.1.0
  tests only check that it succeeds. Persisted-image exploration is the
  path that reports `OK-UNANCHORED` rather than a plain OK.

## 5. What this run does not show

- crates.io reverse dependencies of receipt-explorer: **0**. No consumer
  tree was re-gated.
- That a flip which still decodes to a different valid chain is refused.
  The frozen P4 rule allows a flip that decodes to a different root. The
  measured campaign refused 64/64, so that allowance was not used.
- Signature forgery or a second preimage of the chain head.