#![allow(dead_code)]
//! Shared fixtures for the gate tests.

use flux_trace::{
    ClassMap, Dialect, Flags, Manifest, MemWrite, RegisterId, RegisterKind, RegisterValue,
    RegisterWrite, StepRecord, Trace,
};

/// A manifest that is valid for both dialects.
pub fn sample_manifest() -> Manifest {
    Manifest {
        conserved: vec!["R0".to_string()],
        fuel: Some("R5".to_string()),
        wind: Some("R6".to_string()),
        outputs: vec!["R1".to_string()],
        window: Some(4),
    }
}

/// The steps every dialect is exercised with.
///
/// The set is deliberately awkward: empty fields, absent pc_after, all four
/// flags, negative integers, a float bit pattern, vector bytes, and an operand
/// string that contains every character the text format has to escape.
pub fn sample_steps(dialect: Dialect) -> Vec<StepRecord> {
    let gp = |index: u16| RegisterId {
        kind: RegisterKind::Gp,
        index,
    };
    let fp = |index: u16| RegisterId {
        kind: RegisterKind::Fp,
        index,
    };
    let vec = |index: u16| RegisterId {
        kind: RegisterKind::Vec,
        index,
    };
    let all_flags = Flags {
        zero: true,
        sign: true,
        carry: true,
        overflow: true,
    };
    // The class of a step is never written by hand: it is what the
    // dialect's own map says the opcode byte means.
    let class_of = |opcode: u8| ClassMap::for_dialect(dialect).class_of(opcode);
    vec![
        StepRecord {
            step: 0,
            dialect,
            pc_before: 0,
            pc_after: None,
            class: class_of(0x00),
            opcode: 0x00,
            operand: String::new(),
            writes: Vec::new(),
            mem_writes: Vec::new(),
            flags: None,
        },
        StepRecord {
            step: 1,
            dialect,
            pc_before: 4,
            pc_after: Some(6),
            class: class_of(0x08),
            opcode: 0x08,
            operand: "rd, rs1, rs2".to_string(),
            writes: Vec::new(),
            mem_writes: Vec::new(),
            flags: Some(all_flags),
        },
        StepRecord {
            step: 2,
            dialect,
            pc_before: 6,
            pc_after: Some(9),
            class: class_of(0x2B),
            opcode: 0x2B,
            operand: "rd, imm8".to_string(),
            writes: vec![RegisterWrite {
                register: gp(1),
                value: RegisterValue::Int(-42),
            }],
            mem_writes: vec![MemWrite {
                address: 4096,
                value: -7,
            }],
            flags: Some(Flags::default()),
        },
        StepRecord {
            step: 3,
            dialect,
            pc_before: 9,
            pc_after: None,
            class: class_of(0x03),
            opcode: 0x03,
            operand: "[R10], R1".to_string(),
            writes: vec![RegisterWrite {
                register: fp(2),
                value: RegisterValue::FloatBits(0x4009_21fb_5444_2d18),
            }],
            mem_writes: vec![
                MemWrite {
                    address: 0,
                    value: 0,
                },
                MemWrite {
                    address: u32::MAX,
                    value: i64::MAX,
                },
            ],
            flags: None,
        },
        StepRecord {
            step: 4,
            dialect,
            pc_before: 12,
            pc_after: Some(13),
            class: class_of(0x80),
            opcode: 0x80,
            operand: "a \"b\" c,d=e\n\t".to_string(),
            writes: vec![RegisterWrite {
                register: vec(0),
                value: RegisterValue::Bytes(vec![0x00, 0xff, 0x7f]),
            }],
            mem_writes: Vec::new(),
            flags: None,
        },
    ]
}

/// A trace carrying the sample steps.
pub fn sample_trace(dialect: Dialect) -> Trace {
    Trace {
        dialect,
        map_version: dialect.map_version(),
        manifest: Some(sample_manifest()),
        steps: sample_steps(dialect),
    }
}
