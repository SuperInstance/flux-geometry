//! The ground-truth classes of the corpus.
//!
//! The class is a **claim** about a program. The plan's `label_soundness`
//! test re-derives it with an independent replay harness — a corpus labelled
//! only by the code that produced it proves nothing.

/// The ground-truth class of a generated program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class {
    /// **C0 clean.** Seed programs and no-op-preserving edits: nothing about
    /// the program changes its meaning. `||H|| = 0`, `||[A,B]|| = 0`,
    /// `H_coh <= tau0`.
    Clean,
    /// **C1 subtly order-dependent.** Two adjacent blocks whose memory
    /// footprints alias through a register, in the order that makes the
    /// program's output depend on the order. `||[A,B]|| > 0`. This is the
    /// class the whole design exists to catch.
    OrderDependent,
    /// **C2 broken invariant.** Operand or immediate edits that break the
    /// declared conserved total while preserving halt behaviour. `H_coh >
    /// tau0`; `||H||` possibly 0.
    BrokenInvariant,
    /// **C3 control.** Opcode substitution within the same semantic class,
    /// and branch-target shifts on a branch whose two targets are
    /// equivalent. `||H|| = 0`, `||[A,B]|| = 0`, `H_coh <= tau0`.
    ///
    /// This is the class that kills a naive implementation: if a
    /// same-class substitution changes the score, the score is measuring
    /// syntax.
    ///
    /// The plan's C3 class carries **two** mutations, and the corpus
    /// splits between them: the same-class opcode substitution and the
    /// branch-target shift. They are counted separately, by
    /// [`crate::corpus::Variant`].
    Control,
}

impl Class {
    /// Every class, in order.
    pub const ALL: [Class; 4] = [
        Class::Clean,
        Class::OrderDependent,
        Class::BrokenInvariant,
        Class::Control,
    ];

    /// The class's short name (`C0`..`C3`).
    pub const fn name(self) -> &'static str {
        match self {
            Class::Clean => "C0",
            Class::OrderDependent => "C1",
            Class::BrokenInvariant => "C2",
            Class::Control => "C3",
        }
    }

    /// Whether the class is expected to be **silent**: no defect, no
    /// invariant violation, no order dependence.
    pub const fn expects_silence(self) -> bool {
        matches!(self, Class::Clean | Class::Control)
    }

    /// Whether the class is expected to be **detected**: a commutator defect
    /// (C1) or a broken conserved total (C2).
    pub const fn expects_detection(self) -> bool {
        matches!(self, Class::OrderDependent | Class::BrokenInvariant)
    }
}
