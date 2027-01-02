//! `seed_regression` — a pinned corpus digest for a pinned seed.
//!
//! The generator is deterministic, and a deterministic generator is only
//! useful if something notices when it changes. This test pins the corpus
//! for one seed: the digest is over the whole corpus, in order, with each
//! program's class, variant, dialect and bytes.
//!
//! **The pin is a fingerprint, not a gate.** It says "the generator still
//! produces the corpus it produced when the pin was taken"; it says nothing
//! about whether the corpus is any good. The quality gates are
//! `label_soundness` and the §7.6 measurement.
//!
//! The digest is FNV-1a, 64 bits, written out here rather than pulled in as
//! a dependency (Law 1). The canonical stream is also written to
//! `target/` by this test, so that the pin can be checked against an
//! implementation that is not this one.

mod harness;

use flux_mutate::{build, Corpus};
use std::io::Write;

/// The corpus's seed. Pinned before the §7.6 numbers were measured.
pub const SEED: u64 = 0xF10F_5EED_0F1E_0001;

/// The number of programs per class, per dialect.
pub const PER_CLASS: usize = 125;

/// The pinned FNV-1a digest of the canonical corpus stream.
///
/// Taken from the corpus this generator produces for [`SEED`], and checked
/// against an independent implementation of FNV-1a over the same stream.
pub const PINNED_DIGEST: u64 = 0x4a3a_f2e7_fd02_abeb;

/// The FNV-1a 64-bit offset basis.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
/// The FNV-1a 64-bit prime.
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// The canonical byte stream of a corpus.
///
/// Every program contributes its class, its variant, its dialect and its
/// bytes, each terminated by a zero byte, in corpus order. The order is the
/// builder's order and it is part of the definition.
pub fn canonical_stream(corpus: &Corpus) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(corpus.programs.len() * 64);
    for program in &corpus.programs {
        out.extend_from_slice(program.class.name().as_bytes());
        out.push(0);
        out.extend_from_slice(program.variant.name().as_bytes());
        out.push(0);
        out.extend_from_slice(program.dialect.name().as_bytes());
        out.push(0);
        out.extend_from_slice(&program.bytes);
        out.push(0);
    }
    out
}

/// The FNV-1a digest of a byte stream.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[test]
fn the_pinned_seed_gives_the_pinned_corpus() {
    let corpus = build(SEED, PER_CLASS);
    let stream = canonical_stream(&corpus);

    // The stream is written out so that the pin can be checked against an
    // implementation that is not this one. It goes into the **workspace's**
    // target directory, which is git-ignored: a test artefact must never
    // end up in the repository.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/flux-mutate-corpus-stream.bin");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = std::fs::File::create(path) {
        let _ = file.write_all(&stream);
    }

    let digest = fnv1a(&stream);
    println!(
        "corpus digest (fnv1a-64, seed {:#x}, {} programs): {:#018x} ({} bytes of stream)",
        SEED,
        corpus.programs.len(),
        digest,
        stream.len()
    );
    assert_eq!(
        digest, PINNED_DIGEST,
        "the corpus for seed {:#x} changed",
        SEED
    );
}

#[test]
fn the_stream_covers_every_program() {
    let corpus = build(SEED, PER_CLASS);
    let stream = canonical_stream(&corpus);
    assert!(!stream.is_empty());
    // Every program contributes its bytes, so the stream is at least as
    // long as the sum of the programs.
    let bytes: usize = corpus.programs.iter().map(|p| p.bytes.len()).sum();
    assert!(stream.len() > bytes);
}
