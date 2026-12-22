use std::collections::HashMap;

use crate::{assets::AssetId, compiler::InstructionAddress, node_graph::NodeId};

pub type InstructionGraphTraces = HashMap<InstructionAddress, NodeId>;
pub type InstructionTraces = HashMap<AssetId, InstructionGraphTraces>;

#[derive(Clone)]
pub struct CompileMeta {
    pub trace: InstructionTraces,
}

impl CompileMeta {
    pub fn new() -> Self {
        Self {
            trace: HashMap::new(),
        }
    }
}

impl Default for CompileMeta {
    fn default() -> Self {
        Self::new()
    }
}
