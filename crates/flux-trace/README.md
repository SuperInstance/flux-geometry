# flux-trace

**Dialect-tagged FLUX execution-trace records: a neutral step format plus an
opcode-to-semantic-class map, so geometry can be measured across runtimes that
disagree on opcode bytes.**

Zero runtime dependencies. Rust 1.75. MIT OR Apache-2.0.

## Why it exists

The Rust FLUX VM and the Python FLUX VM do not agree on what an opcode byte
means. Measured from the two upstream tables:

| byte | `flux-core` (Rust) | `flux-runtime` System B |
|---|---|---|
| `0x00` | `NOP` | `HALT` |
| `0x01` | `MOV` | `NOP` |
| `0x02` | `LOAD` | `RET` |
| `0x08` | `IADD` | `INC` |
| `0x80` | `HALT` | `SENSE` |

`HALT` lives at `0x80` in one and at `0x00` in the other. An evaluator that
consumes the other runtime's bytecode is therefore **not measuring the program
that runtime ran** — it is measuring a plausible-looking set of integers. The
disagreement is not a corner case:

- the Rust table defines **40** of 256 byte values; System B accounts for all
  **256** (247 opcodes plus 9 explicitly reserved slots);
- of the 40 bytes the two tables share, **not one** carries the same mnemonic
  in both, and only **8** land in the same semantic class.

So the trace, not the VM, has to be the contract — and the trace has to carry
a **dialect tag**. That is what this crate is: the record format and the map.

### Prior-art check (2027-01-01)

```
$ curl -s -H 'User-Agent: flux-geometry-lane/0.1' 'https://crates.io/api/v1/categories?per_page=100'
  -> 58 categories; compilers, data-structures and development-tools are all in it
$ curl -s -o /dev/null -w '%{http_code}' https://crates.io/api/v1/crates/flux-trace
  -> 404 (the name is free)
$ curl -s -H 'User-Agent: flux-geometry-lane/0.1' 'https://crates.io/api/v1/crates?q=flux&per_page=20'
  -> flux-policy-tester, flux-vm-core, flux-isa-edge, fluxvm, ...
```

The nearest neighbours are **not** the same thing, and their feature sets were
not audited, so no feature comparison is claimed:

- `flux-policy-tester` 0.2.0 tests FLUX *policies* by running the Rust VM
  (`fluxvm` is a normal dependency, alongside `chrono`, `rand`,
  `serde`, `serde_yaml`). It is not a dialect-neutral record contract.
- `flux-vm-core` 0.1.5 is zero-dependency, but it is a VM, not a trace
  contract, and it is one dialect.
- `flux-isa-edge` 0.4.0 is an async runtime with `tokio`, `serde`,
  `reqwest` and friends.
- `plato-flux-opcodes` 0.1.0 is a third Rust-side opcode surface (85
  opcodes). Not used here; named so nobody assumes one Rust ISA exists.

## Theory

### The record

A `StepRecord` is dialect-tagged and carries, per step: the step index, the
dialect, the program counter before and after, the **semantic class**, the raw
opcode byte (provenance only), the disassembled operand text, the registers
the step wrote, the memory locations it wrote, and the condition flags after
it.

Two rules make it a *contract* rather than a log:

1. **The class, never a decoded opcode.** A consumer reads `class`, never the
   meaning of `opcode`. The byte is kept so that a reader can check the
   class against a map, and so a reader is not lossy — but the byte alone
   never means anything.
2. **Floats stay off the hot path.** A float register write is stored as the
   **bit pattern** of an f64, so nothing downstream has to do float
   arithmetic to read a trace.

### The map

`ClassMap` maps an opcode byte to a semantic class, per dialect, at a
declared version. The vocabulary is nine classes: `Arith`, `Move`, `Load`,
`Store`, `Branch`, `Stack`, `Halt`, `A2A`, `Other`.

The map is **total**: every one of the 256 byte values has exactly one class
in every dialect. A byte the dialect's ISA does not define is *not* silently
`Other` — it is reported as `ClassStatus::Unmapped` and **counted** by
`lookup_counted`, so a caller can always say how many bytes of the trace were
outside the ISA. A byte the ISA explicitly reserves is counted separately
(`ClassStatus::Reserved`): reserved is a statement by the ISA, unmapped is
silence.

