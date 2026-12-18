use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompilePlanStep, CompiledInput, Instruction, RegisterAddress},
    node_graph::port::PortDefinition,
    project::ProjectState,
    value::{BaseType, ContainerKind, ValueType},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct VisualizeNode;

#[typetag::serde]
impl NodeKind for VisualizeNode {
    fn name(&self) -> &str {
        "visualize"
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        vec![
            PortDefinition::new_input_execution_port(""),
            PortDefinition::new_input_data_port(
                "value".to_string(),
                vec![
                    ValueType::single(BaseType::Image),
                    ValueType::single(BaseType::MathFunction),
                    ValueType::list(BaseType::Point2d),
                ],
            ),
        ]
    }

    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        Vec::new()
    }

    fn compile(
        &self,
        inputs: &[CompiledInput],
        _: &[RegisterAddress],
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        let input = inputs
            .first()
            .ok_or_else(|| "Visualize node is missing its data input".to_string())?;

        if !input.is_connected {
            return Err("Visualize node requires a connected input".to_string());
        }

        let value_type = input.value_type.ok_or_else(|| {
            "Visualize node could not determine the input type at compile time".to_string()
        })?;

        let instruction = match (value_type.base, value_type.container) {
            (BaseType::Image, ContainerKind::Single) => Instruction::ShowImage(input.register),
            (BaseType::MathFunction, ContainerKind::Single)
            | (BaseType::Point2d, ContainerKind::List) => {
                Instruction::ShowMathGraph(input.register)
            }
            _ => {
                return Err(format!(
                    "Visualize node does not support input type '{}'",
                    value_type
                ));
            }
        };

        Ok(CompilePlan {
            steps: vec![CompilePlanStep::Emit(instruction)],
        })
    }
}
