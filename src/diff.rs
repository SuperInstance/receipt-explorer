//! Where two runs first part company.
//!
//! A chain is a list, so two chains have exactly one first place where they
//! disagree. This module finds it, and says which field disagrees — not
//! just "these runs differ", but "receipt 6, and the value written to cell
//! 7 was 42 on the left and 43 on the right".
//!
//! Two rules make the answer usable:
//!
//! - **The first one wins.** The search stops at the first differing
//!   receipt. A later difference never moves the reported index.
//! - **The index is the index.** Receipt 0 is the first receipt, and the
//!   reported index is its position, counted from zero, exactly as the
//!   chain counts it. There is no off-by-one to get wrong, because there is
//!   only one numbering and it is the chain's own.
//!
//! The field names are checked by a test that plants a difference in each
//! one in turn, so no name in the list can be a decoration.

use determinism_harness::DriftCause;
use honest_core::{Verdict, WhereMeasured};

use crate::payload::{Payload, PayloadRecord};
use crate::run::Run;

/// Which field of a receipt first differs between two runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DivergedField {
    /// Who acted.
    Actor,
    /// What kind of action it was.
    ActionKind,
    /// Which kind of world record the payload carried.
    PayloadKind,
    /// Which cell the payload acted on.
    PayloadCell,
    /// The value written to a cell.
    PayloadCellValue,
    /// Which memory slot the payload wrote.
    PayloadSlot,
    /// The value written to a memory slot.
    PayloadSlotValue,
    /// Which policy was evaluated.
    PayloadPolicy,
    /// Which cell the policy was evaluated against.
    PayloadPolicySubject,
    /// The digest the chain committed to for the payload.
    PayloadDigest,
    /// The decision that came with the receipt.
    Verdict,
    /// The logical timestamp.
    TimestampLogical,
    /// Where the action was measured.
    Locus,
    /// How many receipts, or how many payload records, there are.
    Length,
}

impl DivergedField {
    /// The stable name of this field.
    pub const fn name(self) -> &'static str {
        match self {
            DivergedField::Actor => "actor",
            DivergedField::ActionKind => "action_kind",
            DivergedField::PayloadKind => "payload.kind",
            DivergedField::PayloadCell => "payload.cell",
            DivergedField::PayloadCellValue => "payload.cell_value",
            DivergedField::PayloadSlot => "payload.slot",
            DivergedField::PayloadSlotValue => "payload.slot_value",
            DivergedField::PayloadPolicy => "payload.policy",
            DivergedField::PayloadPolicySubject => "payload.policy_subject",
            DivergedField::PayloadDigest => "payload.digest",
            DivergedField::Verdict => "verdict",
            DivergedField::TimestampLogical => "timestamp_logical",
            DivergedField::Locus => "locus",
            DivergedField::Length => "length",
        }
    }
}

impl core::fmt::Display for DivergedField {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.name())
    }
}

/// The first place two runs disagree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Divergence {
    /// The position of the first differing receipt, counted from zero.
    pub index: usize,
    /// Which field differs.
    pub field: DivergedField,
    /// What the left run has there.
    pub left: String,
    /// What the right run has there.
    pub right: String,
}

impl core::fmt::Display for Divergence {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "receipt {} differs in {}: left {}, right {}",
            self.index, self.field, self.left, self.right
        )
    }
}

/// The full answer about two runs.
///
/// The explorer's own diff and the independent replay harness are both run,
/// and the report says whether they agree. A disagreement is a fault in the
/// explorer, and it is reported rather than hidden.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffReport {
    /// The first difference, if there is one.
    pub divergence: Option<Divergence>,
    /// Whether the two mechanisms agree about the first difference.
    pub agreement: bool,
    /// The step index the independent harness reported.
    pub harness_index: Option<usize>,
    /// What the independent harness said diverged.
    pub harness_cause: Option<DriftCause>,
    /// Why the independent harness could not run, if it could not.
    pub harness_error: Option<String>,
    /// How many receipts the left run holds.
    pub left_len: usize,
    /// How many receipts the right run holds.
    pub right_len: usize,
    /// Whether the two runs are the same chain.
    ///
    /// The diff compares receipts. The genesis is the chain's prehistory and
    /// is not a receipt, so two runs can carry identical receipts over
    /// different genesis bytes and still be different chains. This flag says
    /// whether that happened.
    pub same_chain: bool,
}

