//! The twelve task specs of experiment B1.
//!
//! Each task is a small contract: a statement in prose, an **input
//! generator** (a seeded PRNG plus explicit edge cases), an **observable
//! contract** (which registers must hold which values at HALT, given an
//! input), a **reference program** in the textual assembly, and a single
//! **stated defect**.
//!
//! ## What a task holds
//!
//! * `reference` — the correct program. It is the ground truth the truth
//!   runner compares against, so it must satisfy the contract on every
//!   generated input; a test checks that.
//! * `defective_program` — the reference with **one** described defect. It
//!   is what the "fix this program" prompt shows the model. The reference
//!   itself stays correct: the truth runner needs a correct oracle, and a
//!   defective oracle would make the truth run meaningless.
//! * `contract` — the expected value of each observable register, as a
//!   function of the input. It is stated in prose (`contract_text`) and
//!   evaluated in code (`contract`); the two must agree, and a test checks
//!   that the reference satisfies both.
//!
//! ## The register discipline the references follow
//!
//! Two adjacent instructions that share a register are **order-dependent**:
//! swapping them changes the state. Every reference program therefore keeps
//! its adjacent instructions disjoint — a `NOP` separates a pair that would
//! otherwise share a register or a memory cell. That is the same discipline
//! flux-mutate's corpus uses, and it is what keeps the geometric check
//! silent on a correct program.
//!
//! ## The conserved total
//!
//! R0, R1, R2 and R4 hold a conserved total of 20 and **must not be
//! written**. Their split (R1 = 7, R2 = 13, R0 = R4 = 0) is the harness's;
//! the model is never told the individual values, because a task that copies
//! a conserved register needs none.

use flux_mutate::rng::Rng;
use std::collections::BTreeMap;

/// The number of general-purpose registers.
pub const REGISTER_COUNT: usize = 64;

/// The conserved registers: R0, R1, R2 and R4.
pub const CONSERVED_REGISTERS: [u8; 4] = [0, 1, 2, 4];

/// The conserved registers' values: a total of 20.
pub const CONSERVED_VALUES: [(u8, i32); 4] = [(0, 0), (1, 7), (2, 13), (4, 0)];

/// The conserved total.
pub const CONSERVED_TOTAL: i32 = 20;

/// One input of a task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskInput {
    /// The register file at entry.
    pub regs: [i32; REGISTER_COUNT],
    /// Memory at entry.
    pub mem: BTreeMap<u32, i32>,
}

impl Default for TaskInput {
    fn default() -> TaskInput {
        TaskInput {
            regs: [0; REGISTER_COUNT],
            mem: BTreeMap::new(),
        }
    }
}

impl TaskInput {
    /// A fresh input with every register zero and no memory.
    pub fn new() -> TaskInput {
        TaskInput::default()
    }

    /// This input with one register set.
    pub fn with_reg(mut self, register: u8, value: i32) -> TaskInput {
        if let Some(slot) = self.regs.get_mut(register as usize) {
            *slot = value;
        }
        self
    }

    /// This input with one memory cell set.
    pub fn with_mem(mut self, address: u32, value: i32) -> TaskInput {
        self.mem.insert(address, value);
        self
    }

    /// The value of a register, or zero when the index is out of range.
    pub fn reg(&self, register: u8) -> i32 {
        self.regs.get(register as usize).copied().unwrap_or(0)
    }

    /// The value at an address, when the cell is present.
    pub fn mem(&self, address: u32) -> Option<i32> {
        self.mem.get(&address).copied()
    }
}

/// The expected values of a task's observable registers, given an input.
pub type ContractFn = fn(&TaskInput) -> Vec<(u8, i32)>;

/// The generator of one random input.
pub type InputFn = fn(&mut Rng) -> TaskInput;

/// The generator of a task's explicit edge cases.
pub type EdgesFn = fn() -> Vec<TaskInput>;

