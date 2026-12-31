//! The payload vocabulary: what a receipt's bytes can say about the world.
//!
//! A receipt on a chain records the *digest* of the bytes that describe the
//! act it stands for. Those bytes are not part of the chain: they are what
//! the reader brings. This module gives them a shape, so that a reader can
//! turn a chain into a world.
//!
//! The encoding is canonical, in the family's style: a version tag, a
//! length-prefixed count, little-endian integers, and no floats anywhere.
//! Exactly one byte string decodes to any given set of records, so two
//! readers that agree on the vocabulary agree on the bytes.

/// The tag at the head of every canonical payload.
pub const TAG: &[u8] = b"RXPL1";

/// The digest a receipt carries for a payload body.
///
/// This is the same function the chain uses, so a body can be checked
/// against a receipt without either side recomputing it differently.
pub fn payload_digest(bytes: &[u8]) -> honest_core::Digest {
    receipt_ledger::payload_sha256(bytes)
}

/// The kinds of world record a payload can carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PayloadKind {
    /// A cell's state was set to a value.
    CellWrite,
    /// A value was written into one slot of a cell's memory.
    MemoryWrite,
    /// A policy was evaluated against a subject cell.
    PolicyEval,
}

impl PayloadKind {
    /// The wire tag of this kind.
    pub const fn tag(self) -> u8 {
        match self {
            PayloadKind::CellWrite => 1,
            PayloadKind::MemoryWrite => 2,
            PayloadKind::PolicyEval => 3,
        }
    }

    /// The kind with this wire tag, if the tag names one.
    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            1 => Some(PayloadKind::CellWrite),
            2 => Some(PayloadKind::MemoryWrite),
            3 => Some(PayloadKind::PolicyEval),
            _ => None,
        }
    }

    /// A short, stable name for this kind.
    pub const fn name(self) -> &'static str {
        match self {
            PayloadKind::CellWrite => "cell-write",
            PayloadKind::MemoryWrite => "memory-write",
            PayloadKind::PolicyEval => "policy-eval",
        }
    }
}

/// One world fact carried by a payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PayloadRecord {
    /// A cell's state was set to a value.
    CellWrite {
        /// Which cell changed.
        cell: u32,
        /// The value it now holds.
        value: i64,
    },
    /// A value was written into one slot of a cell's memory.
    MemoryWrite {
        /// Which cell the slot belongs to.
        cell: u32,
        /// Which slot of that cell's memory was written.
        slot: u32,
        /// The value written.
        value: i64,
    },
    /// A policy was evaluated against a subject cell.
    PolicyEval {
        /// Which policy was evaluated.
        policy: u32,
        /// Which cell the policy was evaluated against.
        subject_cell: u32,
    },
}

impl PayloadRecord {
    /// The kind of this record.
    pub const fn kind(&self) -> PayloadKind {
        match self {
            PayloadRecord::CellWrite { .. } => PayloadKind::CellWrite,
            PayloadRecord::MemoryWrite { .. } => PayloadKind::MemoryWrite,
            PayloadRecord::PolicyEval { .. } => PayloadKind::PolicyEval,
        }
    }
}

/// Why a payload could not be decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadError {
    /// The bytes are shorter than the header.
    ShortHeader,
    /// The bytes do not start with the payload tag.
    BadTag,
    /// A record kind byte names no known kind.
    UnknownKind(u8),
    /// The bytes end in the middle of a record.
    Truncated,
    /// Bytes remain after the last record.
    TrailingBytes,
}

impl core::fmt::Display for PayloadError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            PayloadError::ShortHeader => write!(f, "payload is shorter than its header"),
            PayloadError::BadTag => write!(f, "payload does not start with the payload tag"),
            PayloadError::UnknownKind(k) => write!(f, "payload record kind {k} is not known"),
            PayloadError::Truncated => write!(f, "payload ends in the middle of a record"),
            PayloadError::TrailingBytes => write!(f, "bytes remain after the last payload record"),
        }
    }
}

impl std::error::Error for PayloadError {}

/// The records a payload carries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Payload {
    records: Vec<PayloadRecord>,
}

impl Payload {
    /// A payload carrying no records.
    pub fn new() -> Self {
        Payload {
            records: Vec::new(),
        }
    }

    /// A payload carrying exactly these records.
    pub fn with_records(records: Vec<PayloadRecord>) -> Self {
        Payload { records }
    }

    /// Append a record.
    pub fn push(&mut self, record: PayloadRecord) {
        self.records.push(record);
    }

    /// Append a cell write.
    pub fn cell_write(&mut self, cell: u32, value: i64) -> &mut Self {
        self.records.push(PayloadRecord::CellWrite { cell, value });
        self
    }

    /// Append a memory write.
    pub fn memory_write(&mut self, cell: u32, slot: u32, value: i64) -> &mut Self {
        self.records
            .push(PayloadRecord::MemoryWrite { cell, slot, value });
        self
    }

    /// Append a policy evaluation.
    pub fn policy_eval(&mut self, policy: u32, subject_cell: u32) -> &mut Self {
        self.records.push(PayloadRecord::PolicyEval {
            policy,
            subject_cell,
        });
        self
    }

    /// The records this payload carries, in order.
    pub fn records(&self) -> &[PayloadRecord] {
        &self.records
    }

