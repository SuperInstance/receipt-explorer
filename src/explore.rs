//! Explore a persisted receipt-ledger image.
//!
//! The image is the RLDG v1 byte string `Ledger::to_bytes` writes. Decode
//! is `receipt-ledger` 0.2.0. A record fault names the exact index.
//!
//! The anchor is not in the image. Without an RLAN sidecar, a consistent
//! chain is `OK-UNANCHORED`. With a matching sidecar, it is `ANCHORED`.
//! A stored verdict is rendered only after the image has been decoded and
//! the chain re-derived.

use honest_core::{Anchor, Outcome};
use receipt_ledger::{anchor_from_bytes, AnchorError, DecodeError, Ledger};

use crate::run::Run;

/// Why a persisted image could not be explored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExploreError {
    /// The image failed strict decode.
    Decode(DecodeError),
    /// The anchor sidecar failed strict decode.
    Anchor(AnchorError),
    /// The decoded chain did not verify.
    Verify {
        /// First bad record, when the fault names one.
        index: Option<usize>,
        /// Fault text.
        detail: String,
    },
    /// A supplied body does not match the receipt digest.
    BodyMismatch {
        /// Receipt index.
        index: usize,
    },
    /// The body book does not have one entry per receipt.
    BodyCount {
        /// Receipts in the decoded image.
        receipts: usize,
        /// Bodies supplied.
        bodies: usize,
    },
}

impl ExploreError {
    /// The record index this fault names, when it names one.
    pub fn record_index(&self) -> Option<usize> {
        match self {
            Self::Decode(error) => error.record_index(),
            Self::Verify { index, .. } => *index,
            Self::BodyMismatch { index } => Some(*index),
            Self::Anchor(_) | Self::BodyCount { .. } => None,
        }
    }
}

impl core::fmt::Display for ExploreError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Decode(error) => write!(f, "persisted image refused: {error}"),
            Self::Anchor(error) => write!(f, "anchor sidecar refused: {error}"),
            Self::Verify { detail, .. } => write!(f, "persisted chain refused: {detail}"),
            Self::BodyMismatch { index } => {
                write!(
                    f,
                    "the payload body for receipt {index} does not match its digest"
                )
            }
            Self::BodyCount { receipts, bodies } => {
                write!(f, "body count {bodies}/{receipts} does not match the image")
            }
        }
    }
}

impl std::error::Error for ExploreError {}

/// The result of exploring a persisted image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExploreReport {
    /// `OK-UNANCHORED`, `ANCHORED`, or `REFUSED`.
    pub status: &'static str,
    /// Records checked, when decode succeeded.
    pub records: u64,
    /// Records the image declared, when decode succeeded.
    pub declared: u64,
    /// Record index named by a refusal, when there is one.
    pub record_index: Option<usize>,
    /// One line saying what happened.
    pub detail: String,
}

impl ExploreReport {
    /// The explorer output. A refusal names the record index when it has one.
    /// A successful unanchored check says `OK-UNANCHORED`.
    pub fn render(&self) -> String {
        let mut out = format!(
            "chain {}; records {}/{}; {}\n",
            self.status, self.records, self.declared, self.detail
        );
        if let Some(index) = self.record_index {
            out.push_str(&format!("record {index}\n"));
        }
        out
    }
}

fn refused(error: ExploreError) -> ExploreReport {
    ExploreReport {
        status: "REFUSED",
        records: 0,
        declared: 0,
        record_index: error.record_index(),
        detail: error.to_string(),
    }
}

fn status_of(outcome: Outcome) -> (&'static str, u64) {
    match outcome {
        Outcome::Anchored { records } => ("ANCHORED", records),
        Outcome::Unanchored { records } => ("OK-UNANCHORED", records),
    }
}

fn verify_ledger(ledger: &Ledger, anchor: Option<&Anchor>) -> Result<ExploreReport, ExploreError> {
    match ledger.verify(anchor) {
        Ok(outcome) => {
            let (status, records) = status_of(outcome);
            Ok(ExploreReport {
                status,
                records,
                declared: ledger.len() as u64,
                record_index: None,
                detail: match status {
                    "ANCHORED" => "chain matches the supplied anchor".to_string(),
                    _ => "internally consistent; no anchor was supplied".to_string(),
                },
            })
        }
        Err(fault) => {
            let index = match fault {
                receipt_ledger::VerifyFault::Record { index, .. } => Some(index),
                _ => None,
            };
            Err(ExploreError::Verify {
                index,
                detail: fault.to_string(),
            })
        }
    }
}

