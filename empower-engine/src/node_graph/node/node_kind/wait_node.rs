use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompilePlanStep, CompiledInput, Instruction, RegisterAddress},
    node_graph::port::PortDefinition,
    project::ProjectState,
    value::{BaseType, Value, ValueType},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct WaitNode;

#[typetag::serde]
impl NodeKind for WaitNode {
    fn name(&self) -> &str {
        "wait"
    }
    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        vec![
            PortDefinition::new_input_execution_port(""),
            PortDefinition::new_input_data_port(
                "seconds".to_string(),
                vec![ValueType::single(BaseType::Float)],
            )
            .with_default_value(Value::Float(1.0)),
        ]
    }
    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        vec![PortDefinition::new_output_execution_port("")]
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
                CompilePlanStep::Emit(Instruction::Wait(inputs[0].register)),
                CompilePlanStep::CompileFromOutput(0),
            ],
        })
    }
}
