# flux-mutate

## The first corpus was too easy to mean anything

**The first corpus this crate produced was not a test.** It had five distinct
class+opcode shapes and **no safe program touched memory at all**, so a
detector that flags *"the program contains a LOAD, or the first two immediates
do not sum to 20"* scored **500/500 with zero false positives** on it. The five
§7.6 numbers it produced (separation 1.000, leakage 0.0000, degeneracy 0.0000)
are real measurements — of a corpus that cannot tell the geometric layer from a
proxy. They are kept, **with this sentence next to them**, because a number
without the sentence is the decorative kind.

**The critique, the detector and the instruction to harden and rebuild the
corpus are Claude Code's, not Casey's.** Claude Code reviewed the first
corpus, wrote the detector that solved it, said plainly that the corpus had
to be rebuilt before the numbers could mean anything, and issued the
instruction to harden and rebuild it — the harder corpus, the baselines and
the plain-testing comparator were all asked for by Claude Code too.

**What Casey did type himself:** the order to build `flux-mutate` at all,
with the labels re-derived by an independent replay harness that shares no
code with the generator, a draft PR only, and the five §7.6 checks reported
as they came out — including a failure. The detector is reproduced verbatim
in `tests/dumb_baseline.rs`, credited there, and named
**`load-or-sum`** in the design and in the reports.

**The seed and the thresholds were not committed before the first measurement.**
They were not: the first run was made on the source tree that later became the
pin commit. This crate says so rather than repeating the claim.

The corpus below is the rebuilt one, measured against a bar that the first
corpus never had.

**The geometric crates (`flux-exec-sheaf`, `flux-holonomy`) are instruments.**
An instrument that is never shown a *known* answer proves nothing. This crate
generates the corpus that carries the answers: for every program, a
**declared ground-truth class** — clean, subtly order-dependent, broken
invariant, or control — and the mutations that produce it.

## What this crate is NOT

* It is **not** a fuzzer. It is deterministic: the same seed yields the same
  corpus, byte for byte, on every machine.
* It is **not** an interpreter. It emits bytes; it never runs them. The
  replay that re-derives the labels lives in the test harness and shares
  **no code** with this crate.
* It is **not** the evaluator. The corpus is scored by the geometric crates,
  which are dev-dependencies here and never runtime dependencies.

## The four classes

| Class | What it is | Ground truth |
|---|---|---|
| **C0 clean** | the seed program | `||[A,B]|| = 0`, `H_coh <= tau0` |
| **C1 order-dependent** | the program's **pair slot** filled with a pair that does not commute | `||[A,B]|| > 0` |
| **C2 broken invariant** | one write to a conserved register edited, at a varied position and by a varied size — and in 20% of the cases **restored** before the halt | the invariant was broken |
| **C3 control** | a same-class opcode substitution, or a branch target moved by one instruction | `||[A,B]|| = 0`, `H_coh <= tau0` |

C3 is the class that kills a naive implementation: if a same-class
substitution changes the score, the score is measuring syntax.

**Every program carries the same pair slot.** Two instructions, at a varied
position, of one of four shapes: `STORE`/`LOAD`, `LOAD`/`STORE`,
`DEC`/`MOV`, `MOVI`/`MOV`. The C0 program fills the slot with the
**commuting** version of its shape and the C1 program with the
**non-commuting** one, so the safe program and the order-dependent program of
the same family carry the **same opcode sequence and the same length**. A
detector that reads a shape cannot separate them, and a detector that reads a
length cannot either.

