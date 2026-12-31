# receipt-explorer — DISCOVERY

Dog-fooding the seeds, not summarising them.

**Seeds read in full:**

- `.research-cache/vision/CONSTITUTIONAL-STACK.md`
- `.research-cache/vision/seeds-accountable-emergence/02-mechanisms.md`
- `.research-cache/vision/seeds-accountable-emergence/03-critique.md`
- `.research-cache/vision/seeds-accountable-emergence/05-linter.md`
- `.research-cache/vision/seeds-accountable-emergence/07-final-critique.md`
- `.research-cache/vision/HONEST-COGNITION.md`
- `.research-cache/vision/OPEN-QUESTIONS-FOR-DISCOVERY.md`

Labels used below: `[measured]` (a number a run produced), `[proved]` (a
test fires), `[design]` (a choice this crate made and states), `[inferred]`
(a reading of the seeds, not a test), `[unverified]` (a claim nobody has
checked yet).

---

## 1. What was folded

### 1.1 The world-state is a fold over the journal — and that is the whole
### enforcement discipline

`02-mechanisms.md` §2 says the medium is an append-only journal and the
world-state is a *fold* over it, and it says the discipline is that the
world-state "must be *computed from* the journal, not *mutated alongside*
it. Any state that exists outside the fold is a state outside the
jurisdiction."

This crate has no other way to produce a world. `Run::state_at(t)` folds
receipts `0..=t` and returns the result; there is no setter, no side
table, no cache of "the current state". A test cuts the chain in half and
checks that the state at tick `t` of the whole run is byte-identical to the
state at tick `t` of the truncated run. `[proved]`

### 1.2 "A constraint is only as strong as the failure mode it names"

`05-linter.md` §1. This crate takes the sentence literally, in both
directions, and treats it as the design rule for its own error type: every
error variant names a receipt, and every error variant has a test that
fires it. Four world errors, five payload errors, two run errors, fourteen
divergence field names — all constructible, all tested. `[proved]`

### 1.3 The external check the linter asked for

`05-linter.md` §6 says the totality constraints are both broken, that the
`state/1` constraint "references `state/1`, which is defined nowhere", and
that the fix is to "demote the constraints to one primitive declaration and
one external check" — totality "cannot be a derived constraint — it's a
claim about the implementation, that every mutation path passes through
the journal. That's a primitive plus a build-gate, not a theorem."

This crate *is* that external check, for the reading side. It does not
argue that the fold is total; it takes two chains and shows you where they
stop agreeing, and it refuses to fold a body the chain did not commit to.
The claim about the implementation stays a build-gate; the check is
executable. `[design]`

### 1.4 "Run tick 0"

`07-final-critique.md` ends with "stop amending, run tick 0", and records
the honest status as "a syntactically disciplined, semantically honest
specification of an unverified claim". This crate is a tick 0 for one
organ: the reading side of the journal. It answers the critique's
practical question — "can this be BUILT at sane cost" — for one piece:
1,754 lines of library code and 1,310 lines of tests, three published
sibling crates, no third-party dependency, and a pre-registered kill that
fires. `[measured]`

---

## 2. What the seeds did NOT anticipate

This is the part the seeds asked for.

### 2.1 The fold is over *(journal ⊕ attested bodies)*, not over the journal

`02-mechanisms.md` §2 says "the act *is* its record" and "the journal entry
*is* the effect". Building the reader against the real `receipt-ledger`
shows this is true of the **decision** and not of the **effect**.

A `Receipt` carries `actor`, `action_kind`, `payload_digest`, `verdict`,
`timestamp_logical` and `locus`. It does **not** carry what the act did to
the world — it carries the *digest* of the bytes that say so. So the
journal alone cannot produce a world state. The world state is the fold
over the journal **plus the bodies the journal names**, and the bodies
live outside the journal.

This is not pedantry. It decides what "no effect without a record" means.
If the body is not in the record, then the record does not contain the
effect; it contains a *pointer* to the effect, and the pointer is only as
good as the digest check. A reader that folds the body without checking
the digest is folding bytes the chain never vouched for.

So this crate's rule is: the fold is over the journal **and** the
attested bodies, and the attestation check is part of the fold's type, not
a check that happens afterwards. A body whose hash does not match the
digest is refused, and the refusal names the receipt. `[proved]`

The seeds' §2 failure mode — "if any path exists that produces an effect
outside the journal (a side-channel API, a direct memory write, a call
that 'goes around' the journal)" — is real, and it is *checkable here in
a way the seeds did not state*: not by inspecting the capability graph, but
by showing that the reader has exactly one input path and that path
refuses anything the chain did not name.

### 2.2 Totality has a direction, and the seeds only stated one of them

