//! The corpus: seed programs and their mutants.
//!
//! The corpus is organised in **families**. One family builds a **base
//! program** — a shape drawn from a menu of building blocks, so that the
//! length and the composition vary from family to family — and the classes
//! are the base program and its mutants:
//!
//! * **C0** is the base program itself;
//! * **C1** is the base program with its **pair slot** filled with a pair
//!   that does **not** commute;
//! * **C2** is the base program with one write to a conserved register
//!   edited, at a varied position and by a varied size, or edited and then
//!   **restored** before the halt;
//! * **C3** is the base program with a same-class opcode substitution or a
//!   branch target moved by one instruction.
//!
//! ## Why the classes share a shape
//!
//! A corpus is only a test if no proxy can solve it. The first corpus was
//! solvable: a detector that flags "the program contains a LOAD, or the
//! first two immediates do not sum to 20" got 500/500 with zero false
//! positives on it, because the first corpus had five opcode shapes and no
//! safe program touched memory at all.
//!
//! So every program carries the same **pair slot** — two instructions, at a
//! varied position, of one of four shapes — and the classes differ in what
//! the slot *does*, not in which instructions appear:
//!
//! * the C0 program fills the slot with the **commuting** version of the
//!   shape;
//! * the C1 program fills it with the **non-commuting** version.
//!
//! The two versions have the **same opcode sequence** and the same length.
//! For two of the four shapes they are byte-identical apart from the
//! immediate that sets the pair's value register (zero makes the pair
//! commute, one makes it not); for the other two they differ in the one
//! register the second instruction reads. A detector that reads a shape
//! cannot separate them, and a detector that reads a length cannot either.
//!
//! ## The register discipline
//!
//! Every body step avoids the registers the **previous** step touched, in
//! the way the commutator's algebra requires: the next step must not
//! **write** anything the previous step read or wrote, and must not
//! **read** anything the previous step wrote. A step may read what the
//! previous step only read. That is what makes a safe program safe: two
//! adjacent steps that share a register in that way are order-dependent, and
//! a safe program may not contain such a pair. The C1 programs break the
//! rule on purpose, in exactly one place.

use crate::class::Class;
use crate::ops::{
    encode, Dialect, Op, ADDRESS, ADDRESS_B, BRANCH_COND, CONSERVED_A, CONSERVED_B, CONSERVED_C,
    CONSERVED_D, CONSERVED_VALUES, FUEL, LOAD_DST, OUTPUT, PAIR_VALUE, SCRATCH_POOL, WIND,
};
use crate::rng::Rng;

/// The kinds of order dependence a C1 program can carry.
///
/// Each kind has a C0 counterpart with the same opcodes that commutes, so
/// that the two classes cannot be told apart by their shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OrderKind {
    /// `STORE [B], V` then `LOAD OUT, [B]` — the loaded value differs,
    /// because the store has already happened or has not.
    StoreLoad,
    /// `LOAD OUT, [B]` then `STORE [B], V` — the same, the other way round.
    LoadStore,
    /// `DEC R` then `MOV OUT, R` — the moved value is the decremented one or
    /// the old one.
    DecMove,
    /// `MOVI OUT, 7` then `MOV OUT, V` — the register ends holding the
    /// literal or the copied value.
    MoviMove,
}

impl OrderKind {
    /// Every kind of order dependence.
    pub const ALL: [OrderKind; 4] = [
        OrderKind::StoreLoad,
        OrderKind::LoadStore,
        OrderKind::DecMove,
        OrderKind::MoviMove,
    ];

    /// The kind's short name.
    pub const fn name(self) -> &'static str {
        match self {
            OrderKind::StoreLoad => "order-store-load",
            OrderKind::LoadStore => "order-load-store",
            OrderKind::DecMove => "order-dec-move",
            OrderKind::MoviMove => "order-movi-move",
        }
    }
}

