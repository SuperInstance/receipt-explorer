//! A run: a chain of receipts plus the payload bodies they commit to.
//!
//! A chain of receipts says *what was decided*. It does not carry the bytes
//! that say *what happened*; it carries only their digest. So a reader of a
//! chain needs two things, and this type is the pairing of them: the chain,
//! and a book of payload bodies, one per receipt.
//!
//! The pairing is checked, not assumed. Every body in the book must hash to
//! the digest on its receipt, or the run refuses to fold it. A body that is
//! not on the chain is not read: there is no path from a run's world state
//! to any byte the chain does not name.
//!
//! Two failure modes are constructible on purpose, because a forensic tool
//! that cannot demonstrate its own refusals is not worth much:
//!
//! - a receipt with **no body attached** (the body was never brought);
//! - a body that **does not match** the digest on its receipt (the body was
//!   swapped after the fact).

use honest_core::{Anchor, Outcome, Verdict, WhereMeasured};
use receipt_ledger::{Digest, Entry, Ledger, PushError, Receipt, VerifyFault};

use crate::payload::Payload;
use crate::replay::{self, ExplorerMachine, DEFAULT_SEED};
use crate::world::{MemoryWrite, PolicyEvaluation, WorldError, WorldState};

/// Why a run could not be built or changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunError {
    /// The chain refused the receipt.
    Push(PushError),
    /// There is no receipt at that index.
    NoSuchReceipt(usize),
}

impl core::fmt::Display for RunError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RunError::Push(e) => write!(f, "the chain refused the receipt: {e}"),
            RunError::NoSuchReceipt(i) => write!(f, "there is no receipt at index {i}"),
        }
    }
}

impl std::error::Error for RunError {}

/// Builds a run: a chain and a book of payload bodies, in step.
#[derive(Clone, Debug)]
pub struct RunBuilder {
    ledger: Ledger,
    payloads: Vec<Option<Vec<u8>>>,
}

impl Default for RunBuilder {
    fn default() -> Self {
        RunBuilder::new()
    }
}

impl RunBuilder {
    /// A builder over the default genesis.
    pub fn new() -> Self {
        RunBuilder {
            ledger: Ledger::new(),
            payloads: Vec::new(),
        }
    }

    /// A builder over caller-declared genesis bytes.
    pub fn with_genesis(genesis: &[u8]) -> Self {
        RunBuilder {
            ledger: Ledger::with_genesis(genesis),
            payloads: Vec::new(),
        }
    }

    /// Append a receipt and the payload body it stands for.
    ///
    /// The receipt's payload digest is computed from the bytes given, so the
    /// chain commits to exactly these bytes.
    pub fn push(
        &mut self,
        actor: &'static str,
        action_kind: &'static str,
        payload_bytes: &[u8],
        verdict: Verdict,
        timestamp_logical: u64,
        locus: Option<WhereMeasured>,
    ) -> Result<Digest, RunError> {
        let digest = receipt_ledger::payload_sha256(payload_bytes);
        let head = self
            .ledger
            .push(Receipt::new(
                actor,
                action_kind,
                digest,
                verdict,
                timestamp_logical,
                locus,
            ))
            .map_err(RunError::Push)?;
        self.payloads.push(Some(payload_bytes.to_vec()));
        Ok(head)
    }

    /// Append a receipt **without** a payload body.
    ///
    /// The chain commits to the digest of the empty body, but no body is
    /// brought, so folding this receipt is a fault rather than a guess.
    pub fn push_without_payload(
        &mut self,
        actor: &'static str,
        action_kind: &'static str,
        verdict: Verdict,
        timestamp_logical: u64,
        locus: Option<WhereMeasured>,
    ) -> Result<Digest, RunError> {
        let digest = receipt_ledger::payload_sha256(&[]);
        let head = self
            .ledger
            .push(Receipt::new(
                actor,
                action_kind,
                digest,
                verdict,
                timestamp_logical,
                locus,
            ))
            .map_err(RunError::Push)?;
        self.payloads.push(None);
        Ok(head)
    }

    /// Finish the run.
    pub fn build(self) -> Run {
        Run {
            ledger: self.ledger,
            payloads: self.payloads,
        }
    }
}

