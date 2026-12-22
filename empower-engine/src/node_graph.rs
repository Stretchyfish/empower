use std::collections::{HashMap, HashSet};

pub mod node_address;
pub use node_address::NodeAddress;

pub mod node_handle;
pub use node_handle::NodeHandle;

pub mod node;
pub use node::Node;

pub mod port;
pub use port::Port;

pub mod variable;
use serde::{Deserialize, Serialize};
pub use variable::{
    VariableDefinition, VariableId, VariableReference, VariableScope, VariableTable,
};

use crate::{
    node_graph::{
        node::{
            NodeKind,
            node_kind::{GetVariableNode, InputsNode, OutputsNode, SetVariableNode, StartNode},
        },
        port::{PortDefinition, PortDirection},
    },
    value::{Value, ValueType},
};

pub type NodeGraphKey = i32;

#[derive(Clone, Serialize, Deserialize)]
pub struct NodeGraph {
    pub name: String,
    pub start_node_key: NodeGraphKey, // @TODO, add a const for start node key?
    pub end_node_key: Option<NodeGraphKey>,

    pub nodes: HashMap<NodeGraphKey, Node>,
    pub ports: HashMap<NodeGraphKey, Port>,

    pub connections_in: HashMap<NodeGraphKey, NodeGraphKey>, // inputs -> outputs
    pub connections_out: HashMap<NodeGraphKey, HashSet<NodeGraphKey>>, // outputs -> inputs

    #[serde(default)]
    pub variables: VariableTable,
}

impl NodeGraph {
    pub fn new(name: &str) -> Self {
        let mut node_graph = Self {
            name: name.to_string(),
            start_node_key: 1, // @TODO, make this some kind of const?
            end_node_key: None,

            nodes: HashMap::new(),
            ports: HashMap::new(),

            connections_out: HashMap::new(),
            connections_in: HashMap::new(),

            variables: VariableTable::new(),
        };

        let _ = node_graph.add_node(StartNode, None);

        node_graph
    }

