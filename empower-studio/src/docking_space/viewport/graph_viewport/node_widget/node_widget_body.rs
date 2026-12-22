use std::collections::{BTreeMap, HashMap, VecDeque};

use empower_engine::{
    assets::{AssetId, AssetKind, AssetMeta},
    node_graph::{
        Node, NodeGraphKey, VariableReference, VariableScope, VariableTable,
        node::{NodeKind, SettingsKind},
        port::{PortDefinition, PortDirection, PortKind},
    },
    value::{BaseType, ValueType},
};
use rfd::FileDialog;

use crate::{
    docking_space::viewport::graph_viewport::{GraphViewportAction, area_select::AreaSelect},
    studio_context::theme,
};

const NODE_BODY_COLOR: egui::Color32 = egui::Color32::from_rgb(63, 63, 63);

use super::layout::{NodeLayout, PADDING, PORT_LABEL_PADDING, SETTING_ROW_HEIGHT};
use super::rich_text::show_rich_text_edit;

const NODE_EDIT_GAP: f32 = 10.0;
const NODE_EDIT_AND_LABEL_BUFFER: f32 = 20.0;

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    node_key: &NodeGraphKey,
    current_graph_id: &AssetId,
    node: &mut Node,
    variables: &VariableTable,
    graph_viewport_title: &String,
    graph_viewport_actions: &mut VecDeque<GraphViewportAction>,
    area_select: &mut Option<AreaSelect>,
    layout: &NodeLayout,
    asset_meta: &HashMap<AssetId, AssetMeta>,
    developer_mode: &bool,
) {
    let node_rect = egui::Rect::from_min_size(node.position, layout.size);
    if let Some(area_select) = area_select {
        area_select.check_if_node_is_inside_area_select_and_add_if_it_is(node_key, &node_rect);
    }
    let title_box_rect = egui::Rect::from_min_size(
        node.position,
        egui::vec2(layout.size.x, layout.title_height),
    );
    let title_response = ui.interact(
        title_box_rect,
        egui::Id::new(graph_viewport_title.to_owned() + "_node_body_" + &node_key.to_string()),
        egui::Sense::click_and_drag(),
    );
    if title_response.clicked() {
        graph_viewport_actions.push_back(GraphViewportAction::ClickedNodeTitle {
            node_key: *node_key,
        });
    }
    ui.painter().rect_filled(node_rect, 6.0, NODE_BODY_COLOR);
    ui.painter().rect_filled(
        title_box_rect,
        6.0,
        egui::Color32::from_gray(if title_response.hovered() { 40 } else { 50 }),
    );
    let title = if *developer_mode {
        format!("{} [{}]", node.kind.name(), node_key)
    } else {
        node.kind.name().to_owned()
    };
    ui.painter().text(
        title_box_rect.center(),
        egui::Align2::CENTER_CENTER,
        title,
        egui::FontId::proportional(super::layout::TITLE_FONT_SIZE),
        egui::Color32::WHITE,
    );
    let settings_rect = egui::Rect::from_min_max(
        egui::pos2(node.position.x, title_box_rect.bottom()),
        node_rect.max,
    );
    show_settings(
        ui,
        node_key,
        current_graph_id,
        node.position,
        node.kind.as_mut(),
        variables,
        graph_viewport_title,
        graph_viewport_actions,
        settings_rect,
        layout,
        asset_meta,
    );
}

#[allow(clippy::too_many_arguments)]
fn show_settings(
    ui: &mut egui::Ui,
    node_key: &NodeGraphKey,
    current_graph_id: &AssetId,
    node_position: egui::Pos2,
    node_kind: &mut dyn NodeKind,
    variables: &VariableTable,
    graph_viewport_title: &String,
    graph_viewport_actions: &mut VecDeque<GraphViewportAction>,
    settings_rect: egui::Rect,
    layout: &NodeLayout,
    asset_meta: &HashMap<AssetId, AssetMeta>,
) -> f32 {
    let mut settings_height = NODE_EDIT_GAP;
    for (setting_index, setting) in node_kind.settings().into_iter().enumerate() {
        if let SettingsKind::PortList {
            add_label,
            direction,
            port_kind,
            port_start_index,
            ports,
        } = setting
        {
            let changed = show_port_list(
                ui,
                node_position,
                layout,
                add_label,
                direction,
                port_kind,
                port_start_index,
                ports,
                graph_viewport_title,
                node_key,
                setting_index,
            );
            if changed {
                graph_viewport_actions.push_back(GraphViewportAction::NodeSettingsChanged {
                    node_key: *node_key,
                });
            }
            continue;
        }

        let row_height = SETTING_ROW_HEIGHT;
        let row_position = egui::pos2(
            settings_rect.min.x + NODE_EDIT_AND_LABEL_BUFFER,
            settings_rect.min.y + settings_height,
        );
        let changed = show_setting(
            ui,
            setting,
            row_position,
            settings_rect.width(),
            row_height,
            graph_viewport_title,
            node_key,
            current_graph_id,
            setting_index,
            graph_viewport_actions,
            asset_meta,
            variables,
        );

        if changed {
            graph_viewport_actions.push_back(GraphViewportAction::NodeSettingsChanged {
                node_key: *node_key,
            });
        }

        settings_height += row_height;
    }

    settings_height
}

