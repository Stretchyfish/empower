use crate::value::{Value, ValueType};

use super::PortDirection;
use super::PortKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct PortDefinition {
    pub name: String, // @TODO, considering changing this to &'static str (blocked by alphabet counter)
    pub direction: PortDirection,
    pub kind: PortKind,
    pub compatible_types: Vec<ValueType>,
    pub default_value: Option<Value>,
}

impl PortDefinition {
    pub fn new_input_execution_port(name: &str) -> Self {
        Self {
            name: name.to_string(),
            direction: PortDirection::Input,
            kind: PortKind::Execution,
            compatible_types: Vec::new(),
            default_value: None,
        }
    }

    pub fn new_output_execution_port(name: &str) -> Self {
        Self {
            name: name.to_string(),
            direction: PortDirection::Output,
            kind: PortKind::Execution,
            compatible_types: Vec::new(),
            default_value: None,
        }
    }

    pub fn new_input_data_port(name: String, compatible_types: Vec<ValueType>) -> Self {
        Self {
            name,
            direction: PortDirection::Input,
            kind: PortKind::Data,
            compatible_types,
            default_value: None,
        }
    }

    pub fn new_output_data_port(name: String, compatible_types: Vec<ValueType>) -> Self {
        Self {
            name,
            direction: PortDirection::Output,
            kind: PortKind::Data,
            compatible_types,
            default_value: None,
        }
    }

    pub fn with_default_value(mut self, default_value: Value) -> Self {
        self.default_value = Some(default_value);
        self
    }
}
