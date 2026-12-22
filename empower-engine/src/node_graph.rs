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

/// Identifies a node within a single graph. Port IDs are a separate namespace.
///
/// ```compile_fail,E0308
/// use empower_engine::node_graph::NodeGraph;
/// let mut graph = NodeGraph::new_entry_graph();
/// let port_id = graph.nodes[&graph.start_node_id].output_port_ids[0];
/// graph.remove_node(&port_id);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(i32);

impl NodeId {
    /// Wraps an existing ID without allocating or checking graph membership.
    pub const fn from_raw(id: i32) -> Self {
        Self(id)
    }
}

impl std::fmt::Display for NodeId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Identifies a port within a single graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PortId(i32);

impl PortId {
    /// Wraps an existing ID without allocating or checking graph membership.
    pub const fn from_raw(id: i32) -> Self {
        Self(id)
    }
}

impl std::fmt::Display for PortId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Each graph allocates node and port IDs independently, starting at one.
/// IDs survive saving and loading, and deleting an item never frees its ID.
#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "StoredNodeGraph")]
pub struct NodeGraph {
    pub name: String,
    pub start_node_id: NodeId,
    pub end_node_id: Option<NodeId>,

    next_node_id: NodeId,
    next_port_id: PortId,
    pub nodes: HashMap<NodeId, Node>,
    pub ports: HashMap<PortId, Port>,

    pub connections_in: HashMap<PortId, PortId>, // inputs -> outputs
    pub connections_out: HashMap<PortId, HashSet<PortId>>, // outputs -> inputs

    pub variables: VariableTable,
}

// Validate counters on every deserialization path, including graphs embedded in loaded assets.
#[derive(Deserialize)]
struct StoredNodeGraph {
    name: String,
    start_node_id: NodeId,
    end_node_id: Option<NodeId>,
    next_node_id: NodeId,
    next_port_id: PortId,
    nodes: HashMap<NodeId, Node>,
    ports: HashMap<PortId, Port>,
    connections_in: HashMap<PortId, PortId>,
    connections_out: HashMap<PortId, HashSet<PortId>>,
    #[serde(default)]
    variables: VariableTable,
}

impl TryFrom<StoredNodeGraph> for NodeGraph {
    type Error = &'static str;

    fn try_from(graph: StoredNodeGraph) -> Result<Self, Self::Error> {
        if !(1..i32::MAX).contains(&graph.next_node_id.0)
            || graph.nodes.keys().any(|id| *id >= graph.next_node_id)
        {
            return Err("Invalid or exhausted next node ID");
        }
        if !(1..i32::MAX).contains(&graph.next_port_id.0)
            || graph.ports.keys().any(|id| *id >= graph.next_port_id)
        {
            return Err("Invalid or exhausted next port ID");
        }
        Ok(Self {
            name: graph.name,
            start_node_id: graph.start_node_id,
            end_node_id: graph.end_node_id,
            next_node_id: graph.next_node_id,
            next_port_id: graph.next_port_id,
            nodes: graph.nodes,
            ports: graph.ports,
            connections_in: graph.connections_in,
            connections_out: graph.connections_out,
            variables: graph.variables,
        })
    }
}

impl NodeGraph {
    pub fn new(name: &str) -> Self {
        Self::with_start_node(name, StartNode, None)
    }

    fn with_start_node(
        name: &str,
        start_node: impl NodeKind + 'static,
        position: Option<egui::Pos2>,
    ) -> Self {
        let first_node_id = NodeId(1);
        let mut graph = Self {
            name: name.to_string(),
            start_node_id: first_node_id,
            end_node_id: None,
            next_node_id: first_node_id,
            next_port_id: PortId(1),
            nodes: HashMap::new(),
            ports: HashMap::new(),
            connections_out: HashMap::new(),
            connections_in: HashMap::new(),
            variables: VariableTable::new(),
        };
        graph.add_node(start_node, position);
        graph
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
        let mut node_graph =
            Self::with_start_node(name, InputsNode::new(), Some(egui::pos2(-1480.0, -120.0)));
        let outputs_handle =
            node_graph.add_node(OutputsNode::new(), Some(egui::pos2(960.0, -120.0)));

        node_graph.end_node_id = Some(outputs_handle.node_id);

        node_graph
    }

