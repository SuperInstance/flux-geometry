//! `decoder_agreement` — the harness's decoder and the generator's encoder
//! read the same bytes the same way.
//!
//! The harness is independent **on purpose**: it has its own decoder, its own
//! instruction type and its own arithmetic. Independence is only worth
//! anything if both sides are *correct*, so this test checks the two against
//! each other: every program in the corpus is decoded by the harness and
//! re-encoded by the generator, and the bytes must come back identical.
//!
//! It is a check on the **decoder**, not on the label. The labels are
//! re-derived in `label_soundness`, and this suite is what makes sure the
//! bytes the labels were derived from are the bytes the generator meant.

mod harness;

use flux_mutate::{build, Op, Program};
use harness::HInstr;

/// The corpus's seed. Pinned before the §7.6 numbers were measured.
pub const SEED: u64 = 0xF10F_5EED_0F1E_0001;

/// The number of programs per class, per dialect.
pub const PER_CLASS: usize = 125;

/// Mirror a harness instruction back into the generator's model.
///
/// The mirror is written here, in the test, and not in the harness: the
/// harness must not know the generator's instruction type.
fn mirror(instruction: &HInstr) -> Op {
    match *instruction {
        HInstr::Nop => Op::Nop,
        HInstr::Halt => Op::Halt,
        HInstr::Mov { dst, src } => Op::Mov { dst, src },
        HInstr::Movi { dst, imm } => Op::Movi { dst, imm },
        HInstr::Dec { dst } => Op::Dec { dst },
        HInstr::Load { dst, base } => Op::Load { dst, base },
        HInstr::Store { base, value } => Op::Store { base, value },
        HInstr::Jnz { cond, target } => Op::Jnz { cond, target },
    }
}

#[test]
fn every_program_round_trips_through_the_harness_decoder() {
    let corpus = build(SEED, PER_CLASS);
    for program in &corpus.programs {
        let decoded = harness::decode(program.dialect, &program.bytes)
            .unwrap_or_else(|error| panic!("the harness cannot decode: {error:?}"));
        let mirrored: Vec<Op> = decoded.instrs.iter().map(mirror).collect();
        let re_encoded = flux_mutate::ops::encode(&mirrored, program.dialect);
        assert_eq!(
            re_encoded, program.bytes,
            "the harness decoded the program differently from the way it was \
             encoded ({:?}/{:?}/{:?})",
            program.dialect, program.class, program.variant
        );
    }
}

#[test]
fn the_two_dialects_are_decoded_into_the_same_instructions() {
    let corpus = build(SEED, PER_CLASS);
    for program in &corpus.programs {
        if program.dialect != flux_mutate::Dialect::FluxCoreRust {
            continue;
        }
        let twin: &Program = corpus
            .programs
            .iter()
            .find(|other| {
                other.dialect == flux_mutate::Dialect::FluxRuntimeSystemB
                    && other.class == program.class
                    && other.variant == program.variant
                    && other.family == program.family
                    && other.index == program.index
            })
            .expect("every program has a twin in the other dialect");
        let left = harness::decode(program.dialect, &program.bytes).expect("decodes");
        let right = harness::decode(twin.dialect, &twin.bytes).expect("decodes");
        assert_eq!(
            left.instrs, right.instrs,
            "the two dialects decode to different programs"
        );
    }
}

#[test]
fn the_decoder_rejects_what_it_cannot_read() {
    // The decoder is the one place that meets bytes it did not produce, so
    // every failure is a value and never a panic.
    let error = harness::decode(flux_mutate::Dialect::FluxCoreRust, &[0x00]).unwrap();
    assert_eq!(error.len(), 1);

    let error = harness::decode(flux_mutate::Dialect::FluxCoreRust, &[0x01, 0x00]).unwrap_err();
    assert!(matches!(error, harness::DecodeError::Truncated { .. }));

    let error = harness::decode(flux_mutate::Dialect::FluxCoreRust, &[0x99]).unwrap_err();
    assert!(matches!(
        error,
        harness::DecodeError::UnknownOpcode { byte: 0x99, .. }
    ));

    let error = harness::decode(flux_mutate::Dialect::FluxCoreRust, &[0x0F, 0xFF]).unwrap_err();
    assert!(matches!(
        error,
        harness::DecodeError::RegisterOutOfRange { register: 0xFF, .. }
    ));
}