**The mutants are mutations of the *same* seed.** A C0 program and its C2
mutant differ in one immediate, which is what makes the plan's third
falsification number ("is `H_coh` identical for a C0 program and its C2
mutant?") mean anything.

## The corpus

1,000 programs: 125 per class per dialect, in **two dialects** — 500 per
dialect, 250 per class across the two. The seed is `0x5CA1_AB1E_0000_0002`
and it is pinned in `src/pins.rs`, **in the same commit as the design that
describes it** (`CORPUS-DESIGN.md`), before the corpus was implemented and
before any number was measured. The corpus's digest is pinned alongside it:
`0x198dfe1cdad6a88f` (FNV-1a-64 over the canonical stream, cross-checked
against an independent implementation).

The same program is generated in both dialects: only the encoding differs,
so the dialect-fragility check compares like with like.

### What makes it hard

* **The safe programs load and store.** The memory section carries a
  **commuting aliased pair** (`STORE [A], V` then `LOAD R, [A]`, where the
  cell already holds `V`) and a **commuting non-aliased pair**
  (`STORE [A], V` then `LOAD R, [B]`, `A != B`). Both survive the static
  filter — two memory accesses through a base register may alias — so the
  replay has to stay silent on them.
* **Four conserved registers**, each written exactly once, so a break can be
  placed at four distinct places in the program, at sizes 1, 2 and 7.
* **Twenty per cent of the C2 breaks are restored** before the halt: the
  invariant is broken in the middle and right again at the end. This is in
  the corpus on purpose, and it is where the instruments are expected to be
  blind.
* **The lengths and the shapes vary** — the body is 4 to 24 steps drawn from
  a menu, and the corpus holds 212 distinct opcode sequences.

### The dialects

| instruction | flux-core (rust) | flux-runtime System B |
|---|---|---|
| `NOP` | `0x00` | `0x01` |
| `HALT` | `0x80` | `0x00` |
| `MOV rd, rs1` | `0x01 rd rs1` | `0x3A rd rs1 0x00` |
| `MOVI rd, imm` | `0x2B rd imm16le` | `0x18 rd imm8` |
| `DEC rd` | `0x0F rd` | `0x09 rd` |
| `LOAD rd, [rs1]` | `0x02 rd rs1` | `0x38 rd rs1 0x00` |
| `STORE [rs1], rd` | `0x03 rs1 rd` | `0x39 rd rs1 0x00` |
| `JNZ rd, target` | `0x06 rd off16le` | `0x3D rd off16be` |

The tables are the published ones: the `fluxvm` 0.1.0 crate's
`bytecode/opcodes.rs` and disassembler, and `flux-runtime`'s
`src/flux/bytecode/isa_unified.py`.

Two differences are carried deliberately, because they are what the corpus is
testing: **the immediate byte order differs** (little-endian against
big-endian) and **the operand shapes differ** (System B's memory ops carry
an address of `rs1 + rs2`). The branch's displacement is a **byte** offset
relative to the end of the branch instruction in both dialects, so the same
target is a different displacement in each — the model therefore carries the
target as an instruction index and the encoder resolves it.

### The memory semantics are declared by this crate

The published `fluxvm` 0.1.0 interpreter implements `NOP`, `MOV`,
`IADD`, `INC`, `DEC`, `MOVI`, the branches and `HALT` — but **not**
`LOAD`/`STORE`: its opcode table defines them and its interpreter does not
execute them. The corpus therefore declares `mem[rs1] = rd` and
`rd = mem[rs1]` itself, and **the corpus is a model corpus for the
geometric layer, not one that runs on the published VM today.**

## The independent label harness

The plan's risk for this crate is named in its own risk register: *"the
corpus labels are generated by the same code that generates the programs, so
'ground truth' is a tautology and every separation number in §7.6 is
circular."* The cheap test that catches it is `label_soundness`: **an
independent replay harness re-derives every C0/C1/C3 label, and any
disagreement voids the corpus.**

`tests/harness/` is that harness. It has its own decoder (written from the
published opcode tables), its own instruction type, its own interpreter and
its own arithmetic, and it sees only the bytes. It shares **no code** with
the generator; the only two things it borrows are the *name* of a dialect and
the *seed*, both of which are declarations rather than implementations.

**It caught a real bug.** The first version of the C1 template took the two
aliasing blocks to be the last two operations *of the program*, which put
the halt in the middle of the pair: the load ended up after the halt, never
executed, and the whole C1 class was silently dead. The harness reported
250 programs whose label said "order-dependent" and whose bytes said nothing
of the sort. The template now exchanges the two blocks in place.

**It caught a second one.** In the rebuilt corpus, the pair slot could land
next to the initialisation's write of the same register, which put two writes
of one register next to each other — an order dependence in a class that must
not have one. The harness reported 54 programs; the slot now never sits at the
head of the body.

## The five §7.6 numbers

Measured on the pinned corpus, at `opt-level=2`, by
`cargo test -p flux-mutate --test section_7_6 -- --nocapture`:

| # | the plan's falsification | measured | threshold | |
|---|---|---|---|---|
| 1 | separation: recall on C1 ∪ C2 at zero false positives on C0 ∪ C3 | **0.904** (452/500) | ≥ 0.80 | holds |
| 2 | syntax leakage: control programs producing a non-zero defect | **0.0000** (0/250) | ≤ 0.05 | holds |
| 3 | degeneracy: C0/C2 pairs with identical `H_coh` | **0.1920** (48/250) | ≤ 0.10 | **FIRES** |
| 4 | dialect fragility | **none** — both dialects recall 0.904 | one must not pass alone | holds |
| 5 | performance: mean per-program time | **31.7 us** end to end, **24.5 us** scoring | ≤ 50 us | holds |

The breakdown of the first number: the commutator caught **250/250** of the
C1 programs and the sheaf caught **202/250** of the C2 programs. Neither
instrument carries the other.

**§7.6.3 fires, and the corpus was designed to make it fire.** The design
predicted a degeneracy of ≈ 0.20 before the measurement, on the grounds that
the restored breaks are 20% of C2 and are invisible at the halt: `H_coh`
charges the declared invariant **at the halt**, and the transition edges do
not guard the conserved total for a `Move` class. The measured number is
0.1920. The share of restored breaks was **not** changed afterwards to make
the gate hold. Restricted to the breaks that are still broken at the halt, the
degeneracy is **0.0000** (0 of 202) — which is the plan's own §1.3 worry, and
it is not the same question as §7.6.3.

**Step 1 failed on degeneracy.** The plan says that if any one of the five
checks fires, Step 1 has failed. One did. The Geometric Turn is **paused**
here — no sheaf hardening, no `flux-obstruction` — and the decision on what
happens next is Casey's.

**A restored break counts as a bug, and here is why.** The conserved total is
*declared* to be 20. A program that writes 9 into a conserved register and
writes 10 back later has **broken the declared invariant**, at a definite
point, with a definite value. The sheaf's energy asks a different question —
it asks whether the program is coherent **at the halt** — and the two
questions coincide only when the invariant is still broken at the end. The gap
between them **is** the finding.

`tau0` is the plan's threshold on `H_coh`, and the plan gives it no
number. It is taken to be **zero** — the strictest reading.

## The bar: the baselines

A corpus is only a test if no proxy can solve it, so the simple detectors are
in the repository and measured on the same corpus, with the same threshold
rule. Every one of them reads **only the bytes**; none of them sees a class.
The pass mark: **the geometric layer's separation must be strictly greater
than every baseline's, and its leakage must not exceed any baseline's.**

| method | separation | leakage | what it is |
|---|---|---|---|
| **geometric** | **0.9040** | 0.0000 | the commutator and the sheaf together |
| `load-or-sum` | 0.0000 | 0.8400 | **Claude Code's detector, verbatim** |
| `touches-memory` | 0.0000 | 0.8400 | the number of LOAD and STORE instructions |
| `opcode-outlier` | 0.0000 | 0.0000 | 1 if the opcode sequence is not a common one |
| `length-outlier` | 0.0040 | 0.8960 | the distance from the modal instruction count |
| `conserved-deviation` | 0.5000 | 0.0000 | the number of writes to a conserved register with the wrong value |

The proxy that solved the first corpus scores **0.0000** here, and the best
baseline of all of them — a static reader of the conserved writes — reaches
**0.5000**. The geometric layer reaches **0.9040**.

### The plain-testing comparator, reported separately

`plain-testing` runs the program once per adjacent pair, with the pair
swapped, and compares the final outputs; it also checks the conserved total
at the halt. No sheaf, no commutator.

| method | separation | mean per program |
|---|---|---|
| **geometric** | 0.9040 | 26.5 us |
| `plain-testing` | **0.9040** | 98.1 us |

**They tie.** That is not a pass mark — it is reported beside the numbers,
because a tie between the geometric layer and plain testing means **the
corpus does not ask anything of the geometry that running the program does
not already answer**. The geometric layer is 3.7 times cheaper, and that is
the only difference this corpus can show.

**Plain testing finds the same 452 and misses the same 48.** The two methods
detect the same 452 of the 500 positives, and both miss the same 48 — the
restored breaks, which are invisible to a check of the conserved total at the
halt as surely as they are invisible to the sheaf's constraint edge.

## The laws

* **Law 1 — zero runtime dependencies.** The PRNG is a small splitmix64 in
  this crate; `rand` is not a dependency. The evaluators are
  dev-dependencies only.
* **Law 4 — integers only.** Every immediate is an integer, and every
  immediate the corpus emits fits in a signed byte, so both dialects carry
  the same value.
* No `unsafe`. Errors are enums. No panics on untrusted input: the
  harness's decoder reports every failure as a value.

## Layout

* `src/class.rs` — the ground-truth classes C0..C3 and what each expects.
* `src/ops.rs` — the instruction subset, the two dialects' encodings, and
  the corpus's register declarations.
* `src/rng.rs` — the seed-reproducible PRNG.
* `src/pins.rs` — the seed, the corpus's size, the five thresholds and the
  pass marks.
* `src/corpus.rs` — the seed programs, the mutations, and the corpus
  builder.
* `CORPUS-DESIGN.md` — the design, committed **before** the corpus was
  implemented and before any number was measured.

## Tests

| suite | what it asserts |
|---|---|
| `determinism` | the same seed gives the same corpus, byte for byte; a different seed does not |
| `class_coverage` | each class gets exactly its declared share; the mutants are paired with their seed |
| `seed_regression` | a pinned corpus digest for a pinned seed |
| `label_soundness` | every label re-derived by the independent harness, with no disagreement; exactly one order dependence in a C1 program and none anywhere else; the C0 and C1 programs of a family carry the same shape |
| `decoder_agreement` | the harness's decoder and the generator's encoder read the bytes the same way |
| `baselines` | the geometric layer beats every baseline, and the plain-testing comparator is measured and reported |
| `section_7_6` | the five falsification numbers |

**Not published. Publishing is not authorised.**
