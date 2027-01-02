# Changelog

All notable changes to `flux-mutate` are recorded here.

## 0.1.0 — 2027-01-02

First release. Unpublished at the time of writing: the crate is on a branch
(`feat/flux-mutate`, based on `feat/flux-holonomy`) with a draft pull
request, and **publishing is not authorised**.

### Added

- The corpus generator: four ground-truth classes (C0 clean, C1
  order-dependent, C2 broken invariant, C3 control), the seed programs, and
  the mutations that produce each class.
- `Op` — the instruction subset, and the two dialects' encodings, taken
  from the published `fluxvm` 0.1.0 opcode table and from
  `flux-runtime`'s `src/flux/bytecode/isa_unified.py`.
- `Rng` — a small splitmix64, written out rather than depended on, so the
  corpus is byte-for-byte reproducible on every machine.
- `Variant` — which mutation a program carries, so the two C3 mutations
  can be counted separately.
- `OrderKind` — the four kinds of order dependence, and the C0
  counterpart of each one that commutes.
- `pins` — the seed, the corpus's size, the five §7.6 thresholds and the
  pass mark, as one committed declaration.
- `CORPUS-DESIGN.md` — the design of the second corpus, committed
  **before** the corpus was implemented and before any number was measured,
  including its prediction of its own degeneracy.
- Tests: `determinism`, `class_coverage`, `seed_regression`,
  `label_soundness`, `decoder_agreement`, `baselines`, and
  `section_7_6` (the five §7.6 falsification numbers).

### The corpus, rebuilt

The first corpus was **too easy to mean anything**: it had five distinct
class+opcode shapes and no safe program touched memory, so a detector that
flags "the program contains a LOAD, or the first two immediates do not sum to
20" scored 500/500 on it with zero false positives. **That detector is
Claude Code's**, and it is reproduced verbatim in `tests/dumb_baseline.rs`,
credited there, and named `load-or-sum` in the design and the reports.

The rebuilt corpus:

- gives every program the same **pair slot** — two instructions, at a varied
  position, of one of four shapes — and fills it with the commuting version
  for the safe programs and the non-commuting one for the order-dependent
  programs, so the two carry the same opcode sequence and the same length;
- makes the safe programs load and store, with a commuting aliased pair and
  a commuting non-aliased pair, both of which survive the static filter and
  must replay silently;
- declares four conserved registers, each written exactly once, so a break
  can be placed at four distinct places, at sizes 1, 2 and 7;
- restores 20% of the breaks before the halt, which is where the instruments
  are expected to be blind;
- varies the lengths and the shapes: 212 distinct opcode sequences.

### Measured on the rebuilt corpus

**Step 1 failed on degeneracy.** The plan says that if any one of the five
checks fires, Step 1 has failed, and one did: separation 0.904, leakage
0.0000, degeneracy 0.1920 (**§7.6.3 fires, by the design's own prediction**),
no dialect fragility, 31.7 us mean per program. The Geometric Turn is paused
here — no sheaf hardening, no `flux-obstruction` — and the decision is
Casey's. Plain testing finds the same 452 and misses the same 48.
The geometric layer beats every baseline — the best of them reaches 0.5000 —
and ties with the plain-testing comparator at 0.9040, at 26.5 us against
plain testing's 98.1 us. The tie is reported, not gated.

### Notes

- Zero runtime dependencies. The evaluators (`flux-holonomy` and
  `flux-exec-sheaf`) are dev-dependencies only.
- No `unsafe`; errors are enums; no panics on untrusted input.
- **The memory semantics are declared by this crate.** The published
  `fluxvm` 0.1.0 interpreter defines `LOAD`/`STORE` in its opcode table
  and does not execute them, so the corpus is a model corpus for the
  geometric layer and does not run on the published VM today.
- **Correction.** The earlier note in this file said the corpus's seed, its
  per-class count and the thresholds "were committed before the numbers were
  measured". They were not: the first measurement ran on the source tree
  that later became the pin commit. The second corpus's seed and thresholds
  *are* committed, with the design, before the second measurement.