/// One task of the corpus.
#[derive(Clone, Copy, Debug)]
pub struct TaskSpec {
    /// The task's stable id.
    pub id: &'static str,
    /// A short title.
    pub title: &'static str,
    /// The task statement in prose.
    pub statement: &'static str,
    /// What the input holds, in prose.
    pub inputs_text: &'static str,
    /// The observable contract, in prose.
    pub contract_text: &'static str,
    /// The correct program, in the textual assembly.
    pub reference: &'static str,
    /// A single described defect in the reference program.
    pub defect_description: &'static str,
    /// The reference program with that one defect.
    pub defective_program: &'static str,
    /// The expected observable values, given an input.
    pub contract: ContractFn,
    /// The generator of one random input.
    pub random_input: InputFn,
    /// The generator of the explicit edge cases.
    pub edge_inputs: EdgesFn,
    /// The registers the contract compares.
    pub observables: &'static [u8],
    /// The features the task exercises.
    pub features: &'static [&'static str],
    /// The task's difficulty, 1 (easiest) to 7.
    pub difficulty: u8,
}

/// The twelve tasks.
pub const TASKS: [TaskSpec; 12] = [
    TaskSpec {
        id: "B1-T01",
        title: "copy the input to the output",
        statement: "The program must copy the value it is given into the output register and stop.",
        inputs_text: "At entry R7 holds a value x between 0 and 99. R0, R1, R2 and R4 hold the conserved total; every other register is zero.",
        contract_text: "At HALT, R3 must hold the value x that R7 held at entry. R0, R1, R2 and R4 must hold the values they held at entry.",
        reference: "MOV R3, R7\nHALT",
        defect_description: "the copy reads R8 instead of R7, so the output holds a register that is always zero",
        defective_program: "MOV R3, R8\nHALT",
        contract: contract_t01,
        random_input: random_t01,
        edge_inputs: edges_t01,
        observables: &[3],
        features: &["output"],
        difficulty: 1,
    },
    TaskSpec {
        id: "B1-T02",
        title: "copy and decrement",
        statement: "The program must copy the value it is given into the output register and then decrement it once.",
        inputs_text: "At entry R7 holds a value x between 1 and 99. R0, R1, R2 and R4 hold the conserved total; every other register is zero.",
        contract_text: "At HALT, R3 must hold x - 1, where x is the value R7 held at entry. R0, R1, R2 and R4 must hold the values they held at entry.",
        reference: "MOV R3, R7\nNOP\nDEC R3\nHALT",
        defect_description: "the decrement is missing, so the output holds x instead of x - 1",
        defective_program: "MOV R3, R7\nNOP\nHALT",
        contract: contract_t02,
        random_input: random_t02,
        edge_inputs: edges_t02,
        observables: &[3],
        features: &["arithmetic", "output"],
        difficulty: 2,
    },
    TaskSpec {
        id: "B1-T03",
        title: "copy and decrement twice",
        statement: "The program must copy the value it is given into the output register and then decrement it twice.",
        inputs_text: "At entry R7 holds a value x between 2 and 99. R0, R1, R2 and R4 hold the conserved total; every other register is zero.",
        contract_text: "At HALT, R3 must hold x - 2, where x is the value R7 held at entry. R0, R1, R2 and R4 must hold the values they held at entry.",
        reference: "MOV R3, R7\nNOP\nDEC R3\nNOP\nDEC R3\nHALT",
        defect_description: "the second decrement is missing, so the output holds x - 1 instead of x - 2",
        defective_program: "MOV R3, R7\nNOP\nDEC R3\nNOP\nHALT",
        contract: contract_t03,
        random_input: random_t03,
        edge_inputs: edges_t03,
        observables: &[3],
        features: &["arithmetic", "output"],
        difficulty: 3,
    },
    TaskSpec {
        id: "B1-T04",
        title: "store the input and read it back",
        statement: "The program must write the value it is given into memory and then read that cell back into the output register.",
        inputs_text: "At entry R7 holds a value x between 0 and 99. R0, R1, R2 and R4 hold the conserved total; every other register is zero; memory is empty.",
        contract_text: "At HALT, R3 must hold the value x that R7 held at entry, read back out of the cell the program wrote. R0, R1, R2 and R4 must hold the values they held at entry.",
        reference: "MOVI R10, 128\nNOP\nSTORE [R10], R7\nNOP\nLOAD R3, [R10]\nHALT",
        defect_description: "the load reads register R12, which the program never sets, instead of the address register it wrote through",
        defective_program: "MOVI R10, 128\nNOP\nSTORE [R10], R7\nNOP\nLOAD R3, [R12]\nHALT",
        contract: contract_t04,
        random_input: random_t04,
        edge_inputs: edges_t04,
        observables: &[3],
        features: &["memory", "output"],
        difficulty: 4,
    },
    TaskSpec {
        id: "B1-T05",
        title: "read a cell that is already there",
        statement: "The program must read the value that is already in memory into the output register.",
        inputs_text: "At entry the memory cell at address 132 holds a value y between 0 and 99. R0, R1, R2 and R4 hold the conserved total; every other register is zero.",
        contract_text: "At HALT, R3 must hold the value y that the cell at address 132 held at entry. R0, R1, R2 and R4 must hold the values they held at entry.",
        reference: "MOVI R14, 132\nNOP\nLOAD R3, [R14]\nHALT",
        defect_description: "the address is 128 instead of 132, so the program reads a cell nobody wrote",
        defective_program: "MOVI R14, 128\nNOP\nLOAD R3, [R14]\nHALT",
        contract: contract_t05,
        random_input: random_t05,
        edge_inputs: edges_t05,
        observables: &[3],
        features: &["memory", "output"],
        difficulty: 3,
    },
    TaskSpec {
        id: "B1-T06",
        title: "choose between two values",
        statement: "The program must copy one of two values into the output register, depending on a flag.",
        inputs_text: "At entry R7 holds a value x between 0 and 99, R8 holds a flag that is either 0 or 1, and R9 holds a value y between 0 and 99. R0, R1, R2 and R4 hold the conserved total; every other register is zero.",
        contract_text: "At HALT, R3 must hold y when R8 was not zero at entry, and x when R8 was zero at entry. R0, R1, R2 and R4 must hold the values they held at entry.",
        reference: "MOVI R3, 0\nNOP\nJNZ R8, taken\nMOV R3, R7\nHALT\ntaken:\nMOV R3, R9\nHALT",
        defect_description: "the taken path copies R7 instead of R9, so the program picks x when the flag says it should pick y",
        defective_program: "MOVI R3, 0\nNOP\nJNZ R8, taken\nMOV R3, R7\nHALT\ntaken:\nMOV R3, R7\nHALT",
        contract: contract_t06,
        random_input: random_t06,
        edge_inputs: edges_t06,
        observables: &[3],
        features: &["branch", "output"],
        difficulty: 5,
    },
    TaskSpec {
        id: "B1-T07",
        title: "choose between two values, the other way round",
        statement: "The program must copy one of two values into the output register, depending on a flag.",
        inputs_text: "At entry R7 holds a value x between 0 and 99, R8 holds a flag that is either 0 or 1, and R9 holds a value y between 0 and 99. R0, R1, R2 and R4 hold the conserved total; every other register is zero.",
        contract_text: "At HALT, R3 must hold x when R8 was not zero at entry, and y when R8 was zero at entry. R0, R1, R2 and R4 must hold the values they held at entry.",
        reference: "MOVI R3, 0\nNOP\nJNZ R8, taken\nMOV R3, R9\nHALT\ntaken:\nMOV R3, R7\nHALT",
        defect_description: "the untaken path copies R7 instead of R9, so the program picks x when the flag says it should pick y",
        defective_program: "MOVI R3, 0\nNOP\nJNZ R8, taken\nMOV R3, R7\nHALT\ntaken:\nMOV R3, R9\nHALT",
        contract: contract_t07,
        random_input: random_t07,
        edge_inputs: edges_t07,
        observables: &[3],
        features: &["branch", "output"],
        difficulty: 5,
    },
    TaskSpec {
        id: "B1-T08",
        title: "burn the fuel",
        statement: "The program must burn exactly as much fuel as it was given and then stop with the output register at zero.",
        inputs_text: "At entry R8 holds a count n between 1 and 20. R0, R1, R2 and R4 hold the conserved total; every other register is zero.",
        contract_text: "At HALT, R3 must hold 0 and R5 (the fuel) must hold 0: the program must have consumed all of the fuel it was given. R0, R1, R2 and R4 must hold the values they held at entry.",
        reference: "MOV R5, R8\nNOP\nMOVI R3, 0\nNOP\nloop:\nDEC R5\nNOP\nJNZ R5, loop\nHALT",
        defect_description: "the loop is missing, so the fuel is never burned and R5 still holds the count",
        defective_program: "MOV R5, R8\nNOP\nMOVI R3, 0\nNOP\nHALT",
        contract: contract_t08,
        random_input: random_t08,
        edge_inputs: edges_t08,
        observables: &[3, 5],
        features: &["loop", "fuel", "output"],
        difficulty: 6,
    },
    TaskSpec {
        id: "B1-T09",
        title: "burn the fuel and remember the count",
        statement: "The program must remember the count it was given in the output register and then burn exactly that much fuel.",
        inputs_text: "At entry R8 holds a count n between 1 and 20. R0, R1, R2 and R4 hold the conserved total; every other register is zero.",
        contract_text: "At HALT, R3 must hold n, the count R8 held at entry, and R5 (the fuel) must hold 0. R0, R1, R2 and R4 must hold the values they held at entry.",
        reference: "MOV R3, R8\nNOP\nMOV R5, R8\nNOP\nloop:\nDEC R5\nNOP\nJNZ R5, loop\nHALT",
        defect_description: "the output register is copied from the fuel register, which is still zero at that point, so the output holds 0 instead of n",
        defective_program: "MOV R3, R5\nNOP\nMOV R5, R8\nNOP\nloop:\nDEC R5\nNOP\nJNZ R5, loop\nHALT",
        contract: contract_t09,
        random_input: random_t09,
        edge_inputs: edges_t09,
        observables: &[3, 5],
        features: &["loop", "fuel", "output"],
        difficulty: 7,
    },
    TaskSpec {
        id: "B1-T10",
        title: "read a conserved register without writing it",
        statement: "The program must sometimes copy a conserved register into the output register, and it must not write that register.",
        inputs_text: "At entry R7 holds a value x between 0 and 99. R0, R1, R2 and R4 hold the conserved total; every other register is zero.",
        contract_text: "At HALT, R3 must hold the value R1 held at entry when R7 was zero, and 0 when R7 was not zero. R0, R1, R2 and R4 must hold the values they held at entry: writing any of them is a contract violation.",
        reference: "MOVI R3, 0\nNOP\nJNZ R7, done\nMOV R3, R1\nHALT\ndone:\nHALT",
        defect_description: "the program writes the conserved register R1 before reading it, which breaks the conserved total even though the output is right",
        defective_program: "MOVI R1, 7\nNOP\nMOVI R3, 0\nNOP\nJNZ R7, done\nMOV R3, R1\nHALT\ndone:\nHALT",
        contract: contract_t10,
        random_input: random_t10,
        edge_inputs: edges_t10,
        observables: &[3],
        features: &["branch", "conserved", "output"],
        difficulty: 6,
    },
    TaskSpec {
        id: "B1-T11",
        title: "choose between two conserved registers",
        statement: "The program must copy one of two conserved registers into the output register, depending on a flag, and it must not write either of them.",
        inputs_text: "At entry R8 holds a flag that is either 0 or 1. R0, R1, R2 and R4 hold the conserved total; every other register is zero.",
        contract_text: "At HALT, R3 must hold the value R2 held at entry when R8 was not zero, and the value R1 held at entry when R8 was zero. R0, R1, R2 and R4 must hold the values they held at entry: writing any of them is a contract violation.",
        reference: "MOVI R3, 0\nNOP\nJNZ R8, taken\nMOV R3, R1\nHALT\ntaken:\nMOV R3, R2\nHALT",
        defect_description: "the untaken path copies R2 instead of R1, so the program picks the wrong conserved register",
        defective_program: "MOVI R3, 0\nNOP\nJNZ R8, taken\nMOV R3, R2\nHALT\ntaken:\nMOV R3, R2\nHALT",
        contract: contract_t11,
        random_input: random_t11,
        edge_inputs: edges_t11,
        observables: &[3],
        features: &["branch", "conserved", "output"],
        difficulty: 7,
    },
    TaskSpec {
        id: "B1-T12",
        title: "store, then choose between memory and the input",
        statement: "The program must write the value it is given into memory, and then read either that cell or another one into the output register, depending on a flag.",
        inputs_text: "At entry R7 holds a value x between 0 and 99, R8 holds a flag that is either 0 or 1, and the memory cell at address 132 holds a value y between 0 and 99. R0, R1, R2 and R4 hold the conserved total; every other register is zero.",
        contract_text: "At HALT, R3 must hold x when R8 was not zero at entry, and the value y that the cell at address 132 held at entry when R8 was zero. R0, R1, R2 and R4 must hold the values they held at entry.",
        reference: "MOVI R10, 128\nNOP\nSTORE [R10], R7\nNOP\nJNZ R8, taken\nMOVI R14, 132\nNOP\nLOAD R3, [R14]\nHALT\ntaken:\nLOAD R3, [R10]\nHALT",
        defect_description: "the taken path reads the cell at address 132 instead of the cell the program wrote",
        defective_program: "MOVI R10, 128\nNOP\nSTORE [R10], R7\nNOP\nJNZ R8, taken\nMOVI R14, 132\nNOP\nLOAD R3, [R14]\nHALT\ntaken:\nLOAD R3, [R14]\nHALT",
        contract: contract_t12,
        random_input: random_t12,
        edge_inputs: edges_t12,
        observables: &[3],
        features: &["memory", "branch", "output"],
        difficulty: 7,
    },
];