    pub fn from_json(node_graph_json: &str) -> Result<NodeGraph, serde_json::Error> {
        serde_json::from_str(node_graph_json)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self).unwrap()
    }

    pub fn new_entry_graph() -> Self // @TODO, this function could probably be removed
    {
        NodeGraph::new("entry_graph")
    }

    pub fn new_sub_graph(name: &str) -> Self {
        let mut node_graph = Self {
            name: name.to_string(),
            start_node_key: 1,
            end_node_key: None,

            nodes: HashMap::new(),
            ports: HashMap::new(),

            connections_out: HashMap::new(),
            connections_in: HashMap::new(),

            variables: VariableTable::new(),
        };

        let inputs_handle =
            node_graph.add_node(InputsNode::new(), Some(egui::pos2(-1480.0, -120.0)));
        let outputs_handle =
            node_graph.add_node(OutputsNode::new(), Some(egui::pos2(960.0, -120.0)));

        node_graph.start_node_key = inputs_handle.node_key;
        node_graph.end_node_key = Some(outputs_handle.node_key);

        node_graph
    }

    pub fn is_entry_graph(&self) -> bool {
        self.nodes
            .get(&self.start_node_key)
            .is_some_and(|node| node.kind.as_any().is::<StartNode>())
    }

    pub fn is_protected_node(&self, node_key: &NodeGraphKey) -> bool {
        *node_key == self.start_node_key || self.end_node_key == Some(*node_key)
    }

    pub fn add_node<T: NodeKind + 'static>(
        &mut self,
        node_kind: T,
        position: Option<egui::Pos2>,
    ) -> NodeHandle {
        self.add_boxed_node(Box::new(node_kind), position)
    }

    pub fn add_boxed_node(
        &mut self,
        node_kind: Box<dyn NodeKind>,
        position: Option<egui::Pos2>,
    ) -> NodeHandle {
        let input_port_definitions = node_kind.input_port_definitions();
        let output_port_definitions = node_kind.output_port_definitions();

        let node_key = self.get_available_node_key();

        let input_port_keys = self.add_ports(&node_key, input_port_definitions);
        let output_port_keys = self.add_ports(&node_key, output_port_definitions);

        let new_node = Node::new(
            position.unwrap_or_default(),
            input_port_keys.clone(),
            output_port_keys.clone(),
            node_kind,
        );

        self.nodes.insert(node_key, new_node);

        NodeHandle {
            node_key,
            input_port_keys,
            output_port_keys,
        }
    }

    pub fn get_node_handle(&self, node_key: NodeGraphKey) -> NodeHandle {
        let node = self.nodes.get(&node_key).unwrap(); // @TODO, add a propper check here

        NodeHandle {
            node_key,
            input_port_keys: node.input_port_keys.clone(),
            output_port_keys: node.output_port_keys.clone(),
        }
    }

    pub fn create_node_copy(&mut self, node_key: &NodeGraphKey) -> NodeGraphKey {
        // @TODO, this whole function needs a second look

        let mut cloned_node = self
            .nodes
            .get(node_key)
            .expect("ERROR in create_node_copy, asked to get node with incorrect key")
            .clone();

        let new_node_key = self.get_available_node_key();

        // cloned_node.key = new_node_key;

        // @TODO, consider finding a way of utilizing the create input and output port function here
        let mut new_input_port_keys = Vec::with_capacity(cloned_node.input_port_keys.len());
        for input_port_key in &cloned_node.input_port_keys {
            let mut input_port_copy = self.ports.get(input_port_key).expect("ERROR in create_node_copy, requested to fetch input port with a key not in the input port list")
                                                                                .clone();
            let new_copied_input_port_key = self.get_available_port_key();
            input_port_copy.key = new_copied_input_port_key;
            input_port_copy.node_key = new_node_key;

            new_input_port_keys.push(input_port_copy.key);
            self.ports.insert(input_port_copy.key, input_port_copy);

            if self.connections_in.contains_key(input_port_key) {
                let connection = *self.connections_in.get(input_port_key).unwrap();
                let add_connection_result =
                    self.add_connection(&connection, &new_copied_input_port_key);

                if add_connection_result.is_err() {
                    println!("{:?}", "failed to transfer connection to new port");
                }
            }
        }

        let mut new_output_port_keys = Vec::with_capacity(cloned_node.output_port_keys.len());
        for output_port_key in &cloned_node.output_port_keys {
            let mut output_port_copy = self.ports.get(output_port_key).expect("ERROR in create_node_copy, requested to fetch output port with a key not in the output port list")
                                                                                    .clone();
            output_port_copy.key = self.get_available_port_key();
            output_port_copy.node_key = new_node_key;

            new_output_port_keys.push(output_port_copy.key);
            self.ports.insert(output_port_copy.key, output_port_copy);
        }

        cloned_node.input_port_keys = new_input_port_keys.clone();
        cloned_node.output_port_keys = new_output_port_keys.clone();

        self.nodes.insert(new_node_key, cloned_node);

        new_node_key
    }

    pub fn refresh_node(&mut self, node_key: &NodeGraphKey) {
        self.refresh_node_internal(node_key, true);
    }

    fn refresh_node_internal(
        &mut self,
        node_key: &NodeGraphKey,
        disconnect_incompatible: bool,
    ) -> Vec<NodeGraphKey> {
        let (
            existing_input_keys,
            existing_output_keys,
            new_input_definitions,
            new_output_definitions,
        ) = {
            let node = self.nodes.get(node_key).unwrap();
            (
                node.input_port_keys.clone(),
                node.output_port_keys.clone(),
                node.kind.input_port_definitions(),
                node.kind.output_port_definitions(),
            )
        };

        let (final_input_keys, removed_input_keys, retyped_input_keys) = self.reconcile_ports(
            *node_key,
            &existing_input_keys,
            new_input_definitions,
            disconnect_incompatible,
        );
        let (final_output_keys, removed_output_keys, retyped_output_keys) = self.reconcile_ports(
            *node_key,
            &existing_output_keys,
            new_output_definitions,
            disconnect_incompatible,
        );

        let node = self.nodes.get_mut(node_key).unwrap();
        node.input_port_keys = final_input_keys;
        node.output_port_keys = final_output_keys;

        for port_key in removed_input_keys {
            self.ports.remove(&port_key);
            self.remove_connection(&port_key);
        }

        for port_key in removed_output_keys {
            self.ports.remove(&port_key);
            if let Some(input_port_keys) = self.connections_out.get(&port_key).cloned() {
                for input_port_key in input_port_keys {
                    self.remove_connection(&input_port_key);
                }
            }
        }

        let mut retyped_port_keys = retyped_input_keys;
        retyped_port_keys.extend(retyped_output_keys);
        retyped_port_keys
    }

    fn reconcile_ports(
        &mut self,
        node_key: NodeGraphKey,
        existing_keys: &[NodeGraphKey],
        new_definitions: Vec<PortDefinition>,
        disconnect_incompatible: bool,
    ) -> (Vec<NodeGraphKey>, Vec<NodeGraphKey>, Vec<NodeGraphKey>) {
        struct IndexedPort {
            slot_index: usize,
            port_key: NodeGraphKey,
            port: Port,
        }

        let mut unmatched: Vec<IndexedPort> = existing_keys
            .iter()
            .enumerate()
            .filter_map(|(slot_index, key)| {
                self.ports.get(key).cloned().map(|port| IndexedPort {
                    slot_index,
                    port_key: *key,
                    port,
                })
            })
            .collect();

        let mut resolved: Vec<Option<NodeGraphKey>> = vec![None; new_definitions.len()];
        let mut remaining_after_exact_slot: Vec<(usize, PortDefinition)> = Vec::new();
        let mut retyped_keys: Vec<NodeGraphKey> = Vec::new();

        // Pass 1: Match ports that kept both their slot index and name so duplicate names
        // do not steal connections from unchanged slots.
        for (slot_index, definition) in new_definitions.into_iter().enumerate() {
            let matched_index = unmatched.iter().position(|existing| {
                existing.slot_index == slot_index
                    && existing.port.kind == definition.kind
                    && existing.port.direction == definition.direction
                    && existing.port.name == definition.name
            });

            if let Some(index) = matched_index {
                let existing = unmatched.remove(index);
                if self.update_reconciled_port(
                    node_key,
                    existing.port_key,
                    &existing.port,
                    definition,
                    disconnect_incompatible,
                ) {
                    retyped_keys.push(existing.port_key);
                }
                resolved[slot_index] = Some(existing.port_key);
            } else {
                remaining_after_exact_slot.push((slot_index, definition));
            }
        }

        // Pass 2: Match reordered ports by (kind, direction, name).
        let mut unmatched_definitions: Vec<(usize, PortDefinition)> = Vec::new();
        for (slot_index, definition) in remaining_after_exact_slot {
            let matched_index = unmatched.iter().position(|existing| {
                existing.port.kind == definition.kind
                    && existing.port.direction == definition.direction
                    && existing.port.name == definition.name
            });

            if let Some(index) = matched_index {
                let existing = unmatched.remove(index);
                if self.update_reconciled_port(
                    node_key,
                    existing.port_key,
                    &existing.port,
                    definition,
                    disconnect_incompatible,
                ) {
                    retyped_keys.push(existing.port_key);
                }
                resolved[slot_index] = Some(existing.port_key);
            } else {
                unmatched_definitions.push((slot_index, definition));
            }
        }

        // Pass 3: Preserve connections when a single port is renamed in place at the same slot
        // index with the same type signature.
        if unmatched_definitions.len() == 1
            && unmatched.len() == 1
            && unmatched[0].slot_index == unmatched_definitions[0].0
            && unmatched[0].port.kind == unmatched_definitions[0].1.kind
            && unmatched[0].port.direction == unmatched_definitions[0].1.direction
            && unmatched[0].port.compatible_types == unmatched_definitions[0].1.compatible_types
        {
            let existing = unmatched.remove(0);
            let (slot_index, definition) = unmatched_definitions.remove(0);
            if self.update_reconciled_port(
                node_key,
                existing.port_key,
                &existing.port,
                definition,
                disconnect_incompatible,
            ) {
                retyped_keys.push(existing.port_key);
            }
            resolved[slot_index] = Some(existing.port_key);
        }

        for (slot_index, definition) in unmatched_definitions {
            let new_port_key = self.get_available_port_key();
            self.ports
                .insert(new_port_key, Port::new(new_port_key, node_key, definition));
            resolved[slot_index] = Some(new_port_key);
        }

        let final_keys = resolved.into_iter().flatten().collect();
        let removed_keys = unmatched
            .into_iter()
            .map(|existing| existing.port_key)
            .collect();
        (final_keys, removed_keys, retyped_keys)
    }

    fn update_reconciled_port(
        &mut self,
        node_key: NodeGraphKey,
        port_key: NodeGraphKey,
        existing_port: &Port,
        definition: PortDefinition,
        disconnect_incompatible: bool,
    ) -> bool {
        if existing_port.compatible_types != definition.compatible_types {
            let replacement = Port::new(port_key, node_key, definition);
            self.ports.insert(port_key, replacement);
            if disconnect_incompatible {
                self.disconnect_incompatible_connections(port_key);
            }
            true
        } else {
            if let Some(port) = self.ports.get_mut(&port_key) {
                port.name = definition.name;
                if existing_port.direction == PortDirection::Output
                    && definition.default_value.is_some()
                    && existing_port.value != definition.default_value
                {
                    port.value = definition.default_value;
                }
            }
            false
        }
    }

    fn disconnect_incompatible_connections(&mut self, port_key: NodeGraphKey) {
        let Some(port) = self.ports.get(&port_key).cloned() else {
            return;
        };

        if let Some(&from_port_key) = self.connections_in.get(&port_key) {
            let compatible = self
                .ports
                .get(&from_port_key)
                .is_some_and(|from_port| from_port.compatible_with(&port));
            if !compatible {
                self.remove_connection(&port_key);
            }
        }

        if let Some(to_port_keys) = self.connections_out.get(&port_key).cloned() {
            for to_port_key in to_port_keys {
                let compatible = self
                    .ports
                    .get(&to_port_key)
                    .is_some_and(|to_port| port.compatible_with(to_port));
                if !compatible {
                    self.remove_connection(&to_port_key);
                }
            }
        }
    }

    pub fn remove_node(&mut self, node_key: &NodeGraphKey) -> bool {
        if self.is_protected_node(node_key) || !self.nodes.contains_key(node_key) {
            return false;
        }

        let (input_port_keys, output_port_keys) = {
            let node = self.nodes.get(node_key).unwrap();
            (node.input_port_keys.clone(), node.output_port_keys.clone())
        };

        self.nodes.remove(node_key);

        for input_port_key in input_port_keys {
            self.ports.remove(&input_port_key);
            self.remove_connection(&input_port_key);
        }

        for output_port_key in output_port_keys {
            self.ports.remove(&output_port_key);

            if self.connections_out.contains_key(&output_port_key)
            // @TODO, this approach is not great, but works for now
            {
                for input_port_key in self.connections_out.get(&output_port_key).unwrap().clone() {
                    self.remove_connection(&input_port_key);
                }
            }
        }

        true
    }

    fn add_ports(
        &mut self,
        node_key: &NodeGraphKey,
        port_definitions: Vec<PortDefinition>,
    ) -> Vec<NodeGraphKey> {
        let mut new_port_keys = Vec::with_capacity(port_definitions.len());
        for port_definition in port_definitions {
            let new_port_key = self.get_available_port_key();
            let new_port = Port::new(new_port_key, *node_key, port_definition);
            self.ports.insert(new_port_key, new_port);

            new_port_keys.push(new_port_key);
        }

        new_port_keys
    }

    pub fn add_connection(
        &mut self,
        from_port_key: &NodeGraphKey,
        to_port_key: &NodeGraphKey,
    ) -> Result<(), &'static str> {
        if from_port_key == to_port_key {
            return Err("cannot connect to self");
        }

        let from_port = self.ports.get(from_port_key).unwrap(); // This is slightly dangerous, but with the current editor implementation it should be safe (maybe revise in the future though)
        let to_port = self.ports.get(to_port_key).unwrap();

        if !from_port.compatible_with(to_port) {
            return Err("ports not compatible");
        }

        self.connections_in.insert(*to_port_key, *from_port_key); // The ports are switched upon insert as output ports has an 1:N relation and inputs have a 1:1 relation to other ports, the order is then reversed during compilation.
        self.connections_out
            .entry(*from_port_key)
            .or_default()
            .insert(*to_port_key);

        Ok(())
    }

    pub fn remove_connection(&mut self, to_port_key: &NodeGraphKey) -> Option<NodeGraphKey> {
        if !self.connections_in.contains_key(to_port_key) {
            return None;
        }

        let from_port_key = self.connections_in.remove(to_port_key).unwrap();

        let remove_connection_out = {
            let to_port_keys = self.connections_out.get_mut(&from_port_key).unwrap();
            to_port_keys.remove(to_port_key);

            to_port_keys.is_empty()
        };

        if remove_connection_out {
            self.connections_out.remove(&from_port_key);
        }

        Some(from_port_key)
    }

    pub fn contains_connection(&mut self, to_port_key: &NodeGraphKey) -> bool {
        self.connections_in.contains_key(to_port_key) // We don't need to check both connections, as they should be macthing
    }

    fn get_available_node_key(&self) -> NodeGraphKey {
        self.nodes.keys().max().unwrap_or(&0) + 1
    }

    fn get_available_port_key(&self) -> NodeGraphKey {
        self.ports.keys().max().unwrap_or(&0) + 1
    }

    pub fn get_node_input_output(
        &self,
        node_key: NodeGraphKey,
    ) -> Option<(&Node, Vec<&Port>, Vec<&Port>)> {
        let node = self.nodes.get(&node_key).unwrap();
        let mut inputs = Vec::new();
        let mut ouptuts = Vec::new();

        for port_key in &node.input_port_keys {
            let port = self.ports.get(port_key).unwrap();
            inputs.push(port);
        }

        for port_key in &node.output_port_keys {
            let port = self.ports.get(port_key).unwrap();
            ouptuts.push(port);
        }

        Some((node, inputs, ouptuts))
    }

    pub fn get_node_input_ports(&self, node_key: NodeGraphKey) -> Vec<Port> {
        let node = self.nodes.get(&node_key).unwrap();
        let mut inputs = Vec::new();

        for port_key in &node.input_port_keys {
            let port = self.ports.get(port_key).unwrap().clone();
            inputs.push(port);
        }

        inputs
    }

    pub fn get_node_output_ports(&self, node_key: NodeGraphKey) -> Vec<Port> {
        let node = self.nodes.get(&node_key).unwrap();
        let mut outputs = Vec::new();

        for port_key in &node.output_port_keys {
            let port = self.ports.get(port_key).unwrap().clone();
            outputs.push(port);
        }

        outputs
    }

    pub fn set_port_value(&mut self, port_key: NodeGraphKey, value: Value) -> Result<(), String> {
        let port = self.ports.get_mut(&port_key);

        if port.is_none() {
            return Err(format!(
                "node graph doesn't contain port {}, when setting port value",
                port_key
            ));
        }

        let port = port.unwrap();

        // @TODO, add a check if the values are also compatible?

        port.value = Some(value);

        Ok(())
    }

    pub fn get_connected_exec_nodes(&self, node_key: NodeGraphKey) -> Vec<NodeGraphKey> {
        let node = self.nodes.get(&node_key).unwrap();

        if node.output_port_keys.is_empty() {
            return Vec::new();
        }

        let exec_port = self.ports.get(&node.output_port_keys[0]).unwrap();

        match exec_port.kind {
            port::PortKind::Execution => {}
            port::PortKind::Data => {
                return Vec::new();
            }
        }

        Vec::new()
    }

    pub fn add_local_variable(
        &mut self,
        name: impl Into<String>,
        value_type: ValueType,
        default_value: Option<Value>,
    ) -> VariableId {
        self.variables.add(name, value_type, default_value)
    }

    pub fn rename_local_variable(
        &mut self,
        variable_id: VariableId,
        name: impl Into<String>,
    ) -> bool {
        self.variables.rename(variable_id, name)
    }

    pub fn set_local_variable_type(
        &mut self,
        variable_id: VariableId,
        value_type: ValueType,
    ) -> Vec<NodeGraphKey> {
        if !self.variables.set_type(variable_id, value_type) {
            return Vec::new();
        }
        self.sync_variable_nodes()
    }

    pub fn set_local_variable_default_value(
        &mut self,
        variable_id: VariableId,
        value: Value,
    ) -> Result<(), String> {
        self.variables.set_default_value(variable_id, value)
    }

    pub fn remove_local_variable(&mut self, variable_id: VariableId) -> Vec<NodeGraphKey> {
        if self.variables.remove(variable_id).is_none() {
            return Vec::new();
        }
        self.sync_variable_nodes()
    }

    pub fn sync_variable_node(&mut self, node_key: NodeGraphKey) -> Vec<NodeGraphKey> {
        let (stale_ports, retyped_ports) = self.sync_variable_node_internal(node_key, true);
        let _ = retyped_ports;
        stale_ports
    }

    pub fn sync_variable_nodes(&mut self) -> Vec<NodeGraphKey> {
        let node_keys: Vec<NodeGraphKey> = self.nodes.keys().copied().collect();
        let mut stale_port_keys = Vec::new();
        let mut retyped_port_keys = Vec::new();

        // Update all variable nodes' port types before validating connections so wires between
        // two nodes referencing the same retyped variable stay connected.
        for node_key in node_keys {
            let (stale, retyped) = self.sync_variable_node_internal(node_key, false);
            stale_port_keys.extend(stale);
            retyped_port_keys.extend(retyped);
        }

        for port_key in retyped_port_keys {
            self.disconnect_incompatible_connections(port_key);
        }

        stale_port_keys
    }

    fn sync_variable_node_internal(
        &mut self,
        node_key: NodeGraphKey,
        disconnect_incompatible: bool,
    ) -> (Vec<NodeGraphKey>, Vec<NodeGraphKey>) {
        let Some(node) = self.nodes.get_mut(&node_key) else {
            return (Vec::new(), Vec::new());
        };

        let is_variable_node = if let Some(get_node) =
            node.kind.as_any_mut().downcast_mut::<GetVariableNode>()
        {
            sync_variable_reference(
                &mut get_node.variable,
                &mut get_node.cached_value_type,
                &self.variables,
            );
            true
        } else if let Some(set_node) = node.kind.as_any_mut().downcast_mut::<SetVariableNode>() {
            sync_variable_reference(
                &mut set_node.variable,
                &mut set_node.cached_value_type,
                &self.variables,
            );
            true
        } else {
            false
        };

        if !is_variable_node {
            return (Vec::new(), Vec::new());
        }

        let (expected_inputs, expected_outputs, current_inputs, current_outputs) = {
            let node = self.nodes.get(&node_key).unwrap();
            (
                node.kind.input_port_definitions(),
                node.kind.output_port_definitions(),
                node.input_port_keys.clone(),
                node.output_port_keys.clone(),
            )
        };

        let inputs_match = current_inputs.len() == expected_inputs.len()
            && current_inputs
                .iter()
                .zip(&expected_inputs)
                .all(|(port_key, definition)| {
                    self.ports
                        .get(port_key)
                        .is_some_and(|port| port.matches_definition(definition))
                });
        let outputs_match = current_outputs.len() == expected_outputs.len()
            && current_outputs
                .iter()
                .zip(&expected_outputs)
                .all(|(port_key, definition)| {
                    self.ports
                        .get(port_key)
                        .is_some_and(|port| port.matches_definition(definition))
                });

        if inputs_match && outputs_match {
            return (Vec::new(), Vec::new());
        }

        let mut old_port_keys = current_inputs;
        old_port_keys.extend(current_outputs);
        let retyped_ports = self.refresh_node_internal(&node_key, disconnect_incompatible);
        (old_port_keys, retyped_ports)
    }
}

fn sync_variable_reference(
    variable: &mut Option<VariableReference>,
    cached_value_type: &mut Option<ValueType>,
    variables: &VariableTable,
) {
    match *variable {
        Some(VariableReference {
            scope: VariableScope::Local,
            variable_id,
        }) => {
            if let Some(definition) = variables.get(variable_id) {
                *cached_value_type = Some(definition.value_type);
            } else {
                *variable = None;
                *cached_value_type = None;
            }
        }
        None => {
            *cached_value_type = None;
        }
    }
}
