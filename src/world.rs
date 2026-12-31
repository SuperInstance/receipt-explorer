//! The folded world: what the receipts say the world looks like.
//!
//! A world state is not stored anywhere. It is *computed* by folding the
//! receipts of a chain, in order, from the beginning of the chain. There is
//! no other way to get one, so a world state can never contain anything the
//! chain does not account for.
//!
//! Three kinds of world fact are folded:
//!
//! - **cell state** — the value a cell holds, and how many times it was
//!   written;
//! - **memory writes** — every write into a slot of a cell's memory, in
//!   order, with the tick it happened at;
//! - **policy evaluations** — every policy that was evaluated, with the cell
//!   it was evaluated against.
//!
//! The fold is integer-only. Every value is an `i64` or a `u32` or a
//! `u64`; nothing is rounded, nothing is approximate, and the same
//! receipts always fold to the same bytes.

use std::collections::BTreeMap;

use crate::payload::{PayloadError, PayloadRecord};

/// The tag at the head of the canonical world-state encoding.
pub const STATE_TAG: &[u8] = b"WSTATE1";

/// What a cell holds, and how often it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellState {
    /// Which cell this is.
    pub cell: u32,
    /// The value the cell holds now.
    pub value: i64,
    /// How many times the cell was written, over the whole fold.
    pub writes: u64,
}

/// One slot of a cell's memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MemorySlot {
    /// The cell the slot belongs to.
    pub cell: u32,
    /// Which slot of that cell's memory this is.
    pub slot: u32,
    /// The value the slot holds now.
    pub value: i64,
}

/// One write into a cell's memory, kept in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MemoryWrite {
    /// The tick the write happened at.
    pub tick: u64,
    /// The cell the slot belongs to.
    pub cell: u32,
    /// Which slot was written.
    pub slot: u32,
    /// The value written.
    pub value: i64,
}

/// One policy evaluation, kept in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PolicyEvaluation {
    /// The tick the evaluation happened at.
    pub tick: u64,
    /// Which policy was evaluated.
    pub policy: u32,
    /// Which cell the policy was evaluated against.
    pub subject_cell: u32,
}

/// Why a world state could not be produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldError {
    /// The tick is past the end of the chain.
    TickOutOfRange {
        /// The tick that was asked for.
        tick: u64,
        /// How many receipts the chain holds.
        len: usize,
    },
    /// The receipt names a payload body, but no body was brought.
    MissingPayload {
        /// The index of the receipt whose body is missing.
        index: usize,
    },
    /// The body brought does not hash to the digest the chain committed to.
    PayloadDigestMismatch {
        /// The index of the receipt whose body does not match.
        index: usize,
    },
    /// The body brought hashes correctly but is not a readable payload.
    PayloadUndecodable {
        /// The index of the receipt whose body is unreadable.
        index: usize,
        /// What went wrong.
        kind: PayloadError,
    },
}

impl core::fmt::Display for WorldError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            WorldError::TickOutOfRange { tick, len } => {
                write!(
                    f,
                    "tick {tick} is past the end of a chain of {len} receipts"
                )
            }
            WorldError::MissingPayload { index } => {
                write!(f, "receipt {index} has no payload body attached")
            }
            WorldError::PayloadDigestMismatch { index } => {
                write!(
                    f,
                    "the payload body for receipt {index} does not match its digest"
                )
            }
            WorldError::PayloadUndecodable { index, kind } => {
                write!(
                    f,
                    "the payload body for receipt {index} cannot be read: {kind}"
                )
            }
        }
    }
}

impl std::error::Error for WorldError {}

/// The world at one tick: the fold of a prefix of a chain.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorldState {
    tick: u64,
    cells: BTreeMap<u32, CellState>,
    memory: BTreeMap<(u32, u32), MemorySlot>,
    writes: Vec<MemoryWrite>,
    policies: Vec<PolicyEvaluation>,
}

impl WorldState {
    /// An empty world, before anything has been folded into it.
    pub fn empty() -> Self {
        WorldState::default()
    }

    /// The tick this state is the state at.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// The state of one cell, if it was ever written.
    pub fn cell(&self, cell: u32) -> Option<&CellState> {
        self.cells.get(&cell)
    }

    /// Every cell, in cell order.
    pub fn cells(&self) -> impl Iterator<Item = &CellState> {
        self.cells.values()
    }

    /// One memory slot, if it was ever written.
    pub fn memory_slot(&self, cell: u32, slot: u32) -> Option<&MemorySlot> {
        self.memory.get(&(cell, slot))
    }

    /// Every memory slot, in cell-then-slot order.
    pub fn memory(&self) -> impl Iterator<Item = &MemorySlot> {
        self.memory.values()
    }

    /// Every memory write, in the order it happened.
    pub fn writes(&self) -> &[MemoryWrite] {
        &self.writes
    }

    /// Every policy evaluation, in the order it happened.
    pub fn policies(&self) -> &[PolicyEvaluation] {
        &self.policies
    }