    pub fn is_entry_graph(&self) -> bool {
        self.nodes
            .get(&self.start_node_id)
            .is_some_and(|node| node.kind.as_any().is::<StartNode>())
    }

    pub fn is_protected_node(&self, node_id: &NodeId) -> bool {
        *node_id == self.start_node_id || self.end_node_id == Some(*node_id)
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

        let node_id = self.allocate_node_id();

        let input_port_ids = self.add_ports(&node_id, input_port_definitions);
        let output_port_ids = self.add_ports(&node_id, output_port_definitions);

        let new_node = Node::new(
            position.unwrap_or_default(),
            input_port_ids.clone(),
            output_port_ids.clone(),
            node_kind,
        );

        self.nodes.insert(node_id, new_node);

        NodeHandle {
            node_id,
            input_port_ids,
            output_port_ids,
        }
    }

    pub fn get_node_handle(&self, node_id: NodeId) -> NodeHandle {
        let node = self.nodes.get(&node_id).unwrap(); // @TODO, add a propper check here

        NodeHandle {
            node_id,
            input_port_ids: node.input_port_ids.clone(),
            output_port_ids: node.output_port_ids.clone(),
        }
    }

    pub fn create_node_copy(&mut self, node_id: &NodeId) -> NodeId {
        // @TODO, this whole function needs a second look

        let mut cloned_node = self
            .nodes
            .get(node_id)
            .expect("ERROR in create_node_copy, asked to get node with incorrect ID")
            .clone();

        let new_node_id = self.allocate_node_id();

        // @TODO, consider finding a way of utilizing the create input and output port function here
        let mut new_input_port_ids = Vec::with_capacity(cloned_node.input_port_ids.len());
        for input_port_id in &cloned_node.input_port_ids {
            let mut input_port_copy = self
                .ports
                .get(input_port_id)
                .expect("Missing input port when copying node")
                .clone();
            let new_copied_input_port_id = self.allocate_port_id();
            input_port_copy.id = new_copied_input_port_id;
            input_port_copy.node_id = new_node_id;

            new_input_port_ids.push(input_port_copy.id);
            self.ports.insert(input_port_copy.id, input_port_copy);

            if self.connections_in.contains_key(input_port_id) {
                let connection = *self.connections_in.get(input_port_id).unwrap();
                let add_connection_result =
                    self.add_connection(&connection, &new_copied_input_port_id);

                if add_connection_result.is_err() {
                    println!("{:?}", "failed to transfer connection to new port");
                }
            }
        }

        let mut new_output_port_ids = Vec::with_capacity(cloned_node.output_port_ids.len());
        for output_port_id in &cloned_node.output_port_ids {
            let mut output_port_copy = self
                .ports
                .get(output_port_id)
                .expect("Missing output port when copying node")
                .clone();
            output_port_copy.id = self.allocate_port_id();
            output_port_copy.node_id = new_node_id;

            new_output_port_ids.push(output_port_copy.id);
            self.ports.insert(output_port_copy.id, output_port_copy);
        }

        cloned_node.input_port_ids = new_input_port_ids.clone();
        cloned_node.output_port_ids = new_output_port_ids.clone();

        self.nodes.insert(new_node_id, cloned_node);

        new_node_id
    }

    pub fn refresh_node(&mut self, node_id: &NodeId) {
        self.refresh_node_internal(node_id, true);
    }

