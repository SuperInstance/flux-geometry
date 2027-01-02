//! The per-coordinate integer defect.
//!
//! Every magnitude in this crate is an exact integer, and every mismatch is
//! reportable **per coordinate**: "the defect is exactly 1 in the fuel
//! coordinate" is a checkable statement, not a mood.

/// One coordinate's signed difference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoordinateDelta {
    /// The coordinate's name (`T`, `F`, `W`, `O[0]`, ...).
    pub name: String,
    /// The signed difference between the two states.
    pub delta: i64,
}

impl CoordinateDelta {
    /// A named coordinate delta.
    pub fn new(name: &str, delta: i64) -> CoordinateDelta {
        CoordinateDelta {
            name: name.to_string(),
            delta,
        }
    }
}

/// A defect: the quotient coordinates, the fiber term, and the FP count.
///
/// * The **coordinates** are the quotient deltas. For the holonomy they are
///   signed (`s_j - s_i`); for the commutator they are the absolute
///   differences between the two replays.
/// * The **fiber** term is the L1 distance over the scratch registers, plus
///   the count of differing observable cells, plus the clock delta.
/// * The **FP count** is reported separately and never enters a magnitude
///   (Law 4): a float delta is not reproducible across machines and would
///   poison a reward.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Defect {
    /// The per-coordinate differences.
    pub coordinates: Vec<CoordinateDelta>,
    /// The fiber term.
    pub fiber: i64,
    /// The number of differing floating-point registers.
    pub fp_differences: usize,
}

impl Defect {
    /// A defect with no coordinates and no fiber term.
    pub fn zero() -> Defect {
        Defect::default()
    }

    /// The magnitude: the sum of the absolute coordinate deltas plus the
    /// fiber term.
    ///
    /// This is `||[A,B]||`. For the holonomy the magnitude that the plan
    /// defines is the fiber term alone — the quotient coordinates decide
    /// *closure*, and the fiber is what moved.
    pub fn magnitude(&self) -> i64 {
        let coords: i64 = self.coordinates.iter().map(|c| c.delta.abs()).sum();
        coords + self.fiber.abs()
    }

    /// Whether nothing moved at all.
    pub fn is_zero(&self) -> bool {
        self.magnitude() == 0 && self.fp_differences == 0
    }

    /// The delta of the named coordinate, if it is present.
    pub fn coordinate(&self, name: &str) -> Option<i64> {
        self.coordinates
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.delta)
    }
}
