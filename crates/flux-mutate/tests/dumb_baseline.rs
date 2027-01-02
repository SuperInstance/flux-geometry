//! `load-or-sum` — the proxy detector, reproduced **verbatim**.
//!
//! **The detector is Claude Code's, not Casey's.** It was written by Claude
//! Code during the review of the first corpus, and it is the reason the
//! corpus was rebuilt: on the first corpus it scored 500/500 with zero false
//! positives, which showed that the corpus could not tell the geometric
//! layer from a proxy.
//!
//! The detector's body below is **unchanged** from Claude Code's original.
//! Two things around it are not the detector and are ours: the header above,
//! and the seed — which now points at the **second** corpus, the one the
//! design in `CORPUS-DESIGN.md` describes. The measurement it prints is
//! therefore the one that matters: the same detector, on the corpus that
//! was built to defeat it.
//!
//! The baseline is named `load-or-sum` in the design and in the reports.

mod harness;
use flux_mutate::pins::{PER_CLASS, SEED};
use flux_mutate::{build, Class};
use harness::decoder::HInstr;
use std::collections::BTreeSet;
#[test]
fn dumb() {
    let c = build(SEED, PER_CLASS);
    let (mut tp, mut fp, mut p, mut n) = (0, 0, 0, 0);
    let mut bytes = BTreeSet::new();
    let mut shapes = BTreeSet::new();
    let mut safe_mem = 0;
    for x in &c.programs {
        let d = harness::decode(x.dialect, &x.bytes).unwrap();
        let has_load = d.instrs.iter().any(|i| matches!(i, HInstr::Load { .. }));
        let sum: i32 = d
            .instrs
            .iter()
            .take(2)
            .map(|i| {
                if let HInstr::Movi { imm, .. } = i {
                    *imm
                } else {
                    0
                }
            })
            .sum();
        let flag = has_load || sum != 20;
        let bad = matches!(x.class, Class::OrderDependent | Class::BrokenInvariant);
        if bad {
            p += 1;
            if flag {
                tp += 1
            }
        } else {
            n += 1;
            if flag {
                fp += 1
            };
            if has_load {
                safe_mem += 1
            }
        }
        bytes.insert((format!("{:?}", x.dialect), x.bytes.clone()));
        // shape: opcode sequence only
        let ops: Vec<String> = d
            .instrs
            .iter()
            .map(|i| format!("{:?}", i).split(' ').next().unwrap().to_string())
            .collect();
        shapes.insert((format!("{:?}", x.class), ops.join(",")));
    }
    println!("DUMB recall {tp}/{p} false positives {fp}/{n}; safe programs using memory {safe_mem}; distinct byte programs {}; distinct class+opcode shapes {}", bytes.len(), shapes.len());
    for s in &shapes {
        println!("  {} {}", s.0, s.1);
    }
}
