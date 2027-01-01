//! The declared manifest, and the laws it obeys.
//!
//! A manifest says what a program means: which register carries the
//! conserved total, which register is the fuel counter, which register is the
//! winding number, which registers are the outputs, and how wide the analysis
//! window is.
//!
//! A manifest is only meaningful against a **dialect's register file**, so
//! it is validated against one ([`Manifest::validate`]). Two laws make that
//! check bite:
//!
//! 1. A manifest may not name an **ABI-reserved (scratch)** register as
//!    conserved. A scratch slot belongs to the ABI, not to the program's
//!    invariant, and treating it as conserved measures the ABI.
//! 2. A manifest may not name a **fuel register outside the register file**.
//!    A fuel counter that is not a register of the dialect cannot be read
//!    out of the trace, so a measurement built on it is not a measurement.

use crate::dialect::{Dialect, RegisterFile, RegisterRole};
use std::fmt;

/// Which part of the manifest a register was named in.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ManifestField {
    /// The conserved-total register list.
    Conserved,
    /// The fuel counter.
    Fuel,
    /// The winding number.
    Wind,
    /// The output register list.
    Output,
}

impl fmt::Display for ManifestField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl ManifestField {
    /// The stable name of this field.
    pub const fn name(self) -> &'static str {
        match self {
            ManifestField::Conserved => "conserved",
            ManifestField::Fuel => "fuel",
            ManifestField::Wind => "wind",
            ManifestField::Output => "outputs",
        }
    }
}

/// Why a manifest was rejected.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ManifestError {
    /// The named register does not exist in the dialect's register file.
    UnknownRegister {
        /// The register name that was named.
        name: String,
        /// The dialect the manifest was validated against.
        dialect: Dialect,
        /// Where the name appeared.
        field: ManifestField,
    },
    /// The named register is an ABI-reserved (scratch) slot.
    ScratchRegister {
        /// The register name that was named.
        name: String,
        /// The dialect the manifest was validated against.
        dialect: Dialect,
        /// Where the name appeared.
        field: ManifestField,
    },
    /// The named register is not a data register (`PC`, `SP`, `FLAGS`).
    SpecialRegister {
        /// The register name that was named.
        name: String,
        /// The dialect the manifest was validated against.
        dialect: Dialect,
        /// Where the name appeared.
        field: ManifestField,
    },
    /// The same register was named twice in the conserved list.
    DuplicateConserved {
        /// The register name that was named twice.
        name: String,
    },
    /// The analysis window is zero wide.
    ZeroWindow,
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ManifestError::UnknownRegister {
                name,
                dialect,
                field,
            } => write!(
                f,
                "manifest {field}: register {name:?} is not in the {dialect} register file"
            ),
            ManifestError::ScratchRegister {
                name,
                dialect,
                field,
            } => write!(
                f,
                "manifest {field}: register {name:?} is an ABI-reserved (scratch) slot of {dialect}"
            ),
            ManifestError::SpecialRegister {
                name,
                dialect,
                field,
            } => write!(
                f,
                "manifest {field}: register {name:?} is not a data register of {dialect}"
            ),
            ManifestError::DuplicateConserved { name } => {
                write!(f, "manifest conserved: register {name:?} is named twice")
            }
            ManifestError::ZeroWindow => write!(f, "manifest window is zero wide"),
        }
    }
}

/// The declared manifest of a trace.
///
/// Everything a downstream measurement needs to know about the program's
/// meaning, and nothing else.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Manifest {
    /// Registers that carry the program's conserved total.
    pub conserved: Vec<String>,
    /// The register that counts fuel.
    pub fuel: Option<String>,
    /// The register that carries the winding number.
    pub wind: Option<String>,
    /// Registers that hold the program's output.
    pub outputs: Vec<String>,
    /// How wide the analysis window is, in steps.
    pub window: Option<u32>,
}

impl Manifest {
    /// An empty manifest.
    pub fn new() -> Manifest {
        Manifest::default()
    }