impl Run {
    /// Rebuild a run from a decoded ledger and the bodies it commits to.
    pub(crate) fn from_parts(ledger: Ledger, payloads: Vec<Option<Vec<u8>>>) -> Self {
        Run { ledger, payloads }
    }

    /// The persisted RLDG image of this run's chain.
    ///
    /// Payload bodies are not in the image. The anchor stays out of band.
    pub fn image(&self) -> Vec<u8> {
        self.ledger.to_bytes()
    }

    /// The RLAN anchor sidecar for this run.
    pub fn anchor_sidecar(&self) -> [u8; receipt_ledger::ANCHOR_LEN] {
        receipt_ledger::anchor_to_bytes(&self.ledger.anchor())
    }
}

/// A chain of receipts together with the payload bodies it commits to.
#[derive(Clone, Debug)]
pub struct Run {
    ledger: Ledger,
    payloads: Vec<Option<Vec<u8>>>,
}

impl Run {
    /// Start building a run.
    pub fn builder() -> RunBuilder {
        RunBuilder::new()
    }

    /// The chain.
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// The genesis bytes the chain starts from.
    ///
    /// The genesis is the chain's prehistory: it is not a receipt, so the
    /// receipt-level diff does not see it. Two runs built over different
    /// genesis bytes are different chains even when their receipts match
    /// exactly, and `compare` says so.
    pub fn genesis(&self) -> &[u8] {
        self.ledger.genesis()
    }

    /// How many receipts the run holds.
    pub fn len(&self) -> usize {
        self.ledger.len()
    }

    /// Whether the run holds no receipts.
    pub fn is_empty(&self) -> bool {
        self.ledger.is_empty()
    }

    /// The chain head.
    pub fn root(&self) -> Digest {
        self.ledger.root()
    }

    /// The anchor a third party needs to check the run.
    pub fn anchor(&self) -> Anchor {
        self.ledger.anchor()
    }

    /// Verify the chain itself, naming the first bad record.
    ///
    /// This is the chain's own check, not the explorer's: it is the thing
    /// that notices a receipt edited in place.
    pub fn verify(&self) -> Result<Outcome, VerifyFault> {
        self.ledger.verify(None)
    }

    /// The receipt at an index.
    pub fn receipt(&self, index: usize) -> Option<&Receipt> {
        self.ledger.get(index).map(|e: &Entry| &e.receipt)
    }

    /// The payload body attached to a receipt, if one was brought.
    pub fn payload_bytes(&self, index: usize) -> Option<&[u8]> {
        self.payloads.get(index).and_then(|p| p.as_deref())
    }

    /// Whether the body attached to a receipt hashes to that receipt's digest.
    pub fn payload_attested(&self, index: usize) -> bool {
        match (self.receipt(index), self.payload_bytes(index)) {
            (Some(receipt), Some(bytes)) => {
                receipt_ledger::payload_sha256(bytes) == receipt.payload_digest
            }
            _ => false,
        }
    }

    /// Whether every body in the run hashes to its receipt's digest.
    pub fn fully_attested(&self) -> bool {
        (0..self.len()).all(|i| self.payload_attested(i))
    }

    /// Edit a stored receipt in place, breaking the chain on purpose.
    ///
    /// This is a forensic operation: the chain verifier will then name this
    /// exact index, and so will the diff against an untampered run.
    pub fn tamper_receipt(
        &mut self,
        index: usize,
        tamper: impl FnOnce(&mut Receipt),
    ) -> Result<(), RunError> {
        let entry = self
            .ledger
            .get_mut(index)
            .ok_or(RunError::NoSuchReceipt(index))?;
        tamper(&mut entry.receipt);
        Ok(())
    }

    /// Replace the body attached to a receipt, leaving the receipt alone.
    ///
    /// The chain now commits to bytes the book does not hold, so folding
    /// this receipt is refused.
    pub fn replace_payload_bytes(&mut self, index: usize, bytes: Vec<u8>) -> Result<(), RunError> {
        if index >= self.payloads.len() {
            return Err(RunError::NoSuchReceipt(index));
        }
        self.payloads[index] = Some(bytes);
        Ok(())
    }

