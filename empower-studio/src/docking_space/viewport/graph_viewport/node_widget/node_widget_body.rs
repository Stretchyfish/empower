use std::collections::{BTreeMap, HashMap, VecDeque};

use empower_engine::{
    assets::{AssetId, AssetKind, AssetMeta},
    node_graph::{
        Node, NodeGraphKey,
        node::{NodeKind, SettingsKind},
    },
};
use rfd::FileDialog;

use crate::docking_space::viewport::graph_viewport::{
    GraphViewportAction, area_select::AreaSelect,
};

const NODE_BODY_COLOR: egui::Color32 = egui::Color32::from_rgb(63, 63, 63);

use super::layout::{NodeLayout, SETTING_ROW_HEIGHT};
use super::rich_text::show_rich_text_edit;

const NODE_EDIT_GAP: f32 = 10.0;
const NODE_EDIT_AND_LABEL_BUFFER: f32 = 20.0;

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    node_key: &NodeGraphKey,
    current_graph_id: &AssetId,
    node: &mut Node,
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
        node.kind.as_mut(),
        graph_viewport_title,
        graph_viewport_actions,
        settings_rect,
        asset_meta,
    );
}

#[allow(clippy::too_many_arguments)]
fn show_settings(
    ui: &mut egui::Ui,
    node_key: &NodeGraphKey,
    current_graph_id: &AssetId,
    node_kind: &mut dyn NodeKind,
    graph_viewport_title: &String,
    graph_viewport_actions: &mut VecDeque<GraphViewportAction>,
    settings_rect: egui::Rect,
    asset_meta: &HashMap<AssetId, AssetMeta>,
) -> f32 {
    let mut settings_height = NODE_EDIT_GAP;
    for (setting_index, setting) in node_kind.settings().into_iter().enumerate() {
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
