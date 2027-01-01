# CHARTER — flux-geometry

## Mission
Geometric measurement of FLUX bytecode execution: an execution-graph cellular sheaf (H_coh),
quotient-state holonomy and commutator defects, and obstruction extraction — as zero-dependency
Rust crates with falsifiable thresholds.

## Type
vessel

## Captain
Casey Digennaro (SuperInstance)

## Laws
1. **Zero runtime dependencies.** Every published crate here has an empty [dependencies] table.
   Dev-dependencies are permitted only as differential-test oracles.
2. **The contract is the trace, not the VM.** No crate here decodes a raw FLUX opcode byte. Input
   is a dialect-tagged step record; opcode meaning enters only through an explicit, versioned
   opcode-class map.
3. **A stalk is a measurement.** No crate ships a stalk, restriction map or observable whose value
   cannot be computed from the trace plus a declared manifest. A label is not a measurement.
4. **Integers on the hot path.** H_coh, ||H(gamma)|| and ||[A,B]|| are integer-valued. Floats appear
   only in offline spectral analysis, never reachable from the per-program entry point.
5. **Every number is falsifiable.** Each README states the threshold at which its own signal would
   be declared decorative, and names the test that checks it.
6. **A dialect tag is mandatory.** Every trace header and every obstruction record names its
   dialect. Cross-dialect comparison is a feature; silent mixing is a bug.

## Fleet Integration
- Git-Agent Standard v2.0 compliant; I2I protocol compatible.
- Obstruction records are tape-ingestible evidence (trailer sha256).

## Status
Building | Rust | 1 of 6 crates in flight (flux-trace), 0 published