    /// The world at a tick: the fold of the receipts from the beginning of
    /// the chain up to and including that tick.
    pub fn state_at(&self, tick: u64) -> Result<WorldState, WorldError> {
        let len = self.len();
        if tick as usize >= len {
            return Err(WorldError::TickOutOfRange { tick, len });
        }
        let mut state = WorldState::empty();
        for index in 0..=tick as usize {
            let receipt = self
                .receipt(index)
                .expect("index below the length of the chain");
            let bytes = self
                .payload_bytes(index)
                .ok_or(WorldError::MissingPayload { index })?;
            if receipt_ledger::payload_sha256(bytes) != receipt.payload_digest {
                return Err(WorldError::PayloadDigestMismatch { index });
            }
            let payload = Payload::decode(bytes)
                .map_err(|kind| WorldError::PayloadUndecodable { index, kind })?;
            state.advance_to(index as u64);
            for record in payload.records() {
                state.apply(index as u64, record);
            }
        }
        Ok(state)
    }

    /// The world at a tick, as plain-language lines.
    ///
    /// The lines say what each receipt did, what the payloads said, and what
    /// the world looks like afterwards.
    pub fn audit_at(&self, tick: u64) -> Result<Vec<String>, WorldError> {
        let state = self.state_at(tick)?;
        let mut lines = Vec::new();
        for index in 0..=tick as usize {
            let receipt = self
                .receipt(index)
                .expect("index below the length of the chain");
            lines.push(format!(
                "tick {}: {} performed {} ({})",
                index,
                receipt.actor,
                receipt.action_kind,
                receipt.verdict.code()
            ));
            let bytes = self
                .payload_bytes(index)
                .ok_or(WorldError::MissingPayload { index })?;
            let payload = Payload::decode(bytes)
                .map_err(|kind| WorldError::PayloadUndecodable { index, kind })?;
            for record in payload.records() {
                lines.push(format!("tick {}: {}", index, describe(record)));
            }
        }
        lines.extend(state.audit_lines());
        Ok(lines)
    }

    /// The world at a tick, as one block of plain-language text.
    pub fn audit_text(&self, tick: u64) -> Result<String, WorldError> {
        Ok(self.audit_at(tick)?.join("\n"))
    }

    /// The canonical event log for this run, for the replay harness.
    pub fn event_log(&self) -> determinism_harness::EventLog {
        let mut log = determinism_harness::EventLog::with_capacity(self.len());
        for index in 0..self.len() {
            let receipt = self
                .receipt(index)
                .expect("index below the length of the chain");
            let body = self.payload_bytes(index).unwrap_or(&[]);
            let event = replay::encode_event(receipt, body, index as u64);
            log.push(event)
                .expect("sequence numbers increase with the index");
        }
        log
    }

    /// Replay this run through the independent harness.
    pub fn trace(
        &self,
        seed: u64,
    ) -> Result<determinism_harness::TraceDigests, determinism_harness::StepError> {
        determinism_harness::Harness::new(ExplorerMachine::new()).run(seed, &self.event_log())
    }

    /// Replay this run through the independent harness, at the default seed.
    pub fn default_trace(
        &self,
    ) -> Result<determinism_harness::TraceDigests, determinism_harness::StepError> {
        self.trace(DEFAULT_SEED)
    }

    /// The memory writes the run recorded, up to and including a tick.
    pub fn memory_writes_at(&self, tick: u64) -> Result<Vec<MemoryWrite>, WorldError> {
        Ok(self.state_at(tick)?.writes().to_vec())
    }

    /// The policy evaluations the run recorded, up to and including a tick.
    pub fn policy_evaluations_at(&self, tick: u64) -> Result<Vec<PolicyEvaluation>, WorldError> {
        Ok(self.state_at(tick)?.policies().to_vec())
    }
}

/// A plain-language sentence about one world record.
fn describe(record: &crate::payload::PayloadRecord) -> String {
    use crate::payload::PayloadRecord;
    match *record {
        PayloadRecord::CellWrite { cell, value } => {
            format!("cell {cell} was set to {value}")
        }
        PayloadRecord::MemoryWrite { cell, slot, value } => {
            format!("cell {cell} memory slot {slot} was set to {value}")
        }
        PayloadRecord::PolicyEval {
            policy,
            subject_cell,
        } => format!("policy {policy} was evaluated against cell {subject_cell}"),
    }
}
