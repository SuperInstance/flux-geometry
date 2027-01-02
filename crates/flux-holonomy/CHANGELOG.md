# Changelog

All notable changes to `flux-holonomy` are recorded here.

## 0.1.0 — 2027-01-02

First release. Unpublished at the time of writing: the crate is on a branch
(`feat/flux-holonomy`, based on `feat/flux-exec-sheaf`) with a draft pull
request, and **publishing is not authorised**.

### Added

- `Manifest` — the declared manifest (conserved registers and total, fuel,
  wind, outputs, memory window) with `validate()` enforcing its laws.
- `pi` — the quotient projection: the conserved total, the fuel balance, the
  winding number, and the declared outputs plus the memory window's
  contents. Exact integers; never a hash.
- `find_pi_closed_window` — the shortest pi-closed window of a trace.
- `holonomy_defect` — the fiber movement of a closed window.
- `footprint_of` / `provably_commuting` — the static filter: def/use
  footprints and *provable* disjointness.
- `replay_pair` / `commutator_defect` — the two-order replay and the
  per-coordinate commutator defect.
- `Defect` — per-coordinate integer deltas, the fiber term, and the count of
  differing floating-point registers (excluded from every magnitude).
- `Instr::Movi` — the literal move, `regs[dst] = imm`. It is `Move`
  class like `Instr::Move`; it writes its destination register and reads
  nothing. A corpus cannot be scored without one: every program has to be
  able to put a *known* value into a register, or the commutator has nothing
  to be order-dependent about.
- Tests: `quotient_laws`, `aliased_store_load`, `fuel_branch`,
  `false_positive_control`, `literal_move`, `loop_detection`, and `kill_test`.

### Notes

- Zero runtime dependencies and zero dev-dependencies.
- No `unsafe`; errors are enums; no panics on untrusted input.
- Floating-point registers are excluded from every magnitude (Law 4).
- The static filter is **conservative about memory**: two accesses through
  different base registers may still reach the same address, so such a pair
  is never cleared, even when the addresses differ.
