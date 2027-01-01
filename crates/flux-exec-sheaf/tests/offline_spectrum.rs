//! The spectral path is offline, and this test checks that it is.

use flux_exec_sheaf::{eigenvalues, spectral_gap, DenseMatrix};

#[test]
fn spectrum_is_offline_only() {
    // No module on the per-program path names anything the spectral path
    // exports. A doc comment may mention the module; a call cannot.
    let spectral_names = ["eigenvalues", "spectral_gap", "SpectrumError", "spectrum::"];
    for file in [
        "src/energy.rs",
        "src/coboundary.rs",
        "src/laplacian.rs",
        "src/stalk.rs",
        "src/restriction.rs",
        "src/graph.rs",
        "src/dense.rs",
    ] {
        let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
        for name in spectral_names {
            assert!(
                !text.contains(name),
                "{file} names {name}, so the spectral path is reachable from \
                 the per-program path"
            );
        }
    }

    // The per-program entry point itself does not reach it either.
    let lib = std::fs::read_to_string("src/lib.rs").expect("the crate root is readable");
    let start = lib
        .find("pub fn h_coh(&self) -> i64")
        .expect("the per-program entry point exists");
    let body = &lib[start..(start + 200).min(lib.len())];
    for name in spectral_names {
        assert!(
            !body.contains(name),
            "the per-program entry point names {name}, so it reaches the \
             spectral path"
        );
    }

    // The spectral path works when it is asked for directly: the Laplacian
    // of a path with three vertices has the eigenvalues 0, 1 and 3.
    let laplacian = DenseMatrix::from_vec(
        3,
        3,
        vec![
            1, -1, 0, //
            -1, 2, -1, //
            0, -1, 1,
        ],
    );
    let values = eigenvalues(&laplacian).expect("the rotation converges");
    assert_eq!(values.len(), 3);
    for (got, want) in values.iter().zip([0.0f64, 1.0, 3.0].iter()) {
        assert!((got - want).abs() < 1e-9, "eigenvalue {got} is not {want}");
    }
    let gap = spectral_gap(&laplacian).expect("the gap is computed");
    let gap = gap.expect("the gap is not zero");
    assert!((gap - 1.0).abs() < 1e-9, "the spectral gap is {gap}, not 1");
}
