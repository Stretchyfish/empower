use crate::value::{BaseType, ContainerKind, Value, ValueType};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub enum PortEdit {
    None,
    Text(String),
    CheckBox(bool),
    TwoBox(String, String),
}

impl PortEdit {
    pub fn convert_to_value(&self, compatible_types: &[ValueType]) -> Option<Value> {
        match &self {
            PortEdit::None => None,
            PortEdit::Text(text) => attempt_to_parse_text(text, compatible_types),
            PortEdit::CheckBox(toggle) => Some(Value::Bool(*toggle)),
            PortEdit::TwoBox(text1, text2) => attempt_to_parse_two_box(text1, text2),
        }
    }
}

fn attempt_to_parse_text(text: &str, compatible_types: &[ValueType]) -> Option<Value> {
    for value_type in compatible_types {
        match (value_type.base, value_type.container) {
            (BaseType::Integer, ContainerKind::Single) => {
                if let Ok(parsed) = text.parse::<i32>() {
                    return Some(Value::Integer(parsed));
                }
            }
            (BaseType::Float, ContainerKind::Single) => {
                if let Ok(parsed) = text.parse::<f32>() {
                    return Some(Value::Float(parsed));
                }
            }
            (BaseType::Text, ContainerKind::Single) => {
                return Some(Value::Text(text.to_string()));
            }
            _ => continue,
        }
    }

    None
}

fn attempt_to_parse_two_box(text1: &str, text2: &str) -> Option<Value> {
    let parsed1 = text1.parse::<f32>();

    if parsed1.is_err() {
        return None;
    }

    let parsed2 = text2.parse::<f32>();

    if parsed2.is_err() {
        return None;
    }

    Some(Value::Point2d(parsed1.unwrap(), parsed2.unwrap()))
}
