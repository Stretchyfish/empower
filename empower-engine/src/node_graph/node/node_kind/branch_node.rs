use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompilePlanStep, CompiledInput, RegisterAddress},
    node_graph::port::PortDefinition,
    project::ProjectState,
    value::{BaseType, ValueType},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct BranchNode;

#[typetag::serde]
impl NodeKind for BranchNode {
    fn name(&self) -> &str {
        "branch"
    }
    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        vec![
            PortDefinition::new_input_execution_port(""),
            PortDefinition::new_input_data_port(
                "condition".to_string(),
                vec![ValueType::single(BaseType::Bool)],
            ),
        ]
    }
    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        vec![
            PortDefinition::new_output_execution_port("true"),
            PortDefinition::new_output_execution_port("false"),
        ]
    }
    fn compile(
        &self,
        inputs: &[CompiledInput],
        _: &[RegisterAddress],
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        Ok(CompilePlan {
            steps: vec![
                CompilePlanStep::JumpIfFalse(inputs[0].register, "else"),
                CompilePlanStep::CompileFromOutput(0),
                CompilePlanStep::Jump("end"),
                CompilePlanStep::Mark("else"),
                CompilePlanStep::CompileFromOutput(1),
                CompilePlanStep::Mark("end"),
            ],
        })
    }
}
