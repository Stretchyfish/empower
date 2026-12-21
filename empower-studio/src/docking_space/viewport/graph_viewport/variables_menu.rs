use std::collections::{BTreeMap, HashMap};

use empower_engine::{
    assets::{AssetId, AssetKind, AssetMeta},
    node_graph::{NodeGraph, NodeGraphKey, VariableId},
    value::{BaseType, ContainerKind, Value, ValueType},
};

use crate::studio_context::theme;

const TOGGLE_MARGIN: f32 = 12.0;
const PANEL_GAP: f32 = 6.0;
const PANEL_WIDTH: f32 = 296.0;
const PANEL_MAX_HEIGHT: f32 = 480.0;
const PANEL_HEADER_HEIGHT: f32 = 48.0;

const REMOVE_FILL: egui::Color32 = egui::Color32::from_rgb(82, 42, 44);
const REMOVE_STROKE: egui::Color32 = egui::Color32::from_rgb(132, 62, 66);
const REMOVE_TEXT: egui::Color32 = egui::Color32::from_rgb(240, 190, 192);

#[derive(Clone, Default, Debug)]
pub struct VariablesMenu {
    is_open: bool,
}

#[derive(Default)]
pub struct VariablesMenuChange {
    pub modified_graph: bool,
    pub stale_port_keys: Vec<NodeGraphKey>,
    pub pointer_over_ui: bool,
}

