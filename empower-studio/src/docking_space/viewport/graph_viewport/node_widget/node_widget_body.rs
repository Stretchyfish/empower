use std::collections::{BTreeMap, HashMap, VecDeque};

use empower_engine::{assets::{AssetId, AssetKind, AssetMeta}, node_graph::{Node, NodeGraphKey, node::{NodeKind, SettingsKind}}};
use rfd::FileDialog;

use crate::docking_space::viewport::graph_viewport::{GraphViewportAction, area_select::AreaSelect};

const NODE_BODY_COLOR: egui::Color32 = egui::Color32::from_rgb(63, 63, 63);

const NODE_BOTTOM_RECT_HEIGHT: f32 = 20.0;

const NODE_BODY_TITLE_AREA_OVERLAP: f32 = 12.0; // Due to the drawing of the body in 3 steps, a bit of overlap is done to smoothen
const NODE_BODY_BUTTON_AREA_OVERLAP: f32 = 12.0;

const NODE_EDIT_GAP: f32 = 10.0;
const NODE_EDIT_AND_LABEL_BUFFER: f32 = 20.0;

const NODE_TITLE_FONT_SIZE: f32 = 40.0;

fn title_layout(ui: &egui::Ui, node_key: &NodeGraphKey, node: &Node, developer_mode: bool) -> (String, egui::Vec2)
{
    let mut node_title = node.kind.name().to_string();

    if developer_mode
    {
        node_title = format!("{} [{}]", node_title, node_key.to_string());
    }

    let text_size = ui.painter()
                        .layout_no_wrap(
                            node_title.to_string(),
                            egui::FontId::proportional(NODE_TITLE_FONT_SIZE),
                            egui::Color32::YELLOW,
                        )
                        .size();

    (node_title, text_size)
}

pub fn title_center_offset(ui: &egui::Ui, node_kind: &dyn NodeKind) -> egui::Vec2
{
    let text_height = ui.painter().layout_no_wrap(
        node_kind.name().to_string(),
        egui::FontId::proportional(NODE_TITLE_FONT_SIZE),
        egui::Color32::WHITE,
    ).size().y;
    egui::vec2(node_kind.size().x / 2.0, text_height - NODE_BODY_TITLE_AREA_OVERLAP / 2.0)
}

