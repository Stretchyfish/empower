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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visualize_compile_dispatches_supported_types_and_rejects_invalid_inputs() {
        let assets = Assets::new("test");
        let project_state = ProjectState::Temporary;

        let image_plan = VisualizeNode
            .compile(
                &[CompiledInput {
                    register: 3,
                    value_type: Some(ValueType::single(BaseType::Image)),
                    is_connected: true,
                }],
                &[],
                &assets,
                &project_state,
            )
            .unwrap();
        assert!(matches!(
            image_plan.steps.as_slice(),
            [CompilePlanStep::Emit(Instruction::ShowImage(3))]
        ));

        let function_plan = VisualizeNode
            .compile(
                &[CompiledInput {
                    register: 4,
                    value_type: Some(ValueType::single(BaseType::MathFunction)),
                    is_connected: true,
                }],
                &[],
                &assets,
                &project_state,
            )
            .unwrap();
        assert!(matches!(
            function_plan.steps.as_slice(),
            [CompilePlanStep::Emit(Instruction::ShowMathGraph(4))]
        ));

        let point_list_plan = VisualizeNode
            .compile(
                &[CompiledInput {
                    register: 5,
                    value_type: Some(ValueType::list(BaseType::Point2d)),
                    is_connected: true,
                }],
                &[],
                &assets,
                &project_state,
            )
            .unwrap();
        assert!(matches!(
            point_list_plan.steps.as_slice(),
            [CompilePlanStep::Emit(Instruction::ShowMathGraph(5))]
        ));

        assert!(
            VisualizeNode
                .compile(&[], &[], &assets, &project_state)
                .is_err()
        );
        assert!(
            VisualizeNode
                .compile(
                    &[CompiledInput {
                        register: 0,
                        value_type: Some(ValueType::single(BaseType::Image)),
                        is_connected: false,
                    }],
                    &[],
                    &assets,
                    &project_state,
                )
                .is_err()
        );
        assert!(
            VisualizeNode
                .compile(
                    &[CompiledInput {
                        register: 0,
                        value_type: None,
                        is_connected: true,
                    }],
                    &[],
                    &assets,
                    &project_state,
                )
                .is_err()
        );
        assert!(
            VisualizeNode
                .compile(
                    &[CompiledInput {
                        register: 0,
                        value_type: Some(ValueType::list(BaseType::Float)),
                        is_connected: true,
                    }],
                    &[],
                    &assets,
                    &project_state,
                )
                .is_err()
        );
    }
}