impl VariablesMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_open(&mut self, open: bool) {
        self.is_open = open;
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        viewport_rect: egui::Rect,
        viewport_name: &str,
        node_graph: &mut NodeGraph,
        asset_meta: &HashMap<AssetId, AssetMeta>,
    ) -> VariablesMenuChange {
        let mut change = VariablesMenuChange::default();
        let variable_count = node_graph.variables.len();

        let toggle_anchor = viewport_rect.right_top() + egui::vec2(-TOGGLE_MARGIN, TOGGLE_MARGIN);
        let toggle_response = egui::Area::new(egui::Id::new((viewport_name, "variables_toggle")))
            .order(egui::Order::Foreground)
            .fixed_pos(toggle_anchor)
            .pivot(egui::Align2::RIGHT_TOP)
            .interactable(true)
            .show(ui.ctx(), |area_ui| {
                area_ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                let label = if variable_count > 0 {
                    format!("{{x}} {}", variable_count)
                } else {
                    "{x}".to_string()
                };
                let (fill, stroke, text_color) = if self.is_open {
                    (theme::ACCENT_FILL, theme::ACCENT_STROKE, theme::ACCENT_TEXT)
                } else {
                    (theme::SURFACE_BG, theme::BORDER_STRONG, theme::TEXT_PRIMARY)
                };
                let button = egui::Button::new(
                    egui::RichText::new(label)
                        .monospace()
                        .strong()
                        .size(13.0)
                        .color(text_color),
                )
                .wrap_mode(egui::TextWrapMode::Extend)
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, stroke))
                .corner_radius(egui::CornerRadius::same(6))
                .min_size(egui::vec2(38.0, 28.0));

                let response = area_ui.add(button).on_hover_text("Graph Variables");
                if response.clicked() {
                    self.is_open = !self.is_open;
                }
            });

        if toggle_response.response.contains_pointer() {
            change.pointer_over_ui = true;
        }

        if !self.is_open {
            return change;
        }

        let panel_anchor = egui::pos2(
            viewport_rect.right() - TOGGLE_MARGIN,
            toggle_response.response.rect.bottom() + PANEL_GAP,
        );
        let panel_height = (viewport_rect.bottom() - panel_anchor.y - TOGGLE_MARGIN)
            .clamp(180.0, PANEL_MAX_HEIGHT);
        let list_max_height = (panel_height - PANEL_HEADER_HEIGHT).max(120.0);
        let panel_response = egui::Area::new(egui::Id::new((viewport_name, "variables_panel")))
            .order(egui::Order::Foreground)
            .fixed_pos(panel_anchor)
            .pivot(egui::Align2::RIGHT_TOP)
            .interactable(true)
            .show(ui.ctx(), |area_ui| {
                egui::Frame::NONE
                    .fill(theme::SURFACE_BG)
                    .stroke(egui::Stroke::new(1.0, theme::BORDER_STRONG))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(area_ui, |panel_ui| {
                        panel_ui.set_width(PANEL_WIDTH);
                        panel_ui.set_min_height(panel_height);
                        self.show_panel_contents(
                            panel_ui,
                            viewport_name,
                            node_graph,
                            asset_meta,
                            list_max_height,
                            &mut change,
                        );
                    });
            });

        if panel_response.response.contains_pointer() {
            change.pointer_over_ui = true;
        }

        change
    }

    fn show_panel_contents(
        &mut self,
        ui: &mut egui::Ui,
        viewport_name: &str,
        node_graph: &mut NodeGraph,
        asset_meta: &HashMap<AssetId, AssetMeta>,
        list_max_height: f32,
        change: &mut VariablesMenuChange,
    ) {
        ui.horizontal(|header_ui| {
            header_ui.label(
                egui::RichText::new("Local Variables")
                    .strong()
                    .size(13.0)
                    .color(theme::TEXT_PRIMARY),
            );
            header_ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |right_ui| {
                    if right_ui
                        .small_button(egui::RichText::new("+ Add").color(theme::ACCENT_TEXT))
                        .clicked()
                    {
                        let name = node_graph.variables.next_default_name();
                        node_graph.add_local_variable(
                            name,
                            ValueType::single(BaseType::Integer),
                            None,
                        );
                        change.modified_graph = true;
                    }
                },
            );
        });

        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);

        if node_graph.variables.is_empty() {
            ui.label(
                egui::RichText::new("No local variables in this graph yet.")
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
            );
            return;
        }

        let variable_snapshots: Vec<_> = node_graph.variables.variables().to_vec();
        let mut variable_to_remove: Option<VariableId> = None;

        egui::ScrollArea::vertical()
            .id_salt((viewport_name, "variables_scroll"))
            .max_height(list_max_height)
            .show(ui, |scroll_ui| {
                for variable in variable_snapshots {
                    egui::Frame::NONE
                        .fill(theme::PANEL_BG)
                        .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE))
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(egui::Margin::same(8))
                        .show(scroll_ui, |row_ui| {
                            row_ui.set_width(PANEL_WIDTH - 20.0);

                            // Top row: Name + Remove button
                            row_ui.horizontal(|top_ui| {
                                let mut name = variable.name.clone();
                                let remove_button_width = 24.0;
                                let name_width = (top_ui.available_width()
                                    - remove_button_width
                                    - top_ui.spacing().item_spacing.x)
                                    .max(80.0);
                                if top_ui
                                    .add_sized(
                                        [name_width, 22.0],
                                        egui::TextEdit::singleline(&mut name)
                                            .hint_text("variable name"),
                                    )
                                    .changed()
                                {
                                    node_graph.rename_local_variable(variable.id, name);
                                    change.modified_graph = true;
                                }

                                if top_ui
                                    .add_sized(
                                        [remove_button_width, 22.0],
                                        egui::Button::new(
                                            egui::RichText::new("x").size(12.0).color(REMOVE_TEXT),
                                        )
                                        .fill(REMOVE_FILL)
                                        .stroke(egui::Stroke::new(1.0, REMOVE_STROKE)),
                                    )
                                    .on_hover_text("Remove variable")
                                    .clicked()
                                {
                                    variable_to_remove = Some(variable.id);
                                }
                            });

                            row_ui.add_space(4.0);

                            // Bottom row: Type selector + inner list type OR inline default value editor
                            let type_row_height = (row_ui
                                .text_style_height(&egui::TextStyle::Button)
                                + row_ui.spacing().button_padding.y * 2.0)
                                .max(row_ui.spacing().interact_size.y);
                            row_ui.allocate_ui_with_layout(
                                egui::vec2(row_ui.available_width(), type_row_height),
                                egui::Layout::left_to_right(egui::Align::Min),
                                |type_ui| {
                                    #[derive(Clone, Copy, PartialEq, Eq)]
                                    enum TypeSelection {
                                        Single(BaseType),
                                        List,
                                    }

                                    let mut selection = match variable.value_type.container {
                                        ContainerKind::Single => {
                                            TypeSelection::Single(variable.value_type.base)
                                        }
                                        ContainerKind::List => TypeSelection::List,
                                    };
                                    let selected_label = match selection {
                                        TypeSelection::Single(base) => base.type_name(),
                                        TypeSelection::List => "list",
                                    };

                                    egui::ComboBox::from_id_salt((
                                        viewport_name,
                                        "var_type",
                                        variable.id,
                                    ))
                                    .width(108.0)
                                    .selected_text(selected_label)
                                    .show_ui(
                                        type_ui,
                                        |combo_ui| {
                                            for &base_type in BaseType::ALL {
                                                combo_ui.selectable_value(
                                                    &mut selection,
                                                    TypeSelection::Single(base_type),
                                                    base_type.type_name(),
                                                );
                                            }
                                            combo_ui.selectable_value(
                                                &mut selection,
                                                TypeSelection::List,
                                                "list",
                                            );
                                        },
                                    );

                                    let mut inner_base = variable.value_type.base;
                                    if selection == TypeSelection::List {
                                        egui::ComboBox::from_id_salt((
                                            viewport_name,
                                            "var_list_inner_type",
                                            variable.id,
                                        ))
                                        .width(108.0)
                                        .selected_text(inner_base.type_name())
                                        .show_ui(
                                            type_ui,
                                            |combo_ui| {
                                                for &base_type in BaseType::ALL {
                                                    combo_ui.selectable_value(
                                                        &mut inner_base,
                                                        base_type,
                                                        base_type.type_name(),
                                                    );
                                                }
                                            },
                                        );
                                    } else if let Some(new_default) = show_default_value_editor(
                                        type_ui,
                                        viewport_name,
                                        variable.id,
                                        type_row_height,
                                        &variable.default_value,
                                        asset_meta,
                                    ) && node_graph
                                        .set_local_variable_default_value(variable.id, new_default)
                                        .is_ok()
                                    {
                                        change.modified_graph = true;
                                    }

                                    let updated_type = match selection {
                                        TypeSelection::Single(base) => ValueType::single(base),
                                        TypeSelection::List => ValueType::list(inner_base),
                                    };
                                    if updated_type != variable.value_type {
                                        let stale_ports = node_graph
                                            .set_local_variable_type(variable.id, updated_type);
                                        change.stale_port_keys.extend(stale_ports);
                                        change.modified_graph = true;
                                    }
                                },
                            );
                        });
                    scroll_ui.add_space(6.0);
                }
            });

        if let Some(variable_id) = variable_to_remove {
            let stale_ports = node_graph.remove_local_variable(variable_id);
            change.stale_port_keys.extend(stale_ports);
            change.modified_graph = true;
        }
    }
}

