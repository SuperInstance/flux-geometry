mod common;

use flux_exec_sheaf::{delta, delta0, global_section_dimension, laplacian_0};

/// A sparse matrix from either oracle, flattened into one shape.
struct Oracle {
    rows: usize,
    cols: usize,
    entries: Vec<((usize, usize), f64)>,
}

impl Oracle {
    fn get(&self, i: usize, j: usize) -> f64 {
        self.entries
            .iter()
            .find(|((r, c), _)| *r == i && *c == j)
            .map(|(_, v)| *v)
            .unwrap_or(0.0)
    }
}

fn from_sheaf_cohomology(m: &sheaf_cohomology::SparseMatrix) -> Oracle {
    Oracle {
        rows: m.rows,
        cols: m.cols,
        entries: m.entries.iter().map(|(k, v)| (*k, *v)).collect(),
    }
}

fn from_lau(m: &lau_sheaf_cohomology::SparseMatrix) -> Oracle {
    Oracle {
        rows: m.rows,
        cols: m.cols,
        entries: m.entries.iter().map(|(k, v)| (*k, *v)).collect(),
    }
}

/// Compare the integer coboundary with an oracle's sparse coboundary.
fn assert_same_delta(name: &str, mine: &flux_exec_sheaf::SparseMatrix, theirs: &Oracle) {
    assert_eq!(
        (mine.rows(), mine.cols()),
        (theirs.rows, theirs.cols),
        "{name}: shape"
    );
    for &((i, j), v) in &theirs.entries {
        assert!(
            (mine.get(i, j) as f64 - v).abs() < 1e-9,
            "{name}: entry ({i}, {j}) mine {} theirs {v}",
            mine.get(i, j)
        );
    }
    for (&(i, j), &v) in mine.entries() {
        assert!(
            (theirs.get(i, j) - v as f64).abs() < 1e-9,
            "{name}: entry ({i}, {j}) mine {v} theirs {}",
            theirs.get(i, j)
        );
    }
}

/// Compare the integer Laplacian with an oracle's dense Laplacian.
fn assert_same_laplacian(
    name: &str,
    mine: &flux_exec_sheaf::SparseMatrix,
    theirs: &sheaf_cohomology::DenseMatrix,
) {
    let dense = mine.to_dense();
    assert_eq!(dense.rows(), theirs.rows, "{name}: rows");
    assert_eq!(dense.cols(), theirs.cols, "{name}: cols");
    for i in 0..theirs.rows {
        for j in 0..theirs.cols {
            let a = dense.get(i, j) as f64;
            let b = theirs.get(i, j);
            assert!(
                (a - b).abs() < 1e-9,
                "{name}: entry ({i}, {j}) mine {a} theirs {b}"
            );
            assert_eq!(
                a.round() as i64,
                b.round() as i64,
                "{name}: entry ({i}, {j}) is not an integer"
            );
        }
    }
}

/// Compare the integer Laplacian with the other oracle's dense Laplacian.
fn assert_same_laplacian_lau(
    name: &str,
    mine: &flux_exec_sheaf::SparseMatrix,
    theirs: &lau_sheaf_cohomology::DenseMatrix,
) {
    let dense = mine.to_dense();
    assert_eq!(dense.rows(), theirs.rows, "{name}: rows");
    assert_eq!(dense.cols(), theirs.cols, "{name}: cols");
    for i in 0..theirs.rows {
        for j in 0..theirs.cols {
            let a = dense.get(i, j) as f64;
            let b = theirs.get(i, j);
            assert!(
                (a - b).abs() < 1e-9,
                "{name}: entry ({i}, {j}) mine {a} theirs {b}"
            );
        }
    }
}

#[test]
fn differential() {
    let cases = common::sweep();
    assert!(
        cases.len() >= 40,
        "the sweep must not be a toy: {}",
        cases.len()
    );
    eprintln!("the sweep has {} cases", cases.len());

    for case in &cases {
        let name = &case.name;

        // The oracle's view of the same sheaf.
        let sc = common::mirror_sheaf_cohomology(case);
        let lau = common::mirror_lau(case);
        let sc_co = sheaf_cohomology::SheafCohomology::compute(&sc)
            .unwrap_or_else(|e| panic!("{name}: sheaf-cohomology refused the sheaf: {e}"));
        let lau_co = lau_sheaf_cohomology::SheafCohomology::compute(&lau);

        // delta0.
        let mine_delta0 = delta0(&case.sheaf);
        assert_same_delta(
            name,
            &mine_delta0,
            &from_sheaf_cohomology(&sc.coboundary_matrix(0).expect("sheaf-cohomology delta0")),
        );
        assert_same_delta(name, &mine_delta0, &from_lau(&lau.coboundary_matrix(0)));

        // delta1, where the complex has a 2-cell to compare.
        if !case.complex.cells_of_dimension(2).is_empty() {
            let mine_delta1 = delta(&case.sheaf, 1);
            assert_same_delta(
                name,
                &mine_delta1,
                &from_sheaf_cohomology(&sc.coboundary_matrix(1).expect("sheaf-cohomology delta1")),
            );
            assert_same_delta(name, &mine_delta1, &from_lau(&lau.coboundary_matrix(1)));
        }

        // L0.
        let mine_l0 = laplacian_0(&case.sheaf);
        assert_same_laplacian(name, &mine_l0, &sc_co.laplacian_0());
        assert_same_laplacian_lau(name, &mine_l0, &lau_co.laplacian_0());

        // dim H0.
        let mine_h0 = global_section_dimension(&case.sheaf);
        assert_eq!(
            mine_h0, sc_co.h0_dimension,
            "{name}: dim H0 vs sheaf-cohomology"
        );
        assert_eq!(
            mine_h0, lau_co.h0_dimension,
            "{name}: dim H0 vs lau-sheaf-cohomology"
        );

        // Betti numbers of the complex.
        let mine_betti = case.complex.betti_numbers();
        assert_eq!(mine_betti, sc_co.betti, "{name}: Betti vs sheaf-cohomology");
        assert_eq!(
            mine_betti, lau_co.betti,
            "{name}: Betti vs lau-sheaf-cohomology"
        );
    }
}