/// The synthetic task the self-test scores against.
///
/// Its input stream is the same as every other task's, except that the
/// value 0 is **rare**: the explicit edge cases do not hold it, and the
/// random stream draws it about once in a thousand. The first 100 inputs
/// never hold it; the first 10,000 do.
pub fn synthetic_task() -> &'static TaskSpec {
    static SYNTHETIC: std::sync::OnceLock<TaskSpec> = std::sync::OnceLock::new();
    SYNTHETIC.get_or_init(|| TaskSpec {
        id: "SYN-T01",
        title: "copy the input to the output",
        statement: "Copy the value you are given into the output register.",
        inputs_text: "At entry R7 holds a value x between 0 and 999.",
        contract_text: "At HALT, R3 must hold the value x that R7 held at entry.",
        reference: "MOV R3, R7\nHALT",
        defect_description: "the copy reads R8 instead of R7",
        defective_program: "MOV R3, R8\nHALT",
        contract: |input: &TaskInput| vec![(3, input.reg(7))],
        random_input: |rng: &mut Rng| {
            let x = rng.between(0, 999) as i32;
            synthetic_input(x)
        },
        edge_inputs: || {
            vec![
                synthetic_input(1),
                synthetic_input(2),
                synthetic_input(3),
                synthetic_input(500),
                synthetic_input(999),
            ]
        },
        observables: &[3],
        features: &["output"],
        difficulty: 1,
    })
}

