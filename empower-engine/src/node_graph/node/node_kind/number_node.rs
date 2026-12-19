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
pub struct NumberNode {
    pub raw_value: String,
}

impl NumberNode {
    pub fn new() -> Self {
        Self {
            raw_value: "0".to_string(),
        }
    }

    pub fn from_raw(raw_value: impl Into<String>) -> Self {
        Self {
            raw_value: raw_value.into(),
        }
    }

    pub fn parse_literal(raw: &str) -> Result<Value, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("Number value cannot be empty".to_string());
        }

        if looks_like_float(trimmed) {
            let parsed = trimmed
                .parse::<f32>()
                .map_err(|_| format!("Invalid float '{}'", trimmed))?;
            if !parsed.is_finite() {
                return Err(format!("Number '{}' must be finite", trimmed));
            }
            return Ok(Value::Float(parsed));
        }

        trimmed
            .parse::<i32>()
            .map(Value::Integer)
            .map_err(|_| format!("Invalid integer '{}'", trimmed))
    }

    fn inferred_base_type(&self) -> BaseType {
        if looks_like_float(self.raw_value.trim()) {
            BaseType::Float
        } else {
            BaseType::Integer
        }
    }
}

impl Default for NumberNode {
    fn default() -> Self {
        Self::new()
    }
}

fn looks_like_float(trimmed: &str) -> bool {
    trimmed.contains('.') || trimmed.contains('e') || trimmed.contains('E')
}

#[typetag::serde]
impl NodeKind for NumberNode {
    fn name(&self) -> &str {
        "number"
    }

    fn settings(&mut self) -> Vec<SettingsKind<'_>> {
        vec![SettingsKind::RichText {
            value: &mut self.raw_value,
            mode: RichTextMode::Number,
        }]
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        Vec::new()
    }

    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        let base_type = self.inferred_base_type();
        let default_value =
            Self::parse_literal(&self.raw_value).unwrap_or_else(|_| base_type.default_value());

        vec![
            PortDefinition::new_output_data_port(
                "value".to_string(),
                vec![ValueType::single(base_type)],
            )
            .with_default_value(default_value),
        ]
    }

    fn compile(
        &self,
        _: &[CompiledInput],
        output_register_addresses: &[RegisterAddress],
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        let value = Self::parse_literal(&self.raw_value)?;
        Ok(CompilePlan {
            steps: vec![CompilePlanStep::Emit(Instruction::SetConst(
                output_register_addresses[0],
                value,
            ))],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_literal_infers_integer_and_float() {
        assert_eq!(NumberNode::parse_literal("42"), Ok(Value::Integer(42)));
        assert_eq!(NumberNode::parse_literal(" -7 "), Ok(Value::Integer(-7)));
        assert_eq!(NumberNode::parse_literal("42.0"), Ok(Value::Float(42.0)));
        assert_eq!(NumberNode::parse_literal(".5"), Ok(Value::Float(0.5)));
        assert_eq!(NumberNode::parse_literal("1e-3"), Ok(Value::Float(0.001)));
    }

    #[test]
    fn parse_literal_rejects_empty_non_numeric_and_non_finite() {
        assert!(NumberNode::parse_literal("").is_err());
        assert!(NumberNode::parse_literal("   ").is_err());
        assert!(NumberNode::parse_literal("abc").is_err());
        assert!(NumberNode::parse_literal("NaN").is_err());
        assert!(NumberNode::parse_literal("inf").is_err());
        assert!(NumberNode::parse_literal("1e400").is_err());
        assert!(NumberNode::parse_literal("999999999999999").is_err());
    }

    #[test]
    fn intermediate_edits_keep_output_port_alive() {
        let empty = NumberNode::from_raw("");
        assert_eq!(
            empty.output_port_definitions()[0].compatible_types,
            vec![ValueType::single(BaseType::Integer)]
        );

        let trailing_dot = NumberNode::from_raw("3.");
        assert_eq!(
            trailing_dot.output_port_definitions()[0].compatible_types,
            vec![ValueType::single(BaseType::Float)]
        );
    }

    #[test]
    fn compile_emits_const_instruction_for_valid_value() {
        let assets = Assets::new("test");
        let project_state = ProjectState::Temporary;

        let int_plan = NumberNode::from_raw("12")
            .compile(&[], &[0], &assets, &project_state)
            .expect("integer number should compile");
        assert!(matches!(
            int_plan.steps.as_slice(),
            [CompilePlanStep::Emit(Instruction::SetConst(
                0,
                Value::Integer(12)
            ))]
        ));

        let float_plan = NumberNode::from_raw("2.5")
            .compile(&[], &[1], &assets, &project_state)
            .expect("float number should compile");
        assert!(matches!(
            float_plan.steps.as_slice(),
            [CompilePlanStep::Emit(Instruction::SetConst(1, Value::Float(v)))]
                if (*v - 2.5).abs() < f32::EPSILON
        ));

        assert!(
            NumberNode::from_raw("not_a_number")
                .compile(&[], &[0], &assets, &project_state)
                .is_err()
        );
    }
}
