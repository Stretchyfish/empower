use empower_engine::{
    node_graph::{
        node::{NodeKind, SettingsKind},
        port::{PortDefinition, PortDirection, PortKind},
    },
    value::{BaseType, ContainerKind, ValueType},
};

use super::super::GRID_SPACING;

pub const TITLE_FONT_SIZE: f32 = 40.0;
pub const PORT_FONT_SIZE: f32 = 35.0;
pub const PORT_LABEL_PADDING: f32 = GRID_SPACING;
pub const EDIT_GAP: f32 = 20.0;
pub const EDIT_WIDTH: f32 = 120.0;
pub const PORT_SPACING: f32 = GRID_SPACING * 2.0;
pub const SETTING_ROW_HEIGHT: f32 = GRID_SPACING * 2.0;
pub const PADDING: f32 = 20.0;
pub const PORT_LIST_ROW_WIDTH: f32 = 440.0;
pub const EXEC_PORT_LIST_ROW_WIDTH: f32 = 280.0;

#[derive(Clone, Copy, Debug)]
pub struct NodeLayout {
    pub size: egui::Vec2,
    pub title_height: f32,
    pub first_port_y: f32,
    pub footer_height: f32,
}

fn grid_ceil(value: f32) -> f32 {
    (value / GRID_SPACING).ceil() * GRID_SPACING
}

fn text_size(ui: &egui::Ui, text: &str, font_size: f32) -> egui::Vec2 {
    ui.painter()
        .layout_no_wrap(
            text.to_owned(),
            egui::FontId::proportional(font_size),
            egui::Color32::WHITE,
        )
        .size()
}

fn port_width(ui: &egui::Ui, port: &PortDefinition) -> f32 {
    let editor_width = if port.direction == PortDirection::Input {
        match port.compatible_types.first() {
            Some(ValueType {
                base: BaseType::Bool,
                container: ContainerKind::Single,
            }) => EDIT_GAP + checkbox_size(ui).x,
            Some(ValueType {
                base: BaseType::Integer | BaseType::Float | BaseType::Point2d,
                container: ContainerKind::Single,
            }) => EDIT_GAP + EDIT_WIDTH,
            _ => 0.0,
        }
    } else {
        0.0
    };
    PORT_LABEL_PADDING + text_size(ui, &port.name, PORT_FONT_SIZE).x + editor_width
}

pub fn checkbox_size(ui: &egui::Ui) -> egui::Vec2 {
    let style = ui.style().checkbox_style(Default::default());
    egui::Vec2::splat(ui.spacing().interact_size.y.max(style.checkbox_size))
}

impl NodeLayout {
    pub fn measure(ui: &egui::Ui, kind: &mut dyn NodeKind, title: &str) -> Self {
        let title_size = text_size(ui, title, TITLE_FONT_SIZE);
        let title_height = grid_ceil(title_size.y + PADDING).max(GRID_SPACING * 2.0);
        let inputs = kind.input_port_definitions();
        let outputs = kind.output_port_definitions();
        let input_width = inputs.iter().map(|p| port_width(ui, p)).fold(0.0, f32::max);
        let output_width = outputs
            .iter()
            .map(|p| port_width(ui, p))
            .fold(0.0, f32::max);
        let mut width =
            (title_size.x + PADDING * 2.0).max(input_width + output_width + GRID_SPACING);
        let settings = kind.settings();
        let mut settings_row_count = 0usize;
        let mut has_port_list = false;
        for setting in settings {
            if let SettingsKind::PortList { port_kind, .. } = setting {
                has_port_list = true;
                let row_width = match port_kind {
                    PortKind::Data => PORT_LIST_ROW_WIDTH + PORT_LABEL_PADDING + PADDING,
                    PortKind::Execution => EXEC_PORT_LIST_ROW_WIDTH + PORT_LABEL_PADDING * 2.0,
                };
                width = width.max(row_width);
                continue;
            }
            settings_row_count += 1;
            let (label, control_width) = match setting {
                SettingsKind::Text { label, value } => {
                    let value_width = (text_size(ui, value, 30.0).x + 24.0).clamp(140.0, 480.0);
                    (label, value_width)
                }
                SettingsKind::RichText { value, .. } => {
                    let value_width = (text_size(ui, value, 30.0).x + 24.0).clamp(140.0, 480.0);
                    ("", value_width)
                }
                SettingsKind::FilePath { label, .. } => (label, 240.0),
                SettingsKind::Integer { label, .. } => (label, 120.0),
                SettingsKind::Slider { label, .. } => (label, ui.spacing().slider_width + 100.0),
                SettingsKind::Choice { label, options, .. } => {
                    let choice_width = options
                        .iter()
                        .map(|s| text_size(ui, s, 35.0).x)
                        .fold(ui.spacing().combo_width, f32::max);
                    (label, choice_width + 40.0)
                }
                SettingsKind::Asset { label, .. } => (label, ui.spacing().combo_width + 40.0),
                SettingsKind::Variable { label, .. } => (label, ui.spacing().combo_width + 40.0),
                SettingsKind::OpenGraph { .. } => ("", 200.0),
                SettingsKind::PortList { .. } => unreachable!(),
            };
            let label_width = if label.is_empty() {
                0.0
            } else {
                text_size(ui, label, 35.0).x + EDIT_GAP
            };
            width = width.max(PADDING * 2.0 + label_width + control_width);
        }
        let settings_height = settings_row_count as f32 * SETTING_ROW_HEIGHT;
        let footer_height = if has_port_list {
            SETTING_ROW_HEIGHT
        } else {
            0.0
        };
        let first_port_y = title_height + settings_height + GRID_SPACING;
        let port_count = inputs.len().max(outputs.len());
        let height = if port_count == 0 {
            title_height + settings_height + GRID_SPACING + footer_height
        } else {
            first_port_y + (port_count - 1) as f32 * PORT_SPACING + GRID_SPACING + footer_height
        };
        Self {
            size: egui::vec2(grid_ceil(width), grid_ceil(height)),
            title_height,
            first_port_y,
            footer_height,
        }
    }