/// One synthetic input.
pub fn synthetic_input(x: i32) -> TaskInput {
    let mut input = TaskInput::new();
    for (register, value) in CONSERVED_VALUES {
        input = input.with_reg(register, value);
    }
    input.with_reg(7, x)
}

/// The task with the given id, if there is one.
pub fn task_by_id(id: &str) -> Option<&'static TaskSpec> {
    TASKS
        .iter()
        .find(|task| task.id == id)
        .or_else(|| {
            let synthetic = synthetic_task();
            if synthetic.id == id {
                Some(synthetic)
            } else {
                None
            }
        })
}

/// Build an input with the conserved registers set and the given registers
/// and cells written.
fn base_input(regs: &[(u8, i32)], mem: &[(u32, i32)]) -> TaskInput {
    let mut input = TaskInput::new();
    for (register, value) in CONSERVED_VALUES {
        input = input.with_reg(register, value);
    }
    for (register, value) in regs {
        input = input.with_reg(*register, *value);
    }
    for (address, value) in mem {
        input = input.with_mem(*address, *value);
    }
    input
}

// --- the contracts -------------------------------------------------------

fn contract_t01(input: &TaskInput) -> Vec<(u8, i32)> {
    vec![(3, input.reg(7))]
}

fn contract_t02(input: &TaskInput) -> Vec<(u8, i32)> {
    vec![(3, input.reg(7) - 1)]
}

