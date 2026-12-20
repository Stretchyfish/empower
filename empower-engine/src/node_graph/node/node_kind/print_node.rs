use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompilePlanStep, CompiledInput, Instruction, RegisterAddress},
    node_graph::port::PortDefinition,
    project::ProjectState,
    value::{BaseType, ValueType},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct PrintNode;

#[typetag::serde]
impl NodeKind for PrintNode {
    fn name(&self) -> &str {
        "print"
    }
    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        vec![
            PortDefinition::new_input_execution_port(""),
            PortDefinition::new_input_data_port(
                "value".to_string(),
                vec![
                    ValueType::single(BaseType::Integer),
                    ValueType::single(BaseType::Float),
                    ValueType::single(BaseType::Text),
                    ValueType::single(BaseType::MathFunction),
                ],
            ),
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
                CompilePlanStep::Emit(Instruction::Print(inputs[0].register)),
                CompilePlanStep::CompileFromOutput(0),
            ],
        })
    }
}