    /// Validate the manifest against a dialect's register file.
    ///
    /// This is where the two laws live: a scratch register may not be named
    /// as conserved, and the fuel register must be a register of the file.
    pub fn validate(&self, dialect: Dialect) -> Result<(), ManifestError> {
        let file = dialect.register_file();
        self.check_names(&self.conserved, ManifestField::Conserved, dialect, &file)?;
        for (name, field) in [
            (self.fuel.as_deref(), ManifestField::Fuel),
            (self.wind.as_deref(), ManifestField::Wind),
        ] {
            if let Some(name) = name {
                self.check_name(name, field, dialect, &file)?;
            }
        }
        self.check_names(&self.outputs, ManifestField::Output, dialect, &file)?;
        if self.window == Some(0) {
            return Err(ManifestError::ZeroWindow);
        }
        Ok(())
    }

    fn check_names(
        &self,
        names: &[String],
        field: ManifestField,
        dialect: Dialect,
        file: &RegisterFile,
    ) -> Result<(), ManifestError> {
        let mut seen: Vec<&str> = Vec::new();
        for name in names {
            if field == ManifestField::Conserved && seen.contains(&name.as_str()) {
                return Err(ManifestError::DuplicateConserved { name: name.clone() });
            }
            seen.push(name.as_str());
            self.check_name(name, field, dialect, file)?;
        }
        Ok(())
    }

    fn check_name(
        &self,
        name: &str,
        field: ManifestField,
        dialect: Dialect,
        file: &RegisterFile,
    ) -> Result<(), ManifestError> {
        match file.spec(name) {
            None => Err(ManifestError::UnknownRegister {
                name: name.to_string(),
                dialect,
                field,
            }),
            Some(spec) => match spec.role {
                RegisterRole::General => Ok(()),
                RegisterRole::Reserved => Err(ManifestError::ScratchRegister {
                    name: name.to_string(),
                    dialect,
                    field,
                }),
                RegisterRole::Special => Err(ManifestError::SpecialRegister {
                    name: name.to_string(),
                    dialect,
                    field,
                }),
            },
        }
    }

    /// Encode the manifest as the fields of a `manifest=` trace line.
    ///
    /// The returned string has no leading `manifest` token; that is added by
    /// the trace encoder.
    pub fn encode_fields(&self) -> String {
        let mut out = String::new();
        out.push_str("conserved=");
        out.push_str(&self.conserved.join(","));
        if let Some(fuel) = &self.fuel {
            out.push_str(" fuel=");
            out.push_str(fuel);
        }
        if let Some(wind) = &self.wind {
            out.push_str(" wind=");
            out.push_str(wind);
        }
        out.push_str(" outputs=");
        out.push_str(&self.outputs.join(","));
        if let Some(window) = self.window {
            out.push_str(" window=");
            out.push_str(&window.to_string());
        }
        out
    }

    /// Decode the fields of a `manifest=` trace line.
    ///
    /// Returns a human-readable message on a malformed field.
    pub fn decode_fields(fields: &[(String, String)]) -> Result<Manifest, String> {
        let mut manifest = Manifest::new();
        for (key, value) in fields {
            match key.as_str() {
                "conserved" => {
                    manifest.conserved = split_list(value);
                }
                "fuel" => {
                    manifest.fuel = if value.is_empty() {
                        None
                    } else {
                        Some(value.to_string())
                    };
                }
                "wind" => {
                    manifest.wind = if value.is_empty() {
                        None
                    } else {
                        Some(value.to_string())
                    };
                }
                "outputs" => {
                    manifest.outputs = split_list(value);
                }
                "window" => {
                    manifest.window = Some(
                        value
                            .parse::<u32>()
                            .map_err(|_| format!("window {value:?} is not a number"))?,
                    );
                }
                other => return Err(format!("unknown manifest field {other:?}")),
            }
        }
        Ok(manifest)
    }
}

fn split_list(value: &str) -> Vec<String> {
    if value.is_empty() {
        Vec::new()
    } else {
        value.split(',').map(|s| s.to_string()).collect()
    }
}
