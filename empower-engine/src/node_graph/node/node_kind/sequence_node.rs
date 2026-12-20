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
};

#[derive(Clone, Serialize, Deserialize)]
pub struct SequenceNode {
    pub ports: Vec<PortDefinition>,
}

impl SequenceNode {
    pub fn new() -> Self {
        Self {
            ports: vec![
                PortDefinition::new_output_execution_port("step_1"),
                PortDefinition::new_output_execution_port("step_2"),
            ],
        }
    }

    pub fn add_step(&mut self, name: &str) {
        self.ports
            .push(PortDefinition::new_output_execution_port(name));
    }
}

impl Default for SequenceNode {
    fn default() -> Self {
        Self::new()
    }
}

#[typetag::serde]
impl NodeKind for SequenceNode {
    fn name(&self) -> &str {
        "sequence"
    }

    fn settings(&mut self) -> Vec<SettingsKind<'_>> {
        vec![SettingsKind::PortList {
            add_label: "+ add step",
            direction: PortDirection::Output,
            port_kind: PortKind::Execution,
            port_start_index: 0,
            ports: &mut self.ports,
        }]
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        vec![PortDefinition::new_input_execution_port("")]
    }

    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        self.ports.clone()
    }

    fn compile(
        &self,
        _: &[CompiledInput],
        _: &[RegisterAddress],
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        Ok(CompilePlan {
            steps: (0..self.ports.len())
                .map(CompilePlanStep::CompileFromOutput)
                .collect(),
        })
    }
}
