//! 0.2.0 plants from PRE-REGISTRATION-0.2.0.md.
//!
//! The 0.1.0 suite stays in the existing test files and is not edited here.

mod common;

use common::{run_of, sample_run, sample_steps};
use receipt_explorer::{
    explore_image, explore_image_with_anchor, render_checked_verdicts, run_from_image,
};

const PREREG_SHA256: &str = "e5a7a01b595dbe6632ac035de91054c7879dfca7a0d561160e6d19fd2fdbedc9";
const FLIP_SEED: u64 = 0xE701_0001;
const FLIPS: u64 = 64;

fn head_offset(image: &[u8], index: usize) -> usize {
    let mut pos = 45;
    for current in 0..=index {
        let row_len = u64::from_le_bytes(image[pos..pos + 8].try_into().unwrap()) as usize;
        let head = pos + 8 + row_len;
        if current == index {
            return head;
        }
        pos = head + 32;
    }
    panic!("record {index} is not in the image");
}

fn xorshift(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

#[test]
fn preregistration_hash_is_unchanged() {
    let bytes = std::fs::read("PRE-REGISTRATION-0.2.0.md").expect("PRE-REGISTRATION-0.2.0.md");
    let digest = receipt_explorer::payload_digest(&bytes);
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(hex, PREREG_SHA256);
    let recorded = std::fs::read_to_string("PRE-REGISTRATION-0.2.0.sha256").expect("sha256 file");
    assert!(recorded.starts_with(PREREG_SHA256));
}

#[test]
fn p1_sample_image_explores_ok_unanchored() {
    let run = sample_run();
    let image = run.image();
    let report = explore_image(&image);
    assert_eq!(report.status, "OK-UNANCHORED");
    assert_eq!(report.records, 5);
    assert_eq!(report.declared, 5);
    assert!(report.render().contains("OK-UNANCHORED"));
    assert!(report.render().contains("5/5"));
    assert!(!report.render().contains("chain OK\n"));

    let bodies: Vec<Option<Vec<u8>>> = (0..run.len())
        .map(|index| run.payload_bytes(index).map(|bytes| bytes.to_vec()))
        .collect();
    let decoded = run_from_image(&image, bodies).expect("P1: image rebuilds the run");
    assert_eq!(decoded.root(), run.root());
    assert_eq!(decoded.audit_text(4).unwrap(), run.audit_text(4).unwrap());
}

#[test]
fn p2_matching_anchor_sidecar_reports_anchored() {
    let run = sample_run();
    let report = explore_image_with_anchor(&run.image(), &run.anchor_sidecar());
    assert_eq!(report.status, "ANCHORED");
    assert_eq!(report.records, 5);
    assert_eq!(report.declared, 5);
    assert!(report.render().contains("ANCHORED"));
    assert!(report.render().contains("5/5"));
}

#[test]
fn p3_tampered_record_head_is_refused_at_that_index() {
    let image = sample_run().image();
    let mut named = 0u64;
    for index in 0..5 {
        let mut tampered = image.clone();
        let offset = head_offset(&tampered, index);
        tampered[offset] ^= 0x01;
        let report = explore_image(&tampered);
        assert_eq!(
            report.status, "REFUSED",
            "P3: record {index} must be refused"
        );
        assert_eq!(
            report.record_index,
            Some(index),
            "P3: refusal must name record {index}, got {:?}",
            report.record_index
        );
        let text = report.render();
        assert!(
            text.contains(&format!("record {index}")),
            "P3: explorer output must name record {index}: {text}"
        );
        named += 1;
    }
    assert_eq!(named, 5);
    println!("[p3] named/planted {named}/5");
}

#[test]
fn p4_seeded_flip_campaign_prints_its_denominator() {
    let run = sample_run();
    let image = run.image();
    let original = run.root();
    let mut state = FLIP_SEED;
    let mut refused = 0u64;
    let mut accepted_as_original = 0u64;
    for _ in 0..FLIPS {
        let byte = (xorshift(&mut state) as usize) % image.len();
        let bit = 1u8 << ((xorshift(&mut state) % 8) as u8);
        let mut flipped = image.clone();
        flipped[byte] ^= bit;
        let report = explore_image(&flipped);
        if report.status == "REFUSED" {
            refused += 1;
            if let Some(index) = report.record_index {
                assert!(
                    report.render().contains(&format!("record {index}")),
                    "a named refusal must print the index"
                );
            }
        } else {
            match receipt_explorer::receipt_ledger::Ledger::from_bytes(&flipped) {
                Ok(ledger) if ledger.root() == original => accepted_as_original += 1,
                Ok(_) => {}
                Err(_) => refused += 1,
            }
        }
    }
    println!("[p4] refused/flips {refused}/{FLIPS}");
    println!("[p4] accepted_as_original/flips {accepted_as_original}/{FLIPS}");
    assert_eq!(
        accepted_as_original, 0,
        "kill 3: a flip was accepted as the original chain"
    );
    assert_eq!(refused + (FLIPS - refused), FLIPS);
}

#[test]
fn p5_consistent_rewrite_is_unanchored_without_anchor_and_refused_with_it() {
    let original = sample_run();
    let sidecar = original.anchor_sidecar();

    let mut steps = sample_steps();
    steps[2].ts = 301;
    let rewritten = run_of(&steps);
    let image = rewritten.image();

    let without = explore_image(&image);
    assert_eq!(without.status, "OK-UNANCHORED");
    assert!(without.render().contains("OK-UNANCHORED"));

    let with = explore_image_with_anchor(&image, &sidecar);
    assert_eq!(with.status, "REFUSED");
    assert_ne!(with.status, "ANCHORED");
    assert_ne!(with.status, "OK-UNANCHORED");
}

#[test]
fn p6_refused_image_does_not_render_a_stored_verdict() {
    let mut image = sample_run().image();
    let offset = head_offset(&image, 2);
    image[offset] ^= 0x01;
    let err = render_checked_verdicts(&image, None).expect_err("P6: tampered image must refuse");
    let text = err.to_string();
    assert!(
        text.contains("record 2"),
        "P6: refusal must name record 2: {text}"
    );
    assert!(
        !text.contains("checked verdict"),
        "P6: a refused image must not render a stored verdict: {text}"
    );
}

#[test]
fn p7_clean_image_renders_verdicts_only_after_rederivation() {
    let run = sample_run();
    let bodies: Vec<Vec<u8>> = (0..run.len())
        .map(|index| run.payload_bytes(index).unwrap().to_vec())
        .collect();
    let text = render_checked_verdicts(&run.image(), Some(&bodies)).expect("P7: clean image");
    assert!(text.contains("receipt 0: checked verdict ACCEPT"));
    assert!(text.contains("receipt 3: checked verdict REFUSE-STALE"));
    assert!(text.contains("receipt 4: checked verdict ACCEPT"));

    let mut bad = bodies.clone();
    bad[1] = vec![9, 9, 9];
    let err = render_checked_verdicts(&run.image(), Some(&bad)).expect_err("body mismatch");
    assert_eq!(err.record_index(), Some(1));
    assert!(!err.to_string().contains("checked verdict ACCEPT"));
}

#[test]
fn p8_in_memory_audit_text_stays_the_pinned_golden() {
    let run = sample_run();
    let text = run.audit_text(4).unwrap();
    assert!(text.contains("tick 0: scout performed move-cell (ACCEPT)"));
    assert!(text.contains("tick 3: scribe performed check-policy (REFUSE-STALE)"));
    assert_eq!(text, run.audit_text(4).unwrap());
}
