//! The manifest, the coordinates, and the stalk.
//!
//! # Why the manifest is not optional
//!
//! The observable stalk of this crate is built from what a program *declares*:
//! which registers carry the conserved total, what that total is, which
//! registers carry the fuel and the winding number, which carry the outputs,
//! and which memory window is observable. Without that declaration there is
//! no conserved quantity to measure, and the score would be a rescaled
//! "did it halt" -- a sheaf-shaped label on a scalar the VM already
//! computes. So a manifest with no conserved registers is *rejected*, not
//! accepted with an empty invariant.
//!
//! # The coordinates
//!
//! The stalk of every cell is the same integer vector, whose coordinates are
//!
//! | coordinate | source |
//! |---|---|
//! | `ConservedTotal` | the sum of the declared conserved registers |
//! | `Fuel` | the declared fuel register |
//! | `Winding` | the declared winding register |
//! | `Output(i)` | the i-th declared output register |
//! | `Memory(j)` | the j-th cell of the declared memory window |
//!
//! Every coordinate is an integer. Floating point registers cannot be
//! declared: a float delta is not reproducible across machines and would
//! poison a reward.

use std::fmt;

/// One coordinate of the observable stalk.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Coordinate {
    /// The sum of the declared conserved registers.
    ConservedTotal,
    /// The declared fuel register.
    Fuel,
    /// The declared winding register.
    Winding,
    /// The i-th declared output register.
    Output(usize),
    /// The j-th cell of the declared memory window.
    Memory(usize),
}

impl fmt::Display for Coordinate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Coordinate::ConservedTotal => f.write_str("conserved-total"),
            Coordinate::Fuel => f.write_str("fuel"),
            Coordinate::Winding => f.write_str("winding"),
            Coordinate::Output(i) => write!(f, "output[{i}]"),
            Coordinate::Memory(j) => write!(f, "memory[{j}]"),
        }
    }
}

/// Why a manifest was rejected.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ManifestError {
    /// The manifest declares no conserved register.
    ///
    /// Without a conserved quantity there is nothing for the sheaf to
    /// measure, and the score would be a rescaled halt signal.
    NoConservedRegisters,
    /// A declared register is outside the register file.
    RegisterOutOfRange {
        /// The register index that was named.
        index: usize,
        /// The number of registers in the file.
        register_count: usize,
    },
    /// The declared memory window is outside the memory of the program.
    MemoryWindowOutOfRange {
        /// The low end of the window.
        lo: usize,
        /// The high end of the window.
        hi: usize,
        /// The length of the memory of the program.
        memory_len: usize,
    },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ManifestError::NoConservedRegisters => {
                f.write_str("a manifest must declare at least one conserved register")
            }
            ManifestError::RegisterOutOfRange {
                index,
                register_count,
            } => write!(
                f,
                "register {index} is outside a register file of {register_count} registers"
            ),
            ManifestError::MemoryWindowOutOfRange { lo, hi, memory_len } => write!(
                f,
                "memory window [{lo}, {hi}) is outside a memory of {memory_len} cells"
            ),
        }
    }
}

impl std::error::Error for ManifestError {}

/// The declared manifest: what a program means.
///
/// The register indices are indices into the integer register file of the
/// dialect that ran the program. This crate is dialect-free on purpose: the
/// dialect decides how many registers there are and what they are called, and
/// the caller states the numbers.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Manifest {
    /// The registers whose sum is the conserved total.
    pub conserved: Vec<usize>,
    /// The declared conserved total.
    pub total: i64,
    /// The fuel counter register.
    pub fuel: Option<usize>,
    /// The winding number register.
    pub wind: Option<usize>,
    /// The output registers.
    pub outputs: Vec<usize>,
    /// The observable memory window, as [lo, hi).
    pub memwindow: Option<(usize, usize)>,
}

impl Manifest {
    /// The coordinates of the observable stalk, in order.
    pub fn coordinates(&self) -> Vec<Coordinate> {
        let mut coords = vec![Coordinate::ConservedTotal];
        if self.fuel.is_some() {
            coords.push(Coordinate::Fuel);
        }
        if self.wind.is_some() {
            coords.push(Coordinate::Winding);
        }
        for i in 0..self.outputs.len() {
            coords.push(Coordinate::Output(i));
        }
        if let Some((lo, hi)) = self.memwindow {
            for j in lo..hi {
                coords.push(Coordinate::Memory(j));
            }
        }
        coords
    }

    /// The dimension of the observable stalk.
    pub fn stalk_dimension(&self) -> usize {
        self.coordinates().len()
    }