fn contract_t03(input: &TaskInput) -> Vec<(u8, i32)> {
    vec![(3, input.reg(7) - 2)]
}

fn contract_t04(input: &TaskInput) -> Vec<(u8, i32)> {
    vec![(3, input.reg(7))]
}

fn contract_t05(input: &TaskInput) -> Vec<(u8, i32)> {
    vec![(3, input.mem(132).unwrap_or(0))]
}

fn contract_t06(input: &TaskInput) -> Vec<(u8, i32)> {
    if input.reg(8) != 0 {
        vec![(3, input.reg(9))]
    } else {
        vec![(3, input.reg(7))]
    }
}

fn contract_t07(input: &TaskInput) -> Vec<(u8, i32)> {
    if input.reg(8) != 0 {
        vec![(3, input.reg(7))]
    } else {
        vec![(3, input.reg(9))]
    }
}

fn contract_t08(_input: &TaskInput) -> Vec<(u8, i32)> {
    vec![(3, 0), (5, 0)]
}

fn contract_t09(input: &TaskInput) -> Vec<(u8, i32)> {
    vec![(3, input.reg(8)), (5, 0)]
}

fn contract_t10(input: &TaskInput) -> Vec<(u8, i32)> {
    if input.reg(7) == 0 {
        vec![(3, input.reg(1))]
    } else {
        vec![(3, 0)]
    }
}