#[allow(clippy::too_many_arguments)]
fn show_setting(
    ui: &mut egui::Ui,
    setting: SettingsKind<'_>,
    row_position: egui::Pos2,
    node_width: f32,
    row_height: f32,
    graph_viewport_title: &String,
    node_key: &NodeGraphKey,
    current_graph_id: &AssetId,
    setting_index: usize,
    graph_viewport_actions: &mut VecDeque<GraphViewportAction>,
    asset_meta: &HashMap<AssetId, AssetMeta>,
    variables: &VariableTable,
) -> bool {
    match setting {
        SettingsKind::Text { label, value } => {
            let mut row_ui = setting_row(
                ui,
                (graph_viewport_title, "setting_row", node_key, setting_index),
                row_position,
                node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0,
                row_height,
                egui::Align::Center,
            );
            row_ui.label(egui::RichText::new(label).size(30.0));
            let width = row_ui.available_width();
            row_ui
                .add_sized(
                    [width, 40.0],
                    egui::TextEdit::singleline(value).font(egui::FontId::proportional(30.0)),
                )
                .changed()
        }
        SettingsKind::RichText { value, mode } => {
            let mut row_ui = setting_row(
                ui,
                (graph_viewport_title, "setting_row", node_key, setting_index),
                row_position,
                node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0,
                row_height,
                egui::Align::Center,
            );
            let width = row_ui.available_width();
            show_rich_text_edit(
                &mut row_ui,
                (graph_viewport_title, node_key, setting_index),
                value,
                mode,
                width,
            )
        }
        SettingsKind::FilePath { label, value } => {
            let mut row_ui = setting_row(
                ui,
                (graph_viewport_title, "setting_row", node_key, setting_index),
                row_position,
                node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0,
                row_height,
                egui::Align::Center,
            );
            row_ui.label(egui::RichText::new(label).size(30.0));

            let button_width = 80.0;
            let text_width =
                (row_ui.available_width() - button_width - row_ui.spacing().item_spacing.x)
                    .max(40.0);
            let mut changed = row_ui
                .add_sized(
                    [text_width, 40.0],
                    egui::TextEdit::singleline(value).font(egui::FontId::proportional(20.0)),
                )
                .changed();

            if row_ui
                .add_sized([button_width, 40.0], egui::Button::new("select"))
                .clicked()
                && let Some(path) = FileDialog::new().set_title("select file").pick_file()
            {
                *value = path.to_string_lossy().to_string();
                changed = true;
            }

            changed
        }
        SettingsKind::Integer { label, value } => {
            let mut row_ui = setting_row(
                ui,
                (graph_viewport_title, "setting_row", node_key, setting_index),
                row_position,
                node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0,
                row_height,
                egui::Align::Center,
            );
            row_ui.label(egui::RichText::new(label).size(35.0));
            let style = row_ui.style_mut();
            style.drag_value_text_style = egui::TextStyle::Button;
            style
                .text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(35.0));
            style.spacing.interact_size = egui::vec2(100.0, 40.0);
            row_ui.add(egui::DragValue::new(value).speed(1)).changed()
        }
        SettingsKind::Slider {
            label,
            value,
            min,
            max,
        } => {
            let mut row_ui = setting_row(
                ui,
                (graph_viewport_title, "setting_row", node_key, setting_index),
                row_position,
                node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0,
                row_height,
                egui::Align::Center,
            );
            row_ui.label(egui::RichText::new(label).size(30.0));
            row_ui.add(egui::Slider::new(value, min..=max)).changed()
        }
        SettingsKind::Choice {
            label,
            value,
            options,
        } => {
            let row_width = node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0;
            let mut row_ui = setting_row(
                ui,
                (graph_viewport_title, "setting_row", node_key, setting_index),
                row_position,
                row_width,
                row_height,
                egui::Align::Min,
            );
            show_combo_label(&mut row_ui, label);
            let previous_value = value.clone();
            egui::ComboBox::from_id_salt((graph_viewport_title, node_key, setting_index))
                .width(row_ui.available_width())
                .truncate()
                .selected_text(value.clone())
                .show_ui(&mut row_ui, |ui| {
                    for option in options {
                        ui.selectable_value(value, option.to_string(), option);
                    }
                });
            *value != previous_value
        }
        SettingsKind::Asset { label, value, kind } => {
            let row_width = node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0;
            let mut row_ui = setting_row(
                ui,
                (graph_viewport_title, "setting_row", node_key, setting_index),
                row_position,
                row_width,
                row_height,
                egui::Align::Min,
            );
            show_combo_label(&mut row_ui, label);

            let selected_name = if let Some(asset_id) = *value {
                match asset_meta.get(&asset_id) {
                    Some(meta) if meta.kind == kind => meta.name.as_str(),
                    _ => "unknown",
                }
            } else {
                "None"
            };

            let previous_value = *value;
            egui::ComboBox::from_id_salt((graph_viewport_title, node_key, setting_index))
                .width(row_ui.available_width())
                .truncate()
                .selected_text(selected_name)
                .show_ui(&mut row_ui, |ui| {
                    ui.selectable_value(value, None, "None");
                    let options: BTreeMap<AssetId, &AssetMeta> = asset_meta
                        .iter()
                        .filter(|(id, meta)| {
                            meta.kind == kind
                                && (kind != AssetKind::NodeGraph || *id != current_graph_id)
                        })
                        .map(|(id, meta)| (*id, meta))
                        .collect();
                    for (id, meta) in options {
                        ui.selectable_value(value, Some(id), &meta.name);
                    }
                });
            *value != previous_value
        }
        SettingsKind::Variable { label, value } => {
            let row_width = node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0;
            let mut row_ui = setting_row(
                ui,
                (graph_viewport_title, "setting_row", node_key, setting_index),
                row_position,
                row_width,
                row_height,
                egui::Align::Min,
            );
            show_combo_label(&mut row_ui, label);

            let selected_name = match *value {
                Some(VariableReference {
                    scope: VariableScope::Local,
                    variable_id,
                }) => variables
                    .get(variable_id)
                    .map(|definition| {
                        if definition.name.is_empty() {
                            "<unnamed>"
                        } else {
                            definition.name.as_str()
                        }
                    })
                    .unwrap_or("unknown"),
                None => "None",
            };

            let previous_value = *value;
            egui::ComboBox::from_id_salt((graph_viewport_title, node_key, setting_index))
                .width(row_ui.available_width())
                .truncate()
                .selected_text(selected_name)
                .show_ui(&mut row_ui, |ui| {
                    ui.selectable_value(value, None, "None");
                    for definition in variables.variables() {
                        let display_name = if definition.name.is_empty() {
                            "<unnamed>"
                        } else {
                            definition.name.as_str()
                        };
                        ui.selectable_value(
                            value,
                            Some(VariableReference::local(definition.id)),
                            format!("{} ({})", display_name, definition.value_type),
                        );
                    }
                });
            *value != previous_value
        }
        SettingsKind::OpenGraph { graph_id } => {
            let mut row_ui = setting_row(
                ui,
                (graph_viewport_title, "setting_row", node_key, setting_index),
                row_position,
                node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0,
                row_height,
                egui::Align::Center,
            );
            if row_ui
                .add_sized([200.0, 40.0], egui::Button::new("open viewport"))
                .clicked()
            {
                graph_viewport_actions
                    .push_back(GraphViewportAction::RequestNewGraphViewportOrFocus { graph_id });
            }
            false
        }
        SettingsKind::PortList { .. } => false,
    }
}