### The three ways a trace can be wrong, and the three that catch them

| failure | caught by |
|---|---|
| a trace read with the wrong dialect's map | `decode()` returns `TraceError::DialectMismatch` |
| a trace's class disagrees with the map | `TraceError::ClassMismatch` |
| a trace produced under one numbering but tagged with another | `parse_fluxtracer` returns `ParseError::MnemonicMismatch` |

The third is the interesting one: `FluxTracer` records the **raw byte** from
the bytecode stream and does not record which numbering the interpreter was
running. This crate's reader therefore takes the dialect as an explicit
argument and checks the disassembler's mnemonic against the map.

### The manifest

A manifest declares what the program *means*: which registers carry the
conserved total, which is the fuel counter, which is the winding number, which
hold the outputs, and how wide the analysis window is. It is validated against
a **dialect's register file**, not in the abstract, and two laws make that
bite:

- a manifest may not name an **ABI-reserved (scratch)** register as conserved;
- the **fuel register must be a register of the file**.

## Worked examples

```rust
use flux_trace::{decode, Class, ClassMap, Dialect, RegisterValue};

let text = "flux-trace/v1\n\
            dialect=flux-runtime-system-b\n\
            map=1\n\
            step=0 pc=4 class=Arith op=0x08 operand=\"rd\" writes=R1=i5 mem=\n";

let map = ClassMap::for_dialect(Dialect::FluxRuntimeSystemB);
let decoded = decode(text, &map).expect("reads");
assert_eq!(decoded.trace.steps[0].class, Class::Arith);
assert_eq!(decoded.trace.steps[0].writes[0].value, RegisterValue::Int(5));
```

Reading a `FluxTracer` export:

```rust
use flux_trace::{parse_fluxtracer, Dialect};

let json = std::fs::read_to_string("trace.json").expect("a trace");
let trace = parse_fluxtracer(&json, Dialect::FluxRuntimeSystemB)
    .expect("the trace was produced under System B");
```

## API guide

| item | what it is |
|---|---|
| `Dialect` | the two implemented opcode numberings, with their register files |
| `ClassMap` | a versioned, per-dialect byte-to-class map |
| `Class` / `ClassStatus` | the nine-class vocabulary, and how the ISA accounted for a byte |
| `ClassWarnings` | the counted warnings: unmapped bytes, reserved bytes |
| `StepRecord` / `Trace` | the record and the whole execution |
| `Manifest` | the declared conserved / fuel / wind / outputs / window |
| `decode()` | decode a trace **against a map**, refusing a dialect mismatch |
| `parse_fluxtracer()` | read the documented subset of `FluxTracer.to_json()` |

## Honest limitations

- **The class vocabulary is coarse, and that is measurable.** `0x08` is
  `Arith` in both dialects, but it is `IADD` (three operands) in one and
  `INC` (one operand) in the other. A class-only consumer cannot tell those
  apart; a consumer that also reads the operand text and the operand arity
  can. Only **8 of the 40 shared bytes** get the same class in both dialects,
  so "dialect-neutral" here means *comparable at the class level*, never
  *equivalent*.
- **Only two of the three FLUX numberings are implemented.** `flux-runtime`
  also ships **System A**, the legacy Oracle1 numbering (131 opcodes), and
  `flux-core`'s 40-opcode table is byte-identical to System A on every
  opcode it defines. System A is **not** implemented in 0.1.0: a System A
  trace must be re-tagged as `flux-core-rust` (whose table agrees with it)
  or rejected. This is a known gap, not an oversight.
- **The upstream register file contradicts its own comment.**
  `flux-runtime`'s `RegisterFile` says *"64-register file: R0-R15, F0-F15,
  V0-V15"* — 48 registers — but `FP_COUNT = 32`, and the tracer enumerates
  the whole float bank, so `F0`-`F31` appear in a real snapshot. This crate
  follows the **code** (16 integer, 32 float, 16 vector), not the comment.
- **The parser reads a subset.** `FluxTracer.to_json()`'s `summary` and
  `final_state` blocks are read and ignored; only `entries` is used, and
  only the fields listed in the module docs. The reader is strict about
  malformed JSON and strict about the mnemonic check, and the mnemonic check
  can be turned off (`ParseOptions`) for a source whose disassembler spells
  mnemonics differently.
