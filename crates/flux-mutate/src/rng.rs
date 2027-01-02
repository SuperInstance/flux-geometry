//! A small, seed-reproducible PRNG.
//!
//! `rand` is not a dependency (Law 1), and reproducibility is the whole
//! point: the same seed must produce byte-identical corpora, on any machine,
//! forever. SplitMix64 is used because it is eight lines, has no state
//! surprises, and passes the statistical tests that matter for a corpus
//! generator.

/// A splitmix64 pseudo-random generator.
///
/// Deterministic by construction: the same seed always yields the same
/// sequence, on every platform, because every operation is on `u64`.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// A generator seeded with `seed`.
    pub fn new(seed: u64) -> Rng {
        Rng {
            state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15),
        }
    }

    /// The next 64 pseudo-random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A value in `0..bound`.
    ///
    /// Returns `0` when `bound` is zero, so a caller never has to guard the
    /// degenerate case.
    pub fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        self.next_u64() % bound
    }

    /// A value in `low..=high`.
    pub fn between(&mut self, low: i64, high: i64) -> i64 {
        if high <= low {
            return low;
        }
        let span = (high - low + 1) as u64;
        low + self.below(span) as i64
    }

    /// Whether the next bit is set.
    pub fn coin(&mut self) -> bool {
        self.next_u64() & 1 == 1
    }
}
