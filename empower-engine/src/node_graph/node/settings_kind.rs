use crate::{
    assets::{AssetId, AssetKind},
    node_graph::{
        port::{PortDefinition, PortDirection, PortKind},
        variable::VariableReference,
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RichTextMode {
    #[default]
    Plain,
    Math,
    Number,
}

pub enum SettingsKind<'a> {
    Text {
        label: &'a str,
        value: &'a mut String,
    },
    RichText {
        value: &'a mut String,
        mode: RichTextMode,
    },
    FilePath {
        label: &'a str,
        value: &'a mut String,
    },
    Integer {
        label: &'a str,
        value: &'a mut usize,
    },
    Slider {
        label: &'a str,
        value: &'a mut f32,
        min: f32,
        max: f32,
    },
    Choice {
        label: &'a str,
        value: &'a mut String,
        options: Vec<&'a str>,
    },
    Asset {
        label: &'a str,
        value: &'a mut Option<AssetId>,
        kind: AssetKind,
    },
    Variable {
        label: &'a str,
        value: &'a mut Option<VariableReference>,
    },
    OpenGraph {
        graph_id: AssetId,
    },
    PortList {
        add_label: &'a str,
        direction: PortDirection,
        port_kind: PortKind,
        port_start_index: usize,
        ports: &'a mut Vec<PortDefinition>,
    },
}

impl SettingsKind<'_> {
    pub fn height(&self) -> f32 {
        match self {
            SettingsKind::Text { .. } => 50.0,
            SettingsKind::RichText { .. } => 50.0,
            SettingsKind::FilePath { .. } => 50.0,
            SettingsKind::Integer { .. } => 50.0,
            SettingsKind::Slider { .. } => 50.0,
            SettingsKind::Choice { .. } => 50.0,
            SettingsKind::Asset { .. } => 50.0,
            SettingsKind::Variable { .. } => 50.0,
            SettingsKind::OpenGraph { .. } => 50.0,
            SettingsKind::PortList { .. } => 50.0,
        }
    }
}