pub fn show(
            ui: &mut egui::Ui, 
            node_key: &NodeGraphKey,
            current_graph_id: &AssetId,
            node: &mut Node,
            graph_viewport_title: &String, 
            graph_viewport_actions: &mut VecDeque<GraphViewportAction>,
            area_select: &mut Option<AreaSelect>,
            node_size: &egui::Vec2,
            asset_meta: &HashMap<AssetId, AssetMeta>,
            developer_mode: &bool,
        ) -> f32
{
    let node_rect = egui::Rect::from_min_size(node.position, *node_size);

    if area_select.is_some()
    {
        area_select.as_mut().unwrap().check_if_node_is_inside_area_select_and_add_if_it_is(&node_key, &node_rect);
    }

    let (node_title, text_size) = title_layout(ui, node_key, node, *developer_mode);

    let title_box_rect = egui::Rect::from_min_size(
            node_rect.min,
            egui::Vec2 {
                x: node_rect.size().x,
                y: text_size.y * 2.0,
            },
    );
    
    let node_title_pos = egui::Pos2 {
        x: title_box_rect.center().x,
        y: title_box_rect.min.y
            + (title_box_rect.size().y - NODE_BODY_TITLE_AREA_OVERLAP) / 2.0,
    };
    
    let mut title_rect_color = egui::Color32::from_rgb(50, 50, 50);

    let node_title_reponse = ui.interact(
        title_box_rect,
        egui::Id::new(graph_viewport_title.to_owned() + "_node_body_" + node_key.to_string().as_str()),
        egui::Sense::click_and_drag(),
    );

    if node_title_reponse.hovered() // Important that this is done before clicked
    {
        title_rect_color = egui::Color32::from_rgb(40, 40, 40);
    }

    if node_title_reponse.clicked()
    {
        graph_viewport_actions.push_back( GraphViewportAction::ClickedNodeTitle { node_key: *node_key });
    }

    ui.painter().rect(
        title_box_rect,
        6.0,
        title_rect_color,
        egui::Stroke::NONE,
        egui::StrokeKind::Inside,
    );

    ui.painter().text(
        node_title_pos,
        egui::Align2::CENTER_CENTER,
        node_title,
        egui::FontId::proportional(NODE_TITLE_FONT_SIZE),
        egui::Color32::WHITE,
    );

    let node_rect_round_bottom = egui::Rect::from_min_size(
        egui::Pos2 {
            x: node_rect.min.x,
            y: node_rect.max.y - NODE_BOTTOM_RECT_HEIGHT,
            // y: node_rect.max.y,
        },
        egui::Vec2 {
            x: node_rect.size().x,
            y: NODE_BOTTOM_RECT_HEIGHT,
        },
    );

    ui.painter().rect(
        node_rect_round_bottom,
        6.0,
        NODE_BODY_COLOR,
        egui::Stroke::NONE,
        egui::StrokeKind::Inside,
    );
    
    let node_rect_without_title_and_bottom = egui::Rect::from_min_size(
        egui::Pos2 {
            x: node_rect.min.x,
            y: node_rect.min.y + title_box_rect.size().y - NODE_BODY_TITLE_AREA_OVERLAP,
        },
        egui::Vec2 {
            x: node_rect.size().x,
            y: node_rect.size().y
                                    - title_box_rect.size().y + NODE_BODY_TITLE_AREA_OVERLAP
                                    - node_rect_round_bottom.size().y + NODE_BODY_BUTTON_AREA_OVERLAP,
        },
    );

    ui.painter().rect(
        node_rect_without_title_and_bottom,
        0.0,
        NODE_BODY_COLOR,
        egui::Stroke::NONE,
        egui::StrokeKind::Inside,
    );

    let settings_rect = egui::Rect::from_min_max(egui::pos2(node_rect.min.x, title_box_rect.max.y), node_rect.max);
    let settings_height = show_settings(ui, node_key, current_graph_id, node.kind.as_mut(), graph_viewport_title, graph_viewport_actions, settings_rect, asset_meta);

    title_box_rect.size().y + settings_height
}

