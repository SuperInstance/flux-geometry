//! Gate: `class_map` — every byte of both dialects maps to exactly one class,
//! and an unmapped byte never becomes `Other` silently.

use flux_trace::{Class, ClassMap, ClassStatus, ClassWarnings, Dialect};

#[test]
fn class_map() {
    for dialect in Dialect::ALL {
        let map = ClassMap::for_dialect(dialect);
        let coverage = map.coverage();
        assert_eq!(coverage.total, 256, "{dialect}: byte space is not 256");
        assert_eq!(
            coverage.explicit + coverage.reserved + coverage.unmapped,
            256,
            "{dialect}: the byte space is not fully accounted for"
        );
        for byte in 0..=255u8 {
            let lookup = map.lookup(byte);
            assert!(
                Class::ALL.contains(&lookup.class),
                "{dialect}: byte 0x{byte:02X} has no class"
            );
            assert_eq!(
                map.class_of(byte),
                lookup.class,
                "{dialect}: byte 0x{byte:02X} has two classes"
            );
            assert_eq!(
                map.entries()[byte as usize].byte,
                byte,
                "{dialect}: the table is not indexed by byte"
            );
        }
        assert_eq!(map.entries().len(), 256, "{dialect}: table size");
    }
}

#[test]
fn class_map_counts_every_byte_of_both_dialects() {
    let rust = ClassMap::for_dialect(Dialect::FluxCoreRust);
    let coverage = rust.coverage();
    assert_eq!(coverage.explicit, 40, "flux-core defines 40 opcodes");
    assert_eq!(coverage.reserved, 0, "flux-core reserves no slots");
    assert_eq!(coverage.unmapped, 216, "the rest of the byte space");

    let system_b = ClassMap::for_dialect(Dialect::FluxRuntimeSystemB);
    let coverage = system_b.coverage();
    assert_eq!(coverage.explicit, 247, "System B defines 247 opcodes");
    assert_eq!(coverage.reserved, 9, "System B reserves 9 slots");
    assert_eq!(coverage.unmapped, 0, "System B accounts for every byte");
}

#[test]
fn class_map_counts_an_unmapped_byte() {
    let map = ClassMap::for_dialect(Dialect::FluxCoreRust);
    let mut warnings = ClassWarnings::default();
    let lookup = map.lookup_counted(0x30, &mut warnings);
    assert_eq!(lookup.class, Class::Other);
    assert_eq!(lookup.status, ClassStatus::Unmapped);
    assert_eq!(
        warnings.unmapped_count(),
        1,
        "an unmapped byte must be counted, not silently Other"
    );
    assert_eq!(warnings.unmapped_bytes(), &[0x30]);
    assert_eq!(warnings.reserved_count(), 0);
}

#[test]
fn class_map_counts_a_reserved_byte_separately() {
    let map = ClassMap::for_dialect(Dialect::FluxRuntimeSystemB);
    let mut warnings = ClassWarnings::default();
    let lookup = map.lookup_counted(0xDF, &mut warnings);
    assert_eq!(lookup.class, Class::Other);
    assert_eq!(lookup.status, ClassStatus::Reserved);
    assert_eq!(warnings.reserved_count(), 1);
    assert_eq!(warnings.unmapped_count(), 0);
}

#[test]
fn class_map_counts_nothing_for_a_defined_byte() {
    let map = ClassMap::for_dialect(Dialect::FluxCoreRust);
    let mut warnings = ClassWarnings::default();
    let lookup = map.lookup_counted(0x08, &mut warnings);
    assert_eq!(lookup.status, ClassStatus::Explicit);
    assert!(warnings.is_empty());
}

#[test]
fn class_map_is_per_dialect() {
    let rust = ClassMap::for_dialect(Dialect::FluxCoreRust);
    let system_b = ClassMap::for_dialect(Dialect::FluxRuntimeSystemB);
    // 0x00 is NOP in the Rust table and HALT in System B.
    assert_eq!(rust.class_of(0x00), Class::Other);
    assert_eq!(system_b.class_of(0x00), Class::Halt);
    // 0x01 is MOV in the Rust table and NOP in System B.
    assert_eq!(rust.class_of(0x01), Class::Move);
    assert_eq!(system_b.class_of(0x01), Class::Other);
    // HALT lives in a different place in each.
    assert_eq!(rust.class_of(0x80), Class::Halt);
    assert_eq!(system_b.class_of(0x80), Class::Other);
    assert_eq!(system_b.class_of(0xF0), Class::Halt);
}

#[test]
fn class_map_is_coarse_where_the_dialects_disagree() {
    // 0x08 is IADD in the Rust table and INC in System B: the same class,
    // different instructions. The record keeps the operand text and the
    // opcode byte, so the difference is still visible to a consumer that
    // looks — but a class-only consumer cannot tell them apart.
    let rust = ClassMap::for_dialect(Dialect::FluxCoreRust);
    let system_b = ClassMap::for_dialect(Dialect::FluxRuntimeSystemB);
    assert_eq!(rust.class_of(0x08), Class::Arith);
    assert_eq!(system_b.class_of(0x08), Class::Arith);
    assert_ne!(rust.mnemonic(0x08), system_b.mnemonic(0x08));
}

#[test]
fn class_map_keeps_the_upstream_mnemonics() {
    let rust = ClassMap::for_dialect(Dialect::FluxCoreRust);
    let system_b = ClassMap::for_dialect(Dialect::FluxRuntimeSystemB);
    assert_eq!(rust.mnemonic(0x00), Some("NOP"));
    assert_eq!(rust.mnemonic(0x08), Some("IADD"));
    assert_eq!(rust.mnemonic(0x80), Some("HALT"));
    assert_eq!(system_b.mnemonic(0x00), Some("HALT"));
    assert_eq!(system_b.mnemonic(0x08), Some("INC"));
    assert_eq!(system_b.mnemonic(0xDF), Some("RESERVED_DF"));
    assert_eq!(rust.mnemonic(0x30), None);
}