/// Which mutation a program carries.
///
/// The class says what the program is; the variant says how it was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Variant {
    /// The base program, unmutated.
    Seed,
    /// The base program with a write to a conserved register edited, still
    /// broken at the halt.
    InvariantBreak,
    /// The base program with a write to a conserved register edited **and
    /// restored** before the halt.
    InvariantRestored,
    /// The base program with a same-class opcode substitution.
    OpcodeSubstitution,
    /// The base program with a branch target moved by one instruction.
    BranchShift,
    /// The base program with a non-commuting `STORE`/`LOAD` pair.
    OrderStoreLoad,
    /// The base program with a non-commuting `LOAD`/`STORE` pair.
    OrderLoadStore,
    /// The base program with a non-commuting `DEC`/`MOV` pair.
    OrderDecMove,
    /// The base program with a non-commuting `MOVI`/`MOV` pair.
    OrderMoviMove,
}

impl Variant {
    /// Every variant.
    pub const ALL: [Variant; 9] = [
        Variant::Seed,
        Variant::InvariantBreak,
        Variant::InvariantRestored,
        Variant::OpcodeSubstitution,
        Variant::BranchShift,
        Variant::OrderStoreLoad,
        Variant::OrderLoadStore,
        Variant::OrderDecMove,
        Variant::OrderMoviMove,
    ];

    /// The variant's short name.
    pub const fn name(self) -> &'static str {
        match self {
            Variant::Seed => "seed",
            Variant::InvariantBreak => "invariant-break",
            Variant::InvariantRestored => "invariant-restored",
            Variant::OpcodeSubstitution => "opcode-substitution",
            Variant::BranchShift => "branch-shift",
            Variant::OrderStoreLoad => "order-store-load",
            Variant::OrderLoadStore => "order-load-store",
            Variant::OrderDecMove => "order-dec-move",
            Variant::OrderMoviMove => "order-movi-move",
        }
    }

    /// The order-dependence kind this variant carries, if it carries one.
    pub const fn order_kind(self) -> Option<OrderKind> {
        match self {
            Variant::OrderStoreLoad => Some(OrderKind::StoreLoad),
            Variant::OrderLoadStore => Some(OrderKind::LoadStore),
            Variant::OrderDecMove => Some(OrderKind::DecMove),
            Variant::OrderMoviMove => Some(OrderKind::MoviMove),
            _ => None,
        }
    }
}

/// One generated program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// The dialect the bytes are encoded in.
    pub dialect: Dialect,
    /// The ground-truth class.
    pub class: Class,
    /// Which mutation produced it.
    pub variant: Variant,
    /// The program's bytes.
    pub bytes: Vec<u8>,
    /// The seed of the family it came from.
    pub family: u64,
    /// Its index within its class.
    pub index: usize,
}

/// A corpus of programs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Corpus {
    /// The programs, in class order.
    pub programs: Vec<Program>,
}

impl Corpus {
    /// The programs of one class.
    pub fn of_class(&self, class: Class) -> Vec<&Program> {
        self.programs.iter().filter(|p| p.class == class).collect()
    }

    /// The programs of one dialect.
    pub fn of_dialect(&self, dialect: Dialect) -> Vec<&Program> {
        self.programs
            .iter()
            .filter(|p| p.dialect == dialect)
            .collect()
    }

    /// The programs of one variant.
    pub fn of_variant(&self, variant: Variant) -> Vec<&Program> {
        self.programs
            .iter()
            .filter(|p| p.variant == variant)
            .collect()
    }
}

/// The base program of a family, and the places a conserved write can be
/// edited.
#[derive(Clone, Debug)]
pub struct BaseProgram {
    /// The program, with the **commuting** version of the pair in its slot.
    pub ops: Vec<Op>,
    /// The index of the pair slot's first instruction in `ops`.
    pub pair_at: usize,
    /// The index of the writes to a conserved register, in program order.
    /// Each conserved register is written exactly once, so editing any of
    /// these is a break that survives to the halt — unless it is restored.
    pub conserved_writes: Vec<usize>,
    /// The order-dependence kind this family's pair slot carries.
    pub kind: OrderKind,
}

/// The registers an instruction writes.
fn writes_of(instruction: &Op) -> Vec<u8> {
    match *instruction {
        Op::Nop | Op::Halt | Op::Jnz { .. } => Vec::new(),
        Op::Mov { dst, .. } | Op::Movi { dst, .. } | Op::Dec { dst } => vec![dst],
        Op::Load { dst, .. } => vec![dst],
        Op::Store { .. } => Vec::new(),
    }
}

