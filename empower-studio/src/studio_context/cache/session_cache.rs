use std::collections::HashMap;

use crate::docking_space::viewport::graph_viewport::EditablePortValue;
use empower_engine::node_graph::{NodeAddress, NodeGraphKey};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeNodeError {
    pub node_address: Option<NodeAddress>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalEntry {
    Output(String),
    Error(String),
}

#[derive(Clone, Default)]
pub struct SessionCache {
    pub cached_port_positions: HashMap<NodeGraphKey, egui::Pos2>,
    pub cached_editable_port_value: HashMap<NodeGraphKey, EditablePortValue>,
    pub instruction_highlighted_nodes: Option<NodeAddress>,
    pub debug_highlighted_nodes: Vec<NodeAddress>,
    pub runtime_error: Option<RuntimeNodeError>,
    pub outputs: Vec<TerminalEntry>,
}

impl SessionCache {
    pub fn new() -> Self {
        Self {
            cached_port_positions: HashMap::new(),
            cached_editable_port_value: HashMap::new(),
            instruction_highlighted_nodes: None,
            debug_highlighted_nodes: Vec::new(),
            runtime_error: None,
            outputs: Vec::new(),
        }
    }
}
