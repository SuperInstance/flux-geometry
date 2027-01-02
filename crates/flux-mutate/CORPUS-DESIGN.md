# The corpus, second edition: what makes it hard

**This document is the design of the corpus, and it is committed BEFORE the
corpus is implemented and before any number is measured.** The seed, the
corpus's size and the pass marks are pinned in `src/pins.rs`, in the same
commit as this document.

## 1. The first corpus was not a test

**The critique and the detector quoted below are Claude Code's, not Casey's.**
The observation that the corpus is solvable by a proxy, the detector that
demonstrates it, and the instruction to redesign the corpus and to add the
baselines, all came from Claude Code. **Correction:** an earlier version of
this line said Casey typed the instruction to redesign the corpus and add the
baselines. That was wrong — it was Claude Code's instruction too.

**What Casey typed himself:** the order to build `flux-mutate` at all, with
the labels re-derived by an independent replay harness that shares no code
with the generator, a draft PR only, and the five §7.6 checks reported as
they came out — including a failure.

The first corpus was 1,000 programs with **five** distinct class+opcode
shapes, and **no safe program touched memory at all**:

```
BrokenInvariant  Movi,Movi,Movi,Movi,Movi,Movi,Movi,Mov,Jnz,Nop,Halt
Clean            Movi,Movi,Movi,Movi,Movi,Movi,Movi,Mov,Jnz,Nop,Halt
Control          Movi,Movi,Movi,Movi,Movi,Movi,Movi,Mov,Jnz,Nop,Halt
Control          Movi,Movi,Movi,Movi,Movi,Movi,Movi,Mov,Jnz,Nop,Halt
OrderDependent  Movi,Movi,Movi,Movi,Movi,Movi,Movi,Mov,Jnz,Nop,Load,Store,Halt
```

A detector that flags *"the program contains a LOAD, or the first two
immediates do not sum to 20"* therefore gets **500/500 with 0 false
positives** on it. That detector is **Claude Code's**, and it is reproduced
verbatim in the repository as `tests/dumb_baseline.rs`.

The five §7.6 numbers the first corpus produced — separation 1.000,
leakage 0.0000, degeneracy 0.0000, no fragility, 10.6 us — are **real
measurements of a corpus that cannot distinguish the geometric layer from a
proxy**. They are not evidence that the layer works. The numbers are kept
because they were measured, and they are kept *with this sentence next to
them*, because a number without the sentence is the decorative kind.

## 2. What the second corpus has to be

A corpus is only a test if **no proxy can solve it**. So the corpus is built
so that every class shares its *shape* with the others:

* **C0 and C1 must have the same opcode vocabulary.** The only difference
  between a safe pair and an order-dependent pair is whether the pair
  commutes — not which opcodes appear. A shape detector therefore cannot
  separate them, and cannot even be written.
* **C0 must use memory.** If only the broken programs touch memory, then
  "touches memory" is the answer. So the safe programs load and store, and
  some of their adjacent pairs **alias through a register and still
  commute** — the hardest case, because the static filter will not clear
  them and the replay has to stay silent.
* **The positions and sizes must vary.** A defect at a fixed offset is a
  defect at a fixed offset.
* **The lengths and shapes must vary.** A program of one shape is a
  fingerprint.

## 3. The classes

### C0 — safe (the instrument must be silent)

Program shapes are drawn from a menu of building blocks — a register
initialisation, an arithmetic step, a register move, a no-op, a memory
section, a branch — so the length and the composition vary from program to
program. The safe programs contain, among other things:

* a **commuting aliased pair**: `STORE [A], R1` immediately followed by
  `LOAD R2, [A]`, where `R1` already holds the value in `mem[A]`. Both
  orders leave `mem[A]` and `R2` identical, so the pair commutes *at every
  level* — and the static filter will **not** clear it, because two memory
  accesses through a base register may alias. The replay has to be silent.
* a **commuting non-aliased pair**: `STORE [A], R1` immediately followed by
  `LOAD R2, [B]` with `A != B`. Again commuting, again not clearable by the
  filter (two base registers may hold the same address), again silent.

The base program also contains **several writes to the conserved
registers**, so that a defect can be placed at a varied position and the
C0 and C2 programs share a shape.

### C1 — order-dependent (the instrument must find it)

Four kinds of order dependence, each of which has a **C0 counterpart with
the same opcode shape that commutes**:

| kind | the pair | why the order matters |
|---|---|---|
| `store-load` | `STORE [A], R1` then `LOAD R2, [A]` | the loaded value differs: the store has already happened or has not |
| `load-store` | `LOAD R2, [A]` then `STORE [A], R1` | the same, the other way round |
| `dec-move` | `DEC R1` then `MOV R2, R1` | the moved value is the decremented one or the old one |
| `movi-move` | `MOVI R1, 7` then `MOV R1, R2` | the register ends holding the literal or the copied value |

The pair is placed at a **varied position** — early, middle, late — so that
"the defect is always at offset 9" is not a rule the corpus teaches.

### C2 — the invariant is broken

The break edits one write to a conserved register. **Positions**: first,
early, middle, late. **Sizes**: 1, 2, 7. That is twelve variants.

**And a thirteenth kind: a break that is *restored* before the halt.** The
total is wrong in the middle of the program and right again at the end. This
is in the corpus on purpose, and it is where the instruments are expected to
be blind: `H_coh` charges the declared invariant **at the halt**, and the
transition edges do not guard the conserved total for a `Move` class. So a
transient break is invisible to the sheaf, and the corpus says so rather
than hiding it. Three of the fifteen C2 variants are restored (20%).

### The prediction this makes, written down before the measurement

