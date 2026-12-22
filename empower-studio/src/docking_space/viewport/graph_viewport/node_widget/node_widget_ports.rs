use std::collections::{HashMap, VecDeque};

use empower_engine::node_graph::port::{PortDirection, PortKind};
use empower_engine::node_graph::{Port, PortId};
use empower_engine::value::{BaseType, ContainerKind, Value, ValueType};

use super::GraphViewportAction;

use super::super::{
    EXECUTION_PORT_COLOR, NEUTRAL_PORT_COLOR, PortHighlight, classify_port_highlight, dim_color,
    get_value_type_color,
};

use super::PORT_SIZE;
use super::layout::{
    EDIT_GAP as TEXT_AND_EDIT_HORIZONTAL_BUFFER, EDIT_WIDTH as INTEGER_EDIT_BOX_LENGTH, NodeLayout,
    PORT_FONT_SIZE as PORT_TEXT_FONT_SIZE, PORT_LABEL_PADDING as PORT_AND_TEXT_HORIZONTAL_BUFFER,
};

const PORT_RADIUS: f32 = PORT_SIZE.x / 2.0;
const COMPATIBLE_PORT_RADIUS: f32 = PORT_RADIUS + 2.0;
const PORT_INNER_FILL: egui::Color32 = egui::Color32::from_rgb(26, 29, 36);

fn apply_dim(color: egui::Color32, highlight: PortHighlight) -> egui::Color32 {
    if highlight == PortHighlight::Incompatible {
        dim_color(color)
    } else {
        color
    }
}

