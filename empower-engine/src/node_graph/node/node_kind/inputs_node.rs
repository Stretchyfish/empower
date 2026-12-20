use serde::{Deserialize, Serialize};

use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompilePlanStep, CompiledInput, RegisterAddress},
    node_graph::{
        node::SettingsKind,
        port::{PortDefinition, PortDirection, PortKind},
    },
    project::ProjectState,
    value::ValueType,
};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct InputsNode {
    pub ports: Vec<PortDefinition>,
}

impl InputsNode {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_data_port(&mut self, name: impl Into<String>, value_type: ValueType) {
        self.ports.push(PortDefinition::new_output_data_port(
            name.into(),
            vec![value_type],
        ));
    }
}

#[typetag::serde]
impl NodeKind for InputsNode {
    fn name(&self) -> &str {
        "inputs"
    }

    fn settings(&mut self) -> Vec<SettingsKind<'_>> {
        vec![SettingsKind::PortList {
            add_label: "+ add input",
            direction: PortDirection::Output,
            port_kind: PortKind::Data,
            port_start_index: 1,
            ports: &mut self.ports,
        }]
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        Vec::new()
    }

    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        let mut definitions = Vec::with_capacity(1 + self.ports.len());
        definitions.push(PortDefinition::new_output_execution_port(""));
        definitions.extend(self.ports.iter().cloned());
        definitions
    }

    fn compile(
        &self,
        _: &[CompiledInput],
        _: &[RegisterAddress],
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        Ok(CompilePlan {
            steps: vec![CompilePlanStep::CompileFromOutput(0)],
        })
    }
}
