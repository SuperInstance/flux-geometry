//! The FluxTracer reader: the dialect check that catches a mis-tagged trace
//! at the source, and the register diff.

use flux_trace::{
    parse_fluxtracer, parse_fluxtracer_with, Class, Dialect, ParseError, ParseOptions,
    RegisterValue,
};

const SYSTEM_B_TRACE: &str = r#"{
  "summary": {"total_steps": 2, "halted": true},
  "final_state": {"registers": {"R0": 3}},
  "entries": [
    {
      "step": 0,
      "pc": 4,
      "opcode": "0x08",
      "opcode_name": "INC",
      "operand": "rd",
      "registers_before": {"R0": 0, "R1": 7, "F0": 1.5},
      "registers_after": {"R0": 1, "R1": 7, "F0": 1.5},
      "flags_before": {"zero": false, "sign": false, "carry": false, "overflow": false},
      "flags_after": {"zero": false, "sign": false, "carry": false, "overflow": false},
      "timestamp_us": 1.5
    },
    {
      "step": 1,
      "pc": 6,
      "opcode": "0x00",
      "opcode_name": "HALT",
      "operand": "",
      "registers_before": {"R0": 1, "R1": 7, "F0": 1.5},
      "registers_after": {"R0": 1, "R1": 7, "F0": 1.5},
      "flags_before": {"zero": true, "sign": false, "carry": false, "overflow": false},
      "flags_after": {"zero": true, "sign": false, "carry": false, "overflow": false},
      "timestamp_us": 2.5
    }
  ]
}"#;

#[test]
fn fluxtracer_is_read_under_its_dialect() {
    let trace = parse_fluxtracer(SYSTEM_B_TRACE, Dialect::FluxRuntimeSystemB).expect("reads");
    assert_eq!(trace.dialect, Dialect::FluxRuntimeSystemB);
    assert_eq!(trace.steps.len(), 2);
    assert_eq!(trace.steps[0].class, Class::Arith);
    assert_eq!(trace.steps[1].class, Class::Halt);
    assert_eq!(trace.steps[0].pc_before, 4);
    assert_eq!(trace.steps[0].pc_after, None);
}

#[test]
fn fluxtracer_registers_are_diffs() {
    let trace = parse_fluxtracer(SYSTEM_B_TRACE, Dialect::FluxRuntimeSystemB).expect("reads");
    let writes = &trace.steps[0].writes;
    assert_eq!(
        writes.len(),
        1,
        "only the register that changed is recorded"
    );
    assert_eq!(writes[0].register.index, 0);
    assert_eq!(writes[0].value, RegisterValue::Int(1));
    assert!(
        trace.steps[1].writes.is_empty(),
        "a step that changes nothing writes nothing"
    );
}

#[test]
fn fluxtracer_catches_a_mis_tagged_trace() {
    // The same bytes under the Rust dialect: 0x00 is NOP there, not HALT,
    // so the disassembler's mnemonic disagrees with the map.
    let why = parse_fluxtracer(SYSTEM_B_TRACE, Dialect::FluxCoreRust)
        .expect_err("a mis-tagged trace must be rejected");
    match why {
        ParseError::MnemonicMismatch {
            step,
            byte,
            expected,
            found,
        } => {
            assert_eq!(step, 0);
            assert_eq!(byte, 0x08);
            assert_eq!(expected, "IADD");
            assert_eq!(found, "INC");
        }
        other => panic!("expected a mnemonic mismatch, got {other:?}"),
    }
}

#[test]
fn fluxtracer_mnemonic_check_can_be_turned_off() {
    let options = ParseOptions {
        check_mnemonic: false,
    };
    let trace = parse_fluxtracer_with(SYSTEM_B_TRACE, Dialect::FluxCoreRust, options)
        .expect("reads when the check is off");
    assert_eq!(trace.dialect, Dialect::FluxCoreRust);
    assert_eq!(trace.steps[1].class, Class::Other);
}

#[test]
fn fluxtracer_rejects_a_missing_entries_array() {
    let why = parse_fluxtracer("{\"summary\": {}}", Dialect::FluxRuntimeSystemB)
        .expect_err("a trace without entries must be rejected");
    assert!(
        why.to_string().contains("missing field"),
        "unexpected error: {why}"
    );
}

#[test]
fn fluxtracer_rejects_malformed_json() {
    let why = parse_fluxtracer("{not json", Dialect::FluxRuntimeSystemB)
        .expect_err("malformed JSON must be rejected");
    assert!(
        why.to_string().contains("malformed JSON"),
        "unexpected error: {why}"
    );
}

#[test]
fn fluxtracer_reads_a_vector_register() {
    let text = r#"{
      "entries": [
        {
          "step": 0,
          "pc": 0,
          "opcode": "0x08",
          "opcode_name": "INC",
          "operand": "rd",
          "registers_before": {},
          "registers_after": {"V0": "00ff"},
          "flags_after": {"zero": false, "sign": false, "carry": false, "overflow": false},
          "timestamp_us": 0.5
        }
      ]
    }"#;
    let trace = parse_fluxtracer(text, Dialect::FluxRuntimeSystemB).expect("reads");
    assert_eq!(trace.steps[0].writes.len(), 1);
    assert_eq!(
        trace.steps[0].writes[0].value,
        RegisterValue::Bytes(vec![0x00, 0xff])
    );
}
