//! The replay side: an independent way to say where two runs parted company.
//!
//! The explorer's own diff reads receipts field by field and names the
//! first one that differs. That is one mechanism, and a mechanism that
//! agrees with itself proves nothing.
//!
//! So this module adds a second one. A run is turned into a canonical event
//! log; the log is replayed through a step machine that folds the world
//! again, one receipt at a time; the harness fingerprints the world after
//! every step and compares two replays. The harness reports the first step
//! at which the two worlds stopped agreeing, and it knows nothing about
//! fields, verdicts or labels — only fingerprints.
//!
//! The two mechanisms must agree. If the field-level diff says receipt 6
//! and the harness says step 6, the answer is credible. If they disagree,
//! the report says so rather than picking a winner.

use determinism_harness::{sha256::sha256, Event, Step, StepError};

use crate::payload::Payload;
use crate::world::WorldState;

/// The seed every default replay uses. Fixed, so replays are comparable.
pub const DEFAULT_SEED: u64 = 0x5EED_1234_ABCD_0001;

/// The tag at the head of every canonical explorer event.
pub const EVENT_MAGIC: &[u8] = b"RXEV1";

/// The event kind of every explorer event: one receipt.
pub const EVENT_KIND: u16 = 1;

/// A stable numeric id for an actor label.
///
/// The label itself travels in the event body, so a collision here cannot
/// hide a difference; this id only gives the harness a field to compare.
pub fn actor_id(actor: &str) -> u32 {
    let digest = sha256(actor.as_bytes());
    u32::from_le_bytes([digest[0], digest[1], digest[2], digest[3]])
}

/// The canonical event for one receipt and its payload body.
///
/// The body is: the tag, the length of the receipt's canonical row, that
/// row, and then the payload bytes. The receipt's row is included so that a
/// difference in any receipt field — the actor, the action, the decision,
/// the timestamp, the locus, the digest — changes the event, and so is seen
/// by the harness even when it changes nothing in the world.
pub fn encode_event(receipt: &receipt_ledger::Receipt, body: &[u8], seq: u64) -> Event {
    let row = receipt.encode_vec();
    let mut payload = Vec::with_capacity(EVENT_MAGIC.len() + 4 + row.len() + body.len());
    payload.extend_from_slice(EVENT_MAGIC);
    payload.extend_from_slice(&(row.len() as u32).to_le_bytes());
    payload.extend_from_slice(&row);
    payload.extend_from_slice(body);
    Event::new(seq, actor_id(receipt.actor), EVENT_KIND, payload)
}

/// The payload bytes inside a canonical explorer event.
fn event_body(payload: &[u8]) -> Result<&[u8], StepError> {
    if payload.len() < EVENT_MAGIC.len() + 4 {
        return Err(StepError::new(0, EVENT_KIND, "event is too short"));
    }
    if &payload[..EVENT_MAGIC.len()] != EVENT_MAGIC {
        return Err(StepError::new(
            0,
            EVENT_KIND,
            "event does not carry the explorer tag",
        ));
    }
    let mut len_bytes = [0u8; 4];
    len_bytes.copy_from_slice(&payload[EVENT_MAGIC.len()..EVENT_MAGIC.len() + 4]);
    let row_len = u32::from_le_bytes(len_bytes) as usize;
    let start = EVENT_MAGIC.len() + 4 + row_len;
    if payload.len() < start {
        return Err(StepError::new(
            0,
            EVENT_KIND,
            "event is shorter than its receipt row",
        ));
    }
    Ok(&payload[start..])
}

/// The step machine: it folds the world again, one receipt at a time.
///
/// Its state is the same [`WorldState`] the explorer folds by hand, so the
/// final fingerprint of a replay is the fingerprint of the world at the last
/// tick. The two are two ways of computing one thing, and they are checked
/// against each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExplorerMachine;

impl ExplorerMachine {
    /// A new machine.
    pub const fn new() -> Self {
        ExplorerMachine
    }
}

impl Step for ExplorerMachine {
    type State = WorldState;

    fn init(&self, _seed: u64) -> WorldState {
        WorldState::empty()
    }

    fn step(&self, state: &mut WorldState, event: &Event) -> Result<(), StepError> {
        let body = event_body(&event.payload)?;
        let payload = Payload::decode(body).map_err(|_| {
            StepError::new(event.seq, event.kind, "the payload body does not decode")
        })?;
        state.advance_to(event.seq);
        for record in payload.records() {
            state.apply(event.seq, record);
        }
        Ok(())
    }

    fn fingerprint(state: &WorldState) -> [u8; 32] {
        state.fingerprint()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actor_ids_are_stable_and_distinct() {
        assert_eq!(actor_id("scout"), actor_id("scout"));
        assert_ne!(actor_id("scout"), actor_id("scribe"));
    }

    #[test]
    fn event_body_is_the_payload_bytes() {
        let receipt = receipt_ledger::Receipt::new(
            "scout",
            "move-cell",
            receipt_ledger::payload_sha256(b"body"),
            honest_core::Verdict::Accept,
            1,
            None,
        );
        let event = encode_event(&receipt, b"body", 0);
        assert_eq!(event_body(&event.payload).unwrap(), b"body");
    }
}