impl DiffReport {
    /// The index of the first difference, if there is one.
    pub fn index(&self) -> Option<usize> {
        self.divergence.as_ref().map(|d| d.index)
    }

    /// Whether the two runs are the same chain with the same receipts.
    ///
    /// `divergence.is_none()` alone is not enough: it says the receipts
    /// match, and says nothing about the prehistory.
    pub fn identical(&self) -> bool {
        self.divergence.is_none() && self.same_chain
    }
}

/// The first receipt where two runs differ, and the field that differs.
///
/// The fields are checked in a fixed order: the actor, the action, the
/// payload's records (kind, cell, cell value, slot, slot value, policy,
/// policy subject), the payload's digest, the decision, the timestamp, the
/// locus, and finally the length. The order only matters when more than one
/// field differs at the same receipt; the index never moves.
pub fn diff(left: &Run, right: &Run) -> Option<Divergence> {
    let shared = left.len().min(right.len());
    for index in 0..shared {
        let lr = left
            .receipt(index)
            .expect("index below the length of the chain");
        let rr = right
            .receipt(index)
            .expect("index below the length of the chain");

        if lr.actor != rr.actor {
            return Some(Divergence {
                index,
                field: DivergedField::Actor,
                left: lr.actor.to_string(),
                right: rr.actor.to_string(),
            });
        }
        if lr.action_kind != rr.action_kind {
            return Some(Divergence {
                index,
                field: DivergedField::ActionKind,
                left: lr.action_kind.to_string(),
                right: rr.action_kind.to_string(),
            });
        }

        let lrecs = records(left, index);
        let rrecs = records(right, index);
        if let (Some(lrecs), Some(rrecs)) = (lrecs, rrecs) {
            if let Some(d) = compare_records(index, &lrecs, &rrecs) {
                return Some(d);
            }
        }

        if lr.payload_digest != rr.payload_digest {
            return Some(Divergence {
                index,
                field: DivergedField::PayloadDigest,
                left: digest_text(&lr.payload_digest),
                right: digest_text(&rr.payload_digest),
            });
        }
        if lr.verdict != rr.verdict {
            return Some(Divergence {
                index,
                field: DivergedField::Verdict,
                left: verdict_text(&lr.verdict),
                right: verdict_text(&rr.verdict),
            });
        }
        if lr.timestamp_logical != rr.timestamp_logical {
            return Some(Divergence {
                index,
                field: DivergedField::TimestampLogical,
                left: lr.timestamp_logical.to_string(),
                right: rr.timestamp_logical.to_string(),
            });
        }
        if lr.locus != rr.locus {
            return Some(Divergence {
                index,
                field: DivergedField::Locus,
                left: locus_text(&lr.locus),
                right: locus_text(&rr.locus),
            });
        }
    }
    if left.len() != right.len() {
        return Some(Divergence {
            index: shared,
            field: DivergedField::Length,
            left: format!("{} receipts", left.len()),
            right: format!("{} receipts", right.len()),
        });
    }
    None
}

/// Compare two runs and say whether the two mechanisms agree.
pub fn compare(left: &Run, right: &Run) -> DiffReport {
    let divergence = diff(left, right);
    let mut report = DiffReport {
        divergence: divergence.clone(),
        agreement: false,
        harness_index: None,
        harness_cause: None,
        harness_error: None,
        left_len: left.len(),
        right_len: right.len(),
        same_chain: left.genesis() == right.genesis() && left.root() == right.root(),
    };
    let left_trace = left.default_trace();
    let right_trace = right.default_trace();
    match (left_trace, right_trace) {
        (Ok(a), Ok(b)) => match determinism_harness::replay_compare(&a, &b) {
            Ok(()) => {
                report.agreement = divergence.is_none();
            }
            Err(drift) => {
                report.harness_index = Some(drift.step_index);
                report.harness_cause = Some(drift.cause);
                report.agreement = divergence.map(|d| d.index) == Some(drift.step_index);
            }
        },
        (Err(e), _) => {
            report.harness_error = Some(format!("left run could not be replayed: {e}"));
        }
        (_, Err(e)) => {
            report.harness_error = Some(format!("right run could not be replayed: {e}"));
        }
    }
    report
}