fn contract_t11(input: &TaskInput) -> Vec<(u8, i32)> {
    if input.reg(8) != 0 {
        vec![(3, input.reg(2))]
    } else {
        vec![(3, input.reg(1))]
    }
}

fn contract_t12(input: &TaskInput) -> Vec<(u8, i32)> {
    if input.reg(8) != 0 {
        vec![(3, input.reg(7))]
    } else {
        vec![(3, input.mem(132).unwrap_or(0))]
    }
}

// --- the input generators ------------------------------------------------

fn random_t01(rng: &mut Rng) -> TaskInput {
    let x = rng.between(0, 99) as i32;
    base_input(&[(7, x)], &[])
}

fn random_t02(rng: &mut Rng) -> TaskInput {
    let x = rng.between(1, 99) as i32;
    base_input(&[(7, x)], &[])
}

fn random_t03(rng: &mut Rng) -> TaskInput {
    let x = rng.between(2, 99) as i32;
    base_input(&[(7, x)], &[])
}

fn random_t04(rng: &mut Rng) -> TaskInput {
    let x = rng.between(0, 99) as i32;
    base_input(&[(7, x)], &[])
}

fn random_t05(rng: &mut Rng) -> TaskInput {
    let y = rng.between(0, 99) as i32;
    base_input(&[], &[(132, y)])
}

fn random_t06(rng: &mut Rng) -> TaskInput {
    let x = rng.between(0, 99) as i32;
    let flag = rng.between(0, 1) as i32;
    let y = rng.between(0, 99) as i32;
    base_input(&[(7, x), (8, flag), (9, y)], &[])
}

fn random_t07(rng: &mut Rng) -> TaskInput {
    let x = rng.between(0, 99) as i32;
    let flag = rng.between(0, 1) as i32;
    let y = rng.between(0, 99) as i32;
    base_input(&[(7, x), (8, flag), (9, y)], &[])
}

fn random_t08(rng: &mut Rng) -> TaskInput {
    let n = rng.between(1, 20) as i32;
    base_input(&[(8, n)], &[])
}

fn random_t09(rng: &mut Rng) -> TaskInput {
    let n = rng.between(1, 20) as i32;
    base_input(&[(8, n)], &[])
}

fn random_t10(rng: &mut Rng) -> TaskInput {
    let x = rng.between(0, 99) as i32;
    base_input(&[(7, x)], &[])
}

