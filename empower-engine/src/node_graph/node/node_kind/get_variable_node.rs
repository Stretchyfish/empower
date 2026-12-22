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
pub struct GetVariableNode {
    pub variable: Option<VariableReference>,
    #[serde(default)]
    pub cached_value_type: Option<ValueType>,
}

impl GetVariableNode {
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

impl Default for GetVariableNode {
    fn default() -> Self {
        Self::new()
    }
}

#[typetag::serde]
impl NodeKind for GetVariableNode {
    fn name(&self) -> &str {
        "get"
    }

    fn settings(&mut self) -> Vec<SettingsKind<'_>> {
        vec![SettingsKind::Variable {
            label: "variable",
            value: &mut self.variable,
        }]
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        Vec::new()
    }

    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        match self.cached_value_type {
            Some(value_type) => vec![PortDefinition::new_output_data_port(
                "value".to_string(),
                vec![value_type],
            )],
            None => Vec::new(),
        }
    }

    fn compile(
        &self,
        _inputs: &[CompiledInput],
        _output_register_addresses: &[RegisterAddress],
        _assets: &Assets,
        _project_state: &ProjectState,
    ) -> Result<CompilePlan, String> {
        Err("GetVariableNode must be compiled through the graph variable compiler".to_string())
    }
}
