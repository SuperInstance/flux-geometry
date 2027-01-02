# The corpus, second edition: what makes it hard

**This document is the design of the corpus, and it is committed BEFORE the
corpus is implemented and before any number is measured.** The seed, the
corpus's size and the pass marks are pinned in `src/pins.rs`, in the same
commit as this document.

## 1. The first corpus was not a test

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
positives** on it. The five §7.6 numbers it produced — separation 1.000,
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
| `casey-dumb` | 1 if the program contains a LOAD, or the first two immediates do not sum to 20; else 0. **Casey's detector, verbatim.** |
| `touches-memory` | the number of LOAD and STORE instructions |
| `opcode-outlier` | 1 if the program's opcode sequence is not one of the corpus's most common sequences; else 0 |
| `length-outlier` | the absolute difference between the instruction count and the corpus's modal instruction count |
| `conserved-deviation` | the number of writes to a conserved register whose value is not the declared one |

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