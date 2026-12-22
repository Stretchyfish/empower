use super::PortId;

pub mod node_kind;
pub use node_kind::NodeKind;

mod settings_kind;
pub use settings_kind::{RichTextMode, SettingsKind};

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Node {
    pub position: egui::Pos2,
    pub input_port_ids: Vec<PortId>,
    pub output_port_ids: Vec<PortId>,
    pub kind: Box<dyn NodeKind>,
}

impl Node {
    pub fn new(
        position: egui::Pos2,
        input_port_ids: Vec<PortId>,
        output_port_ids: Vec<PortId>,
        kind: Box<dyn NodeKind>,
    ) -> Self {
        Self {
            position,
            input_port_ids,
            output_port_ids,
            kind,
        }
    }
}