const PORT_LIST_FONT_SIZE: f32 = 24.0;
const PORT_LIST_CONTROL_HEIGHT: f32 = 40.0;
const PORT_LIST_REMOVE_WIDTH: f32 = 40.0;
const PORT_LIST_REMOVE_FILL: egui::Color32 = theme::DANGER_FILL;
const PORT_LIST_REMOVE_STROKE: egui::Color32 = theme::DANGER_STROKE;
const PORT_LIST_REMOVE_TEXT: egui::Color32 = theme::DANGER_TEXT;
const PORT_LIST_TYPE_WIDTH: f32 = 150.0;
const PORT_LIST_GAP: f32 = 10.0;

fn port_list_row_rects(
    direction: PortDirection,
    port_kind: PortKind,
    row_left: f32,
    row_top: f32,
    name_width: f32,
) -> (egui::Rect, Option<egui::Rect>, egui::Rect) {
    let (remove_x, type_x, name_x) = match (direction, port_kind) {
        (PortDirection::Output, PortKind::Data) => {
            let remove_x = row_left;
            let type_x = remove_x + PORT_LIST_REMOVE_WIDTH + PORT_LIST_GAP;
            let name_x = type_x + PORT_LIST_TYPE_WIDTH + PORT_LIST_GAP;
            (remove_x, Some(type_x), name_x)
        }
        (PortDirection::Input, PortKind::Data) => {
            let name_x = row_left;
            let type_x = name_x + name_width + PORT_LIST_GAP;
            let remove_x = type_x + PORT_LIST_TYPE_WIDTH + PORT_LIST_GAP;
            (remove_x, Some(type_x), name_x)
        }
        (PortDirection::Output, PortKind::Execution) => {
            let remove_x = row_left;
            let name_x = remove_x + PORT_LIST_REMOVE_WIDTH + PORT_LIST_GAP;
            (remove_x, None, name_x)
        }
        (PortDirection::Input, PortKind::Execution) => {
            let name_x = row_left;
            let remove_x = name_x + name_width + PORT_LIST_GAP;
            (remove_x, None, name_x)
        }
    };
    (
        egui::Rect::from_min_size(
            egui::pos2(remove_x, row_top),
            egui::vec2(PORT_LIST_REMOVE_WIDTH, PORT_LIST_CONTROL_HEIGHT),
        ),
        type_x.map(|x| {
            egui::Rect::from_min_size(
                egui::pos2(x, row_top),
                egui::vec2(PORT_LIST_TYPE_WIDTH, PORT_LIST_CONTROL_HEIGHT),
            )
        }),
        egui::Rect::from_min_size(
            egui::pos2(name_x, row_top),
            egui::vec2(name_width, PORT_LIST_CONTROL_HEIGHT),
        ),
    )
}