/// Pick a scratch register that is not in `avoid` and not `extra`.
///
/// The search **scans** the pool rather than sampling it, so it always
/// succeeds: the pool holds four registers and the callers avoid at most
/// two, so there is always a free one. A sampling picker that gave up would
/// silently reintroduce a shared register between two adjacent steps — and
/// a shared register between adjacent steps is exactly the order dependence
/// the C0 class must not have.
fn pick(rng: &mut Rng, avoid: &[u8], extra: Option<u8>) -> u8 {
    let count = SCRATCH_POOL.len();
    let start = rng.below(count as u64) as usize;
    for offset in 0..count {
        let candidate = SCRATCH_POOL[(start + offset) % count];
        if extra != Some(candidate) && !avoid.contains(&candidate) {
            return candidate;
        }
    }
    SCRATCH_POOL[0]
}

/// The pair slot's two instructions, commuting or not.
///
/// The commuting version is the one the C0, C2 and C3 programs carry; the
/// non-commuting version is the one the C1 programs carry.
fn pair_ops(kind: OrderKind, commuting: bool, spare: u8) -> [Op; 2] {
    match kind {
        OrderKind::StoreLoad => [
            Op::Store {
                base: ADDRESS_B,
                value: PAIR_VALUE,
            },
            Op::Load {
                dst: OUTPUT,
                base: ADDRESS_B,
            },
        ],
        OrderKind::LoadStore => [
            Op::Load {
                dst: OUTPUT,
                base: ADDRESS_B,
            },
            Op::Store {
                base: ADDRESS_B,
                value: PAIR_VALUE,
            },
        ],
        OrderKind::DecMove => {
            if commuting {
                [
                    Op::Dec { dst: PAIR_VALUE },
                    Op::Mov {
                        dst: OUTPUT,
                        src: spare,
                    },
                ]
            } else {
                [
                    Op::Dec { dst: PAIR_VALUE },
                    Op::Mov {
                        dst: OUTPUT,
                        src: PAIR_VALUE,
                    },
                ]
            }
        }
        OrderKind::MoviMove => {
            if commuting {
                [
                    Op::Movi {
                        dst: PAIR_VALUE,
                        imm: 7,
                    },
                    Op::Mov {
                        dst: OUTPUT,
                        src: spare,
                    },
                ]
            } else {
                [
                    Op::Movi {
                        dst: OUTPUT,
                        imm: 7,
                    },
                    Op::Mov {
                        dst: OUTPUT,
                        src: PAIR_VALUE,
                    },
                ]
            }
        }
    }
}

/// The corpus's memory section.
///
/// The section is safe by construction, and it carries the two **commuting**
/// memory pairs the design calls for:
///
/// * the **aliased** pair, `STORE [A], V` immediately followed by
///   `LOAD R, [A]`, where the cell already holds `V` — so both orders
///   leave the cell and the register identical. The static filter does
///   **not** clear it (two memory accesses through a base register may
///   alias), so the replay has to stay silent;
/// * the **non-aliased** pair, `STORE [A], V` immediately followed by
///   `LOAD R, [B]` with `A != B` — again commuting, again not clearable
///   by the filter, again silent.
///
/// The value register is a conserved register, so the section's stores
/// always write the same value twice and the cell always holds it.
fn memory_section() -> Vec<Op> {
    vec![
        Op::Store {
            base: ADDRESS,
            value: CONSERVED_A,
        },
        Op::Store {
            base: ADDRESS,
            value: CONSERVED_A,
        },
        Op::Load {
            dst: LOAD_DST,
            base: ADDRESS,
        },
        Op::Store {
            base: ADDRESS,
            value: CONSERVED_A,
        },
        Op::Load {
            dst: LOAD_DST,
            base: ADDRESS_B,
        },
    ]
}

