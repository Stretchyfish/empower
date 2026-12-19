use serde::{Deserialize, Serialize};

use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompilePlanStep, CompiledInput, Instruction, RegisterAddress},
    node_graph::{
        node::{RichTextMode, SettingsKind},
        port::PortDefinition,
    },
    project::ProjectState,
    value::{BaseType, Value, ValueType},
};

#[derive(Serialize, Deserialize, Clone)]
pub struct TextNode {
    pub text: String,
}

impl TextNode {
    pub fn new() -> Self {
        Self {
            text: String::new(),
        }
    }

    pub fn from_text(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

impl Default for TextNode {
    fn default() -> Self {
        Self::new()
    }
}

#[typetag::serde]
impl NodeKind for TextNode {
    fn name(&self) -> &str {
        "text"
    }

    fn settings(&mut self) -> Vec<SettingsKind<'_>> {
        vec![SettingsKind::RichText {
            value: &mut self.text,
            mode: RichTextMode::Plain,
        }]
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        Vec::new()
    }

    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        vec![
            PortDefinition::new_output_data_port(
                "value".to_string(),
                vec![ValueType::single(BaseType::Text)],
            )
            .with_default_value(Value::Text(self.text.clone())),
        ]
    }

    fn compile(
        &self,
        _: &[CompiledInput],
        output_register_addresses: &[RegisterAddress],
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        Ok(CompilePlan {
            steps: vec![CompilePlanStep::Emit(Instruction::SetConst(
                output_register_addresses[0],
                Value::Text(self.text.clone()),
            ))],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_port_exposes_text_type_and_value() {
        let node = TextNode::from_text("hello");
        let outputs = node.output_port_definitions();
        assert_eq!(outputs.len(), 1);
        assert_eq!(
            outputs[0].compatible_types,
            vec![ValueType::single(BaseType::Text)]
        );
        assert_eq!(
            outputs[0].default_value,
            Some(Value::Text("hello".to_string()))
        );
    }

    #[test]
    fn compile_emits_text_const_instruction() {
        let assets = Assets::new("test");
        let project_state = ProjectState::Temporary;
        let plan = TextNode::from_text("empower")
            .compile(&[], &[0], &assets, &project_state)
            .expect("text node should compile");
        assert!(matches!(
            plan.steps.as_slice(),
            [CompilePlanStep::Emit(Instruction::SetConst(0, Value::Text(text)))]
                if text == "empower"
        ));
    }
}