    /// The observed vector of a program state.
    ///
    /// The registers are the integer registers of the dialect that ran the
    /// program, indexed as the manifest names them; the memory is the memory
    /// of that program.
    pub fn observe(&self, registers: &[i64], memory: &[i64]) -> Vec<i64> {
        let total: i64 = self.conserved.iter().map(|&r| registers[r]).sum();
        let mut values = vec![total];
        if let Some(fuel) = self.fuel {
            values.push(registers[fuel]);
        }
        if let Some(wind) = self.wind {
            values.push(registers[wind]);
        }
        for &out in &self.outputs {
            values.push(registers[out]);
        }
        if let Some((lo, hi)) = self.memwindow {
            values.extend(memory[lo..hi].iter().copied());
        }
        values
    }

    /// The declared target vector: the boundary data of the constraint edge.
    ///
    /// It carries the declared conserved total and zeroes everywhere else.
    pub fn target(&self) -> Vec<i64> {
        let mut values = vec![0i64; self.stalk_dimension()];
        if let Some(pos) = self
            .coordinates()
            .iter()
            .position(|c| *c == Coordinate::ConservedTotal)
        {
            values[pos] = self.total;
        }
        values
    }

    /// Check the manifest against the register file and the memory of a
    /// program.
    pub fn validate(&self, register_count: usize, memory_len: usize) -> Result<(), ManifestError> {
        if self.conserved.is_empty() {
            return Err(ManifestError::NoConservedRegisters);
        }
        let check = |index: usize| -> Result<(), ManifestError> {
            if index >= register_count {
                Err(ManifestError::RegisterOutOfRange {
                    index,
                    register_count,
                })
            } else {
                Ok(())
            }
        };
        for &r in &self.conserved {
            check(r)?;
        }
        if let Some(fuel) = self.fuel {
            check(fuel)?;
        }
        if let Some(wind) = self.wind {
            check(wind)?;
        }
        for &out in &self.outputs {
            check(out)?;
        }
        if let Some((lo, hi)) = self.memwindow {
            if lo >= hi || hi > memory_len {
                return Err(ManifestError::MemoryWindowOutOfRange { lo, hi, memory_len });
            }
        }
        Ok(())
    }
}

/// The stalk of a cell: how many integers it holds and what they mean.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Stalk {
    dim: usize,
    coordinates: Vec<Coordinate>,
}

impl Stalk {
    /// Build a stalk from the manifest that declares it.
    pub fn from_manifest(manifest: &Manifest) -> Self {
        let coordinates = manifest.coordinates();
        Self {
            dim: coordinates.len(),
            coordinates,
        }
    }

    /// The dimension of the stalk.
    pub fn dim(&self) -> usize {
        self.dim
    }

    /// The coordinates of the stalk, in order.
    pub fn coordinates(&self) -> &[Coordinate] {
        &self.coordinates
    }

    /// The position of a coordinate in the stalk.
    pub fn position(&self, coordinate: Coordinate) -> Option<usize> {
        self.coordinates.iter().position(|c| *c == coordinate)
    }
}

/// A section of a sheaf: one integer vector per vertex.
///
/// The values are stored vertex by vertex, each vertex occupying a contiguous
/// block of the stalk dimension.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Section {
    dim: usize,
    vertices: usize,
    values: Vec<i64>,
}

impl Section {
    /// A section with a zero value at every vertex.
    pub fn zeros(vertices: usize, dim: usize) -> Self {
        Self {
            dim,
            vertices,
            values: vec![0; vertices * dim],
        }
    }

    /// A section from a flat, vertex-major list of values.
    ///
    /// The number of vertices is the length of the list divided by the
    /// dimension of the stalk.
    pub fn from_values(dim: usize, values: Vec<i64>) -> Self {
        let vertices = values.len().checked_div(dim).unwrap_or(0);
        Self {
            dim,
            vertices,
            values,
        }
    }

    /// The dimension of the stalk.
    pub fn dim(&self) -> usize {
        self.dim
    }

    /// The number of vertices.
    pub fn vertices(&self) -> usize {
        self.vertices
    }

    /// The value of a coordinate at a vertex.
    pub fn value(&self, vertex: usize, coordinate: usize) -> i64 {
        self.values[vertex * self.dim + coordinate]
    }

    /// Overwrite the value of a coordinate at a vertex.
    pub fn set_value(&mut self, vertex: usize, coordinate: usize, value: i64) {
        self.values[vertex * self.dim + coordinate] = value;
    }

    /// The values, vertex by vertex.
    pub fn values(&self) -> &[i64] {
        &self.values
    }
}
