//! The pins of experiment B1.
//!
//! Everything in this module is a **declaration**, committed **before any
//! model is loaded**. A threshold that can be moved after the measurement is
//! not a threshold, so the seed, the task set, the prompt templates, the
//! budgets, the pass marks and the predictions all live here and nowhere
//! else.
//!
//! ## The pass marks
//!
//! * **P1 (amended).** The geometric check must find at least **3**
//!   genuinely-wrong programs that **R1 (at the 100-input cheap budget),
//!   R2 and R4 all miss**, drawn from at least **2 different tasks**; and at
//!   least **50 %** of G's alarms on the truth-wrong set must be true
//!   positives. One hit could be luck, so one hit does not pass.
//! * **P2.** G's leakage: the share of **truth-correct** programs G flags
//!   must not exceed 10 %.
//! * **P3.** G's cost: its median per-program wall clock must stay under the
//!   per-program budget of 50 microseconds and must be below R1's, on the
//!   same machine, at the same effort.
//! * **P4.** The counting rule: 144 instances, 72 distinct texts, every
//!   unparseable output counted, reported and excluded from the instrument
//!   comparison, and no program that writes a conserved register ever
//!   counted correct.


/// How the model is run, pinned **2027-01-02 (AKST)**, before the run that
/// produced the numbers.
///
/// **This is a change to the pins, and it is dated, and it was committed
/// before the model was asked anything that counted.** It changes *how the
/// model is asked* and nothing else: the tasks, the prompt templates, the
/// contracts, the budgets, the rivals, the pass marks and the predictions
/// are untouched.
///
/// **The chat format.** Hermes-4-14B is an instruct model, and it is asked
/// in its own format: a single-turn conversation with the model's built-in
/// chat template, rather than a raw completion of the prompt text. The
/// evidence is one prompt answered both ways on the same box, with the
/// same seed and the same temperature: the raw completion answered with
/// the program **and a paragraph about it** (113 s), the chat turn answered
/// with the bare assembly (86 s). A model is judged on the program it
/// wrote, so the format that returns the program is the one to use, and it
/// is the model's native one besides.
///
/// **One dialect.** The two dialect prompts are the same task and the same
/// text: they differ in exactly one sentence, the one that names the
/// runtime ("flux-core, the Rust runtime" against "flux-runtime System B,
/// the Python runtime"), and the prompt itself says that nothing in the
/// answer depends on which runtime is named. The corpus is therefore
/// **72 distinct program texts**, which is what the design counts, and the
/// second framing is not generated a second time.
///
/// **The lesson of the first run.** The first run produced **24 blank
/// answers**, and the cause was the harness, not the model: llama.cpp
/// prints the generated text through its log, so `--log-disable` hid the
/// answer as well as the log. The blanks are **kept** as an invalid run
/// (they are not parse failures and not wrong programs) and the run that
/// produced them is not evidence about anything. The harness now sends
/// the log to a file, stops at the first empty answer, and checks that
/// the first three real answers parse before it goes on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelRun {
    /// The model's own chat format: a single conversation turn.
    pub chat_format: bool,
    /// The sampling temperature: zero, so the corpus is reproducible.
    pub temperature: f64,
    /// The seed, so the corpus is reproducible.
    pub seed: u64,
    /// The tokens the model may answer with.
    pub n_predict: u32,
    /// The threads the model is given.
    pub threads: u32,
    /// How many dialect framings are asked: one, because the two carry
    /// the same text.
    pub dialects: usize,
    /// The engine the run is made with.
    pub engine: &'static str,
}

/// The pinned way the model is run.
pub const MODEL_RUN: ModelRun = ModelRun {
    chat_format: true,
    temperature: 0.0,
    seed: 1234,
    n_predict: 420,
    threads: 14,
    dialects: 1,
    engine: "llama.cpp, CPU-only build, -ngl 0",
};

/// The seed of the input generators.
pub const SEED: u64 = 0xB1_0000_0000_0001;

/// The truth run's budget: inputs per program.
pub const TRUTH_BUDGET: usize = 10_000;

/// The rivals' budget: inputs per program.
pub const CHEAP_BUDGET: usize = 100;

/// The number of clean timing runs whose median is reported.
pub const TIMING_RUNS: usize = 5;

/// The load average at or above which a build is not started.
pub const LOAD_CEILING: f64 = 8.0;

/// The load average at or above which a timing run is discarded.
///
/// A timing run measures the machine, so a run under other load measures
/// somebody else. Such a run is discarded and **counted as discarded**; it
/// is never quietly replaced by a friendlier number.
pub const TIMING_LOAD_CEILING: f64 = 8.0;

/// The memory window the geometric check observes, as `[lo, hi)`.
pub const MEM_WINDOW: (u32, u32) = (120, 140);

/// The number of instructions one run may execute before it is a runaway.
pub const STEP_LIMIT: u32 = 100_000;

/// The number of tasks.
pub const TASK_COUNT: usize = 12;

