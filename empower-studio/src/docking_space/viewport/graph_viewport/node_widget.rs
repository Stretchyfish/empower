use std::collections::{HashMap, VecDeque};

use crate::docking_space::viewport::graph_viewport::area_select::AreaSelect;
use empower_engine::{
    assets::{AssetId, AssetMeta},
    node_graph::{NodeGraph, NodeGraphKey, Port},
};

use super::GraphViewportAction;

mod layout;
mod node_widget_body;
mod rich_text;
pub use layout::NodeLayout;
mod node_widget_ports;
pub use node_widget_ports::EditablePortValue;

const PORT_SIZE: egui::Vec2 = egui::Vec2 { x: 50.0, y: 50.0 };

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    node_key: &NodeGraphKey,
    current_graph_id: &AssetId,
    node_graph: &mut NodeGraph,
    graph_viewport_title: &String,
    graph_viewport_actions: &mut VecDeque<GraphViewportAction>,
    area_select: &mut Option<AreaSelect>,
    cached_port_positions: &mut HashMap<NodeGraphKey, egui::Pos2>,
    cached_editable_port_values: &mut HashMap<NodeGraphKey, EditablePortValue>,
    asset_meta: &HashMap<AssetId, AssetMeta>,
    developer_mode: &bool,
    layout: &NodeLayout,
    active_drag_port: Option<&Port>,
) {
    let node = node_graph.nodes.get_mut(node_key).unwrap();

    node_widget_body::show(
        ui,
        node_key,
        current_graph_id,
        node,
        graph_viewport_title,
        graph_viewport_actions,
        area_select,
        layout,
        asset_meta,
        developer_mode,
    );

    let node_position = node.position;
    let input_port_keys = node.input_port_keys.clone();
    let output_port_keys = node.output_port_keys.clone();

    for (input_port_index, input_port_key) in input_port_keys.iter().enumerate() {
        let connected_output_port = node_graph
            .connections_in
            .get(input_port_key)
            .and_then(|from_port_key| node_graph.ports.get(from_port_key));
        let port_has_connection = connected_output_port.is_some();
        let connected_value_type =
            connected_output_port.and_then(|from_port| from_port.compatible_types.first().copied());

        let input_port = node_graph.ports.get(input_port_key).unwrap();
        node_widget_ports::show(
            ui,
            &node_position,
            input_port_key,
            input_port,
            input_port_index,
            &port_has_connection,
            connected_value_type,
            active_drag_port,
            &String::from(graph_viewport_title),
            graph_viewport_actions,
            layout,
            cached_port_positions,
            cached_editable_port_values,
            developer_mode,
        );
    }

    for (output_port_index, output_port_key) in output_port_keys.iter().enumerate() {
        let output_port = node_graph.ports.get(output_port_key).unwrap();
        node_widget_ports::show(
            ui,
            &node_position,
            output_port_key,
            output_port,
            output_port_index,
            &false,
            None,
            active_drag_port,
            &String::from(graph_viewport_title),
            graph_viewport_actions,
            layout,
            cached_port_positions,
            cached_editable_port_values,
            developer_mode,
        );
    }
}

pub fn highlight(
    ui: &mut egui::Ui,
    node_key: &NodeGraphKey,
    node_graph: &NodeGraph,
    color: egui::Color32,
    layout: &NodeLayout,
) {
    let node = node_graph.nodes.get(node_key).unwrap();
    let node_rect = egui::Rect::from_min_size(node.position, layout.size);

    let node_body_outline_margin = egui::Vec2 { x: 10.0, y: 10.0 };
    let node_outline_rect = node_rect.expand2(node_body_outline_margin); // @TODO, make this global?

    ui.painter().rect(
        node_outline_rect,
        6.0,
        color,
        egui::Stroke::NONE,
        egui::StrokeKind::Inside,
    );
}
