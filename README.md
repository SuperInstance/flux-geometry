# flux-geometry

Geometric measurement of FLUX bytecode execution, as zero-dependency Rust crates.

The crates here share one contract — the **dialect-tagged step record** — and one corpus. The
Rust and Python FLUX VMs disagree on what an opcode byte means (`0x00` is `NOP` in the Rust
table and `HALT` in the Python System B table; `HALT` lives at `0x80` and `0x00` respectively),
so a geometric evaluator that consumes the other runtime's bytes is not measuring the program that
runtime ran. Every artifact here therefore carries a **dialect tag**, and no crate in this repo
decodes a raw opcode byte: meaning enters only through an explicit, versioned
opcode-to-semantic-class map.

## What is here

| Crate | Job | State |
|---|---|---|
| [`flux-trace`](crates/flux-trace) | Dialect-tagged step-record format + opcode-to-semantic-class map | in review (PR #1) |
| [`flux-exec-sheaf`](crates/flux-exec-sheaf) | Cellular sheaf on a FLUX execution graph: coboundary, sheaf Laplacian, integer Dirichlet energy `H_coh` | in review (stacked on `feat/flux-trace`) |

Not yet built: `flux-holonomy`, `flux-obstruction`, `flux-mutate`, and the
gated `flux-ring`. Their names and gates are fixed in the design plan; see
[CHARTER.md](CHARTER.md) for the laws they must obey.

## Laws

See [CHARTER.md](CHARTER.md). The short version: zero runtime dependencies, the trace is the
contract rather than the VM, every number is falsifiable, and a dialect tag is mandatory.

## Licence

MIT OR Apache-2.0 — see [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
