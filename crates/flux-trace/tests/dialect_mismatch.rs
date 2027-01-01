//! Gate: `dialect_mismatch` — a trace tagged with one dialect, decoded with
//! another dialect's map, is rejected rather than reinterpreted.

mod common;

use common::sample_trace;
use flux_trace::{decode, ClassMap, Dialect, Trace, TraceError};

fn expect_mismatch(text: &str, map: &ClassMap) -> (Dialect, Dialect) {
    match decode(text, map).expect_err("a cross-dialect decode must be rejected") {
        TraceError::DialectMismatch { declared, map } => (declared, map),
        other => panic!("expected a dialect mismatch, got {other:?}"),
    }
}

#[test]
fn dialect_mismatch() {
    for (trace_dialect, map_dialect) in [
        (Dialect::FluxRuntimeSystemB, Dialect::FluxCoreRust),
        (Dialect::FluxCoreRust, Dialect::FluxRuntimeSystemB),
    ] {
        let text = sample_trace(trace_dialect).to_text();
        let map = ClassMap::for_dialect(map_dialect);
        let (declared, used) = expect_mismatch(&text, &map);
        assert_eq!(declared, trace_dialect);
        assert_eq!(used, map_dialect);
    }
}

#[test]
fn dialect_mismatch_is_not_silent() {
    // The same bytes, read under the dialect they belong to, decode fine.
    let text = sample_trace(Dialect::FluxRuntimeSystemB).to_text();
    let map = ClassMap::for_dialect(Dialect::FluxRuntimeSystemB);
    let decoded = decode(&text, &map).expect("the matching map must decode");
    assert_eq!(decoded.trace.dialect, Dialect::FluxRuntimeSystemB);
}

#[test]
fn dialect_survives_the_round_trip() {
    for dialect in Dialect::ALL {
        let trace = sample_trace(dialect);
        let decoded = Trace::from_text(&trace.to_text()).expect("decodes");
        assert_eq!(decoded.dialect, dialect);
        for step in &decoded.steps {
            assert_eq!(step.dialect, dialect, "a step lost its dialect tag");
        }
    }
}

#[test]
fn dialect_mismatch_changes_the_meaning_of_a_byte() {
    // Why the tag matters: the same byte is a different class in each
    // dialect, so a trace read with the wrong map would measure the wrong
    // program without any error.
    let rust = ClassMap::for_dialect(Dialect::FluxCoreRust);
    let system_b = ClassMap::for_dialect(Dialect::FluxRuntimeSystemB);
    assert_ne!(rust.class_of(0x00), system_b.class_of(0x00));
    assert_ne!(rust.class_of(0x80), system_b.class_of(0x80));
}

#[test]
fn dialect_mismatch_in_a_hand_written_step() {
    // A step line may carry its own dialect tag; if it disagrees with the
    // trace header, the trace is rejected.
    let text = concat!(
        "flux-trace/v1\n",
        "dialect=flux-core-rust\n",
        "map=1\n",
        "step=0 dialect=flux-runtime-system-b pc=0 class=Other op=0x00 operand=\"\" writes= mem=\n"
    );
    let why = Trace::from_text(text).expect_err("a disagreeing step tag must be rejected");
    assert!(
        why.to_string().contains("declares dialect"),
        "unexpected error: {why}"
    );
}

#[test]
fn map_version_mismatch_is_rejected() {
    let trace = sample_trace(Dialect::FluxCoreRust);
    let text = trace.to_text().replace("map=1\n", "map=7\n");
    let map = ClassMap::for_dialect(Dialect::FluxCoreRust);
    let why = decode(&text, &map).expect_err("a map version mismatch must be rejected");
    assert!(
        why.to_string().contains("class-map version"),
        "unexpected error: {why}"
    );
}
