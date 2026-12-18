use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompilePlanStep, Instruction, RegisterAddress},
    node_graph::port::PortDefinition,
    project::ProjectState,
    value::{BaseType, ValueType},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct MathGraphNode;

#[typetag::serde]
impl NodeKind for MathGraphNode {
    fn name(&self) -> &str {
        "math graph"
    }
    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        vec![
            PortDefinition::new_input_execution_port(""),
            PortDefinition::new_input_data_port(
                "math graph".to_string(),
                vec![
                    ValueType::list(BaseType::Point2d),
                    ValueType::single(BaseType::MathFunction),
                ],
            ),
        ]
    }
    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        Vec::new()
    }
    fn compile(
        &self,
        input: &[RegisterAddress],
        _: &[RegisterAddress],
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        Ok(CompilePlan {
            steps: vec![CompilePlanStep::Emit(Instruction::ShowMathGraph(input[0]))],
        })
    }
}