/// Build a family's base program.
///
/// The program is: an initialisation, a body of steps drawn from a menu, the
/// pair slot, an optional memory section, and the branch. The body's steps
/// avoid the registers the previous step touched, which is what keeps the
/// program safe.
pub fn base_program(
    rng: &mut Rng,
    family: u64,
    length: usize,
    memory: bool,
    kind: OrderKind,
) -> BaseProgram {
    let address_a = 100 + (family % 8) as i32 * 4;
    let address_b = address_a + 4;

    let mut ops: Vec<Op> = Vec::new();

    // The initialisation. The two conserved registers come first, so that
    // the "first two immediates" proxy has something to work with, and the
    // pair slot's value register comes last, set to zero: zero is what
    // makes the slot's commuting version commute.
    for (dst, imm) in [
        (CONSERVED_A, 10),
        (CONSERVED_B, 10),
        (FUEL, 4),
        (WIND, 0),
        (OUTPUT, 0),
        (ADDRESS, address_a),
        (ADDRESS_B, address_b),
        (PAIR_VALUE, 0),
    ] {
        ops.push(Op::Movi { dst, imm });
    }

    // The body.
    let mut body: Vec<Op> = Vec::new();
    let mut previous_writes: Vec<u8> = Vec::new();
    let mut previous_reads: Vec<u8> = Vec::new();
    for _ in 0..length {
        let roll = rng.below(10);
        let (instruction, writes, reads) = if roll < 3 {
            let mut avoid = previous_writes.clone();
            avoid.extend_from_slice(&previous_reads);
            let dst = pick(rng, &avoid, None);
            (Op::Dec { dst }, vec![dst], vec![dst])
        } else if roll < 6 {
            let mut avoid = previous_writes.clone();
            avoid.extend_from_slice(&previous_reads);
            let dst = pick(rng, &avoid, None);
            let src = pick(rng, &previous_writes, Some(dst));
            (Op::Mov { dst, src }, vec![dst], vec![src])
        } else {
            (Op::Nop, Vec::new(), Vec::new())
        };
        body.push(instruction);
        previous_writes = writes;
        previous_reads = reads;
    }

    // The two remaining conserved writes, at two places in the body: the
    // third early, the fourth late. Nothing else writes them, so a break
    // placed on one survives to the halt.
    let half = body.len() / 2;
    let late = half + rng.below((body.len() - half + 1) as u64) as usize;
    body.insert(
        late,
        Op::Movi {
            dst: CONSERVED_D,
            imm: 0,
        },
    );
    let early = rng.below((late + 1) as u64) as usize;
    body.insert(
        early,
        Op::Movi {
            dst: CONSERVED_C,
            imm: 0,
        },
    );

    // The pair slot: a varied position in the body. Its second
    // instruction may read a scratch register, which must not be one the
    // following step writes.
    //
    // The slot never sits at the head of the body: the initialisation
    // ends by writing the pair's value register, and a slot that wrote
    // the same register would put two writes of one register next to each
    // other — which is an order dependence the safe class must not have.
    let at = 1 + rng.below((body.len() - 1) as u64) as usize;
    let following_writes: Vec<u8> = body.get(at).map(writes_of).unwrap_or_default();
    let spare = pick(rng, &following_writes, None);
    let pair = pair_ops(kind, true, spare);
    body.splice(at..at, pair.iter().copied());

    ops.extend(body);

    // The memory section.
    if memory {
        ops.extend(memory_section());
    }

    // The branch: never taken, because its condition register is never
    // written, and it skips a no-op.
    let branch = ops.len();
    ops.push(Op::Jnz {
        cond: BRANCH_COND,
        target: branch + 1,
    });
    ops.push(Op::Nop);
    ops.push(Op::Halt);

    // Where each conserved register is written.
    let conserved_writes: Vec<usize> = ops
        .iter()
        .enumerate()
        .filter(|(_, op)| match op {
            Op::Movi { dst, .. } => CONSERVED_VALUES
                .iter()
                .any(|(register, _)| *register == *dst),
            _ => false,
        })
        .map(|(index, _)| index)
        .collect();

    BaseProgram {
        ops,
        pair_at: 8 + at,
        conserved_writes,
        kind,
    }
}

/// The C2 variants: where the break goes and how big it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreakSpec {
    /// Which conserved write is edited: an index into the family's
    /// conserved writes, modulo its length.
    pub which: usize,
    /// How much the write is reduced by.
    pub size: i32,
    /// Whether the break is restored before the halt.
    pub restored: bool,
}