fn show_settings(
    ui: &mut egui::Ui,
    node_key: &NodeGraphKey,
    current_graph_id: &AssetId,
    node_kind: &mut dyn NodeKind,
    graph_viewport_title: &String,
    graph_viewport_actions: &mut VecDeque<GraphViewportAction>,
    settings_rect: egui::Rect,
    asset_meta: &HashMap<AssetId, AssetMeta>,
) -> f32
{
    let mut settings_height = NODE_EDIT_GAP;
    for (setting_index, setting) in node_kind.settings().into_iter().enumerate()
    {
        let row_height = setting.height();
        let row_position = egui::pos2(settings_rect.min.x + NODE_EDIT_AND_LABEL_BUFFER, settings_rect.min.y + settings_height);
        let changed = show_setting(ui, setting, row_position, settings_rect.width(), row_height, graph_viewport_title, node_key, current_graph_id, setting_index, graph_viewport_actions, asset_meta);

        if changed
        {
            graph_viewport_actions.push_back(GraphViewportAction::NodeSettingsChanged { node_key: *node_key });
        }

        settings_height += row_height;
    }

    settings_height
}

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
) -> bool
{
    match setting
    {
        SettingsKind::Text { label, value } =>
        {
            let mut row_ui = setting_row(ui, row_position, node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0, row_height, egui::Align::Center);
            row_ui.label(egui::RichText::new(label).size(30.0));
            let width = row_ui.available_width();
            row_ui.add_sized([width, 40.0], egui::TextEdit::singleline(value).font(egui::FontId::proportional(30.0))).changed()
        },
        SettingsKind::FilePath { label, value } =>
        {
            let mut row_ui = setting_row(ui, row_position, node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0, row_height, egui::Align::Center);
            row_ui.label(egui::RichText::new(label).size(30.0));

            let button_width = 80.0;
            let text_width = (row_ui.available_width() - button_width - row_ui.spacing().item_spacing.x).max(40.0);
            let mut changed = row_ui.add_sized([text_width, 40.0], egui::TextEdit::singleline(value).font(egui::FontId::proportional(20.0))).changed();

            if row_ui.add_sized([button_width, 40.0], egui::Button::new("select")).clicked()
            {
                if let Some(path) = FileDialog::new().set_title("select file").pick_file()
                {
                    *value = path.to_string_lossy().to_string();
                    changed = true;
                }
            }

            changed
        },
        SettingsKind::Integer { label, value } =>
        {
            let mut row_ui = setting_row(ui, row_position, node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0, row_height, egui::Align::Center);
            row_ui.label(egui::RichText::new(label).size(35.0));
            let style = row_ui.style_mut();
            style.drag_value_text_style = egui::TextStyle::Button;
            style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(35.0));
            style.spacing.interact_size = egui::vec2(100.0, 40.0);
            row_ui.add(egui::DragValue::new(value).speed(1)).changed()
        },
        SettingsKind::Slider { label, value, min, max } =>
        {
            let mut row_ui = setting_row(ui, row_position, node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0, row_height, egui::Align::Center);
            row_ui.label(egui::RichText::new(label).size(30.0));
            row_ui.add(egui::Slider::new(value, min..=max)).changed()
        },
        SettingsKind::Choice { label, value, options } =>
        {
            let row_width = (ui.clip_rect().right() - row_position.x).max(0.0);
            let mut row_ui = setting_row(ui, row_position, row_width, row_height, egui::Align::Min);
            show_combo_label(&mut row_ui, label);
            let previous_value = value.clone();
            egui::ComboBox::from_id_salt((graph_viewport_title, node_key, setting_index))
                .selected_text(value.clone())
                .show_ui(&mut row_ui, |ui|
                {
                    for option in options
                    {
                        ui.selectable_value(value, option.to_string(), option);
                    }
                });
            *value != previous_value
        },
        SettingsKind::Asset { label, value, kind } =>
        {
            let row_width = (ui.clip_rect().right() - row_position.x).max(0.0);
            let mut row_ui = setting_row(ui, row_position, row_width, row_height, egui::Align::Min);
            show_combo_label(&mut row_ui, label);

            let selected_name = if let Some(asset_id) = *value
            {
                match asset_meta.get(&asset_id)
                {
                    Some(meta) if meta.kind == kind => meta.name.as_str(),
                    _ => "unknown",
                }
            }
            else
            {
                "None"
            };

            let previous_value = *value;
            egui::ComboBox::from_id_salt((graph_viewport_title, node_key, setting_index))
                .selected_text(selected_name)
                .show_ui(&mut row_ui, |ui|
                {
                    ui.selectable_value(value, None, "None");
                    let options: BTreeMap<AssetId, &AssetMeta> = asset_meta.iter()
                        .filter(|(id, meta)| meta.kind == kind && (kind != AssetKind::NodeGraph || *id != current_graph_id))
                        .map(|(id, meta)| (*id, meta))
                        .collect();
                    for (id, meta) in options
                    {
                        ui.selectable_value(value, Some(id), &meta.name);
                    }
                });
            *value != previous_value
        },
        SettingsKind::OpenGraph { graph_id } =>
        {
            let mut row_ui = setting_row(ui, row_position, node_width - NODE_EDIT_AND_LABEL_BUFFER * 2.0, row_height, egui::Align::Center);
            if row_ui.add_sized([200.0, 40.0], egui::Button::new("open viewport")).clicked()
            {
                graph_viewport_actions.push_back(GraphViewportAction::RequestNewGraphViewportOrFocus { graph_id });
            }
            false
        },
    }
}

fn show_combo_label(row_ui: &mut egui::Ui, label: &str)
{
    let style = row_ui.style_mut();
    style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(35.0));
    style.visuals.override_text_color = Some(egui::Color32::WHITE);
    style.spacing.button_padding.y = 0.0;

    row_ui.label(egui::RichText::new(label).font(egui::FontId::proportional(35.0)).color(egui::Color32::WHITE));
    row_ui.add_space(NODE_EDIT_GAP * 2.0);
}

fn setting_row(ui: &mut egui::Ui, position: egui::Pos2, width: f32, height: f32, alignment: egui::Align) -> egui::Ui
{
    let rect = egui::Rect::from_min_size(position, egui::vec2(width, height));
    ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(alignment)),
    )
}
