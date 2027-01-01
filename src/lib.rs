//! # receipt-explorer
//!
//! A forensic time-travel debugger for chains of receipts.
//!
//! A chain of receipts records *what was decided*: who acted, what they
//! did, the decision that came with it, when, and where. That is enough to
//! check a chain, but not enough to *read* it. This crate reads it.
//!
//! Three things it does:
//!
//! - **Reconstruct.** Given a chain and the payload bodies it commits to,
//!   it folds the chain into the state of the world at any tick. The state
//!   at tick `t` is the fold of the first `t + 1` receipts and nothing
//!   else: there is no state that the chain does not account for.
//! - **Diff.** Given two runs, it says where they first parted company —
//!   the exact index of the first differing receipt and the name of the
//!   field that differs — and it says so twice, by two independent
//!   mechanisms that must agree.
//! - **Show.** At a chosen tick it renders the cells, the memory writes and
//!   the policy evaluations in plain language, so somebody who did not
//!   write the system can read what happened.
//!
//! ## What it needs, and why
//!
//! A receipt carries the *digest* of the payload it stands for, never the
//! payload itself. That is deliberate: the chain says which bytes are
//! allowed, and the bytes are the reader's business. So a reader needs
//! both, and this crate refuses to use a payload body whose hash does not
//! match the digest on the chain. A body that does not match is not
//! out-of-band data, it is a fault, and the fault names the receipt.
//!
//! A persisted RLDG image can be explored the same way. Decode happens
//! first. A record fault names the exact index. Without an anchor sidecar
//! the chain status is `OK-UNANCHORED`. A stored verdict is rendered only
//! after that re-derivation.
//!
//! ## Example
//!
//! ```
//! use receipt_explorer::{Payload, RunBuilder, Verdict};
//!
//! let mut payload = Payload::new();
//! payload.cell_write(7, 42);
//!
//! let mut builder = RunBuilder::new();
//! builder
//!     .push(
//!         "scout",
//!         "move-cell",
//!         &payload.encode(),
//!         Verdict::Accept,
//!         1_700_000_000_000,
//!         None,
//!     )
//!     .unwrap();
//! let run = builder.build();
//!
//! let state = run.state_at(0).unwrap();
//! assert_eq!(state.cell(7).unwrap().value, 42);
//!
//! let report = receipt_explorer::compare(&run, &run);
//! assert!(report.divergence.is_none());
//! assert!(report.agreement);
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod diff;
pub mod explore;
pub mod payload;
pub mod replay;
pub mod run;
pub mod world;

pub use diff::{compare, diff, DiffReport, DivergedField, Divergence};
pub use explore::{
    explore_image, explore_image_with_anchor, explore_image_with_genesis,
    explore_image_with_genesis_and_anchor, render_checked_verdicts, run_from_image,
    run_from_image_with_genesis, ExploreError, ExploreReport,
};
pub use payload::{
    payload_digest, Payload, PayloadError, PayloadKind, PayloadRecord, TAG as PAYLOAD_TAG,
};
pub use replay::{ExplorerMachine, DEFAULT_SEED};
pub use run::{Run, RunBuilder, RunError};
pub use world::{
    CellState, MemorySlot, MemoryWrite, PolicyEvaluation, WorldError, WorldState, STATE_TAG,
};

/// The decisions a chain can carry, re-exported so a reader needs one
/// import for the whole vocabulary.
pub use honest_core::{Anchor, Cert, Outcome, Refusal, Value, Verdict, WhereMeasured};

/// The chain itself, re-exported so a reader can check a run without
/// reaching for a second crate.
pub use receipt_ledger::{Digest, Entry, Ledger, Receipt, VerifyFault};

/// The replay machinery of `determinism-harness`, re-exported for callers
/// who want to hold a trace of their own.
pub use determinism_harness::{Drift, DriftCause, Event, EventLog, TraceDigests};

/// The crates this one is built from, re-exported so that a reader can
/// reach their types without a second dependency line.
pub use determinism_harness;
pub use honest_core;
pub use receipt_ledger;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
