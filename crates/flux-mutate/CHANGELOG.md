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
- Tests: `determinism`, `class_coverage`, `seed_regression`,
  `label_soundness`, `decoder_agreement`, and `section_7_6` (the five
  §7.6 falsification numbers).

### Notes

- Zero runtime dependencies. The evaluators (`flux-holonomy` and
  `flux-exec-sheaf`) are dev-dependencies only.
- No `unsafe`; errors are enums; no panics on untrusted input.
- **The memory semantics are declared by this crate.** The published
  `fluxvm` 0.1.0 interpreter defines `LOAD`/`STORE` in its opcode table
  and does not execute them, so the corpus is a model corpus for the
  geometric layer and does not run on the published VM today.
- The corpus's seed, its per-class count and the four §7.6 thresholds are
  pinned in the test sources and were committed before the numbers were
  measured.