fn paint_port(
    painter: &egui::Painter,
    position: egui::Pos2,
    port: &Port,
    connected_value_type: Option<ValueType>,
    highlight: PortHighlight,
) {
    let radius = if highlight == PortHighlight::Compatible {
        COMPATIBLE_PORT_RADIUS
    } else {
        PORT_RADIUS
    };

    match highlight {
        PortHighlight::Compatible => {
            painter.circle_stroke(
                position,
                radius + 8.0,
                egui::Stroke::new(4.5, egui::Color32::WHITE),
            );
        }
        PortHighlight::Source => {
            painter.circle_stroke(
                position,
                radius + 7.0,
                egui::Stroke::new(3.0, egui::Color32::from_white_alpha(180)),
            );
        }
        PortHighlight::Normal | PortHighlight::Incompatible => {}
    }

    match port.kind {
        PortKind::Execution => {
            let execution_color = apply_dim(EXECUTION_PORT_COLOR, highlight);
            painter.circle(position, radius, execution_color, egui::Stroke::NONE);
        }
        PortKind::Data => {
            if let Some(resolved_type) =
                connected_value_type.or_else(|| port.single_compatible_type())
            {
                let fill = apply_dim(get_value_type_color(resolved_type), highlight);
                painter.circle(position, radius, fill, egui::Stroke::NONE);
            } else {
                const RING_STROKE_WIDTH: f32 = 6.0;
                let neutral = apply_dim(NEUTRAL_PORT_COLOR, highlight);
                painter.circle(
                    position,
                    radius - RING_STROKE_WIDTH / 2.0,
                    apply_dim(PORT_INNER_FILL, highlight),
                    egui::Stroke::new(RING_STROKE_WIDTH, neutral),
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    node_position: &egui::Pos2,
    port_id: &PortId,
    port: &Port,
    port_index: usize,
    port_has_connection: &bool,
    connected_value_type: Option<ValueType>,
    active_drag_port: Option<&Port>,
    hide_label_and_editor: bool,
    graph_viewport_title: &String,
    graph_viewport_action: &mut VecDeque<GraphViewportAction>,
    layout: &NodeLayout,
    cached_port_positions: &mut HashMap<PortId, egui::Pos2>,
    cached_editable_port_value: &mut HashMap<PortId, EditablePortValue>,
    developer_mode: &bool,
) {
    let port_position = *node_position + layout.port_offset(port.direction, port_index);
    let port_rect = egui::Rect::from_center_size(port_position, PORT_SIZE);

    let is_input = port.direction == PortDirection::Input;
    let port_response = ui.interact(
        port_rect,
        egui::Id::new((
            graph_viewport_title,
            "port",
            port.node_id,
            is_input,
            port_index,
        )),
        egui::Sense::click_and_drag(),
    );

    if port_response.drag_started() {
        graph_viewport_action.push_back(GraphViewportAction::ClickedPort { port_id: *port_id });
    }

    if port_response.clicked() {
        graph_viewport_action.push_back(GraphViewportAction::ClickedPort { port_id: *port_id });
    }

    let resolved_display_type = connected_value_type.or_else(|| port.single_compatible_type());

    let type_text = if !*developer_mode {
        if let Some(value_type) = resolved_display_type {
            value_type.type_string()
        } else if let Some(value) = port.value.as_ref() {
            value.type_string()
        } else if let Some(first_type) = port.compatible_types.first() {
            first_type.type_string()
        } else {
            "".to_string()
        }
    } else if let Some(value) = port.value.as_ref() {
        value.type_string() + " (" + value.to_string().as_str() + ")"
    } else if let Some(first_type) = port.compatible_types.first() {
        let default_value = first_type.default_value();
        "undefined, will default to: ".to_string()
            + first_type.type_string().as_str()
            + " ("
            + default_value.to_string().as_str()
            + ")"
    } else {
        "undefined".to_string()
    };

    let compatible_type_text: Vec<String> = port
        .compatible_types
        .iter()
        .map(|value_type| value_type.type_string())
        .collect();

    port_response.on_hover_text(format!("{} : {:?}", type_text, compatible_type_text));

    let highlight = classify_port_highlight(port, active_drag_port);
    paint_port(
        ui.painter(),
        port_position,
        port,
        connected_value_type,
        highlight,
    );

    if *developer_mode {
        let is_hollow_data_port = port.kind == PortKind::Data && resolved_display_type.is_none();
        let id_text_color = if is_hollow_data_port || highlight == PortHighlight::Incompatible {
            egui::Color32::WHITE
        } else {
            egui::Color32::BLACK
        };
        ui.painter().text(
            port_position,
            egui::Align2::CENTER_CENTER,
            port_id.to_string(),
            egui::FontId::proportional(25.0),
            id_text_color,
        );
    }

    cached_port_positions.insert(*port_id, port_position); // @TODO, find a better way of handling these two caches

    if !cached_editable_port_value.contains_key(port_id) {
        cached_editable_port_value.insert(*port_id, EditablePortValue::from(port));
    } else if matches!(EditablePortValue::from(port), EditablePortValue::None) {
        cached_editable_port_value.insert(*port_id, EditablePortValue::None);
    }

    if hide_label_and_editor {
        return;
    }

    let port_text_position = port_position
        + egui::Vec2 {
            x: if port.direction == PortDirection::Input {
                PORT_AND_TEXT_HORIZONTAL_BUFFER
            } else {
                -PORT_AND_TEXT_HORIZONTAL_BUFFER
            },
            y: 0.0,
        };

    let label_color = if highlight == PortHighlight::Incompatible {
        egui::Color32::from_white_alpha(80)
    } else {
        egui::Color32::WHITE
    };

    let painted_text = ui.painter().text(
        port_text_position,
        if port.direction == PortDirection::Input {
            egui::Align2::LEFT_CENTER
        } else {
            egui::Align2::RIGHT_CENTER
        },
        &port.name,
        egui::FontId::proportional(PORT_TEXT_FONT_SIZE),
        label_color,
    );

    if port.kind == PortKind::Execution {
        return;
    }

    if port.direction == PortDirection::Output {
        return;
    }

    if *port_has_connection
    // This only ever applies to the input ports
    {
        return;
    }

    let painted_text_size = painted_text.size();
    let port_edit_position = port_text_position
        + egui::Vec2 {
            x: painted_text_size.x + TEXT_AND_EDIT_HORIZONTAL_BUFFER,
            y: -painted_text_size.y / 2.0,
        };

    let text_edit_color = if port.value.is_some() {
        egui::Color32::WHITE
    } else {
        egui::Color32::RED
    };

    let editable_port_value = cached_editable_port_value.get_mut(port_id).unwrap(); // Safe due to above checks

    let editable_value_was_changed = match editable_port_value {
        EditablePortValue::None => false,
        EditablePortValue::TextBox(text) => {
            let port_edit_box_size = egui::Vec2 {
                x: INTEGER_EDIT_BOX_LENGTH,
                y: painted_text_size.y,
            };
            let input_port_value_box_rect =
                egui::Rect::from_min_size(port_edit_position, port_edit_box_size);

            let text_edit = egui::TextEdit::singleline(text)
                .id(egui::Id::new((
                    graph_viewport_title,
                    "port_edit",
                    port.node_id,
                    port_index,
                )))
                .font(egui::FontId::proportional(35.0))
                .text_color(text_edit_color)
                .background_color(egui::Color32::BLACK);

            let response = ui.put(input_port_value_box_rect, text_edit);
            response.changed()
        }
        EditablePortValue::CheckBox(toggle) => {
            let size = super::layout::checkbox_size(ui);
            let center = egui::pos2(port_edit_position.x + size.x / 2.0, port_position.y);
            let rect = egui::Rect::from_center_size(center, size);
            ui.push_id(
                (
                    graph_viewport_title,
                    "port_checkbox",
                    port.node_id,
                    port_index,
                ),
                |ui| ui.put(rect, egui::Checkbox::without_text(toggle)).changed(),
            )
            .inner
        }
        EditablePortValue::TwoBox(text1, text2) => {
            let port_value_box_size = egui::Vec2 {
                x: 50.0,
                y: painted_text_size.y,
            };

            let mut box_one_changed = false;
            let mut box_two_changed = false;
            ui.push_id(
                (
                    graph_viewport_title,
                    "port_two_box",
                    port.node_id,
                    port_index,
                ),
                |ui| {
                    ui.horizontal(|ui| {
                        let text_edit = egui::TextEdit::singleline(text1)
                            .id(egui::Id::new((
                                graph_viewport_title,
                                "port_edit_x",
                                port.node_id,
                                port_index,
                            )))
                            .font(egui::FontId::proportional(35.0));
                        box_one_changed = ui
                            .put(
                                egui::Rect::from_min_size(port_edit_position, port_value_box_size),
                                text_edit,
                            )
                            .changed();

                        let text_edit = egui::TextEdit::singleline(text2)
                            .id(egui::Id::new((
                                graph_viewport_title,
                                "port_edit_y",
                                port.node_id,
                                port_index,
                            )))
                            .font(egui::FontId::proportional(35.0));
                        box_two_changed = ui
                            .put(
                                egui::Rect::from_min_size(
                                    port_edit_position + egui::Vec2 { x: 60.0, y: 0.0 },
                                    port_value_box_size,
                                ),
                                text_edit,
                            )
                            .changed();
                    });
                },
            );

            box_one_changed || box_two_changed
        }
    };

    if editable_value_was_changed {
        graph_viewport_action
            .push_back(GraphViewportAction::PortEditWasChanged { port_id: *port_id });
    }

    // let edit_width = match port.edit
    // {
    //     PortEdit::None => PORT_AND_TEXT_HORIZONTAL_BUFFER + painted_text_size.x,
    //     PortEdit::Text(_) => 150.0,
    //     PortEdit::CheckBox(_) => 150.0,
    // };
}

#[derive(Clone, Default)]
pub enum EditablePortValue {
    #[default]
    None,
    TextBox(String),
    CheckBox(bool),
    TwoBox(String, String),
}

impl EditablePortValue {
    pub fn from(port: &Port) -> Self {
        let value = port.value.clone().or_else(|| {
            port.compatible_types
                .first()
                .map(|value_type| value_type.default_value())
        });

        match &value {
            None => EditablePortValue::None,
            Some(actual_value) => match actual_value {
                Value::Integer(int) => EditablePortValue::TextBox(int.to_string()),
                Value::Float(int) => EditablePortValue::TextBox(int.to_string()),
                Value::Text(text) => EditablePortValue::TextBox(text.clone()),
                Value::Bool(boolean) => EditablePortValue::CheckBox(*boolean),
                Value::Point2d(float1, float2) => {
                    EditablePortValue::TwoBox(float1.to_string(), float2.to_string())
                }
                _ => EditablePortValue::None,
            },
        }
    }

    pub fn attempt_to_convert_to_value(&self, compatible_types: &[ValueType]) -> Option<Value> {
        match &self {
            EditablePortValue::None => None,
            EditablePortValue::TextBox(text) => attempt_to_parse_text(text, compatible_types),
            EditablePortValue::CheckBox(toggle) => Some(Value::Bool(*toggle)),
            EditablePortValue::TwoBox(text1, text2) => attempt_to_parse_two_box(text1, text2),
        }
    }
}

fn attempt_to_parse_text(text: &str, compatible_types: &[ValueType]) -> Option<Value> {
    for value_type in compatible_types {
        match (value_type.base, value_type.container) {
            (BaseType::Integer, ContainerKind::Single) => {
                if let Ok(parsed) = text.parse::<i32>() {
                    return Some(Value::Integer(parsed));
                }
            }
            (BaseType::Float, ContainerKind::Single) => {
                if let Ok(parsed) = text.parse::<f32>() {
                    return Some(Value::Float(parsed));
                }
            }
            (BaseType::Text, ContainerKind::Single) => {
                return Some(Value::Text(text.to_string()));
            }
            _ => continue,
        }
    }

    None
}

fn attempt_to_parse_two_box(text1: &str, text2: &str) -> Option<Value> {
    let parsed1 = text1.parse::<f32>();

    if parsed1.is_err() {
        return None;
    }

    let parsed2 = text2.parse::<f32>();

    if parsed2.is_err() {
        return None;
    }

    Some(Value::Point2d(parsed1.unwrap(), parsed2.unwrap()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use empower_engine::node_graph::{NodeId, port::PortDefinition};

    #[test]
    fn editable_port_value_uses_port_default_and_handles_mixed_types_without_panicking() {
        let wait_port = Port::new(
            PortId::from_raw(1),
            NodeId::from_raw(1),
            PortDefinition::new_input_data_port(
                "seconds".to_string(),
                vec![ValueType::single(BaseType::Float)],
            )
            .with_default_value(Value::Float(1.5)),
        );
        match EditablePortValue::from(&wait_port) {
            EditablePortValue::TextBox(text) => assert_eq!(text, "1.5"),
            _ => panic!("expected TextBox for float port"),
        }

        let mut text_port = Port::new(
            PortId::from_raw(2),
            NodeId::from_raw(1),
            PortDefinition::new_input_data_port(
                "value".to_string(),
                vec![
                    ValueType::single(BaseType::Integer),
                    ValueType::single(BaseType::Text),
                ],
            ),
        );
        text_port.value = Some(Value::Text("hello".to_string()));
        match EditablePortValue::from(&text_port) {
            EditablePortValue::TextBox(text) => assert_eq!(text, "hello"),
            _ => panic!("expected TextBox for port holding Value::Text"),
        }

        let print_types = [
            ValueType::single(BaseType::Integer),
            ValueType::single(BaseType::Float),
            ValueType::single(BaseType::Text),
            ValueType::single(BaseType::MathFunction),
        ];
        assert_eq!(
            EditablePortValue::TextBox("42".to_string()).attempt_to_convert_to_value(&print_types),
            Some(Value::Integer(42))
        );
        assert_eq!(
            EditablePortValue::TextBox("3.5".to_string()).attempt_to_convert_to_value(&print_types),
            Some(Value::Float(3.5))
        );
        assert_eq!(
            EditablePortValue::TextBox("hello".to_string())
                .attempt_to_convert_to_value(&print_types),
            Some(Value::Text("hello".to_string()))
        );

        let numeric_and_list = [
            ValueType::single(BaseType::Integer),
            ValueType::list(BaseType::Point2d),
        ];
        assert_eq!(
            EditablePortValue::TextBox("not_a_number".to_string())
                .attempt_to_convert_to_value(&numeric_and_list),
            None
        );
    }

    #[test]
    fn classify_port_highlight_distinguishes_source_compatible_and_incompatible_ports() {
        let image_output = Port::new(
            PortId::from_raw(1),
            NodeId::from_raw(10),
            PortDefinition::new_output_data_port(
                "image".to_string(),
                vec![ValueType::single(BaseType::Image)],
            ),
        );
        let visualize_input = Port::new(
            PortId::from_raw(2),
            NodeId::from_raw(20),
            PortDefinition::new_input_data_port(
                "value".to_string(),
                vec![
                    ValueType::single(BaseType::Image),
                    ValueType::single(BaseType::MathFunction),
                    ValueType::list(BaseType::Point2d),
                ],
            ),
        );
        let print_input = Port::new(
            PortId::from_raw(3),
            NodeId::from_raw(30),
            PortDefinition::new_input_data_port(
                "value".to_string(),
                vec![
                    ValueType::single(BaseType::Integer),
                    ValueType::single(BaseType::Float),
                ],
            ),
        );
        let same_node_input = Port::new(
            PortId::from_raw(4),
            NodeId::from_raw(10),
            PortDefinition::new_input_data_port(
                "same".to_string(),
                vec![ValueType::single(BaseType::Image)],
            ),
        );
        let other_image_output = Port::new(
            PortId::from_raw(5),
            NodeId::from_raw(40),
            PortDefinition::new_output_data_port(
                "other".to_string(),
                vec![ValueType::single(BaseType::Image)],
            ),
        );
        let integer_list_output = Port::new(
            PortId::from_raw(6),
            NodeId::from_raw(50),
            PortDefinition::new_output_data_port(
                "list".to_string(),
                vec![ValueType::list(BaseType::Integer)],
            ),
        );

        assert_eq!(
            classify_port_highlight(&visualize_input, None),
            PortHighlight::Normal
        );
        assert_eq!(
            classify_port_highlight(&image_output, Some(&image_output)),
            PortHighlight::Source
        );
        assert_eq!(
            classify_port_highlight(&visualize_input, Some(&image_output)),
            PortHighlight::Compatible
        );
        assert_eq!(
            classify_port_highlight(&print_input, Some(&image_output)),
            PortHighlight::Incompatible
        );
        assert_eq!(
            classify_port_highlight(&same_node_input, Some(&image_output)),
            PortHighlight::Incompatible
        );
        assert_eq!(
            classify_port_highlight(&other_image_output, Some(&image_output)),
            PortHighlight::Incompatible
        );
        assert_eq!(
            classify_port_highlight(&visualize_input, Some(&integer_list_output)),
            PortHighlight::Incompatible
        );
    }
}
