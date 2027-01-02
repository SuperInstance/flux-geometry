# flux-holonomy

**Quotient-state holonomy and commutator defects on a FLUX execution trace:
integer per-coordinate defects for pi-closed loops and for replayed
block-order swaps.**

Zero runtime dependencies. Rust 1.75. MIT OR Apache-2.0.

## Why it exists

A program can return to where it started *in the part that matters* while the
part nobody is watching has moved a long way — and the size of that movement
is a number worth measuring. This crate measures it two ways, both as exact
integers:

* **`||H(gamma)||`** — the holonomy of a **pi-closed loop**: a trace window
  whose endpoints share the same *quotient* state. The quotient keeps the
  conserved total, the fuel balance, the winding number and the declared
  outputs; it projects out the fiber (scratch registers, the FP file, the
  program counter, flags, memory *layout*). A closed window is one that
  returns to the same quotient while the fiber moved — and the fiber's
  movement is the defect.
* **`||[A,B]||`** — the **commutator defect** of two instruction blocks the
  program treats as interchangeable, measured per coordinate by replaying
  `A;B` and `B;A` from the same pre-state.

The risk that makes this crate worth building is specific: a defect measured
by a *hash* is probabilistic, and a defect measured by a *diff* says that
something differs without saying **what**. This crate decides closure with
`pi` itself — a short vector of integers — so every disagreement is
reportable per coordinate: "the defect is exactly 1 in the fuel coordinate"
is a checkable statement, not a mood.

Two dialects that disagree on opcode bytes (`0x00` is `NOP` in one and `HALT`
in the other) still agree on geometry if they agree on *classes*, so this
crate consumes classes and never a byte.

## Theory

The quotient `pi` keeps four things and projects out everything else:

```text
pi(s) = ( T(s), F(s), W(s), O(s) )

T(s) = sum_{r in conserved} R[r]      integer — the conserved total
F(s) = R[fuel]                        integer — fuel balance
W(s) = R[wind]                        integer — winding number
O(s) = ( R[o1], ..., R[om] ) ++ ( mem[a] for a in memwindow )
```

A trace window `[i,j)` is **pi-closed** iff `pi(s_i) = pi(s_j)` — integer
equality on all four coordinates. The holonomy of a closed window is the
movement of the fiber:

```text
||H(gamma)|| = sum_{r in scratch} |R_j[r] - R_i[r]|   (L1 over scratch registers)
             + |{ a in memwindow : mem_j[a] != mem_i[a] }|
             + delta_clock
```

The observable-cell term is **zero on every genuinely closed window, by
construction**: `pi` includes the contents of the declared memory window, so two
states that share a quotient share those contents. It is exercised in the tests
on a deliberately *non*-closed pair, where the magnitude is still defined.

The commutator of two blocks is found in **two stages, and both are
required**. The *static filter* computes each block's def/use footprint over
registers, memory base registers and constant memory cells, and clears the
pairs that are **provably** commuting — it never claims a pair is
non-commuting, it only clears the provably-safe ones. The *replay* is
authoritative: for each surviving candidate, `A;B` and `B;A` are executed
from the same pre-state and compared per coordinate.

Static-only misses aliasing through a register; replay-only cannot tell a
provably-safe reorder from an unsafe one, and the false-positive control
needs the provably-safe class. Both stages are therefore kept.

**The filter is conservative about memory.** Two accesses through *different*
base registers may still reach the same address — the registers are only known
to hold *some* address — so the only memory pair it clears is two **distinct
constant** cells. A pair it cannot clear is a pair the replay must answer
silently, and that is where the false-alarm risk lives: a commutator that
fires on pairs which really do commute is measuring syntax. `tests/kill_test.rs`
keeps such pairs on purpose — stores through different base registers that
hold different addresses, a load through one base register against a store
through another — and asserts they stay silent.

## Worked examples

**The aliased store/load diamond.** `A: STORE [R10], R1` and
`B: LOAD R3, [R10]`. The static filter refuses to clear them — both blocks
touch memory through `R10` — and the replay shows the disagreement in the
output coordinate: `A;B` gives `R3 = R1`, `B;A` gives `R3 = R1_old`.

**The fuel/branch diamond.** `A: DEC R5` and `B: JNZ R5, loop`. The branch
is taken on the **decremented** fuel in `A;B` and on the old fuel in `B;A`,
so in the second order the decrement never runs at all. The defect is
therefore **exactly 1 in the fuel coordinate** — a clean unit defect, the
ideal calibration signal: *if the evaluator cannot see a defect of exactly
1, it cannot see anything.*

**The false-positive control.** Two stores to **provably distinct constant
addresses** cannot alias. The filter clears them and the replay reports
exactly zero. A commutator that reports anything here is measuring syntax
rather than meaning.

## API guide / public signatures