fn show_default_value_editor(
    ui: &mut egui::Ui,
    viewport_name: &str,
    variable_id: VariableId,
    row_height: f32,
    current_value: &Value,
    asset_meta: &HashMap<AssetId, AssetMeta>,
) -> Option<Value> {
    match current_value {
        Value::Integer(value) => {
            let mut edited = *value;
            let width = ui.available_width().max(64.0);
            if ui
                .add_sized(
                    [width, row_height],
                    egui::DragValue::new(&mut edited).speed(1),
                )
                .on_hover_text("Default value")
                .changed()
            {
                return Some(Value::Integer(edited));
            }
        }
        Value::Float(value) => {
            let mut edited = *value;
            let width = ui.available_width().max(64.0);
            if ui
                .add_sized(
                    [width, row_height],
                    egui::DragValue::new(&mut edited).speed(0.1),
                )
                .on_hover_text("Default value")
                .changed()
            {
                return Some(Value::Float(edited));
            }
        }
        Value::Bool(value) => {
            let mut edited = *value;
            if ui
                .add_sized(
                    [row_height, row_height],
                    egui::Checkbox::without_text(&mut edited),
                )
                .on_hover_text("Default value")
                .changed()
            {
                return Some(Value::Bool(edited));
            }
        }
        Value::Text(value) => {
            let mut edited = value.clone();
            let width = ui.available_width().max(80.0);
            if ui
                .add_sized(
                    [width, row_height],
                    egui::TextEdit::singleline(&mut edited).hint_text("default"),
                )
                .on_hover_text("Default value")
                .changed()
            {
                return Some(Value::Text(edited));
            }
        }
        Value::Point2d(x, y) => {
            let mut edited_x = *x;
            let mut edited_y = *y;
            let half_width = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(40.0);
            let changed_x = ui
                .add_sized(
                    [half_width, row_height],
                    egui::DragValue::new(&mut edited_x).speed(0.1).prefix("x: "),
                )
                .on_hover_text("Default X")
                .changed();
            let changed_y = ui
                .add_sized(
                    [half_width, row_height],
                    egui::DragValue::new(&mut edited_y).speed(0.1).prefix("y: "),
                )
                .on_hover_text("Default Y")
                .changed();
            if changed_x || changed_y {
                return Some(Value::Point2d(edited_x, edited_y));
            }
        }
        Value::Image(asset_id) => {
            let mut edited = *asset_id;
            let selected_name = edited
                .and_then(|id| asset_meta.get(&id))
                .filter(|meta| meta.kind == AssetKind::Image)
                .map(|meta| meta.name.as_str())
                .unwrap_or("None");
            let previous = edited;
            egui::ComboBox::from_id_salt((viewport_name, "var_default_image", variable_id))
                .width(ui.available_width().max(80.0))
                .truncate()
                .selected_text(selected_name)
                .show_ui(ui, |combo_ui| {
                    combo_ui.selectable_value(&mut edited, None, "None");
                    let options: BTreeMap<AssetId, &AssetMeta> = asset_meta
                        .iter()
                        .filter(|(_, meta)| meta.kind == AssetKind::Image)
                        .map(|(id, meta)| (*id, meta))
                        .collect();
                    for (id, meta) in options {
                        combo_ui.selectable_value(&mut edited, Some(id), &meta.name);
                    }
                });
            if edited != previous {
                return Some(Value::Image(edited));
            }
        }
        Value::MathFunction(_) => {
            ui.label(
                egui::RichText::new("default function")
                    .monospace()
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
            );
        }
        Value::List(_) => {}
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn toggle_button_stays_single_line_when_count_grows_from_zero_to_one() {
        let mut menu = VariablesMenu::new();
        menu.set_open(true);
        let mut graph = NodeGraph::new("test");
        let asset_meta = HashMap::new();

        let mut themed = false;
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(640.0, 480.0))
            .build_ui(move |ui| {
                if !themed {
                    theme::apply_theme(ui.ctx());
                    themed = true;
                }
                let viewport_rect = ui.max_rect();
                menu.show(ui, viewport_rect, "test_viewport", &mut graph, &asset_meta);
            });

        harness.step();
        let initial_rect = harness.get_by_label("{x}").rect();
        harness.get_by_label("+ Add").click();
        harness.step();
        harness.step();

        let updated_rect = harness.get_by_label("{x} 1").rect();
        assert_eq!(
            updated_rect.height(),
            initial_rect.height(),
            "toggle button wrapped onto a second line: initial={initial_rect:?}, updated={updated_rect:?}"
        );
        assert!(
            updated_rect.width() > initial_rect.width(),
            "toggle button should expand horizontally for the count"
        );
    }

    #[test]
    fn list_type_combo_boxes_align_vertically() {
        let mut menu = VariablesMenu::new();
        menu.set_open(true);
        let mut graph = NodeGraph::new("test");
        graph.add_local_variable("items", ValueType::list(BaseType::Integer), None);
        let asset_meta = HashMap::new();

        let mut themed = false;
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(640.0, 480.0))
            .build_ui(move |ui| {
                if !themed {
                    theme::apply_theme(ui.ctx());
                    themed = true;
                }
                let viewport_rect = ui.max_rect();
                menu.show(ui, viewport_rect, "test_viewport", &mut graph, &asset_meta);
            });

        harness.step();
        harness.step();

        let list_rect = harness.get_by_value("list").rect();
        let inner_rect = harness.get_by_value("integer").rect();
        assert_eq!(
            list_rect.top(),
            inner_rect.top(),
            "list and inner type dropdowns should align vertically: list={list_rect:?}, inner={inner_rect:?}"
        );
        assert_eq!(list_rect.bottom(), inner_rect.bottom());
    }
}
