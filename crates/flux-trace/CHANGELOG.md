# Changelog

All notable changes to this crate are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this crate
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2027-01-01

### Added
- `Dialect`: the `flux-core-rust` (40 opcodes) and `flux-runtime-system-b`
  (247 opcodes + 9 reserved slots) numberings, each with its register file.
- `ClassMap`: a versioned, per-dialect map from opcode byte to semantic
  class, total over all 256 byte values for both dialects, with counted
  warnings for bytes the dialect's ISA does not define.
- `StepRecord` / `Trace` and the `flux-trace/v1` line-oriented text
  format: a lossless record -> text -> record round trip for every dialect.
- `Manifest`: the declared conserved / fuel / wind / outputs / window, and
  its laws against a dialect's register file.
- `decode()`: decoding a trace against a class map, refusing a
  dialect mismatch and a class-map version mismatch.
- `parse_fluxtracer()`: a reader for the documented subset of
  `FluxTracer.to_json()`, with a mnemonic cross-check that rejects a trace
  tagged with the wrong dialect.

### Known gaps
- System A, the legacy `flux-runtime` numbering, is not implemented.
- The tracer's `summary` and `final_state` blocks are read and ignored.
