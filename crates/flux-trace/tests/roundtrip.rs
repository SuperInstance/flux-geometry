//! Gate: `roundtrip` — a record survives text unchanged, for every dialect.

mod common;

use common::{sample_manifest, sample_steps, sample_trace};
use flux_trace::{decode, ClassMap, Dialect, Trace};

#[test]
fn roundtrip() {
    for dialect in Dialect::ALL {
        for step in sample_steps(dialect) {
            let trace = Trace {
                dialect,
                map_version: dialect.map_version(),
                manifest: Some(sample_manifest()),
                steps: vec![step.clone()],
            };
            let text = trace.to_text();
            let decoded = Trace::from_text(&text)
                .unwrap_or_else(|why| panic!("{dialect} step {} did not decode: {why}", step.step));
            assert_eq!(
                trace, decoded,
                "{dialect} step {} did not survive the text round trip",
                step.step
            );
        }
    }
}

#[test]
fn roundtrip_keeps_the_text_stable() {
    for dialect in Dialect::ALL {
        let trace = sample_trace(dialect);
        let once = trace.to_text();
        let twice = Trace::from_text(&once)
            .unwrap_or_else(|why| panic!("{dialect} trace did not decode: {why}"))
            .to_text();
        assert_eq!(once, twice, "{dialect} text is not a fixed point");
    }
}

#[test]
fn roundtrip_covers_every_dialect() {
    assert_eq!(Dialect::ALL.len(), 2, "the gate must cover both dialects");
    for dialect in Dialect::ALL {
        let trace = sample_trace(dialect);
        let decoded = Trace::from_text(&trace.to_text()).expect("decodes");
        assert_eq!(decoded.dialect, dialect);
        assert_eq!(decoded.steps.len(), trace.steps.len());
        assert_eq!(decoded.manifest, trace.manifest);
    }
}

#[test]
fn roundtrip_survives_the_class_map() {
    for dialect in Dialect::ALL {
        let map = ClassMap::for_dialect(dialect);
        let trace = sample_trace(dialect);
        let decoded = decode(&trace.to_text(), &map)
            .unwrap_or_else(|why| panic!("{dialect} trace did not decode against its map: {why}"));
        assert_eq!(decoded.trace, trace);
        assert!(decoded.warnings.is_empty(), "{dialect} decode warned");
    }
}

#[test]
fn roundtrip_rejects_a_foreign_format() {
    let why = Trace::from_text("some-other-format/v3\ndialect=flux-core-rust\nmap=1\n")
        .expect_err("a foreign format must be rejected");
    assert!(
        why.to_string().contains("unsupported trace format"),
        "unexpected error: {why}"
    );
}

#[test]
fn roundtrip_rejects_an_unknown_field() {
    let text = "flux-trace/v1\ndialect=flux-core-rust\nmap=1\nstep=0 pc=0 class=Other op=0x00 operand=\"\" writes= mem= surprise=1\n";
    let why = Trace::from_text(text).expect_err("an unknown field must be rejected");
    assert!(
        why.to_string().contains("unknown field"),
        "unexpected error: {why}"
    );
}
