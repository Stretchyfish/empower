use std::collections::HashMap;

use empower_engine::node_graph::{NodeGraph, NodeGraphKey, Port, port::PortDirection};

use super::{dim_color, get_port_color};

fn is_port_active_for_drag(port: &Port, source: &Port) -> bool {
    port.key == source.key
        || (port.direction != source.direction
            && port.node_key != source.node_key
            && source.compatible_with(port))
}

fn connection_curve(
    from: egui::Pos2,
    to: egui::Pos2,
    color: egui::Color32,
) -> egui::epaint::CubicBezierShape {
    let handle_length = ((to.x - from.x).abs() * 0.5).max(80.0);
    let handle_offset = egui::vec2(handle_length, 0.0);

    egui::epaint::CubicBezierShape::from_points_stroke(
        [from, from + handle_offset, to - handle_offset, to],
        false,
        egui::Color32::TRANSPARENT,
        egui::Stroke::new(10.0_f32, color),
    )
}

pub fn show(
    ui: &mut egui::Ui,
    port_from: &NodeGraphKey,
    port_to: &NodeGraphKey,
    node_graph: &NodeGraph,
    cached_port_position: &HashMap<NodeGraphKey, egui::Pos2>,
    developer_mode: &bool,
    active_drag_port: Option<&Port>,
) {
    if !cached_port_position.contains_key(port_from) || !cached_port_position.contains_key(port_to)
    // First time drawn, these values will not be there due to being drawn before node widget
    {
        return;
    }

    let port_from_position = cached_port_position.get(port_from).unwrap();
    let port_to_position = cached_port_position.get(port_to).unwrap();

    let from_port = node_graph.ports.get(port_from).unwrap();
    let to_port = node_graph.ports.get(port_to).unwrap();
    let mut connection_color = get_port_color(from_port);
    if let Some(source) = active_drag_port
        && (!is_port_active_for_drag(from_port, source)
            || !is_port_active_for_drag(to_port, source))
    {
        connection_color = dim_color(connection_color);
    }

    let curve = connection_curve(*port_from_position, *port_to_position, connection_color);
    let connection_curve_midpoint = curve.sample(0.5);
    ui.painter().add(curve);

    if !*developer_mode {
        return;
    }

    ui.painter().text(
        connection_curve_midpoint,
        egui::Align2::CENTER_CENTER,
        port_to.to_string(),
        egui::FontId::proportional(25.0),
        egui::Color32::WHITE,
    );
}

pub fn search_show(
    ui: &mut egui::Ui,
    selected_port: &NodeGraphKey,
    node_graph: &NodeGraph,
    mouse_scene_position: &egui::Pos2,
    cached_port_position: &HashMap<NodeGraphKey, egui::Pos2>,
) {
    if !cached_port_position.contains_key(selected_port) {
        return;
    }

    let port_position = cached_port_position.get(selected_port).unwrap();

    let port = node_graph.ports.get(selected_port).unwrap();
    let connection_color = get_port_color(port);

    let (from, to) = match port.direction {
        PortDirection::Output => (*port_position, *mouse_scene_position),
        PortDirection::Input => (*mouse_scene_position, *port_position),
    };
    ui.painter()
        .add(connection_curve(from, to, connection_color));
}