The seeds state totality as "**no effect without a record**". Every effect
is recorded. Fine. But the explorer's three constructible refusals are the
*converse*: a record whose effect cannot be reconstructed.

- a receipt whose body was never brought (`MissingPayload`);
- a receipt whose body has been swapped (`PayloadDigestMismatch`);
- a receipt whose body is committed to but is not readable
  (`PayloadUndecodable`).

A journal can be perfectly total in the seeds' direction and still be
partial in this one: every act is recorded, and some of those records
cannot be replayed. The seeds' spec never asks what the fold should do
with such a receipt, because in the seeds' model the record *is* the
effect, so the question cannot arise.

This crate's answer is that the question must arise and must have a named
answer: **a record with no reconstructible effect is not a record of an
act.** The fold refuses, and the refusal names the receipt, so the hole
in the jurisdiction is *visible* rather than silent. This is the seeds'
own "the shape of the hole is recorded" (mechanism §11) applied to the
reading side, and the seeds never applied it there. `[proved]`

### 2.3 A report is only as strong as its second, independent witness — the
### two-number law applied to names

The family already has a two-number law: two independent computations that
must agree, or the merge is broken. The seeds never extend it to outputs
that are not numbers.

A diff says "receipt 6, and the field that differs is
`payload.cell_value`". That is a *narrative* output — a name, not a
number — and a narrative output asserted by one mechanism is worth exactly
what that mechanism is worth. So the pre-registered kill required a second
mechanism that knows nothing about the field vocabulary: the replay harness
fingerprints the folded world after every step and reports the first step
at which two replays disagree. It cannot name a field. It can only say
"step 6".

The generalisation, which the seeds did not draw: **for any output that is
not a number, the second witness must be computed in a vocabulary disjoint
from the first's.** If both mechanisms could say "cell value", their
agreement would be one mechanism talking to itself. `[proved]`

### 2.4 The vacuity-lint line the seeds opened is a special case of a
### method, not a tool

`OPEN-QUESTIONS-FOR-DISCOVERY.md` opens a new line: "constraint-vacuity-lint:
a tool that detects vacuous prohibitions (derived rights, undefined
predicates under NAF, inverted permissions, constraints naming no failure
mode)."

Building the diff made the shape of that line clearer than the seeds
stated it. What the linter wants — *does this constraint name a failure
mode, and can that failure mode actually occur?* — is the same question
the diff has to answer about itself: *does this checker name a failure
mode, can that failure mode be constructed, and does the checker name it
correctly when it occurs?*

So the transferable unit is not "a Prolog linter". It is: **give every
checker a closed vocabulary of failure names, make each name constructible,
and test the checker by planting each name in turn.** This crate ships
that pattern as a working instance over 14 field names: each is planted,
and the diff is required to name it. `[proved]`

### 2.5 "Unreachable fault" is the mirror of vacuity, and the seeds' linter
### has no category for it

The seeds' linter finds constraints that *cannot fire*. This crate needs
the opposite claim: that a fault *cannot happen*. Two of its claims are
of this kind — no value is ever rounded or approximated during the fold,
and two readers can never read the same bytes into different records.

Neither is checkable by firing a test, because there is nothing to fire.
The method that works is: **name the construction that would produce the
fault, show that the construction does not exist, and test the nearest
thing that does.** Here: the fold copies `i64`/`u32`/`u64` values and
there is no float in the crate at all, so the nearest test is that
`i64::MAX` and `i64::MIN` survive the fold bit for bit; and the payload
encoding is canonical and total, so the nearest test is that encoding is
injective and that decoding inverts encoding.

The seeds' linter has a name for "this constraint is vacuous" and no name
for "this fault is impossible". They are the same question asked in two
directions, and a vacuity audit that only runs one direction is half an
audit. `[proved]`

### 2.6 The seeds' tick is not the family's tick, and the difference is
### load-bearing

The seeds' tick 0 is a simulation step. The family's tick is a receipt's
position in its chain. `05-linter.md` §5 already caught one constraint
that was "standing, not tick-indexed" — a constraint that read the world at
tick 500 as invalid because the seed's joint object had died.

This crate pins tick to the chain's own numbering and nothing else: tick
`t` is the fold of receipts `0..=t`, counted the way the chain counts them.
One consequence is worth stating because it makes the seeds' demand
literal: "run tick 0" now means "the first receipt", and the
prefix-independence check is a one-line property rather than a modelling
decision. `[design]`

### 2.7 The field vocabulary of a diff is *seeded*, and the seeds'
### trichotomy had nowhere to put it

`05-linter.md` §5 and `07-final-critique.md` both insist on the trichotomy
— seeded / emergent / constitutional — because "accountable emergence"
over-advertises when a headline institution was handed in at tick 0.