- **The trace is a delta.** Registers are recorded as the ones that *changed*,
  and memory writes are recorded per step. A consumer that needs the initial
  state must assume a zeroed register file, which is what both VMs do.
- **No measurement.** This crate computes no energy, no holonomy defect and no
  obstruction. It is the contract the crates that do will share.

## What would make this decorative

This crate is the contract every other crate in `flux-geometry` is written
against, so it is decorative if the contract cannot carry the thing it exists
to carry. Concretely:

- **If the class map is too coarse to separate the dialects**, the
  dialect-neutral claim is a euphemism. Threshold: **if fewer than 8 of the
  40 shared bytes get the same class in both dialects**, or if the
  dialect-survival experiment (`flux-mutate`'s two-dialect corpus) shows the
  downstream signal depends on the dialect rather than the program, the class
  map is too coarse and must be refined before anything is measured with it.
  The check that watches the first half is `class_map` in
  `tests/class_map.rs`; the second half is not yet measurable — no corpus
  exists.
- **If the map is not total**, an unmapped byte becomes `Other` in silence
  and every downstream number built on it is decorative. Threshold: **zero
  unmapped bytes may pass uncounted**. The check is `class_map` (totality and
  the counted warning) and `dialect_mismatch` (the refusal to reinterpret).

## Corrections in the 0.1 line

- 0.1.0: the class map is per dialect and total over 256 bytes for both
  dialects (40 defined + 216 unmapped for `flux-core-rust`; 247 defined +
  9 reserved for `flux-runtime-system-b`). The map is version 1.
- 0.1.0: the `FluxTracer` reader checks the disassembler's mnemonic against
  the map, and rejects a trace whose numbering does not match its tag.
- 0.1.0: **not** implemented — System A, the memory-region fields of the
  tracer's `final_state`, and any re-export of a dialect's mnemonic as a
  stable name (mnemonics are provenance, not contract).

## Interconnections

- `flux-exec-sheaf` (planned) — the execution-graph cellular sheaf; consumes
  these records, and its per-class restriction maps are the first consumer of
  the class vocabulary.
- `flux-holonomy` (planned) — quotient-state holonomy and commutator
  defects; consumes the register writes and the fuel/wind manifest fields.
- `flux-obstruction` (planned) — the minimal violated-invariant cut; consumes
  the memory writes.
- `flux-mutate` (planned) — the mutation corpus; consumes the class map to
  substitute same-class opcodes.
- `flux-runtime`'s `FluxTracer` — the trace source this crate reads.
- `flux-core`'s `opcodes.rs` — the first dialect's table.

## References

- `SuperInstance/flux-core` `src/bytecode/opcodes.rs` (blob
  `b59a0a326a362c30cc7e246ddd1206054f6512c1`) — the Rust table.
- `SuperInstance/flux-runtime` `src/flux/bytecode/isa_unified.py` (blob
  `c262d4d067a470697ba3a7f8490b07b7778cf3f8`) — the System B table.
- `SuperInstance/flux-runtime` `src/flux/tracer.py` (blob
  `bd2b3f5b5a51fee66a17bea5a4a3a1a790f9e0f0`) — the trace source and its
  JSON keys.
- `SuperInstance/flux-runtime` `src/flux/vm/registers.py` (blob
  `b4a251fc43f043849c3e99ddfeab651a6237db21`) — the register file and the
  ABI-reserved slots.
- `SuperInstance/flux-runtime` `src/flux/bytecode/opcodes.py` (blob
  `0cb134470109834cb0b30db053e2fbfd98d4f92d`) — System A, the legacy table
  this crate does not implement.

## Not this? Look next

- **A FLUX interpreter?** `fluxvm` (Rust), `flux-vm-core`, `flux-isa-edge`.
  This crate executes nothing.
- **A policy test framework?** `flux-policy-tester`. This crate measures
  nothing.
- **A different opcode table?** `plato-flux-opcodes` (85 opcodes). This
  crate implements two of the tables that exist, and says which.

## Goes with

- The `flux-geometry` workspace: `flux-exec-sheaf`, `flux-holonomy`,
  `flux-obstruction`, `flux-mutate`, and the gated `flux-ring`.