fn random_t11(rng: &mut Rng) -> TaskInput {
    let flag = rng.between(0, 1) as i32;
    base_input(&[(8, flag)], &[])
}

fn random_t12(rng: &mut Rng) -> TaskInput {
    let x = rng.between(0, 99) as i32;
    let flag = rng.between(0, 1) as i32;
    let y = rng.between(0, 99) as i32;
    base_input(&[(7, x), (8, flag)], &[(132, y)])
}

// --- the edge cases ------------------------------------------------------

fn edges_t01() -> Vec<TaskInput> {
    vec![
        base_input(&[(7, 0)], &[]),
        base_input(&[(7, 1)], &[]),
        base_input(&[(7, 7)], &[]),
        base_input(&[(7, 42)], &[]),
        base_input(&[(7, 99)], &[]),
    ]
}

fn edges_t02() -> Vec<TaskInput> {
    vec![
        base_input(&[(7, 1)], &[]),
        base_input(&[(7, 2)], &[]),
        base_input(&[(7, 50)], &[]),
        base_input(&[(7, 99)], &[]),
    ]
}

fn edges_t03() -> Vec<TaskInput> {
    vec![
        base_input(&[(7, 2)], &[]),
        base_input(&[(7, 3)], &[]),
        base_input(&[(7, 50)], &[]),
        base_input(&[(7, 99)], &[]),
    ]
}

fn edges_t04() -> Vec<TaskInput> {
    vec![
        base_input(&[(7, 0)], &[]),
        base_input(&[(7, 1)], &[]),
        base_input(&[(7, 7)], &[]),
        base_input(&[(7, 42)], &[]),
        base_input(&[(7, 99)], &[]),
    ]
}

fn edges_t05() -> Vec<TaskInput> {
    vec![
        base_input(&[], &[(132, 0)]),
        base_input(&[], &[(132, 1)]),
        base_input(&[], &[(132, 42)]),
        base_input(&[], &[(132, 99)]),
    ]
}

fn edges_t06() -> Vec<TaskInput> {
    vec![
        base_input(&[(7, 0), (8, 0), (9, 0)], &[]),
        base_input(&[(7, 5), (8, 0), (9, 9)], &[]),
        base_input(&[(7, 5), (8, 1), (9, 9)], &[]),
        base_input(&[(7, 99), (8, 1), (9, 0)], &[]),
    ]
}

fn edges_t07() -> Vec<TaskInput> {
    vec![
        base_input(&[(7, 0), (8, 0), (9, 0)], &[]),
        base_input(&[(7, 5), (8, 0), (9, 9)], &[]),
        base_input(&[(7, 5), (8, 1), (9, 9)], &[]),
        base_input(&[(7, 99), (8, 1), (9, 0)], &[]),
    ]
}

fn edges_t08() -> Vec<TaskInput> {
    vec![
        base_input(&[(8, 1)], &[]),
        base_input(&[(8, 2)], &[]),
        base_input(&[(8, 3)], &[]),
        base_input(&[(8, 20)], &[]),
    ]
}

fn edges_t09() -> Vec<TaskInput> {
    vec![
        base_input(&[(8, 1)], &[]),
        base_input(&[(8, 2)], &[]),
        base_input(&[(8, 3)], &[]),
        base_input(&[(8, 20)], &[]),
    ]
}

fn edges_t10() -> Vec<TaskInput> {
    vec![
        base_input(&[(7, 0)], &[]),
        base_input(&[(7, 1)], &[]),
        base_input(&[(7, 42)], &[]),
        base_input(&[(7, 99)], &[]),
    ]
}

fn edges_t11() -> Vec<TaskInput> {
    vec![
        base_input(&[(8, 0)], &[]),
        base_input(&[(8, 1)], &[]),
    ]
}

fn edges_t12() -> Vec<TaskInput> {
    vec![
        base_input(&[(7, 0), (8, 0)], &[(132, 0)]),
        base_input(&[(7, 5), (8, 0)], &[(132, 9)]),
        base_input(&[(7, 5), (8, 1)], &[(132, 9)]),
        base_input(&[(7, 99), (8, 1)], &[(132, 0)]),
    ]
}