/// The twelve ordinary break specs, over four positions and three sizes.
pub const BREAK_SPECS: [BreakSpec; 12] = [
    BreakSpec {
        which: 0,
        size: 1,
        restored: false,
    },
    BreakSpec {
        which: 0,
        size: 2,
        restored: false,
    },
    BreakSpec {
        which: 0,
        size: 7,
        restored: false,
    },
    BreakSpec {
        which: 1,
        size: 1,
        restored: false,
    },
    BreakSpec {
        which: 1,
        size: 2,
        restored: false,
    },
    BreakSpec {
        which: 1,
        size: 7,
        restored: false,
    },
    BreakSpec {
        which: 2,
        size: 1,
        restored: false,
    },
    BreakSpec {
        which: 2,
        size: 2,
        restored: false,
    },
    BreakSpec {
        which: 2,
        size: 7,
        restored: false,
    },
    BreakSpec {
        which: 3,
        size: 1,
        restored: false,
    },
    BreakSpec {
        which: 3,
        size: 2,
        restored: false,
    },
    BreakSpec {
        which: 3,
        size: 7,
        restored: false,
    },
];

/// The three restored break specs: one per position group.
pub const RESTORED_SPECS: [BreakSpec; 3] = [
    BreakSpec {
        which: 0,
        size: 1,
        restored: true,
    },
    BreakSpec {
        which: 1,
        size: 3,
        restored: true,
    },
    BreakSpec {
        which: 2,
        size: 7,
        restored: true,
    },
];

/// The fifteen C2 variants, in the order the corpus assigns them: the
/// twelve ordinary breaks first, then the three restored ones. Three of the
/// fifteen are restored, which is the 20% the design predicts.
pub const C2_SPECS: [BreakSpec; 15] = [
    BreakSpec {
        which: 0,
        size: 1,
        restored: false,
    },
    BreakSpec {
        which: 0,
        size: 2,
        restored: false,
    },
    BreakSpec {
        which: 0,
        size: 7,
        restored: false,
    },
    BreakSpec {
        which: 1,
        size: 1,
        restored: false,
    },
    BreakSpec {
        which: 1,
        size: 2,
        restored: false,
    },
    BreakSpec {
        which: 1,
        size: 7,
        restored: false,
    },
    BreakSpec {
        which: 2,
        size: 1,
        restored: false,
    },
    BreakSpec {
        which: 2,
        size: 2,
        restored: false,
    },
    BreakSpec {
        which: 2,
        size: 7,
        restored: false,
    },
    BreakSpec {
        which: 3,
        size: 1,
        restored: false,
    },
    BreakSpec {
        which: 3,
        size: 2,
        restored: false,
    },
    BreakSpec {
        which: 3,
        size: 7,
        restored: false,
    },
    BreakSpec {
        which: 0,
        size: 1,
        restored: true,
    },
    BreakSpec {
        which: 1,
        size: 3,
        restored: true,
    },
    BreakSpec {
        which: 2,
        size: 7,
        restored: true,
    },
];

/// Edit a write to a conserved register, and optionally restore it.
pub fn break_invariant(base: &BaseProgram, spec: &BreakSpec) -> Vec<Op> {
    let mut ops = base.ops.clone();
    let Some(&index) = base.conserved_writes.get(spec.which) else {
        return ops;
    };
    let Op::Movi { dst, .. } = base.ops[index] else {
        return ops;
    };
    if let Some(Op::Movi { imm, .. }) = ops.get_mut(index) {
        *imm -= spec.size;
    }
    if spec.restored {
        // A write that puts the declared value back, just before the
        // branch. The invariant was broken between the two writes and is
        // intact at the halt.
        let declared = CONSERVED_VALUES
            .iter()
            .find(|(register, _)| *register == dst)
            .map(|(_, value)| *value)
            .unwrap_or(0);
        let branch = ops
            .iter()
            .position(|op| matches!(op, Op::Jnz { .. }))
            .unwrap_or(ops.len());
        ops.insert(branch, Op::Movi { dst, imm: declared });
    }
    ops
}

/// The C1 mutant of a base program: the pair slot filled with the
/// **non-commuting** version of the shape.
///
/// The slot keeps its position and its opcodes; what changes is the
/// immediate that sets the pair's value register (zero makes the pair
/// commute, one makes it not) and, for two of the four shapes, the register
/// the second instruction reads.
pub fn order_mutant(base: &BaseProgram) -> Vec<Op> {
    let mut ops = base.ops.clone();
    for op in ops.iter_mut() {
        if let Op::Movi { dst, imm } = op {
            if *dst == PAIR_VALUE && *imm == 0 {
                *imm = 1;
                break;
            }
        }
    }
    let pair = pair_ops(base.kind, false, 0);
    ops[base.pair_at] = pair[0];
    ops[base.pair_at + 1] = pair[1];
    ops
}

