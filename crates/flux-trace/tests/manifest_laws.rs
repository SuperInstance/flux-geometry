//! Gate: `manifest_laws` — a manifest naming a scratch register as conserved,
//! or a fuel register outside the register file, is rejected.

use flux_trace::{Dialect, Manifest, ManifestError, ManifestField};

fn manifest_with(conserved: Vec<&str>, fuel: Option<&str>) -> Manifest {
    Manifest {
        conserved: conserved.into_iter().map(|s| s.to_string()).collect(),
        fuel: fuel.map(|s| s.to_string()),
        wind: None,
        outputs: Vec::new(),
        window: Some(4),
    }
}

#[test]
fn manifest_laws() {
    // A scratch register may not be named as conserved. In the System B
    // register file R11-R15 are ABI-reserved: the stack pointer, the region
    // id, the trust token, the frame pointer and the link register.
    for scratch in ["R11", "R12", "R13", "R14", "R15"] {
        let manifest = manifest_with(vec![scratch], None);
        let why = manifest
            .validate(Dialect::FluxRuntimeSystemB)
            .expect_err("a scratch register must not be conserved");
        match why {
            ManifestError::ScratchRegister {
                name,
                dialect,
                field,
            } => {
                assert_eq!(name, scratch);
                assert_eq!(dialect, Dialect::FluxRuntimeSystemB);
                assert_eq!(field, ManifestField::Conserved);
            }
            other => panic!("expected a scratch-register error, got {other:?}"),
        }
    }

    // A fuel register outside the register file is rejected.
    for outside in ["R16", "R99", "X0", "PC", "SP", "FLAGS"] {
        let manifest = manifest_with(Vec::new(), Some(outside));
        let why = manifest
            .validate(Dialect::FluxRuntimeSystemB)
            .expect_err("a fuel register outside the file must be rejected");
        match why {
            ManifestError::UnknownRegister { name, field, .. } => {
                assert_eq!(name, outside);
                assert_eq!(field, ManifestField::Fuel);
            }
            ManifestError::SpecialRegister { name, field, .. } => {
                assert_eq!(name, outside);
                assert_eq!(field, ManifestField::Fuel);
            }
            other => panic!("expected a fuel-register error, got {other:?}"),
        }
    }
}

#[test]
fn manifest_laws_accept_a_valid_manifest() {
    let manifest = Manifest {
        conserved: vec!["R0".to_string(), "R1".to_string()],
        fuel: Some("R5".to_string()),
        wind: Some("R6".to_string()),
        outputs: vec!["R2".to_string()],
        window: Some(4),
    };
    assert!(manifest.validate(Dialect::FluxRuntimeSystemB).is_ok());
    assert!(manifest.validate(Dialect::FluxCoreRust).is_ok());
}

#[test]
fn manifest_laws_reject_a_duplicate_conserved_register() {
    let manifest = manifest_with(vec!["R0", "R0"], None);
    let why = manifest
        .validate(Dialect::FluxCoreRust)
        .expect_err("a duplicate conserved register must be rejected");
    assert!(
        matches!(why, ManifestError::DuplicateConserved { .. }),
        "unexpected error: {why:?}"
    );
}

#[test]
fn manifest_laws_reject_a_zero_window() {
    let mut manifest = manifest_with(vec!["R0"], None);
    manifest.window = Some(0);
    let why = manifest
        .validate(Dialect::FluxCoreRust)
        .expect_err("a zero window must be rejected");
    assert!(
        matches!(why, ManifestError::ZeroWindow),
        "unexpected error: {why:?}"
    );
}

#[test]
fn manifest_laws_reject_an_unknown_output_register() {
    let mut manifest = manifest_with(vec!["R0"], None);
    manifest.outputs = vec!["R200".to_string()];
    let why = manifest
        .validate(Dialect::FluxCoreRust)
        .expect_err("an unknown output register must be rejected");
    match why {
        ManifestError::UnknownRegister { name, field, .. } => {
            assert_eq!(name, "R200");
            assert_eq!(field, ManifestField::Output);
        }
        other => panic!("expected an unknown-register error, got {other:?}"),
    }
}

#[test]
fn manifest_laws_check_the_dialect_they_are_given() {
    // The Rust dialect's register file has no ABI-reserved slot, so the same
    // manifest is accepted there and rejected under System B. That is the
    // point: a manifest is validated against a dialect, not in the abstract.
    let manifest = manifest_with(vec!["R15"], None);
    assert!(manifest.validate(Dialect::FluxCoreRust).is_ok());
    assert!(manifest.validate(Dialect::FluxRuntimeSystemB).is_err());
}
