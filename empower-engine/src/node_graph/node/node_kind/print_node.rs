use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompilePlanStep, Instruction, RegisterAddress},
    node_graph::port::PortDefinition,
    project::ProjectState,
    value::Value,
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
                    Value::Integer(0),
                    Value::Float(0.0),
                    Value::Text(String::new()),
                ],
            ),
        ]
    }
    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        Vec::new()
    }
    fn compile(
        &self,
        input: &Vec<RegisterAddress>,
        _: &Vec<RegisterAddress>,
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        Ok(CompilePlan {
            steps: vec![CompilePlanStep::Emit(Instruction::Print(input[0]))],
        })
    }
}
