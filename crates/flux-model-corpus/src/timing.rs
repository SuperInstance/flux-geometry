//! The timing harness: CPU-only wall clock, with the load checked.
//!
//! ## What is measured
//!
//! The per-program wall clock of G (zero inputs) against R1 (the cheap
//! budget of 100 inputs), on the same machine and at the same effort, as
//! the **median of five clean runs**.
//!
//! ## What a clean run is
//!
//! A run whose one-minute load average was at or above
//! `TIMING_LOAD_CEILING` is **discarded and counted as discarded**. Such a
//! run measures the machine's other tenants, not the instrument, and it is
//! never quietly replaced by a friendlier number. The counter is reported
//! next to the median, so a median taken over fewer than five clean runs is
//! visible rather than implied.

use crate::pins::PINS;
use std::time::Instant;

/// The result of a timing measurement.
#[derive(Clone, Debug)]
pub struct TimingStats {
    /// The median of the clean runs, in microseconds.
    pub median_micros: f64,
    /// The clean runs, in microseconds.
    pub samples: Vec<f64>,
    /// How many runs were discarded because the machine was busy.
    pub discarded: usize,
    /// How many clean runs were collected.
    pub clean_runs: usize,
}

/// The one-minute load average, when it can be read.
pub fn load_average() -> Option<f64> {
    let text = std::fs::read_to_string("/proc/loadavg").ok()?;
    let first = text.split_whitespace().next()?;
    first.parse::<f64>().ok()
}

/// The median of a set of measurements.
pub fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        (sorted[middle - 1] + sorted[middle]) / 2.0
    }
}

/// Measure a workload, discarding the runs that ran under other load.
///
/// The workload is run until `runs` clean runs are collected, or until
/// `runs * 20` attempts have been made.
pub fn measure<F: FnMut()>(mut workload: F, runs: usize) -> TimingStats {
    let mut samples: Vec<f64> = Vec::with_capacity(runs);
    let mut discarded = 0usize;
    let mut attempts = 0usize;
    let limit = runs.saturating_mul(20).max(runs);
    while samples.len() < runs && attempts < limit {
        attempts += 1;
        let busy = load_average()
            .map(|load| load >= PINS.timing_load_ceiling)
            .unwrap_or(false);
        if busy {
            discarded += 1;
            continue;
        }
        let start = Instant::now();
        workload();
        let elapsed = start.elapsed().as_secs_f64() * 1_000_000.0;
        samples.push(elapsed);
    }
    let clean_runs = samples.len();
    TimingStats {
        median_micros: median(&samples),
        samples,
        discarded,
        clean_runs,
    }
}

/// How many cores the workload may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreMode {
    /// One core: the work is done in sequence.
    One,
    /// Every core: the work is split across the available parallelism.
    All,
}

/// The wall clock of a corpus-wide workload, in microseconds.
///
/// The same work is measured twice: once on one core, once across all
/// cores. The per-program cost is the same in both; what changes is the
/// wall clock of the whole corpus.
pub fn measure_corpus<T: Sync>(work: &[T], mode: CoreMode, run: fn(&T)) -> f64 {
    let start = Instant::now();
    match mode {
        CoreMode::One => {
            for item in work {
                run(item);
            }
        }
        CoreMode::All => {
            let workers = std::thread::available_parallelism()
                .map(|count| count.get())
                .unwrap_or(1)
                .min(work.len().max(1));
            let chunk_size = work.len().div_ceil(workers).max(1);
            std::thread::scope(|scope| {
                for chunk in work.chunks(chunk_size) {
                    scope.spawn(move || {
                        for item in chunk {
                            run(item);
                        }
                    });
                }
            });
        }
    }
    start.elapsed().as_secs_f64() * 1_000_000.0
}