    /// Move the world's tick forward without folding anything.
    pub fn advance_to(&mut self, tick: u64) {
        self.tick = tick;
    }

    /// Fold one world record into the world.
    pub fn apply(&mut self, tick: u64, record: &PayloadRecord) {
        self.tick = tick;
        match *record {
            PayloadRecord::CellWrite { cell, value } => {
                let writes = self.cells.get(&cell).map_or(0, |c| c.writes);
                self.cells.insert(
                    cell,
                    CellState {
                        cell,
                        value,
                        writes: writes + 1,
                    },
                );
            }
            PayloadRecord::MemoryWrite { cell, slot, value } => {
                self.memory
                    .insert((cell, slot), MemorySlot { cell, slot, value });
                self.writes.push(MemoryWrite {
                    tick,
                    cell,
                    slot,
                    value,
                });
            }
            PayloadRecord::PolicyEval {
                policy,
                subject_cell,
            } => {
                self.policies.push(PolicyEvaluation {
                    tick,
                    policy,
                    subject_cell,
                });
            }
        }
    }

    /// The canonical bytes of this state.
    ///
    /// The encoding is version-tagged and integer-only: the tag, the tick,
    /// then each table in a fixed order with its count in front of it. Two
    /// states are equal exactly when their canonical bytes are equal.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(STATE_TAG);
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&(self.cells.len() as u32).to_le_bytes());
        for cell in self.cells.values() {
            out.extend_from_slice(&cell.cell.to_le_bytes());
            out.extend_from_slice(&cell.value.to_le_bytes());
            out.extend_from_slice(&cell.writes.to_le_bytes());
        }
        out.extend_from_slice(&(self.memory.len() as u32).to_le_bytes());
        for slot in self.memory.values() {
            out.extend_from_slice(&slot.cell.to_le_bytes());
            out.extend_from_slice(&slot.slot.to_le_bytes());
            out.extend_from_slice(&slot.value.to_le_bytes());
        }
        out.extend_from_slice(&(self.writes.len() as u32).to_le_bytes());
        for write in &self.writes {
            out.extend_from_slice(&write.tick.to_le_bytes());
            out.extend_from_slice(&write.cell.to_le_bytes());
            out.extend_from_slice(&write.slot.to_le_bytes());
            out.extend_from_slice(&write.value.to_le_bytes());
        }
        out.extend_from_slice(&(self.policies.len() as u32).to_le_bytes());
        for policy in &self.policies {
            out.extend_from_slice(&policy.tick.to_le_bytes());
            out.extend_from_slice(&policy.policy.to_le_bytes());
            out.extend_from_slice(&policy.subject_cell.to_le_bytes());
        }
        out
    }

    /// The fingerprint of this state: SHA-256 of its canonical bytes.
    pub fn fingerprint(&self) -> [u8; 32] {
        receipt_ledger::payload_sha256(&self.canonical_bytes())
    }

    /// Plain-language lines describing what this world looks like.
    pub fn audit_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!("state at tick {}:", self.tick));
        if self.cells.is_empty() {
            lines.push("  no cell has been written".to_string());
        }
        for cell in self.cells.values() {
            lines.push(format!(
                "  cell {} = {} (written {} time{})",
                cell.cell,
                cell.value,
                cell.writes,
                if cell.writes == 1 { "" } else { "s" }
            ));
        }
        if self.memory.is_empty() {
            lines.push("  no memory slot has been written".to_string());
        }
        for slot in self.memory.values() {
            lines.push(format!(
                "  cell {} memory slot {} = {}",
                slot.cell, slot.slot, slot.value
            ));
        }
        if self.writes.is_empty() {
            lines.push("  no memory write has happened".to_string());
        } else {
            for write in &self.writes {
                lines.push(format!(
                    "  at tick {} cell {} memory slot {} was set to {}",
                    write.tick, write.cell, write.slot, write.value
                ));
            }
        }
        if self.policies.is_empty() {
            lines.push("  no policy has been evaluated".to_string());
        } else {
            for policy in &self.policies {
                lines.push(format!(
                    "  at tick {} policy {} was evaluated against cell {}",
                    policy.tick, policy.policy, policy.subject_cell
                ));
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_is_order_sensitive_and_deterministic() {
        let mut a = WorldState::empty();
        a.apply(0, &PayloadRecord::CellWrite { cell: 1, value: 5 });
        a.apply(1, &PayloadRecord::CellWrite { cell: 1, value: 6 });
        let mut b = WorldState::empty();
        b.apply(0, &PayloadRecord::CellWrite { cell: 1, value: 5 });
        b.apply(1, &PayloadRecord::CellWrite { cell: 1, value: 6 });
        assert_eq!(a.canonical_bytes(), b.canonical_bytes());
        assert_eq!(a.cell(1).unwrap().value, 6);
        assert_eq!(a.cell(1).unwrap().writes, 2);
    }

    #[test]
    fn empty_state_has_a_stable_fingerprint() {
        let a = WorldState::empty();
        let b = WorldState::empty();
        assert_eq!(a.fingerprint(), b.fingerprint());
    }
}
