use serde::{Deserialize, Serialize};

use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompiledInput, RegisterAddress},
    node_graph::{
        node::SettingsKind,
        port::PortDefinition,
        variable::{VariableId, VariableReference},
    },
    project::ProjectState,
    value::ValueType,
};

#[derive(Serialize, Deserialize, Clone)]
pub struct SetVariableNode {
    pub variable: Option<VariableReference>,
    #[serde(default)]
    pub cached_value_type: Option<ValueType>,
}

impl SetVariableNode {
    pub fn new() -> Self {
        Self {
            variable: None,
            cached_value_type: None,
        }
    }

    pub fn local(variable_id: VariableId, value_type: ValueType) -> Self {
        Self {
            variable: Some(VariableReference::local(variable_id)),
            cached_value_type: Some(value_type),
        }
    }
}

impl Default for SetVariableNode {
    fn default() -> Self {
        Self::new()
    }
}

#[typetag::serde]
impl NodeKind for SetVariableNode {
    fn name(&self) -> &str {
        "set"
    }

    fn settings(&mut self) -> Vec<SettingsKind<'_>> {
        vec![SettingsKind::Variable {
            label: "variable",
            value: &mut self.variable,
        }]
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        let mut ports = vec![PortDefinition::new_input_execution_port("")];
        if let Some(value_type) = self.cached_value_type {
            ports.push(
                PortDefinition::new_input_data_port("value".to_string(), vec![value_type])
                    .with_default_value(value_type.default_value()),
            );
        }
        ports
    }

    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        let mut ports = vec![PortDefinition::new_output_execution_port("")];
        if let Some(value_type) = self.cached_value_type {
            ports.push(PortDefinition::new_output_data_port(
                "value".to_string(),
                vec![value_type],
            ));
        }
        ports
    }

    fn compile(
        &self,
        _inputs: &[CompiledInput],
        _output_register_addresses: &[RegisterAddress],
        _assets: &Assets,
        _project_state: &ProjectState,
    ) -> Result<CompilePlan, String> {
        Err("SetVariableNode must be compiled through the graph variable compiler".to_string())
    }
}
