use serde::{Deserialize, Serialize};

use super::NodeKind;
use crate::{
    assets::{AssetId, AssetKind, Assets},
    compiler::{CompilePlan, CompilePlanStep, CompiledInput, Instruction, RegisterAddress},
    node_graph::{
        NodeGraph,
        node::SettingsKind,
        port::{PortDefinition, PortDirection},
    },
    project::ProjectState,
};

#[derive(Serialize, Deserialize, Clone)]
pub struct SubGraphNode {
    pub graph_asset_id: Option<AssetId>,

    graph_start_node_output_port_definitions: Vec<PortDefinition>, // The output and input nodes are switched here due to the nature of the start en end node
    graph_end_node_input_port_definitions: Vec<PortDefinition>,
}

impl SubGraphNode {
    pub fn new() -> Self {
        Self {
            graph_asset_id: None,

            graph_start_node_output_port_definitions: Vec::new(),
            graph_end_node_input_port_definitions: Vec::new(),
        }
    }

    pub fn from(graph_id: AssetId, graph: &NodeGraph) -> Self {
        let start_node_output_ports = graph.get_node_output_ports(graph.start_node_key);

        let end_node_input_ports = if let Some(end_node_key) = graph.end_node_key {
            graph.get_node_input_ports(end_node_key)
        } else {
            Vec::new()
        };

        let start_node_output_definitions: Vec<PortDefinition> = start_node_output_ports
            .iter()
            .map(|i| {
                let mut port_definition = i.to_port_definitions();
                port_definition.direction = PortDirection::Input;
                port_definition
            })
            .collect();

        let mut end_node_input_definitions: Vec<PortDefinition> = Vec::new();
        if graph.end_node_key.is_some() {
            // Subgraphs always expose a completion trigger on SubGraphNode, fired automatically
            // once the subgraph finishes executing and evaluates its OutputsNode.
            end_node_input_definitions.push(PortDefinition::new_output_execution_port(""));
        }
        end_node_input_definitions.extend(end_node_input_ports.iter().filter_map(|port| {
            if port.kind == crate::node_graph::port::PortKind::Execution {
                return None;
            }
            let mut port_definition = port.to_port_definitions();
            port_definition.direction = PortDirection::Output;
            Some(port_definition)
        }));

        Self {
            graph_asset_id: Some(graph_id),

            graph_start_node_output_port_definitions: start_node_output_definitions,
            graph_end_node_input_port_definitions: end_node_input_definitions,
        }
    }
}

impl Default for SubGraphNode {
    fn default() -> Self {
        Self::new()
    }
}

#[typetag::serde]
impl NodeKind for SubGraphNode {
    fn name(&self) -> &str {
        "sub graph"
    }

    fn settings(&mut self) -> Vec<SettingsKind<'_>> {
        let graph_id = self.graph_asset_id;
        let mut settings = vec![SettingsKind::Asset {
            label: "graph",
            value: &mut self.graph_asset_id,
            kind: AssetKind::NodeGraph,
        }];

        if let Some(graph_id) = graph_id {
            settings.push(SettingsKind::OpenGraph { graph_id });
        }

        settings
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        self.graph_start_node_output_port_definitions.clone()
    }

    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        self.graph_end_node_input_port_definitions.clone()
    }
    fn compile(
        &self,
        inputs: &[CompiledInput],
        output_register_addresses: &[RegisterAddress],
        assets: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        let Some(graph_id) = self.graph_asset_id else {
            return Ok(CompilePlan { steps: Vec::new() });
        };

        let Some(target_graph) = assets.get_node_graph(&graph_id) else {
            return Err(format!(
                "SubGraph target graph '{}' was not found",
                graph_id
            ));
        };

        let expected_inputs: Vec<_> = target_graph
            .get_node_output_ports(target_graph.start_node_key)
            .into_iter()
            .filter(|port| port.kind == crate::node_graph::port::PortKind::Data)
            .collect();
        if inputs.len() != expected_inputs.len() {
            return Err(format!(
                "SubGraph '{}' input port count mismatch: expected {}, got {}",
                target_graph.name,
                expected_inputs.len(),
                inputs.len()
            ));
        }

        let cached_input_definitions: Vec<_> = self
            .graph_start_node_output_port_definitions
            .iter()
            .filter(|port| port.kind == crate::node_graph::port::PortKind::Data)
            .collect();
        for (expected, cached) in expected_inputs.iter().zip(cached_input_definitions.iter()) {
            if expected.compatible_types != cached.compatible_types {
                return Err(format!(
                    "SubGraph '{}' input port '{}' type mismatch with target graph",
                    target_graph.name, expected.name
                ));
            }
        }

        let expected_outputs: Vec<_> = target_graph
            .end_node_key
            .map(|end_node_key| {
                target_graph
                    .get_node_input_ports(end_node_key)
                    .into_iter()
                    .filter(|port| port.kind == crate::node_graph::port::PortKind::Data)
                    .collect()
            })
            .unwrap_or_default();
        if output_register_addresses.len() != expected_outputs.len() {
            return Err(format!(
                "SubGraph '{}' output port count mismatch: expected {}, got {}",
                target_graph.name,
                expected_outputs.len(),
                output_register_addresses.len()
            ));
        }

        let cached_output_definitions: Vec<_> = self
            .graph_end_node_input_port_definitions
            .iter()
            .filter(|port| port.kind == crate::node_graph::port::PortKind::Data)
            .collect();
        for (expected, cached) in expected_outputs
            .iter()
            .zip(cached_output_definitions.iter())
        {
            if expected.compatible_types != cached.compatible_types {
                return Err(format!(
                    "SubGraph '{}' output port '{}' type mismatch with target graph",
                    target_graph.name, expected.name
                ));
            }
        }

        let mut steps = vec![
            CompilePlanStep::QueueGraph(graph_id),
            CompilePlanStep::Emit(Instruction::CallGraph {
                graph_id,
                input_registers: inputs.iter().map(|input| input.register).collect(),
                output_registers: output_register_addresses.to_vec(),
            }),
        ];

        if self
            .graph_end_node_input_port_definitions
            .first()
            .is_some_and(|port| port.kind == crate::node_graph::port::PortKind::Execution)
        {
            steps.push(CompilePlanStep::CompileFromOutput(0));
        }

        Ok(CompilePlan { steps })
    }
}