#[allow(clippy::too_many_arguments)]
fn show_port_list(
    ui: &mut egui::Ui,
    node_position: egui::Pos2,
    layout: &NodeLayout,
    add_label: &str,
    direction: PortDirection,
    port_kind: PortKind,
    port_start_index: usize,
    ports: &mut Vec<PortDefinition>,
    graph_viewport_title: &String,
    node_key: &NodeGraphKey,
    setting_index: usize,
) -> bool {
    let mut changed = false;
    let mut remove_index: Option<usize> = None;

    let (row_left, row_width) = match (direction, port_kind) {
        (PortDirection::Output, PortKind::Data) => (
            node_position.x + PADDING,
            layout.size.x - PADDING - PORT_LABEL_PADDING,
        ),
        (PortDirection::Input, PortKind::Data) => (
            node_position.x + PORT_LABEL_PADDING,
            layout.size.x - PORT_LABEL_PADDING - PADDING,
        ),
        (_, PortKind::Execution) => (
            node_position.x + PORT_LABEL_PADDING,
            layout.size.x - PORT_LABEL_PADDING * 2.0,
        ),
    };

    let name_width = match port_kind {
        PortKind::Data => {
            (row_width - PORT_LIST_REMOVE_WIDTH - PORT_LIST_TYPE_WIDTH - PORT_LIST_GAP * 2.0)
                .max(100.0)
        }
        PortKind::Execution => (row_width - PORT_LIST_REMOVE_WIDTH - PORT_LIST_GAP).max(100.0),
    };

    for (port_list_index, port_definition) in ports.iter_mut().enumerate() {
        let pin_y = node_position.y
            + layout
                .port_offset(direction, port_start_index + port_list_index)
                .y;
        let row_top = pin_y - PORT_LIST_CONTROL_HEIGHT / 2.0;

        let (remove_rect, type_rect, name_rect) =
            port_list_row_rects(direction, port_kind, row_left, row_top, name_width);

        if ui
            .put(
                remove_rect,
                egui::Button::new(
                    egui::RichText::new("x")
                        .size(PORT_LIST_FONT_SIZE)
                        .color(PORT_LIST_REMOVE_TEXT),
                )
                .fill(PORT_LIST_REMOVE_FILL)
                .stroke(egui::Stroke::new(1.0, PORT_LIST_REMOVE_STROKE)),
            )
            .clicked()
        {
            remove_index = Some(port_list_index);
        }

        if let Some(type_rect) = type_rect {
            let current_base_type = port_definition
                .compatible_types
                .first()
                .map(|value_type| value_type.base)
                .unwrap_or(BaseType::Integer);
            let mut selected_base_type = current_base_type;
            let combo_id = (
                graph_viewport_title,
                node_key,
                setting_index,
                "port_type",
                port_list_index,
            );
            show_port_type_combo(ui, type_rect, combo_id, &mut selected_base_type);

            if selected_base_type != current_base_type {
                port_definition.compatible_types = vec![ValueType::single(selected_base_type)];
                port_definition.default_value = None;
                changed = true;
            }
        }

        if ui
            .put(
                name_rect,
                egui::TextEdit::singleline(&mut port_definition.name)
                    .font(egui::FontId::proportional(PORT_LIST_FONT_SIZE))
                    .vertical_align(egui::Align::Center),
            )
            .changed()
        {
            changed = true;
        }
    }

    if let Some(index) = remove_index {
        ports.remove(index);
        changed = true;
    }

    let footer_rect = egui::Rect::from_min_size(
        egui::pos2(
            node_position.x + PADDING,
            node_position.y
                + layout.footer_y()
                + (layout.footer_height - PORT_LIST_CONTROL_HEIGHT) / 2.0,
        ),
        egui::vec2(layout.size.x - PADDING * 2.0, PORT_LIST_CONTROL_HEIGHT),
    );
    if ui
        .put(
            footer_rect,
            egui::Button::new(egui::RichText::new(add_label).size(PORT_LIST_FONT_SIZE)),
        )
        .clicked()
    {
        let prefix = match (direction, port_kind) {
            (_, PortKind::Execution) => "step",
            (PortDirection::Output, PortKind::Data) => "input",
            (PortDirection::Input, PortKind::Data) => "output",
        };
        let next_name = next_unique_port_name(ports, prefix);
        let new_port = match (direction, port_kind) {
            (PortDirection::Output, PortKind::Data) => PortDefinition::new_output_data_port(
                next_name,
                vec![ValueType::single(BaseType::Integer)],
            ),
            (PortDirection::Input, PortKind::Data) => PortDefinition::new_input_data_port(
                next_name,
                vec![ValueType::single(BaseType::Integer)],
            ),
            (PortDirection::Output, PortKind::Execution) => {
                PortDefinition::new_output_execution_port(&next_name)
            }
            (PortDirection::Input, PortKind::Execution) => {
                PortDefinition::new_input_execution_port(&next_name)
            }
        };
        ports.push(new_port);
        changed = true;
    }

    changed
}