Now apply the trichotomy to a tool's *output*. In `DivergedField`, the
fourteen names are stipulated: this crate chose them, they are not derived
from the receipts, and a different reader could choose differently. The
*index* — the first differing receipt — is emergent from the two runs: it
is not chosen, it is found. So a diff has a seeded half and an emergent
half, and the two sit in the same struct.

Nobody in the seeds had to answer "which parts of my tool's output did I
choose?", because they had not built one. The trichotomy is about
institutions in a field; it turns out to apply just as well to the
vocabulary of a report, and applying it is how a reader knows that
`payload.cell_value` is a stipulation and not a discovered fact. `[design]`

### 2.8 The prehistory is part of the chain and not part of any receipt

Found by building the tool and nearly shipping a trap.

The diff compares receipts. The genesis is the chain's prehistory, and it
is not a receipt — `receipt-ledger` keeps it out of band, by design. So two
runs carrying byte-identical receipts over *different* genesis bytes are
different chains, and a receipt-level diff correctly reports "no
divergence" about them. Which is exactly what a reader would misread as
"the same run".

This is §2.2 again, one level up: the journal's prehistory is part of what
the chain means, and the binding to it is not a receipt, so a
receipt-level checker cannot see it. The report therefore carries
`same_chain` separately from `divergence`, and `identical()` requires
both. A tool that says "no divergence" without saying "but these are
different chains" is a trap; this one does not set it. `[proved]`

---

## 3. What was deferred, and why

| Deferred | Why |
|---|---|
| The Prolog vacuity-lint itself | The seeds' new line needs the constraint corpus and a dialectic, not a receipt chain. The *method* transfers (§2.4) and ships here as a working instance; the linter is a separate crate with a different input format. |
| Alignment-aware diffing (insertion vs. change) | The diff is positional, which is what "the first differing receipt" means. An inserted receipt shifts every later index, and the report says "differ at index k" without claiming *why*. Choosing an alignment policy would be a stipulation of the kind the trichotomy asks us to mark as seeded — so it is deferred rather than made silently. |
| Diffing two systems with different payload vocabularies | The payload vocabulary (`RXPL1` kinds) is a per-system stipulation. A cross-vocabulary diff needs a mapping nobody has stated. |
| Sealing and contesting (mechanism §10, witness-receipt) | This crate reads chains that are fully visible. Sealing changes what a reader can see, which is a different organ's question. What this crate does provide is the primitive a sealing layer would sit behind: `payload_attested` / `fully_attested` say exactly which bodies are the ones the chain vouched for. |
| Reading the seeds' Prolog dialectic directly | Deferred to the same crate as the vacuity-lint. |

---

## 4. What this crate says back to the seeds

1. **The fold needs its second operand named.** "The world-state is a fold
   over the journal" is right and incomplete: it is a fold over the
   journal *and the bodies the journal names*, and the binding between
   them is the digest. Say it that way and the totality question becomes
   answerable. (§2.1)

2. **State totality in both directions.** "No effect without a record"
   plus "no record without a reconstructible effect" is the pair that
   closes the hole. The first alone leaves a journal that is total and
   unreadable. (§2.2)

3. **The external check the linter asked for is differential.** A build
   gate for the totality claim needs something to compare against, and the
   comparison has to be made by a mechanism whose vocabulary does not
   overlap the one being checked. (§1.3, §2.3)

4. **Vacuity audits run both ways.** Name the faults that cannot happen,
   not only the constraints that cannot fire. (§2.5)

5. **Every report needs a second witness with a disjoint vocabulary.**
   The two-number law generalises from numbers to names. (§2.3)

6. **Apply the trichotomy to tools, not only to institutions.** The field
   vocabulary of a diff is seeded; the index it reports is emergent. (§2.7)

7. **The chain's prehistory binds too.** If the genesis is out of band,
   then a receipt-level checker is blind to it, and any tool that reports
   at receipt granularity must say so. (§2.8)

---

## 5. Open questions this crate leaves

- `[unverified]` Is a first-divergence report over *positional* receipts
  the right unit for a field that inserts records? The seeds' journal is
  append-only, so this has not arisen for them. It arises the moment a
  system can insert.
- `[unverified]` Does the same "two witnesses, disjoint vocabularies" rule
  have to hold for the seeds' *narrative* outputs (self-model revisions,
  rationalisations)? Those are records whose content is avowal-class and
  therefore unverifiable (mechanism §11) — so what is the second witness
  for an avowal? This crate's answer for verifiable records does not
  obviously extend.
- `[unverified]` If the receipt's `payload_digest` is the only binding
  between a record and its effect, is a digest the right *kind* of
  binding? A hash says "these are the bytes"; it does not say "these bytes
  are the effect" — that is a convention every producer must honour. The
  seeds' "no effect without a record" is a claim about the whole
  implementation, and this crate checks it only for the bodies it is
  handed.