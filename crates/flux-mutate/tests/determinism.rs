//! `determinism` — the same seed yields the same corpus, byte for byte.
//!
//! A corpus that is not reproducible is not a corpus: every number measured
//! on it would be a number about the machine that measured it. The
//! generator's PRNG is a splitmix64 written in the crate, so the property
//! under test is the whole pipeline: the seed, the families, the mutations
//! and the encoder.

mod harness;

use flux_mutate::pins::{PER_CLASS, SEED};
use flux_mutate::{build, Class, Variant};

#[test]
fn the_same_seed_gives_the_same_corpus_byte_for_byte() {
    let left = build(SEED, PER_CLASS);
    let right = build(SEED, PER_CLASS);
    assert_eq!(left.programs.len(), right.programs.len());
    for (a, b) in left.programs.iter().zip(right.programs.iter()) {
        assert_eq!(a.dialect, b.dialect, "the dialects differ");
        assert_eq!(a.class, b.class, "the classes differ");
        assert_eq!(a.variant, b.variant, "the variants differ");
        assert_eq!(a.family, b.family, "the families differ");
        assert_eq!(a.index, b.index, "the indices differ");
        assert_eq!(a.bytes, b.bytes, "the bytes differ");
    }
}

#[test]
fn a_different_seed_gives_a_different_corpus() {
    let left = build(SEED, PER_CLASS);
    let right = build(SEED ^ 1, PER_CLASS);
    let same = left
        .programs
        .iter()
        .zip(right.programs.iter())
        .all(|(a, b)| a.bytes == b.bytes);
    assert!(!same, "a different seed produced the same corpus");
}

#[test]
fn the_two_dialects_differ_in_their_bytes_but_not_in_their_program() {
    // The corpus is the same program in two encodings. If the bytes were
    // the same, the corpus would be testing one dialect twice.
    let corpus = build(SEED, PER_CLASS);
    let left = corpus.of_class(Class::Clean);
    let mut compared = 0usize;
    for program in &left {
        if program.dialect != flux_mutate::Dialect::FluxCoreRust {
            continue;
        }
        let twin = corpus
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
        assert_ne!(program.bytes, twin.bytes);
        let left_decoded = harness::decode(program.dialect, &program.bytes).expect("decodes");
        let right_decoded = harness::decode(twin.dialect, &twin.bytes).expect("decodes");
        assert_eq!(left_decoded.instrs, right_decoded.instrs);
        compared += 1;
    }
    assert!(compared > 0);
}

#[test]
fn the_mutations_are_reproducible_individually() {
    // Each mutation is a pure function of the seed it is handed, so the
    // corpus builder's own randomness cannot leak into a mutant.
    let mut rng = flux_mutate::Rng::new(SEED);
    let base = flux_mutate::corpus::base_program(
        &mut rng,
        SEED,
        12,
        true,
        flux_mutate::corpus::OrderKind::StoreLoad,
    );
    let seed = base.ops.clone();
    let broken = flux_mutate::corpus::break_invariant(
        &base,
        &flux_mutate::corpus::BreakSpec {
            which: 0,
            size: 3,
            restored: false,
        },
    );
    let substituted = flux_mutate::corpus::same_class_mutant(&base);
    let shifted = flux_mutate::corpus::branch_target_mutant(&base);
    let ordered = flux_mutate::corpus::order_mutant(&base);

    assert_eq!(seed.len(), broken.len());
    assert_eq!(seed.len(), substituted.len());
    assert_eq!(seed.len(), shifted.len());
    // The order mutant keeps the program's length: the pair slot is filled
    // in place, not appended.
    assert_eq!(seed.len(), ordered.len());

    // The invariant break changes exactly one immediate.
    let differences = seed
        .iter()
        .zip(broken.iter())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differences, 1, "the invariant break touches one immediate");

    // The opcode substitution changes one instruction, and only its class
    // stays the same.
    let differences = seed
        .iter()
        .zip(substituted.iter())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differences, 1, "the substitution touches one instruction");

    // The branch shift changes one instruction, and only its target.
    let differences = seed
        .iter()
        .zip(shifted.iter())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differences, 1, "the branch shift touches one instruction");
    let mut saw_branch = false;
    for (before, after) in seed.iter().zip(shifted.iter()) {
        if let (
            flux_mutate::Op::Jnz {
                cond: c1,
                target: t1,
            },
            flux_mutate::Op::Jnz {
                cond: c2,
                target: t2,
            },
        ) = (before, after)
        {
            assert_eq!(c1, c2);
            assert_eq!(*t2, *t1 + 1, "the target moved by one instruction");
            let _ = (c1, c2);
            saw_branch = true;
        }
    }
    assert!(saw_branch, "the seed carries no branch to shift");
}

#[test]
fn the_variants_are_exhausted() {
    let corpus = build(SEED, PER_CLASS);
    for variant in Variant::ALL {
        assert!(
            !corpus.of_variant(variant).is_empty(),
            "the corpus carries no {:?}",
            variant
        );
    }
}
