use crate::{
    assets::AssetId,
    compiler::{RegisterAddress, formula::FormulaOperation},
    value::Value,
};

pub type InstructionSet = Vec<Instruction>;

pub type InstructionAddress = usize;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Instruction {
    SetConst(RegisterAddress, Value),
    Copy(RegisterAddress, RegisterAddress),
    Add(RegisterAddress, RegisterAddress, RegisterAddress),
    Compare(RegisterAddress, RegisterAddress, RegisterAddress),
    CreateList(Vec<RegisterAddress>, RegisterAddress), // @TODO, find a better name?
    Jump(InstructionAddress),
    JumpIfFalse(InstructionAddress, RegisterAddress),
    JumpIfTrue(InstructionAddress, RegisterAddress),
    Print(RegisterAddress),
    Return,
    Wait(RegisterAddress),
    CallGraph {
        graph_id: AssetId,
        input_registers: Vec<RegisterAddress>,
        output_registers: Vec<RegisterAddress>,
    },
    ReturnOutputs(Vec<RegisterAddress>),
    ShowImage(RegisterAddress),
    ShowMathGraph(RegisterAddress),
    ReadFile(RegisterAddress, Value),
    ReadAsset(RegisterAddress, AssetId),
    EvaluateFormula {
        operations: Vec<FormulaOperation>,
        inputs: Vec<RegisterAddress>,
        output: RegisterAddress,
    },
    CreateMathFunction {
        name: String,
        parameter_count: usize,
        operations: Vec<FormulaOperation>,
        captured_inputs: Vec<RegisterAddress>,
        output: RegisterAddress,
    },
    Fork(InstructionAddress),
    Join,
}

impl std::fmt::Display for Instruction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Instruction::SetConst(register_address, value) => {
                write!(
                    f,
                    "SetConst ( r_addr: {}, value: {})",
                    register_address, value
                )
            }
            Instruction::Copy(from_register_address, to_register_address) => write!(
                f,
                "Copy ( r_addr: {}, r_addr: {})",
                from_register_address, to_register_address
            ),
            Instruction::CreateList(from_addresses_of_elements, to_register_address) => write!(
                f,
                "CreateList ( v_r_addr {:?}, r_addr: {})",
                from_addresses_of_elements, to_register_address
            ),
            Instruction::Jump(instruction_address) => {
                write!(f, "Jump ( i_addr: {})", instruction_address)
            }
            Instruction::JumpIfFalse(instruction_address, register_address) => write!(
                f,
                "JumpIfFalse( i_addr: {}, i_addr: {})",
                instruction_address, register_address
            ),
            Instruction::Print(register_address) => {
                write!(f, "Print ( r_addr: {})", register_address)
            }
            Instruction::Return => f.write_str("Return"),
            Instruction::Wait(register_address) => {
                write!(f, "Wait ( r_addr: {})", register_address)
            }
            Instruction::CallGraph {
                graph_id,
                input_registers,
                output_registers,
            } => {
                write!(
                    f,
                    "CallGraph ( asset_id: {}, inputs: {:?}, outputs: {:?} )",
                    graph_id, input_registers, output_registers
                )
            }
            Instruction::ReturnOutputs(output_registers) => {
                write!(f, "ReturnOutputs ( r_addrs: {:?} )", output_registers)
            }
            Instruction::ShowImage(register_address) => {
                write!(f, "ShowImage( r_addr: {})", register_address)
            }
            Instruction::ShowMathGraph(register_address) => {
                write!(f, "ShowMathGraph ( r_addr: {})", register_address)
            }
            Instruction::Fork(instruction_address) => {
                write!(f, "Fork( i_addr: {})", instruction_address)
            }
            Instruction::Join => f.write_str("Join"),
            Instruction::Add(result_register_address, register_address_1, register_address_2) => {
                write!(
                    f,
                    "Add ( r_addr: {}, r_addr: {}, r_addr: {})",
                    result_register_address, register_address_1, register_address_2
                )
            }
            Instruction::Compare(
                result_register_address,
                register_address_1,
                register_address_2,
            ) => write!(
                f,
                "Compare ( r_addr: {}, r_addr: {}, r_addr: {})",
                result_register_address, register_address_1, register_address_2
            ),
            Instruction::JumpIfTrue(instruction_address, register_address) => write!(
                f,
                "JumpIfTrue( i_addr: {}, i_addr: {})",
                instruction_address, register_address
            ),
            Instruction::ReadFile(register_address, value) => {
                write!(
                    f,
                    "ReadFile( r_addr: {}, value: {})",
                    register_address, value
                )
            }
            Instruction::ReadAsset(register_address, asset_id) => {
                write!(
                    f,
                    "ReadAsset( r_addr: {}, asset_id: {})",
                    register_address, asset_id
                )
            }
            Instruction::EvaluateFormula {
                operations,
                inputs,
                output,
            } => {
                write!(
                    f,
                    "EvaluateFormula( operations: {:?}, inputs: {:?}, r_addr: {})",
                    operations, inputs, output
                )
            }
            Instruction::CreateMathFunction {
                name,
                parameter_count,
                operations,
                captured_inputs,
                output,
            } => {
                write!(
                    f,
                    "CreateMathFunction( name: {}, parameter_count: {}, operations: {:?}, captured_inputs: {:?}, r_addr: {})",
                    name, parameter_count, operations, captured_inputs, output
                )
            }
        }
    }
}
