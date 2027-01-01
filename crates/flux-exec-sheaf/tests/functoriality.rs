mod common;

use common::Case;

/// The broken sheaf: a sheaf whose restriction maps do not compose.
fn broken_case() -> Case {
    let cases = common::sweep();
    let case = cases
        .iter()
        .find(|c| c.name.starts_with("tetrahedron/d3"))
        .expect("the sweep has a tetrahedron");
    Case {
        name: format!("{}/broken", case.name),
        complex: case.complex.clone(),
        sheaf: common::broken_sheaf(case),
    }
}

#[test]
fn functoriality() {
    let cases = common::sweep();
    assert!(!cases.is_empty());

    // Every sheaf of the sweep satisfies the composition axiom.
    for case in &cases {
        assert!(
            case.sheaf.verify_functoriality(),
            "{}: the restriction maps do not compose",
            case.name
        );
        let oracle = common::mirror_sheaf_cohomology(case);
        assert!(
            oracle.verify_functoriality(),
            "{}: sheaf-cohomology 0.4.1 rejects the sheaf",
            case.name
        );
    }

    // The sheaf built from a program satisfies it too.
    let program = common::reference_program();
    assert!(
        program.sheaf().verify_functoriality(),
        "the sheaf of a program satisfies the composition axiom"
    );

    // The negative control: a sheaf that does not compose must be rejected.
    //
    // The broken sheaf still has the right shapes and the right face
    // relations, so only a real composition check can reject it.
    let broken = broken_case();
    assert!(
        !broken.sheaf.verify_functoriality(),
        "the composition check must reject a sheaf that does not compose"
    );
    let broken_oracle = common::mirror_sheaf_cohomology(&broken);
    assert!(
        !broken_oracle.verify_functoriality(),
        "sheaf-cohomology 0.4.1 rejects the broken sheaf as well"
    );

    // The published 0.1.1 of lau-sheaf-cohomology does not perform this
    // check correctly: its own README records that the 0.2 line fixed it
    // because it "always agreed". This assertion pins that finding down: the
    // 0.1.1 accepts a sheaf that does not compose.
    let broken_lau = common::mirror_lau(&broken);
    assert!(
        broken_lau.verify_functoriality(),
        "lau-sheaf-cohomology 0.1.1 accepts the broken sheaf: the composition \
         axiom is not checked in the direction that matters"
    );
}