/// Decode `image` over the receipt-ledger default genesis and verify it
/// with no anchor. A consistent chain is `OK-UNANCHORED`.
pub fn explore_image(image: &[u8]) -> ExploreReport {
    explore_decoded(Ledger::from_bytes(image), None)
}

/// Decode `image` over `genesis` and verify it with no anchor.
pub fn explore_image_with_genesis(genesis: &[u8], image: &[u8]) -> ExploreReport {
    explore_decoded(Ledger::from_bytes_with_genesis(genesis, image), None)
}

/// Decode `image` and verify it against an RLAN anchor sidecar.
pub fn explore_image_with_anchor(image: &[u8], sidecar: &[u8]) -> ExploreReport {
    let anchor = match anchor_from_bytes(sidecar) {
        Ok(anchor) => anchor,
        Err(error) => return refused(ExploreError::Anchor(error)),
    };
    explore_decoded(Ledger::from_bytes(image), Some(&anchor))
}

/// Decode `image` over `genesis` and verify it against an RLAN sidecar.
pub fn explore_image_with_genesis_and_anchor(
    genesis: &[u8],
    image: &[u8],
    sidecar: &[u8],
) -> ExploreReport {
    let anchor = match anchor_from_bytes(sidecar) {
        Ok(anchor) => anchor,
        Err(error) => return refused(ExploreError::Anchor(error)),
    };
    explore_decoded(
        Ledger::from_bytes_with_genesis(genesis, image),
        Some(&anchor),
    )
}

fn explore_decoded(decoded: Result<Ledger, DecodeError>, anchor: Option<&Anchor>) -> ExploreReport {
    let ledger = match decoded {
        Ok(ledger) => ledger,
        Err(error) => return refused(ExploreError::Decode(error)),
    };
    match verify_ledger(&ledger, anchor) {
        Ok(report) => report,
        Err(error) => refused(error),
    }
}

/// Decode a persisted image into a run, with caller-supplied bodies.
///
/// The image carries digests, not bodies. Each body is checked when the
/// run is folded, the same way an in-memory run checks it.
pub fn run_from_image(image: &[u8], payloads: Vec<Option<Vec<u8>>>) -> Result<Run, ExploreError> {
    run_from_decoded(Ledger::from_bytes(image), payloads)
}

/// Decode a persisted image over `genesis` into a run.
pub fn run_from_image_with_genesis(
    genesis: &[u8],
    image: &[u8],
    payloads: Vec<Option<Vec<u8>>>,
) -> Result<Run, ExploreError> {
    run_from_decoded(Ledger::from_bytes_with_genesis(genesis, image), payloads)
}

fn run_from_decoded(
    decoded: Result<Ledger, DecodeError>,
    payloads: Vec<Option<Vec<u8>>>,
) -> Result<Run, ExploreError> {
    let ledger = decoded.map_err(ExploreError::Decode)?;
    if payloads.len() != ledger.len() {
        return Err(ExploreError::BodyCount {
            receipts: ledger.len(),
            bodies: payloads.len(),
        });
    }
    Ok(Run::from_parts(ledger, payloads))
}

/// Render stored verdicts only after the image decodes and the chain
/// re-derives.
///
/// A refused image returns an error and does not render a verdict. When
/// bodies are supplied, each body must hash to its receipt digest before
/// that receipt's verdict is rendered.
pub fn render_checked_verdicts(
    image: &[u8],
    bodies: Option<&[Vec<u8>]>,
) -> Result<String, ExploreError> {
    let ledger = Ledger::from_bytes(image).map_err(ExploreError::Decode)?;
    verify_ledger(&ledger, None)?;
    if let Some(bodies) = bodies {
        if bodies.len() != ledger.len() {
            return Err(ExploreError::BodyCount {
                receipts: ledger.len(),
                bodies: bodies.len(),
            });
        }
    }
    let mut lines = Vec::new();
    for (index, entry) in ledger.iter().enumerate() {
        if let Some(bodies) = bodies {
            if receipt_ledger::payload_sha256(&bodies[index]) != entry.receipt.payload_digest {
                return Err(ExploreError::BodyMismatch { index });
            }
        }
        lines.push(format!(
            "receipt {index}: checked verdict {}",
            entry.receipt.verdict.code()
        ));
    }
    Ok(lines.join("\n"))
}