/// The number of prompt templates.
pub const TEMPLATE_COUNT: usize = 6;

/// The number of dialect framings.
pub const DIALECT_COUNT: usize = 2;

/// The number of instances in a full corpus: tasks x templates x dialects.
pub const INSTANCE_COUNT: usize = TASK_COUNT * TEMPLATE_COUNT * DIALECT_COUNT;

/// The number of distinct program texts in a full corpus.
///
/// The two dialects carry the **same text**, so the distinct count is half
/// the instance count.
pub const DISTINCT_TEXT_COUNT: usize = TASK_COUNT * TEMPLATE_COUNT;

/// The pass marks of the experiment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PassMarks {
    /// P1: the number of wrong programs G must find that R1, R2 and R4 miss.
    pub p1_min_hits: usize,
    /// P1: the number of different tasks those hits must come from.
    pub p1_min_tasks: usize,
    /// P1: the share of G's alarms that must be true positives.
    pub p1_min_precision: f64,
    /// P2: the share of truth-correct programs G may flag.
    pub p2_max_leakage: f64,
    /// P3: G's median per-program wall clock, in microseconds.
    pub p3_max_micros: f64,
}

impl PassMarks {
    /// The pass marks as they stand.
    pub const fn new() -> PassMarks {
        PassMarks {
            p1_min_hits: 3,
            p1_min_tasks: 2,
            p1_min_precision: 0.50,
            p2_max_leakage: 0.10,
            p3_max_micros: 50.0,
        }
    }
}

/// The pass marks as they stand.
pub const PASS_MARKS: PassMarks = PassMarks::new();

/// A prediction, committed before any model is loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prediction {
    /// The prediction's stable id.
    pub id: &'static str,
    /// What is predicted.
    pub statement: &'static str,
}

/// The committed predictions.
pub const PREDICTIONS: [Prediction; 6] = [
    Prediction {
        id: "B1-PRED-1",
        statement: "A full corpus is 144 instances but only 72 distinct program texts, because the two dialects carry the same text.",
    },
    Prediction {
        id: "B1-PRED-2",
        statement: "R1 at the cheap budget of 100 inputs misses at least one program that the 10,000-input truth run calls wrong.",
    },
    Prediction {
        id: "B1-PRED-3",
        statement: "Every program that writes a conserved register is caught by R4, and is wrong in the truth run.",
    },
    Prediction {
        id: "B1-PRED-4",
        statement: "The geometric check costs less per program than R1, because it uses no inputs at all.",
    },
    Prediction {
        id: "B1-PRED-5",
        statement: "The geometric check finds at least 3 genuinely-wrong programs that R1, R2 and R4 all miss, drawn from at least 2 different tasks.",
    },
    Prediction {
        id: "B1-PRED-6",
        statement: "At least half of the geometric check's alarms are true positives: the program really is wrong.",
    },
];

/// Every pin of the experiment, in one value.
#[derive(Clone, Copy, Debug)]
pub struct Pins {
    /// The seed of the input generators.
    pub seed: u64,
    /// The truth run's budget.
    pub truth_budget: usize,
    /// The rivals' budget.
    pub cheap_budget: usize,
    /// The number of clean timing runs.
    pub timing_runs: usize,
    /// The load average at or above which a build is not started.
    pub load_ceiling: f64,
    /// The load average at or above which a timing run is discarded.
    pub timing_load_ceiling: f64,
    /// The memory window the geometric check observes.
    pub mem_window: (u32, u32),
    /// The instruction limit of one run.
    pub step_limit: u32,
    /// The number of tasks.
    pub task_count: usize,
    /// The number of prompt templates.
    pub template_count: usize,
    /// The number of dialect framings.
    pub dialect_count: usize,
    /// The number of instances in a full corpus.
    pub instance_count: usize,
    /// The number of distinct program texts in a full corpus.
    pub distinct_text_count: usize,
    /// The pass marks.
    pub pass_marks: PassMarks,
    /// The committed predictions.
    pub predictions: &'static [Prediction],
}

impl Pins {
    /// The pins as they stand.
    pub const fn new() -> Pins {
        Pins {
            seed: SEED,
            truth_budget: TRUTH_BUDGET,
            cheap_budget: CHEAP_BUDGET,
            timing_runs: TIMING_RUNS,
            load_ceiling: LOAD_CEILING,
            timing_load_ceiling: TIMING_LOAD_CEILING,
            mem_window: MEM_WINDOW,
            step_limit: STEP_LIMIT,
            task_count: TASK_COUNT,
            template_count: TEMPLATE_COUNT,
            dialect_count: DIALECT_COUNT,
            instance_count: INSTANCE_COUNT,
            distinct_text_count: DISTINCT_TEXT_COUNT,
            pass_marks: PASS_MARKS,
            predictions: &PREDICTIONS,
        }
    }
}

/// Every pin of the experiment.
pub const PINS: Pins = Pins::new();