    fn refresh_node_internal(
        &mut self,
        node_id: &NodeId,
        disconnect_incompatible: bool,
    ) -> Vec<PortId> {
        let (
            existing_input_ids,
            existing_output_ids,
            new_input_definitions,
            new_output_definitions,
        ) = {
            let node = self.nodes.get(node_id).unwrap();
            (
                node.input_port_ids.clone(),
                node.output_port_ids.clone(),
                node.kind.input_port_definitions(),
                node.kind.output_port_definitions(),
            )
        };

        let (final_input_ids, removed_input_ids, retyped_input_ids) = self.reconcile_ports(
            *node_id,
            &existing_input_ids,
            new_input_definitions,
            disconnect_incompatible,
        );
        let (final_output_ids, removed_output_ids, retyped_output_ids) = self.reconcile_ports(
            *node_id,
            &existing_output_ids,
            new_output_definitions,
            disconnect_incompatible,
        );

        let node = self.nodes.get_mut(node_id).unwrap();
        node.input_port_ids = final_input_ids;
        node.output_port_ids = final_output_ids;

        for port_id in removed_input_ids {
            self.ports.remove(&port_id);
            self.remove_connection(&port_id);
        }

        for port_id in removed_output_ids {
            self.ports.remove(&port_id);
            if let Some(input_port_ids) = self.connections_out.get(&port_id).cloned() {
                for input_port_id in input_port_ids {
                    self.remove_connection(&input_port_id);
                }
            }
        }

        let mut retyped_port_ids = retyped_input_ids;
        retyped_port_ids.extend(retyped_output_ids);
        retyped_port_ids
    }