| item | what it is |
|---|---|
| `Manifest` | the declared manifest: conserved registers and total, fuel, wind, outputs, memory window — with `validate()` enforcing its laws |
| `pi(&Manifest, &State) -> Quotient` | the projection; exact integers, never a hash |
| `find_pi_closed_window(&[State], &Manifest) -> Option<Window>` | the **shortest** pi-closed window, if one exists |
| `holonomy_defect(&Manifest, &[State], Window) -> Defect` | the fiber movement of a closed window |
| `footprint_of(&[Instr]) -> Footprint` / `provably_commuting(&Footprint, &Footprint) -> bool` | the static filter |
| `replay_pair(&State, &Block, &Block, u32) -> PairOutcome` | the two-order replay |
| `commutator_defect(&Manifest, &State, &Block, &Block, u32) -> Defect` | the per-coordinate commutator defect |
| `Defect` | the coordinates (signed for holonomy, absolute for the commutator), the fiber term, and the FP count |

Errors are enums, never panics: `ManifestError` covers an out-of-range
register, a register holding two roles, a missing conserved total and an
empty memory window. No `unsafe` is used anywhere.

## Honest limitations

* **The corpus is a unit-test corpus, not the 1,000-program corpus.** The
  plan's reference corpus (250 programs per class, in both dialects) belongs
  to `flux-mutate`, which does not exist yet. The corpus in `tests/kill_test.rs`
  is small and hand-written: it says the instrument responds to a planted
  defect and stays silent otherwise. It does **not** claim a recall estimate
  for the real corpus.
* **The replay is semantic, not a bytecode interpreter.** It executes
  *classes* over the instruction model in this crate, not FLUX bytecode. A
  trace from a real runtime must be lowered into this model first; that
  lowering is `flux-exec-sheaf`'s job (the trace's *section*), not this
  crate's.
* **Only the manifest's own laws are enforced here.** Whether a register is a
  *scratch* register in the dialect's sense is `flux-trace`'s knowledge (it
  owns the register file and the roles); this crate takes the manifest as
  declared and rejects only what is structurally impossible.
* **No dialect has been run through this crate yet.** The claim that two
  dialects agree on geometry is a property of the *class* vocabulary, and it
  has not been measured on real traces from both dialects.
* **This crate has not been audited.** No feature comparison is claimed
  against any other implementation.

### Prior-art check (2027-01-01)

```console
$ curl -s -H 'User-Agent: superinstance-fleet/1.0' \
    https://crates.io/api/v1/crates/flux-holonomy
{"errors":[{"detail":"crate `flux-holonomy` does not exist"}]}
```

The name is **free** — on crates.io a name is free only on an `errors` body,
and without a `User-Agent` the request fails open and reads as "not found".
The three category slugs were checked against the live categories API
(`https://crates.io/api/v1/categories?per_page=100`, 58 slugs): `mathematics`,
`algorithms` and `compilers` are all valid.

### Corrections in the 0.x line

None yet — this is 0.1.0.

## What would make this decorative

Per Law 5, with the numeric threshold that would say so:

* **Separability.** On the reference corpus, at a threshold giving **zero**
  false positives on the control class, recall on the planted class below
  **0.80** means the instrument is decorative.
* **Syntax leakage.** More than **5%** of the control programs producing a
  non-zero defect means the commutator is measuring opcode spelling rather
  than semantics.
* **Degeneracy.** The quotient failing to distinguish a program from its
  order-swapped mutant means the fiber is not being measured.

The first two are measured, as numbers, by `tests/kill_test.rs` on this
crate's unit corpus. The third belongs to `flux-exec-sheaf`'s energy path.
The corpus here is small, so these numbers are a floor, not an estimate.

## Interconnections

* `flux-trace` — the **class map** and the dialect-tagged trace record. This
  crate consumes classes; it does not depend on `flux-trace` at build time
  (Law 1), and it re-implements the class *vocabulary* it needs.
* `flux-exec-sheaf` — the execution-graph sheaf and the integer Dirichlet
  energy `H_coh`. The trace's *section* — the lowering of a runtime trace
  into states — is where the two meet.
* `flux-obstruction` — extracts a minimal violated-invariant edge set from a
  trace that carries a defect; it consumes what this crate reports.

## References

* The Geometric Turn plan and its review, in
  `~/fleet-handoff/designs/geometric-turn-plan.md` (§2.2 for the quotient and
  the commutator, §4.5 for this crate, §6.1 for the required tests, §7.6 for
  the falsification thresholds).

## Not this? Look next

* `flux-exec-sheaf` — if you want the *energy* of a program rather than the
  movement of its fiber.
* `flux-obstruction` — if you want the minimal set of edges that explains a
  defect, rather than the defect itself.

## Goes with

`flux-trace` (the class map) and `flux-exec-sheaf` (the trace's section).
