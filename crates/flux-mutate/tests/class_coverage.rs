//! `class_coverage` — each class gets exactly its declared share.
//!
//! The plan asks for 1,000 programs: 250 in each of C0, C1, C2 and C3, in
//! both dialects. The corpus is built 125 per class per dialect, which is
//! 250 per class across the two dialects and 500 per dialect.
//!
//! The check is not a formality: a corpus whose classes are lopsided would
//! make every ratio in §7.6 a ratio against the wrong denominator.

mod harness;

use flux_mutate::{build, Class, Dialect, Variant};

/// The corpus's seed. Pinned before the §7.6 numbers were measured.
pub const SEED: u64 = 0xF10F_5EED_0F1E_0001;

/// The number of programs per class, per dialect.
pub const PER_CLASS: usize = 125;

/// The plan's declared share of a class, across both dialects.
pub const PER_CLASS_TOTAL: usize = 250;

/// The plan's whole corpus.
pub const CORPUS_TOTAL: usize = 1000;

#[test]
fn each_class_gets_exactly_its_declared_share() {
    let corpus = build(SEED, PER_CLASS);
    assert_eq!(corpus.programs.len(), CORPUS_TOTAL);
    for class in Class::ALL {
        let total = corpus.of_class(class).len();
        assert_eq!(
            total, PER_CLASS_TOTAL,
            "the class {:?} has {} programs, not {}",
            class, total, PER_CLASS_TOTAL
        );
        for dialect in Dialect::ALL {
            let in_dialect = corpus
                .of_class(class)
                .iter()
                .filter(|program| program.dialect == dialect)
                .count();
            assert_eq!(
                in_dialect, PER_CLASS,
                "the class {:?} in {:?} has {} programs, not {}",
                class, dialect, in_dialect, PER_CLASS
            );
        }
    }
}

#[test]
fn each_dialect_gets_half_the_corpus() {
    let corpus = build(SEED, PER_CLASS);
    for dialect in Dialect::ALL {
        let count = corpus.of_dialect(dialect).len();
        assert_eq!(
            count,
            CORPUS_TOTAL / 2,
            "the dialect {:?} has {} programs",
            dialect,
            count
        );
    }
}

#[test]
fn the_c3_class_is_split_between_the_plan_two_mutations() {
    // The plan's C3 class carries two mutations, and the corpus's split
    // between them is deterministic: the larger half is the opcode
    // substitution, the smaller half the branch-target shift.
    let corpus = build(SEED, PER_CLASS);
    let substitutions = corpus.of_variant(Variant::OpcodeSubstitution).len();
    let shifts = corpus.of_variant(Variant::BranchShift).len();
    let expected_substitutions = (PER_CLASS - PER_CLASS / 2) * 2;
    let expected_shifts = (PER_CLASS / 2) * 2;
    assert_eq!(substitutions, expected_substitutions);
    assert_eq!(shifts, expected_shifts);
    assert_eq!(substitutions + shifts, PER_CLASS_TOTAL);
}

#[test]
fn the_mutants_are_paired_with_their_seed() {
    // The plan's third falsification number compares "a C0 program and its
    // C2 mutant", so the corpus has to *contain* such pairs: the same
    // family, the same index, one immediate apart.
    let corpus = build(SEED, PER_CLASS);
    for dialect in Dialect::ALL {
        for index in 0..PER_CLASS {
            let seed = corpus
                .programs
                .iter()
                .find(|p| p.dialect == dialect && p.class == Class::Clean && p.index == index)
                .expect("every family has a clean seed");
            let broken = corpus
                .programs
                .iter()
                .find(|p| {
                    p.dialect == dialect && p.class == Class::BrokenInvariant && p.index == index
                })
                .expect("every family has a broken mutant");
            assert_eq!(seed.family, broken.family, "the pair is not a pair");
            assert_eq!(seed.variant, Variant::Seed);
            assert_eq!(broken.variant, Variant::InvariantBreak);
            assert_ne!(seed.bytes, broken.bytes, "the mutant is not a mutant");
        }
    }
}
