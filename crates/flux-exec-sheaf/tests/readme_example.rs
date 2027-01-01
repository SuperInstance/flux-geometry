use flux_exec_sheaf::{Component, Node, Program, SemanticClass};

#[test]
fn readme_example() {
    let manifest = flux_exec_sheaf::Manifest {
        conserved: vec![0, 1],
        total: 10,
        fuel: Some(2),
        wind: Some(3),
        outputs: vec![4],
        memwindow: None,
    };

    let steps = vec![
        (SemanticClass::Arith, vec![10, 9, 0, 1]),
        (SemanticClass::Move, vec![10, 9, 0, 1]),
        (SemanticClass::Halt, vec![11, 9, 0, 1]),
    ];

    let component = Component {
        nodes: steps
            .iter()
            .map(|(class, observed)| Node {
                class: *class,
                observed: observed.clone(),
            })
            .collect(),
        links: Vec::new(),
    };

    let mut builder = Program::builder(manifest);
    builder.component(component);
    let program = builder.build().expect("the program builds");

    assert_eq!(program.h_coh(), 1);
}
