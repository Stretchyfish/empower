use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompilePlanStep, CompiledInput, RegisterAddress},
    node_graph::port::PortDefinition,
    project::ProjectState,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct StartNode;

#[typetag::serde]
impl NodeKind for StartNode {
    fn name(&self) -> &str {
        "start"
    }
    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        Vec::new()
    }
    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        vec![PortDefinition::new_output_execution_port("")]
    }
    fn compile(
        &self,
        _: &[CompiledInput],
        _: &[RegisterAddress],
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        Ok(CompilePlan {
            steps: vec![CompilePlanStep::CompileFromOutput(0)],
        })
    }
}