/// The C3 mutant of a base program: a same-class opcode substitution.
///
/// `MOVI rd, imm` is replaced by `MOV rd, rs`, where `rs` already holds the
/// same value. Both are `Move` class, so the class map cannot tell them
/// apart — which is the point: a score that moves here is measuring syntax.
pub fn same_class_mutant(base: &BaseProgram) -> Vec<Op> {
    let mut rebuilt = Vec::with_capacity(base.ops.len());
    let mut substituted = false;
    for op in base.ops.iter() {
        match op {
            Op::Movi { dst, imm } if *dst == OUTPUT && *imm == 0 && !substituted => {
                rebuilt.push(Op::Mov {
                    dst: OUTPUT,
                    src: WIND,
                });
                substituted = true;
            }
            other => rebuilt.push(*other),
        }
    }
    if !substituted {
        return base.ops.clone();
    }
    rebuilt
}

/// The C3 mutant of a base program: a branch target moved by one
/// instruction.
///
/// The seed's branch targets a no-op; the mutant targets the instruction
/// after it. The two targets are equivalent: the branch is never taken (its
/// condition register is never written), and even if it were, the
/// instruction it skips does nothing.
pub fn branch_target_mutant(base: &BaseProgram) -> Vec<Op> {
    let mut ops = base.ops.clone();
    for op in ops.iter_mut() {
        if let Op::Jnz { target, .. } = op {
            *target += 1;
            break;
        }
    }
    ops
}

/// Build the corpus.
///
/// `per_class` is the number of programs per class **per dialect**; the
/// plan asks for 125, which with two dialects and four classes is the
/// plan's 1,000-program corpus (500 per dialect).
pub fn build(seed: u64, per_class: usize) -> Corpus {
    let mut programs = Vec::with_capacity(per_class * 4 * 2);
    for dialect in Dialect::ALL {
        for index in 0..per_class {
            let family = seed ^ ((index as u64) << 32);
            let mut rng = Rng::new(family);
            let length = 4 + rng.below(21) as usize;
            let memory = rng.below(4) > 0;
            let kind = OrderKind::ALL[index % OrderKind::ALL.len()];
            let base = base_program(&mut rng, family, length, memory, kind);

            programs.push(Program {
                dialect,
                class: Class::Clean,
                variant: Variant::Seed,
                bytes: encode(&base.ops, dialect),
                family,
                index,
            });

            // C1: the same program with a pair slot that does not commute.
            let order = order_mutant(&base);
            programs.push(Program {
                dialect,
                class: Class::OrderDependent,
                variant: match kind {
                    OrderKind::StoreLoad => Variant::OrderStoreLoad,
                    OrderKind::LoadStore => Variant::OrderLoadStore,
                    OrderKind::DecMove => Variant::OrderDecMove,
                    OrderKind::MoviMove => Variant::OrderMoviMove,
                },
                bytes: encode(&order, dialect),
                family,
                index,
            });

            // C2: the break specs, in order, so that the share of restored
            // breaks is fixed by the design and not by the seed.
            let spec = C2_SPECS[index % C2_SPECS.len()];
            let broken = break_invariant(&base, &spec);
            programs.push(Program {
                dialect,
                class: Class::BrokenInvariant,
                variant: if spec.restored {
                    Variant::InvariantRestored
                } else {
                    Variant::InvariantBreak
                },
                bytes: encode(&broken, dialect),
                family,
                index,
            });

            // C3: the two controls.
            let control = if index % 2 == 0 {
                same_class_mutant(&base)
            } else {
                branch_target_mutant(&base)
            };
            programs.push(Program {
                dialect,
                class: Class::Control,
                variant: if index % 2 == 0 {
                    Variant::OpcodeSubstitution
                } else {
                    Variant::BranchShift
                },
                bytes: encode(&control, dialect),
                family,
                index,
            });
        }
    }
    Corpus { programs }
}
