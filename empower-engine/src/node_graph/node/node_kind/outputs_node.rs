use serde::{Deserialize, Serialize};

use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompilePlanStep, CompiledInput, Instruction, RegisterAddress},
    node_graph::{
        node::SettingsKind,
        port::{PortDefinition, PortDirection},
    },
    project::ProjectState,
    value::ValueType,
};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct OutputsNode {
    pub ports: Vec<PortDefinition>,
}

impl OutputsNode {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_data_port(&mut self, name: impl Into<String>, value_type: ValueType) {
        self.ports.push(PortDefinition::new_input_data_port(
            name.into(),
            vec![value_type],
        ));
    }
}

#[typetag::serde]
impl NodeKind for OutputsNode {
    fn name(&self) -> &str {
        "outputs"
    }

    fn settings(&mut self) -> Vec<SettingsKind<'_>> {
        vec![SettingsKind::PortList {
            add_label: "+ add output",
            direction: PortDirection::Input,
            port_start_index: 1,
            ports: &mut self.ports,
        }]
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        let mut definitions = Vec::with_capacity(1 + self.ports.len());
        definitions.push(PortDefinition::new_input_execution_port(""));
        definitions.extend(self.ports.iter().cloned());
        definitions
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
        Ok(CompilePlan {
            steps: vec![CompilePlanStep::Emit(Instruction::ReturnOutputs(
                inputs.iter().map(|input| input.register).collect(),
            ))],
        })
    }
}