    /// Whether this payload carries no records.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// The canonical bytes of this payload.
    ///
    /// The record count is a 32-bit little-endian integer. A payload cannot
    /// hold more records than a machine can allocate, so the count never
    /// truncates.
    pub fn encode(&self) -> Vec<u8> {
        let count = self.records.len() as u32;
        let mut out = Vec::with_capacity(TAG.len() + 4 + (self.records.len() * 17));
        out.extend_from_slice(TAG);
        out.extend_from_slice(&count.to_le_bytes());
        for record in &self.records {
            out.push(record.kind().tag());
            match record {
                PayloadRecord::CellWrite { cell, value } => {
                    out.extend_from_slice(&cell.to_le_bytes());
                    out.extend_from_slice(&value.to_le_bytes());
                }
                PayloadRecord::MemoryWrite { cell, slot, value } => {
                    out.extend_from_slice(&cell.to_le_bytes());
                    out.extend_from_slice(&slot.to_le_bytes());
                    out.extend_from_slice(&value.to_le_bytes());
                }
                PayloadRecord::PolicyEval {
                    policy,
                    subject_cell,
                } => {
                    out.extend_from_slice(&policy.to_le_bytes());
                    out.extend_from_slice(&subject_cell.to_le_bytes());
                }
            }
        }
        out
    }

    /// Decode canonical payload bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() < TAG.len() + 4 {
            return Err(PayloadError::ShortHeader);
        }
        if &bytes[..TAG.len()] != TAG {
            return Err(PayloadError::BadTag);
        }
        let mut count_bytes = [0u8; 4];
        count_bytes.copy_from_slice(&bytes[TAG.len()..TAG.len() + 4]);
        let count = u32::from_le_bytes(count_bytes) as usize;
        let mut at = TAG.len() + 4;
        let mut records = Vec::new();
        for _ in 0..count {
            let tag = *bytes.get(at).ok_or(PayloadError::Truncated)?;
            let kind = PayloadKind::from_tag(tag).ok_or(PayloadError::UnknownKind(tag))?;
            at += 1;
            let record = match kind {
                PayloadKind::CellWrite => {
                    let cell = read_u32(bytes, &mut at)?;
                    let value = read_i64(bytes, &mut at)?;
                    PayloadRecord::CellWrite { cell, value }
                }
                PayloadKind::MemoryWrite => {
                    let cell = read_u32(bytes, &mut at)?;
                    let slot = read_u32(bytes, &mut at)?;
                    let value = read_i64(bytes, &mut at)?;
                    PayloadRecord::MemoryWrite { cell, slot, value }
                }
                PayloadKind::PolicyEval => {
                    let policy = read_u32(bytes, &mut at)?;
                    let subject_cell = read_u32(bytes, &mut at)?;
                    PayloadRecord::PolicyEval {
                        policy,
                        subject_cell,
                    }
                }
            };
            records.push(record);
        }
        if at != bytes.len() {
            return Err(PayloadError::TrailingBytes);
        }
        Ok(Payload { records })
    }
}

fn read_u32(bytes: &[u8], at: &mut usize) -> Result<u32, PayloadError> {
    let end = at.checked_add(4).ok_or(PayloadError::Truncated)?;
    let slice = bytes.get(*at..end).ok_or(PayloadError::Truncated)?;
    *at = end;
    let mut buf = [0u8; 4];
    buf.copy_from_slice(slice);
    Ok(u32::from_le_bytes(buf))
}

fn read_i64(bytes: &[u8], at: &mut usize) -> Result<i64, PayloadError> {
    let end = at.checked_add(8).ok_or(PayloadError::Truncated)?;
    let slice = bytes.get(*at..end).ok_or(PayloadError::Truncated)?;
    *at = end;
    let mut buf = [0u8; 8];
    buf.copy_from_slice(slice);
    Ok(i64::from_le_bytes(buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_is_exact() {
        let mut p = Payload::new();
        p.cell_write(7, 42);
        p.memory_write(7, 3, -1);
        p.policy_eval(5, 7);
        let bytes = p.encode();
        assert_eq!(Payload::decode(&bytes).unwrap(), p);
    }

    #[test]
    fn encoding_is_deterministic() {
        let mut p = Payload::new();
        p.cell_write(1, 2);
        assert_eq!(p.encode(), p.encode());
    }

    #[test]
    fn bad_tag_is_refused() {
        let bytes = b"XXPL1    ";
        assert_eq!(Payload::decode(bytes), Err(PayloadError::BadTag));
    }

    #[test]
    fn short_header_is_refused() {
        assert_eq!(Payload::decode(b"RX"), Err(PayloadError::ShortHeader));
    }

    #[test]
    fn truncated_record_is_refused() {
        let mut one = Payload::new();
        one.cell_write(1, 2);
        let mut bytes = one.encode();
        bytes.truncate(bytes.len() - 3);
        assert_eq!(Payload::decode(&bytes), Err(PayloadError::Truncated));
    }

    #[test]
    fn trailing_bytes_are_refused() {
        let mut bytes = Payload::new().encode();
        bytes.push(0);
        assert_eq!(Payload::decode(&bytes), Err(PayloadError::TrailingBytes));
    }

    #[test]
    fn unknown_kind_is_refused() {
        let mut one = Payload::new();
        one.cell_write(1, 2);
        let mut bytes = one.encode();
        bytes[TAG.len() + 4] = 9;
        assert_eq!(Payload::decode(&bytes), Err(PayloadError::UnknownKind(9)));
    }
}
