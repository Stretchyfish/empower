use std::collections::HashMap;

use empower_engine::node_graph::{NodeGraph, Port, PortId, port::PortDirection};

use super::{PortHighlight, classify_port_highlight, dim_color, get_port_color};

fn should_dim_connection(
    from_port: &Port,
    to_port: &Port,
    active_drag_port: Option<&Port>,
) -> bool {
    active_drag_port.is_some()
        && (classify_port_highlight(from_port, active_drag_port) == PortHighlight::Incompatible
            || classify_port_highlight(to_port, active_drag_port) == PortHighlight::Incompatible)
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
    port_from: &PortId,
    port_to: &PortId,
    node_graph: &NodeGraph,
    cached_port_position: &HashMap<PortId, egui::Pos2>,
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
    if should_dim_connection(from_port, to_port, active_drag_port) {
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
    selected_port: &PortId,
    node_graph: &NodeGraph,
    mouse_scene_position: &egui::Pos2,
    cached_port_position: &HashMap<PortId, egui::Pos2>,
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

#[cfg(test)]
mod tests {
    use super::*;
    use empower_engine::node_graph::{NodeId, port::PortDefinition};
    use empower_engine::value::{BaseType, ValueType};

    #[test]
    fn should_dim_connection_dims_wires_with_inactive_endpoints() {
        let start_exec = Port::new(
            PortId::from_raw(1),
            NodeId::from_raw(10),
            PortDefinition::new_output_execution_port(""),
        );
        let print_exec = Port::new(
            PortId::from_raw(2),
            NodeId::from_raw(20),
            PortDefinition::new_input_execution_port(""),
        );
        let formula_out = Port::new(
            PortId::from_raw(3),
            NodeId::from_raw(30),
            PortDefinition::new_output_data_port(
                "f".to_string(),
                vec![ValueType::single(BaseType::MathFunction)],
            ),
        );
        let print_value = Port::new(
            PortId::from_raw(4),
            NodeId::from_raw(20),
            PortDefinition::new_input_data_port(
                "value".to_string(),
                vec![
                    ValueType::single(BaseType::Integer),
                    ValueType::single(BaseType::MathFunction),
                ],
            ),
        );
        let image_out = Port::new(
            PortId::from_raw(5),
            NodeId::from_raw(40),
            PortDefinition::new_output_data_port(
                "image".to_string(),
                vec![ValueType::single(BaseType::Image)],
            ),
        );
        let visualize_value = Port::new(
            PortId::from_raw(6),
            NodeId::from_raw(50),
            PortDefinition::new_input_data_port(
                "value".to_string(),
                vec![
                    ValueType::single(BaseType::Image),
                    ValueType::single(BaseType::MathFunction),
                ],
            ),
        );

        assert!(!should_dim_connection(&start_exec, &print_exec, None));
        assert!(should_dim_connection(
            &start_exec,
            &print_exec,
            Some(&formula_out)
        ));
        assert!(!should_dim_connection(
            &formula_out,
            &print_value,
            Some(&formula_out)
        ));
        assert!(!should_dim_connection(
            &formula_out,
            &print_value,
            Some(&print_value)
        ));
        assert!(should_dim_connection(
            &image_out,
            &visualize_value,
            Some(&formula_out)
        ));
    }
}