/// The records a receipt's payload carries, if the body is readable.
fn records(run: &Run, index: usize) -> Option<Vec<PayloadRecord>> {
    let bytes = run.payload_bytes(index)?;
    let payload = Payload::decode(bytes).ok()?;
    Some(payload.records().to_vec())
}

/// Compare two lists of world records, field by field.
fn compare_records(
    index: usize,
    left: &[PayloadRecord],
    right: &[PayloadRecord],
) -> Option<Divergence> {
    let shared = left.len().min(right.len());
    for i in 0..shared {
        let l = &left[i];
        let r = &right[i];
        if l.kind() != r.kind() {
            return Some(Divergence {
                index,
                field: DivergedField::PayloadKind,
                left: l.kind().name().to_string(),
                right: r.kind().name().to_string(),
            });
        }
        match (l, r) {
            (
                PayloadRecord::CellWrite {
                    cell: lc,
                    value: lv,
                },
                PayloadRecord::CellWrite {
                    cell: rc,
                    value: rv,
                },
            ) => {
                if lc != rc {
                    return Some(Divergence {
                        index,
                        field: DivergedField::PayloadCell,
                        left: lc.to_string(),
                        right: rc.to_string(),
                    });
                }
                if lv != rv {
                    return Some(Divergence {
                        index,
                        field: DivergedField::PayloadCellValue,
                        left: lv.to_string(),
                        right: rv.to_string(),
                    });
                }
            }
            (
                PayloadRecord::MemoryWrite {
                    cell: lc,
                    slot: ls,
                    value: lv,
                },
                PayloadRecord::MemoryWrite {
                    cell: rc,
                    slot: rs,
                    value: rv,
                },
            ) => {
                if lc != rc {
                    return Some(Divergence {
                        index,
                        field: DivergedField::PayloadCell,
                        left: lc.to_string(),
                        right: rc.to_string(),
                    });
                }
                if ls != rs {
                    return Some(Divergence {
                        index,
                        field: DivergedField::PayloadSlot,
                        left: ls.to_string(),
                        right: rs.to_string(),
                    });
                }
                if lv != rv {
                    return Some(Divergence {
                        index,
                        field: DivergedField::PayloadSlotValue,
                        left: lv.to_string(),
                        right: rv.to_string(),
                    });
                }
            }
            (
                PayloadRecord::PolicyEval {
                    policy: lp,
                    subject_cell: ls,
                },
                PayloadRecord::PolicyEval {
                    policy: rp,
                    subject_cell: rs,
                },
            ) => {
                if lp != rp {
                    return Some(Divergence {
                        index,
                        field: DivergedField::PayloadPolicy,
                        left: lp.to_string(),
                        right: rp.to_string(),
                    });
                }
                if ls != rs {
                    return Some(Divergence {
                        index,
                        field: DivergedField::PayloadPolicySubject,
                        left: ls.to_string(),
                        right: rs.to_string(),
                    });
                }
            }
            _ => unreachable!("kinds were compared above"),
        }
    }
    if left.len() != right.len() {
        return Some(Divergence {
            index,
            field: DivergedField::Length,
            left: format!("{} payload records", left.len()),
            right: format!("{} payload records", right.len()),
        });
    }
    None
}

/// A digest as hexadecimal.
fn digest_text(digest: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// A verdict as a short, readable phrase.
pub fn verdict_text(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Accept => "ACCEPT".to_string(),
        Verdict::Inconclusive => "INCONCLUSIVE".to_string(),
        Verdict::CouldNotLook => "COULD-NOT-LOOK".to_string(),
        Verdict::Refuse { why, cert } => match cert {
            None => why.code().to_string(),
            Some(c) => format!(
                "{} ({} {} = {}/{}, rule {})",
                why.code(),
                c.kind,
                c.unit,
                c.bound.num(),
                c.bound.den(),
                c.rule.unwrap_or("none")
            ),
        },
    }
}

/// A locus as a short, readable phrase.
pub fn locus_text(locus: &Option<WhereMeasured>) -> String {
    match locus {
        None => "no locus".to_string(),
        Some(w) => match (w.channel, w.frame) {
            (Some(c), Some(f)) => format!("channel {c} frame {f}"),
            (Some(c), None) => format!("channel {c}"),
            (None, Some(f)) => format!("frame {f}"),
            (None, None) => "whole".to_string(),
        },
    }
}