    fn reconcile_ports(
        &mut self,
        node_id: NodeId,
        existing_ids: &[PortId],
        new_definitions: Vec<PortDefinition>,
        disconnect_incompatible: bool,
    ) -> (Vec<PortId>, Vec<PortId>, Vec<PortId>) {
        struct IndexedPort {
            slot_index: usize,
            port_id: PortId,
            port: Port,
        }

        let mut unmatched: Vec<IndexedPort> = existing_ids
            .iter()
            .enumerate()
            .filter_map(|(slot_index, port_id)| {
                self.ports.get(port_id).cloned().map(|port| IndexedPort {
                    slot_index,
                    port_id: *port_id,
                    port,
                })
            })
            .collect();

        let mut resolved: Vec<Option<PortId>> = vec![None; new_definitions.len()];
        let mut remaining_after_exact_slot: Vec<(usize, PortDefinition)> = Vec::new();
        let mut retyped_ids: Vec<PortId> = Vec::new();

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
                    node_id,
                    existing.port_id,
                    &existing.port,
                    definition,
                    disconnect_incompatible,
                ) {
                    retyped_ids.push(existing.port_id);
                }
                resolved[slot_index] = Some(existing.port_id);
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
                    node_id,
                    existing.port_id,
                    &existing.port,
                    definition,
                    disconnect_incompatible,
                ) {
                    retyped_ids.push(existing.port_id);
                }
                resolved[slot_index] = Some(existing.port_id);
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
                node_id,
                existing.port_id,
                &existing.port,
                definition,
                disconnect_incompatible,
            ) {
                retyped_ids.push(existing.port_id);
            }
            resolved[slot_index] = Some(existing.port_id);
        }

        for (slot_index, definition) in unmatched_definitions {
            let new_port_id = self.allocate_port_id();
            self.ports
                .insert(new_port_id, Port::new(new_port_id, node_id, definition));
            resolved[slot_index] = Some(new_port_id);
        }

        let final_ids = resolved.into_iter().flatten().collect();
        let removed_ids = unmatched
            .into_iter()
            .map(|existing| existing.port_id)
            .collect();
        (final_ids, removed_ids, retyped_ids)
    }

    fn update_reconciled_port(
        &mut self,
        node_id: NodeId,
        port_id: PortId,
        existing_port: &Port,
        definition: PortDefinition,
        disconnect_incompatible: bool,
    ) -> bool {
        if existing_port.compatible_types != definition.compatible_types {
            let replacement = Port::new(port_id, node_id, definition);
            self.ports.insert(port_id, replacement);
            if disconnect_incompatible {
                self.disconnect_incompatible_connections(port_id);
            }
            true
        } else {
            if let Some(port) = self.ports.get_mut(&port_id) {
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

    fn disconnect_incompatible_connections(&mut self, port_id: PortId) {
        let Some(port) = self.ports.get(&port_id).cloned() else {
            return;
        };

        if let Some(&from_port_id) = self.connections_in.get(&port_id) {
            let compatible = self
                .ports
                .get(&from_port_id)
                .is_some_and(|from_port| from_port.compatible_with(&port));
            if !compatible {
                self.remove_connection(&port_id);
            }
        }

        if let Some(to_port_ids) = self.connections_out.get(&port_id).cloned() {
            for to_port_id in to_port_ids {
                let compatible = self
                    .ports
                    .get(&to_port_id)
                    .is_some_and(|to_port| port.compatible_with(to_port));
                if !compatible {
                    self.remove_connection(&to_port_id);
                }
            }
        }
    }

    pub fn remove_node(&mut self, node_id: &NodeId) -> bool {
        if self.is_protected_node(node_id) || !self.nodes.contains_key(node_id) {
            return false;
        }

        let (input_port_ids, output_port_ids) = {
            let node = self.nodes.get(node_id).unwrap();
            (node.input_port_ids.clone(), node.output_port_ids.clone())
        };

        self.nodes.remove(node_id);

        for input_port_id in input_port_ids {
            self.ports.remove(&input_port_id);
            self.remove_connection(&input_port_id);
        }

        for output_port_id in output_port_ids {
            self.ports.remove(&output_port_id);

            if self.connections_out.contains_key(&output_port_id)
            // @TODO, this approach is not great, but works for now
            {
                for input_port_id in self.connections_out.get(&output_port_id).unwrap().clone() {
                    self.remove_connection(&input_port_id);
                }
            }
        }

        true
    }

    fn add_ports(
        &mut self,
        node_id: &NodeId,
        port_definitions: Vec<PortDefinition>,
    ) -> Vec<PortId> {
        let mut new_port_ids = Vec::with_capacity(port_definitions.len());
        for port_definition in port_definitions {
            let new_port_id = self.allocate_port_id();
            let new_port = Port::new(new_port_id, *node_id, port_definition);
            self.ports.insert(new_port_id, new_port);

            new_port_ids.push(new_port_id);
        }

        new_port_ids
    }

    pub fn add_connection(
        &mut self,
        from_port_id: &PortId,
        to_port_id: &PortId,
    ) -> Result<(), &'static str> {
        if from_port_id == to_port_id {
            return Err("cannot connect to self");
        }

        let from_port = self.ports.get(from_port_id).unwrap(); // This is slightly dangerous, but with the current editor implementation it should be safe (maybe revise in the future though)
        let to_port = self.ports.get(to_port_id).unwrap();

        if !from_port.compatible_with(to_port) {
            return Err("ports not compatible");
        }

        self.connections_in.insert(*to_port_id, *from_port_id); // The ports are switched upon insert as output ports has an 1:N relation and inputs have a 1:1 relation to other ports, the order is then reversed during compilation.
        self.connections_out
            .entry(*from_port_id)
            .or_default()
            .insert(*to_port_id);

        Ok(())
    }

    pub fn remove_connection(&mut self, to_port_id: &PortId) -> Option<PortId> {
        if !self.connections_in.contains_key(to_port_id) {
            return None;
        }

        let from_port_id = self.connections_in.remove(to_port_id).unwrap();

        let remove_connection_out = {
            let to_port_ids = self.connections_out.get_mut(&from_port_id).unwrap();
            to_port_ids.remove(to_port_id);

            to_port_ids.is_empty()
        };

        if remove_connection_out {
            self.connections_out.remove(&from_port_id);
        }

        Some(from_port_id)
    }

    pub fn contains_connection(&mut self, to_port_id: &PortId) -> bool {
        self.connections_in.contains_key(to_port_id) // We don't need to check both connections, as they should be macthing
    }

    fn allocate_node_id(&mut self) -> NodeId {
        let id = self.next_node_id;
        self.next_node_id = NodeId(id.0.checked_add(1).expect("Node ID space exhausted"));
        id
    }

    fn allocate_port_id(&mut self) -> PortId {
        let id = self.next_port_id;
        self.next_port_id = PortId(id.0.checked_add(1).expect("Port ID space exhausted"));
        id
    }

    pub fn get_node_input_output(
        &self,
        node_id: NodeId,
    ) -> Option<(&Node, Vec<&Port>, Vec<&Port>)> {
        let node = self.nodes.get(&node_id).unwrap();
        let mut inputs = Vec::new();
        let mut ouptuts = Vec::new();

        for port_id in &node.input_port_ids {
            let port = self.ports.get(port_id).unwrap();
            inputs.push(port);
        }

        for port_id in &node.output_port_ids {
            let port = self.ports.get(port_id).unwrap();
            ouptuts.push(port);
        }

        Some((node, inputs, ouptuts))
    }

    pub fn get_node_input_ports(&self, node_id: NodeId) -> Vec<Port> {
        let node = self.nodes.get(&node_id).unwrap();
        let mut inputs = Vec::new();

        for port_id in &node.input_port_ids {
            let port = self.ports.get(port_id).unwrap().clone();
            inputs.push(port);
        }

        inputs
    }

    pub fn get_node_output_ports(&self, node_id: NodeId) -> Vec<Port> {
        let node = self.nodes.get(&node_id).unwrap();
        let mut outputs = Vec::new();

        for port_id in &node.output_port_ids {
            let port = self.ports.get(port_id).unwrap().clone();
            outputs.push(port);
        }

        outputs
    }

    pub fn set_port_value(&mut self, port_id: PortId, value: Value) -> Result<(), String> {
        let port = self.ports.get_mut(&port_id);

        if port.is_none() {
            return Err(format!(
                "node graph doesn't contain port {}, when setting port value",
                port_id
            ));
        }

        let port = port.unwrap();

        // @TODO, add a check if the values are also compatible?

        port.value = Some(value);

        Ok(())
    }

    pub fn get_connected_exec_nodes(&self, node_id: NodeId) -> Vec<NodeId> {
        let node = self.nodes.get(&node_id).unwrap();

        if node.output_port_ids.is_empty() {
            return Vec::new();
        }

        let exec_port = self.ports.get(&node.output_port_ids[0]).unwrap();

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
    ) -> Vec<PortId> {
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

    pub fn remove_local_variable(&mut self, variable_id: VariableId) -> Vec<PortId> {
        if self.variables.remove(variable_id).is_none() {
            return Vec::new();
        }
        self.sync_variable_nodes()
    }

    pub fn sync_variable_node(&mut self, node_id: NodeId) -> Vec<PortId> {
        let (stale_ports, retyped_ports) = self.sync_variable_node_internal(node_id, true);
        let _ = retyped_ports;
        stale_ports
    }

    pub fn sync_variable_nodes(&mut self) -> Vec<PortId> {
        let node_ids: Vec<NodeId> = self.nodes.keys().copied().collect();
        let mut stale_port_ids = Vec::new();
        let mut retyped_port_ids = Vec::new();

        // Update all variable nodes' port types before validating connections so wires between
        // two nodes referencing the same retyped variable stay connected.
        for node_id in node_ids {
            let (stale, retyped) = self.sync_variable_node_internal(node_id, false);
            stale_port_ids.extend(stale);
            retyped_port_ids.extend(retyped);
        }

        for port_id in retyped_port_ids {
            self.disconnect_incompatible_connections(port_id);
        }

        stale_port_ids
    }

    fn sync_variable_node_internal(
        &mut self,
        node_id: NodeId,
        disconnect_incompatible: bool,
    ) -> (Vec<PortId>, Vec<PortId>) {
        let Some(node) = self.nodes.get_mut(&node_id) else {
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
            let node = self.nodes.get(&node_id).unwrap();
            (
                node.kind.input_port_definitions(),
                node.kind.output_port_definitions(),
                node.input_port_ids.clone(),
                node.output_port_ids.clone(),
            )
        };

        let inputs_match = current_inputs.len() == expected_inputs.len()
            && current_inputs
                .iter()
                .zip(&expected_inputs)
                .all(|(port_id, definition)| {
                    self.ports
                        .get(port_id)
                        .is_some_and(|port| port.matches_definition(definition))
                });
        let outputs_match = current_outputs.len() == expected_outputs.len()
            && current_outputs
                .iter()
                .zip(&expected_outputs)
                .all(|(port_id, definition)| {
                    self.ports
                        .get(port_id)
                        .is_some_and(|port| port.matches_definition(definition))
                });

        if inputs_match && outputs_match {
            return (Vec::new(), Vec::new());
        }

        let mut old_port_ids = current_inputs;
        old_port_ids.extend(current_outputs);
        let retyped_ports = self.refresh_node_internal(&node_id, disconnect_incompatible);
        (old_port_ids, retyped_ports)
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