    pub fn footer_y(&self) -> f32 {
        self.size.y - self.footer_height
    }

    pub fn port_offset(&self, direction: PortDirection, index: usize) -> egui::Vec2 {
        let x = if direction == PortDirection::Input {
            0.0
        } else {
            self.size.x
        };
        egui::vec2(x, self.first_port_y + index as f32 * PORT_SPACING)
    }

    pub fn title_center_offset(&self) -> egui::Vec2 {
        egui::vec2(self.size.x / 2.0, self.title_height / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use empower_engine::node_graph::node::node_kind::{
        BranchNode, EndNode, FormulaNode, InputsNode, ListNode, OutputsNode, ReadFileNode,
        SequenceNode, SubGraphNode,
    };

    #[test]
    fn bounds_and_ports_stay_on_grid_for_runtime_content() {
        let context = egui::Context::default();
        let _ = context.run_ui(egui::RawInput::default(), |root_ui| {
            egui::CentralPanel::default().show_inside(root_ui, |ui| {
                let mut populated_inputs = InputsNode::new();
                populated_inputs.add_data_port("imu", ValueType::single(BaseType::Float));
                populated_inputs.add_data_port("target", ValueType::single(BaseType::Float));

                let mut populated_outputs = OutputsNode::new();
                populated_outputs.add_data_port("cmd", ValueType::single(BaseType::Float));

                let mut kinds: Vec<Box<dyn NodeKind>> = vec![
                    Box::new(BranchNode),
                    Box::new(ListNode::new()),
                    Box::new(ReadFileNode::asset(None)),
                    Box::new(FormulaNode::from_expression("sin(x * freq) * amp")),
                    Box::new(InputsNode::new()),
                    Box::new(populated_inputs),
                    Box::new(OutputsNode::new()),
                    Box::new(populated_outputs),
                    Box::new(SequenceNode::new()),
                    Box::new(EndNode),
                    Box::new(SubGraphNode::new()),
                ];
                for kind in &mut kinds {
                    let title = kind.name().to_owned();
                    let layout = NodeLayout::measure(ui, kind.as_mut(), &title);
                    for value in [layout.size.x, layout.size.y, layout.title_height] {
                        assert_eq!(value % GRID_SPACING, 0.0);
                    }
                    for (direction, ports) in [
                        (PortDirection::Input, kind.input_port_definitions()),
                        (PortDirection::Output, kind.output_port_definitions()),
                    ] {
                        for index in 0..ports.len() {
                            let offset = layout.port_offset(direction, index);
                            assert_eq!(offset.x % GRID_SPACING, 0.0);
                            assert_eq!(offset.y % GRID_SPACING, 0.0);
                            assert!(offset.y > layout.title_height);
                            assert!(offset.y < layout.footer_y());
                        }
                    }
                }
            });
        });
    }

    #[test]
    fn layout_grows_with_ports_and_title() {
        let context = egui::Context::default();
        let _ = context.run_ui(egui::RawInput::default(), |root_ui| {
            egui::CentralPanel::default().show_inside(root_ui, |ui| {
                let mut kind = ListNode::new();
                let before = NodeLayout::measure(ui, &mut kind, "list");
                for setting in kind.settings() {
                    if let SettingsKind::Integer { value, .. } = setting {
                        *value += 5;
                    }
                }
                let after = NodeLayout::measure(ui, &mut kind, "list");
                assert!(after.size.y >= before.size.y + 4.0 * PORT_SPACING);
                let long_title = NodeLayout::measure(
                    ui,
                    &mut kind,
                    "A very long title that must fit inside the node",
                );
                assert!(long_title.size.x > after.size.x);
                assert!(
                    long_title.size.x
                        >= text_size(
                            ui,
                            "A very long title that must fit inside the node",
                            TITLE_FONT_SIZE
                        )
                        .x + 2.0 * PADDING
                );

                let mut short_formula = FormulaNode::from_expression("a");
                let mut long_formula = FormulaNode::from_expression(
                    "f(x) = sin(x * freq) * amp + cos(x * phase) * decay + offset",
                );
                let short_layout = NodeLayout::measure(ui, &mut short_formula, "formula");
                let long_layout = NodeLayout::measure(ui, &mut long_formula, "formula");
                assert!(long_layout.size.x > short_layout.size.x);
                assert!(long_layout.size.x <= grid_ceil(480.0 + 2.0 * PADDING));
            });
        });
    }
}