fn show_port_type_combo(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id_salt: impl std::hash::Hash,
    selected_type: &mut BaseType,
) {
    let mut combo_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
    ));
    let style = combo_ui.style_mut();
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::proportional(PORT_LIST_FONT_SIZE),
    );
    style.spacing.interact_size.y = rect.height();
    style.spacing.button_padding.y = 0.0;

    egui::ComboBox::from_id_salt(id_salt)
        .width(rect.width())
        .truncate()
        .selected_text(selected_type.type_name())
        .show_ui(&mut combo_ui, |ui| {
            for &option in BaseType::ALL {
                ui.selectable_value(selected_type, option, option.type_name());
            }
        });
}

fn next_unique_port_name(ports: &[PortDefinition], prefix: &str) -> String {
    let mut index = ports.len() + 1;
    loop {
        let candidate = format!("{}_{}", prefix, index);
        if !ports.iter().any(|port| port.name == candidate) {
            return candidate;
        }
        index += 1;
    }
}

fn show_combo_label(row_ui: &mut egui::Ui, label: &str) {
    let style = row_ui.style_mut();
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(35.0));
    style.visuals.override_text_color = Some(egui::Color32::WHITE);
    style.spacing.button_padding.y = 0.0;

    row_ui.label(
        egui::RichText::new(label)
            .font(egui::FontId::proportional(35.0))
            .color(egui::Color32::WHITE),
    );
    row_ui.add_space(NODE_EDIT_GAP * 2.0);
}

fn setting_row(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    position: egui::Pos2,
    width: f32,
    height: f32,
    alignment: egui::Align,
) -> egui::Ui {
    let rect = egui::Rect::from_min_size(position, egui::vec2(width, height));
    ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id_salt)
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(alignment)),
    )
}