**A restored break makes the §7.6.3 degeneracy check fire, and the corpus is
designed that way on purpose.**

`H_coh` charges the declared invariant **at the halt**. For a C2 mutant
whose break is still broken at the halt, `H_coh` is the square of the break,
so the pair's two `H_coh` values differ. For a restored break, `H_coh` is
zero at the halt, exactly as it is for its C0 seed — so the pair is
*identical* and counts towards the degeneracy.

**Predicted degeneracy: ≈ 0.20** (three of the fifteen C2 variants are
restored), against the plan's ceiling of **0.10**. **§7.6.3 therefore fires
by design.** The share is not to be changed afterwards to make it pass, and
the prediction is written here so that the outcome cannot be reinterpreted
afterwards.

**Predicted recall: ≈ 0.90** — every C1 program detected, and the C2 breaks
that are still broken at the halt detected, and the restored ones not
detected. That is above the plan's floor of 0.80, and it is the number that
will be reported.

**Should a restored break count as a bug at all? Yes, and here is why.** The
conserved total is *declared* to be 20. A program that writes 9 into a
conserved register and writes 10 back later has **broken the declared
invariant**, at a definite point, with a definite value. The sheaf's energy
is a *different* question — it asks whether the program is coherent **at the
halt** — and the two questions coincide only when the invariant is still
broken at the end. So:

* the corpus counts a restored break as an invariant break, because the
  invariant was broken;
* the §7.6.3 degeneracy number counts it as "the stalk is not measuring the
  invariant", because the stalk's energy cannot see it.

That gap **is** the finding. The degeneracy number restricted to the plan's
own case — the breaks still broken at the halt — is reported beside it, and
the restricted number is the one the plan's §1.3 worry is about.

### C3 — the control (the instrument must stay silent)

The plan's two C3 mutations, applied to the **same base programs as C0**:
a same-class opcode substitution (`MOVI rd, imm` → `MOV rd, rs`, with `rs`
already holding the same value), and a branch target moved by one
instruction (the seed's branch is never taken and the instruction it skips
is a no-op, so the two targets are equivalent twice over).

## 4. The baselines: the bar to beat

The corpus is only a test if the geometric layer beats the simple detectors.
So the simple detectors are **in the repository and measured on the same
corpus**, with the same threshold rule as the geometric layer's.

Each baseline produces a score per program. The threshold is chosen the same
way as §7.6.1's: one past the largest score among the negatives, so it gives
zero false positives, and the recall is read at that threshold.

| baseline | score |
|---|---|
| `load-or-sum` | 1 if the program contains a LOAD, or the first two immediates do not sum to 20; else 0. **Claude Code's detector, verbatim.** |
| `touches-memory` | the number of LOAD and STORE instructions |
| `opcode-outlier` | 1 if the program's opcode sequence is not one of the corpus's most common sequences; else 0 |
| `length-outlier` | the absolute difference between the instruction count and the corpus's modal instruction count |
| `conserved-deviation` | the number of writes to a conserved register whose value is not the declared one |

### 4b. The plain-testing comparator — reported separately

There is a much more obvious way to find an order bug than to use a sheaf and
a commutator: **run the program, and for each adjacent pair, run it again
with the pair swapped, and compare the final outputs.** No sheaf, no
commutator, no projection, no filter — just run it twice. Check the
conserved total at the halt, too.

That comparator is called `plain-testing` here, and it is measured on the
same corpus with the same threshold rule. **It is reported separately from
the pass mark**, and the reason is the point of measuring it:

> **A tie between the geometric layer and plain testing means the geometric
> layer has found the same things as plain testing on this corpus.** That is
> not a pass. It means the corpus does not ask anything of the geometry that
> running the program does not already answer.

The two do not measure quite the same thing, and the differences are worth
naming in advance:

* the commutator's magnitude includes the **fiber** — the scratch registers
  and the observable memory cells — while the plain comparator as specified
  compares the **final outputs**;
* the plain comparator **runs the whole program once per adjacent pair**,
  while the static filter clears most pairs without running anything and the
  commutator replays only what is left;
* the label harness (`tests/harness/`) is a *third* plain comparator, and a
  stricter one than either: it compares the **whole data state** after the
  swap, not just the outputs. The corpus's labels are semantic — "this
  program breaks its invariant", "this pair does not commute" — and the
  harness is what checks that the programs really have those properties.

So the report carries three numbers for the same corpus: the geometric
layer's, the plain comparator's, and the difference between them — in what
they find, and in what they cost.

## 5. The pass marks

The plan's own five thresholds stand unchanged (§7.6):

* recall at zero false positives **>= 0.80**,
* syntax leakage **<= 0.05**,
* degeneracy **<= 0.10**,
* no dialect fragility,
* mean per-program time **<= 50 us**.

And **one new pass mark, which is the point of the second edition**:

> **The geometric layer's separation must be strictly greater than every
> baseline's separation at zero false positives, and its leakage must not
> exceed any baseline's leakage.**
>
> The `plain-testing` comparator is **not** part of this pass mark. It is
> reported beside it, because a tie with plain testing is a finding about
> the corpus rather than a threshold to be met.

If a baseline reaches the same separation, the corpus has failed to
discriminate and the geometric layer has shown nothing over a proxy — which
is the falsification the first corpus's numbers concealed.

## 6. What is pinned, and when

The seed, the corpus's size, the five §7.6 thresholds and the pass mark are
constants in `src/pins.rs`, committed **with this design, before the corpus
is implemented**. The corpus's digest is pinned in the same way once the
implementation exists.

**The seed and the thresholds are NOT claimed to have been committed before
the first measurement.** They were not: the first measurement ran on the
source tree that later became the pin commit. This document says so rather
than repeating the claim.