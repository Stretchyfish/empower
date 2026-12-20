use serde::{Deserialize, Serialize};

use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompilePlanStep, CompiledInput, Instruction, RegisterAddress},
    node_graph::port::PortDefinition,
    project::ProjectState,
};

#[derive(Clone, Serialize, Deserialize)]
pub struct EndNode;

#[typetag::serde]
impl NodeKind for EndNode {
    fn name(&self) -> &str {
        "end"
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        vec![PortDefinition::new_input_execution_port("")]
    }

    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        Vec::new()
    }

    fn compile(
        &self,
        _: &[CompiledInput],
        _: &[RegisterAddress],
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        Ok(CompilePlan {
            steps: vec![CompilePlanStep::Emit(Instruction::End)],
        })
    }
}
