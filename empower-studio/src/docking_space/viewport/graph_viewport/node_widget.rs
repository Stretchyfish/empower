use std::collections::{HashMap, VecDeque};

use crate::docking_space::viewport::graph_viewport::area_select::AreaSelect;
use empower_engine::{
    assets::{AssetId, AssetMeta},
    node_graph::{NodeGraph, NodeGraphKey, Port, node::SettingsKind, port::PortDirection},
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

    // Capture the inline port-list range before `node_widget_body::show` so removing a port
    // does not briefly flash the old pin's label/editor for a single frame prior to refresh.
    let inline_port_list_range: Option<(PortDirection, usize, usize)> = node
        .kind
        .settings()
        .into_iter()
        .find_map(|setting| match setting {
            SettingsKind::PortList {
                direction,
                port_start_index,
                ports,
                ..
            } => Some((direction, port_start_index, ports.len())),
            _ => None,
        });

    node_widget_body::show(
        ui,
        node_key,
        current_graph_id,
        node,
        &node_graph.variables,
        graph_viewport_title,
        graph_viewport_actions,
        area_select,
        layout,
        asset_meta,
        developer_mode,
    );

    let node = node_graph.nodes.get(node_key).unwrap();
    let node_position = node.position;

    for (input_port_index, input_port_key) in node.input_port_keys.iter().enumerate() {
        let hide_label_and_editor =
            inline_port_list_range.is_some_and(|(direction, start, len)| {
                direction == PortDirection::Input
                    && input_port_index >= start
                    && input_port_index < start + len
            });
        let input_port = node_graph.ports.get(input_port_key).unwrap();
        let connected_output_port = node_graph
            .connections_in
            .get(input_port_key)
            .and_then(|from_port_key| node_graph.ports.get(from_port_key));
        let port_has_connection = connected_output_port.is_some();
        let connected_value_type = connected_output_port
            .and_then(|from_port| from_port.resolved_connection_type(input_port));

        node_widget_ports::show(
            ui,
            &node_position,
            input_port_key,
            input_port,
            input_port_index,
            &port_has_connection,
            connected_value_type,
            active_drag_port,
            hide_label_and_editor,
            &String::from(graph_viewport_title),
            graph_viewport_actions,
            layout,
            cached_port_positions,
            cached_editable_port_values,
            developer_mode,
        );
    }

    for (output_port_index, output_port_key) in node.output_port_keys.iter().enumerate() {
        let hide_label_and_editor =
            inline_port_list_range.is_some_and(|(direction, start, len)| {
                direction == PortDirection::Output
                    && output_port_index >= start
                    && output_port_index < start + len
            });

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
            hide_label_and_editor,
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

const ERROR_CALLOUT_FONT_SIZE: f32 = 26.0;
const ERROR_CALLOUT_PADDING: egui::Vec2 = egui::vec2(18.0, 12.0);
const ERROR_CALLOUT_GAP_ABOVE_NODE: f32 = 24.0;
const ERROR_CALLOUT_MIN_WRAP_WIDTH: f32 = 420.0;
const ERROR_CALLOUT_FILL: egui::Color32 = egui::Color32::from_rgb(125, 24, 24);
const ERROR_CALLOUT_STROKE: egui::Color32 = egui::Color32::from_rgb(235, 70, 70);

pub fn show_runtime_error_callout(
    ui: &egui::Ui,
    node_key: &NodeGraphKey,
    node_graph: &NodeGraph,
    layout: &NodeLayout,
    message: &str,
) {
    let Some(node) = node_graph.nodes.get(node_key) else {
        return;
    };

    let painter = ui.painter();
    let max_text_width = layout.size.x.max(ERROR_CALLOUT_MIN_WRAP_WIDTH);
    let galley = painter.layout(
        format!("! {}", message),
        egui::FontId::proportional(ERROR_CALLOUT_FONT_SIZE),
        egui::Color32::WHITE,
        max_text_width,
    );

    let box_size = galley.size() + ERROR_CALLOUT_PADDING * 2.0;
    let center_x = node.position.x + layout.size.x / 2.0;
    let bottom_y = node.position.y - ERROR_CALLOUT_GAP_ABOVE_NODE;
    let callout_rect = egui::Rect::from_min_size(
        egui::pos2(center_x - box_size.x / 2.0, bottom_y - box_size.y),
        box_size,
    );

    painter.rect(
        callout_rect,
        8.0,
        ERROR_CALLOUT_FILL,
        egui::Stroke::new(3.0, ERROR_CALLOUT_STROKE),
        egui::StrokeKind::Outside,
    );
    painter.galley(
        callout_rect.min + ERROR_CALLOUT_PADDING,
        galley,
        egui::Color32::WHITE,
    );
}
