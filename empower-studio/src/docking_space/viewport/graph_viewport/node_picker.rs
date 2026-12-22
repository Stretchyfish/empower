use std::collections::VecDeque;

use empower_engine::node_graph::node::{
    NodeKind,
    node_kind::{
        BranchNode, EndNode, FormulaNode, GetVariableNode, ImageNode, ListNode, LoopNode,
        NumberNode, PrintNode, ReadFileNode, SequenceNode, SetVariableNode, SubGraphNode, TextNode,
        VisualizeNode, WaitNode,
    },
};

use crate::studio_context::theme;

use super::{GraphViewportAction, node_widget};

const PICKER_WIDTH: f32 = 224.0;
const LIST_MAX_HEIGHT: f32 = 280.0;
const ROW_HEIGHT: f32 = 25.0;
const ROW_SPACING: f32 = 2.0;
const LIST_VERTICAL_PADDING: f32 = 10.0;
const HEADER_ESTIMATED_HEIGHT: f32 = 34.0;
const WINDOW_MARGIN: f32 = 8.0;

const POPUP_FILL: egui::Color32 = theme::SURFACE_BG;
const POPUP_STROKE: egui::Color32 = theme::BORDER_STRONG;
const HEADER_FILL: egui::Color32 = theme::PANEL_BG;
const DIVIDER_COLOR: egui::Color32 = theme::BORDER_SUBTLE;
const ROW_HOVER_FILL: egui::Color32 = theme::WIDGET_HOVER_BG;
const SELECTED_FILL: egui::Color32 = theme::ACCENT_FILL;
const SELECTED_STROKE: egui::Color32 = theme::ACCENT_STROKE;
const MATCH_HIGHLIGHT_TEXT: egui::Color32 = theme::ACCENT_TEXT;
const TEXT_PRIMARY: egui::Color32 = theme::TEXT_PRIMARY;
const TEXT_MUTED: egui::Color32 = theme::TEXT_MUTED;
const TAG_FILL: egui::Color32 = theme::WIDGET_BG;
const SELECTED_TAG_FILL: egui::Color32 = theme::ACCENT_FILL_STRONG;
const SELECTED_TAG_TEXT: egui::Color32 = theme::ACCENT_TEXT;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum NodeCategory {
    Values,
    FlowControl,
    Math,
    Io,
    Graph,
}

impl NodeCategory {
    const ALL: &[Self] = &[
        Self::Values,
        Self::FlowControl,
        Self::Math,
        Self::Io,
        Self::Graph,
    ];

    fn index(self) -> usize {
        self as usize
    }

    fn label(self) -> &'static str {
        match self {
            Self::Values => "Values",
            Self::FlowControl => "Flow Control",
            Self::Math => "Math",
            Self::Io => "I/O",
            Self::Graph => "Graph",
        }
    }

    fn short_label(self) -> &'static str {
        match self {
            Self::Values => "Value",
            Self::FlowControl => "Flow",
            Self::Math => "Math",
            Self::Io => "I/O",
            Self::Graph => "Graph",
        }
    }

    fn accent_color(self) -> egui::Color32 {
        match self {
            Self::Values => egui::Color32::from_rgb(45, 212, 191),
            Self::FlowControl => egui::Color32::from_rgb(245, 158, 11),
            Self::Math => egui::Color32::from_rgb(96, 165, 250),
            Self::Io => egui::Color32::from_rgb(192, 132, 252),
            Self::Graph => egui::Color32::from_rgb(34, 211, 238),
        }
    }
}

struct NodeCatalogEntry {
    name: &'static str,
    category: NodeCategory,
    keywords: &'static [&'static str],
    description: &'static str,
    constructor: fn() -> Box<dyn NodeKind>,
}

static NODE_CATALOG: &[NodeCatalogEntry] = &[
    NodeCatalogEntry {
        name: "Number",
        category: NodeCategory::Values,
        keywords: &["int", "integer", "float", "const", "constant", "literal"],
        description: "Outputs an integer or float value (inferred automatically).",
        constructor: || Box::new(NumberNode::new()),
    },
    NodeCatalogEntry {
        name: "Text",
        category: NodeCategory::Values,
        keywords: &["string", "str", "message", "const", "literal"],
        description: "Outputs a text string value.",
        constructor: || Box::new(TextNode::new()),
    },
    NodeCatalogEntry {
        name: "List",
        category: NodeCategory::Values,
        keywords: &["array", "vec", "collection"],
        description: "Creates or holds a list of values.",
        constructor: || Box::new(ListNode::new()),
    },
    NodeCatalogEntry {
        name: "Image",
        category: NodeCategory::Values,
        keywords: &["img", "picture", "png", "texture", "asset"],
        description: "Outputs an image asset.",
        constructor: || Box::new(ImageNode::new()),
    },
    NodeCatalogEntry {
        name: "Get Variable",
        category: NodeCategory::Values,
        keywords: &["var", "variable", "local", "read", "get"],
        description: "Reads the current value of a graph variable.",
        constructor: || Box::new(GetVariableNode::new()),
    },
    NodeCatalogEntry {
        name: "Set Variable",
        category: NodeCategory::Values,
        keywords: &["var", "variable", "local", "write", "assign", "set"],
        description: "Updates the value of a graph variable.",
        constructor: || Box::new(SetVariableNode::new()),
    },
    NodeCatalogEntry {
        name: "Branch",
        category: NodeCategory::FlowControl,
        keywords: &["if", "else", "condition", "bool"],
        description: "Routes execution based on a boolean condition.",
        constructor: || Box::new(BranchNode),
    },
    NodeCatalogEntry {
        name: "Sequence",
        category: NodeCategory::FlowControl,
        keywords: &["then", "order", "steps", "serial", "chain"],
        description: "Runs each connected execution output step in order.",
        constructor: || Box::new(SequenceNode::new()),
    },
    NodeCatalogEntry {
        name: "Loop",
        category: NodeCategory::FlowControl,
        keywords: &["for", "while", "repeat", "iterate"],
        description: "Repeats execution in a loop.",
        constructor: || Box::new(LoopNode::forever()),
    },
    NodeCatalogEntry {
        name: "Wait",
        category: NodeCategory::FlowControl,
        keywords: &["sleep", "delay", "pause", "timer"],
        description: "Pauses execution for a given duration.",
        constructor: || Box::new(WaitNode),
    },
    NodeCatalogEntry {
        name: "End",
        category: NodeCategory::FlowControl,
        keywords: &["stop", "exit", "return", "halt", "finish"],
        description: "Stops execution of the current graph immediately.",
        constructor: || Box::new(EndNode),
    },
    NodeCatalogEntry {
        name: "Formula",
        category: NodeCategory::Math,
        keywords: &["expr", "expression", "calc", "add", "multiply", "equation"],
        description: "Evaluates a custom math expression.",
        constructor: || Box::new(FormulaNode::new()),
    },
    NodeCatalogEntry {
        name: "Math Function",
        category: NodeCategory::Math,
        keywords: &["sin", "cos", "fn", "f(x)", "curve", "formula"],
        description: "Pre-filled formula defining f(x) = sin(x).",
        constructor: || Box::new(FormulaNode::from_expression("f(x) = sin(x)")),
    },
    NodeCatalogEntry {
        name: "Print",
        category: NodeCategory::Io,
        keywords: &["log", "output", "console", "debug", "text"],
        description: "Prints a value to the terminal output.",
        constructor: || Box::new(PrintNode),
    },
    NodeCatalogEntry {
        name: "Read File",
        category: NodeCategory::Io,
        keywords: &["load", "fs", "text", "asset", "io"],
        description: "Reads text content from a file or asset.",
        constructor: || Box::new(ReadFileNode::asset(None)),
    },
    NodeCatalogEntry {
        name: "Visualize",
        category: NodeCategory::Io,
        keywords: &[
            "show", "image", "img", "plot", "graph", "chart", "display", "viewer", "preview",
        ],
        description: "Displays an image, math function, or plot in the viewer.",
        constructor: || Box::new(VisualizeNode),
    },
    NodeCatalogEntry {
        name: "Sub Graph",
        category: NodeCategory::Graph,
        keywords: &["subgraph", "call", "module", "nested"],
        description: "Invokes another node graph as a reusable node.",
        constructor: || Box::new(SubGraphNode::new()),
    },
];

#[derive(Clone, Copy)]
enum VisibleRow {
    Category {
        category: NodeCategory,
        node_count: usize,
        is_expanded: bool,
    },
    Node {
        entry: &'static NodeCatalogEntry,
        indented: bool,
    },
}

#[derive(Clone, Default, Debug)]
pub struct NodePicker {
    is_open: bool,
    search_text: String,
    anchor_screen_position: egui::Pos2,
    expanded_categories: [bool; NodeCategory::ALL.len()],
    highlighted_index: usize,
    focus_search_on_open: bool,
    scroll_highlighted_into_view: bool,
    reset_scroll_to_top: bool,
    opened_this_frame: bool,
}

impl NodePicker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn open(&mut self, screen_position: egui::Pos2) {
        self.is_open = true;
        self.anchor_screen_position = screen_position;
        self.search_text.clear();
        self.expanded_categories = [false; NodeCategory::ALL.len()];
        self.highlighted_index = 0;
        self.focus_search_on_open = true;
        self.scroll_highlighted_into_view = false;
        self.reset_scroll_to_top = true;
        self.opened_this_frame = true;
    }

    pub fn close(&mut self) {
        self.is_open = false;
        self.search_text.clear();
        self.expanded_categories = [false; NodeCategory::ALL.len()];
        self.highlighted_index = 0;
        self.focus_search_on_open = false;
        self.scroll_highlighted_into_view = false;
        self.reset_scroll_to_top = false;
        self.opened_this_frame = false;
    }

    pub fn toggle_show(&mut self, mouse_position: &egui::Pos2) {
        if self.is_open {
            self.close();
        } else {
            self.open(*mouse_position);
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        viewport_name: &str,
        graph_viewport_actions: &mut VecDeque<GraphViewportAction>,
        placement_scene_position: egui::Pos2,
    ) {
        if !self.is_open {
            return;
        }

        let query_is_empty = self.search_text.trim().is_empty();
        let (
            pressed_escape,
            pressed_up,
            pressed_down,
            pressed_right,
            pressed_left,
            pressed_enter,
            pointer_moved,
        ) = ui.ctx().input_mut(|input| {
            let escape = input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            let up = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
            let down = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
            let right =
                query_is_empty && input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight);
            let left =
                query_is_empty && input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft);
            let enter = input.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
            let moved = input.pointer.delta() != egui::Vec2::ZERO;
            (escape, up, down, right, left, enter, moved)
        });

        if pressed_escape {
            self.close();
            return;
        }

        let query = self.search_text.trim().to_lowercase();
        let mut visible_rows = build_visible_rows(&query, &self.expanded_categories);

        if visible_rows.is_empty() {
            self.highlighted_index = 0;
        } else {
            if self.highlighted_index >= visible_rows.len() {
                self.highlighted_index = 0;
            }
            if pressed_up {
                self.highlighted_index = if self.highlighted_index == 0 {
                    visible_rows.len() - 1
                } else {
                    self.highlighted_index - 1
                };
                self.scroll_highlighted_into_view = true;
            } else if pressed_down {
                self.highlighted_index = (self.highlighted_index + 1) % visible_rows.len();
                self.scroll_highlighted_into_view = true;
            }
        }

        let mut picked_entry: Option<&NodeCatalogEntry> = None;
        if let Some(&highlighted_row) = visible_rows.get(self.highlighted_index) {
            match highlighted_row {
                VisibleRow::Category {
                    category,
                    is_expanded,
                    ..
                } => {
                    if pressed_enter {
                        self.toggle_category(category);
                        visible_rows = build_visible_rows(&query, &self.expanded_categories);
                    } else if pressed_right && !is_expanded {
                        self.expanded_categories[category.index()] = true;
                        visible_rows = build_visible_rows(&query, &self.expanded_categories);
                    } else if pressed_left && is_expanded {
                        self.expanded_categories[category.index()] = false;
                        visible_rows = build_visible_rows(&query, &self.expanded_categories);
                    }
                }
                VisibleRow::Node { entry, indented } => {
                    if pressed_enter {
                        picked_entry = Some(entry);
                    } else if pressed_left && indented {
                        self.expanded_categories[entry.category.index()] = false;
                        visible_rows = build_visible_rows(&query, &self.expanded_categories);
                        if let Some(parent_index) = visible_rows.iter().position(|row| {
                            matches!(
                                row,
                                VisibleRow::Category { category, .. } if *category == entry.category
                            )
                        }) {
                            self.highlighted_index = parent_index;
                            self.scroll_highlighted_into_view = true;
                        }
                    }
                }
            }
        }

        let constrain_rect = ui.ctx().content_rect().shrink(WINDOW_MARGIN);
        let list_content_height = list_content_height_for_rows(visible_rows.len());
        let collapsed_list_height =
            list_content_height_for_rows(NodeCategory::ALL.len()).min(LIST_MAX_HEIGHT);
        let collapsed_picker_height = HEADER_ESTIMATED_HEIGHT + collapsed_list_height;
        let max_x = (constrain_rect.right() - PICKER_WIDTH).max(constrain_rect.left());
        let max_y = (constrain_rect.bottom() - collapsed_picker_height).max(constrain_rect.top());
        let initial_position = egui::pos2(
            (self.anchor_screen_position.x - PICKER_WIDTH * 0.5)
                .clamp(constrain_rect.left(), max_x),
            (self.anchor_screen_position.y - 18.0).clamp(constrain_rect.top(), max_y),
        );
        let popup_frame = egui::Frame::popup(ui.style())
            .fill(POPUP_FILL)
            .stroke(egui::Stroke::new(1.0, POPUP_STROKE))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::same(0));

        // Position is clamped explicitly using the collapsed height so expanding rows never shifts
        // the popup upward; the list height below is capped to the remaining space to the bottom.
        let area_response = egui::Area::new(egui::Id::new((viewport_name, "node_picker")))
            .order(egui::Order::Foreground)
            .fixed_pos(initial_position)
            .constrain(false)
            .show(ui.ctx(), |area_ui| {
                popup_frame.show(area_ui, |frame_ui| {
                    frame_ui.set_width(PICKER_WIDTH);
                    frame_ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

                    self.show_search_bar(frame_ui, viewport_name);
                    draw_horizontal_divider(frame_ui);

                    let max_list_height = (constrain_rect.bottom() - frame_ui.cursor().top())
                        .clamp(0.0, LIST_MAX_HEIGHT);
                    let list_height = list_content_height.min(max_list_height);

                    self.show_row_list(
                        frame_ui,
                        &query,
                        &visible_rows,
                        list_height,
                        pointer_moved,
                        &mut picked_entry,
                    );
                });
            });

        self.scroll_highlighted_into_view = false;

        if let Some(entry) = picked_entry {
            let mut node_kind = (entry.constructor)();
            let title = node_kind.name().to_owned();
            let layout = node_widget::NodeLayout::measure(ui, node_kind.as_mut(), &title);
            let position = placement_scene_position - layout.title_center_offset();
            graph_viewport_actions.push_back(GraphViewportAction::PickNode {
                node_kind,
                position,
            });
            self.close();
            return;
        }

        let clicked_outside = !self.opened_this_frame
            && ui.ctx().input(|input| {
                input.pointer.primary_clicked()
                    && input
                        .pointer
                        .interact_pos()
                        .is_some_and(|position| !area_response.response.rect.contains(position))
            });
        self.opened_this_frame = false;

        if clicked_outside {
            self.close();
        }
    }

    fn toggle_category(&mut self, category: NodeCategory) {
        let slot = &mut self.expanded_categories[category.index()];
        *slot = !*slot;
    }

    fn show_search_bar(&mut self, ui: &mut egui::Ui, viewport_name: &str) {
        egui::Frame::NONE
            .fill(HEADER_FILL)
            .inner_margin(egui::Margin::symmetric(9, 7))
            .corner_radius(egui::CornerRadius {
                nw: 8,
                ne: 8,
                sw: 0,
                se: 0,
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let search_id = egui::Id::new((viewport_name, "node_picker_search"));
                    let clear_button_width = if self.search_text.is_empty() {
                        0.0
                    } else {
                        20.0
                    };
                    let input_width = (ui.available_width() - clear_button_width).max(80.0);

                    let edit = egui::TextEdit::singleline(&mut self.search_text)
                        .id(search_id)
                        .hint_text("Search nodes...")
                        .frame(egui::Frame::NONE)
                        .desired_width(input_width);

                    let response = ui.add(edit);
                    if self.focus_search_on_open {
                        response.request_focus();
                        self.focus_search_on_open = false;
                    }
                    if response.changed() {
                        self.highlighted_index = 0;
                        self.scroll_highlighted_into_view = false;
                        self.reset_scroll_to_top = true;
                    }

                    if !self.search_text.is_empty()
                        && ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("×").size(12.5).color(TEXT_MUTED),
                                )
                                .frame(false),
                            )
                            .clicked()
                    {
                        self.search_text.clear();
                        self.highlighted_index = 0;
                        self.reset_scroll_to_top = true;
                        self.focus_search_on_open = true;
                    }
                });
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn show_row_list(
        &mut self,
        ui: &mut egui::Ui,
        query: &str,
        visible_rows: &[VisibleRow],
        list_height: f32,
        pointer_moved: bool,
        picked_entry: &mut Option<&'static NodeCatalogEntry>,
    ) {
        let mut scroll_area = egui::ScrollArea::vertical()
            .min_scrolled_height(list_height)
            .max_height(list_height)
            .auto_shrink([false, false]);
        if self.reset_scroll_to_top {
            scroll_area = scroll_area.vertical_scroll_offset(0.0);
            self.reset_scroll_to_top = false;
        }
        scroll_area.show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin::same(5))
                .show(ui, |ui| {
                    ui.set_width(PICKER_WIDTH - 10.0);
                    ui.spacing_mut().item_spacing.y = 2.0;

                    if visible_rows.is_empty() {
                        ui.add_space(12.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "No nodes match \"{}\"",
                                    self.search_text.trim()
                                ))
                                .size(11.5)
                                .color(TEXT_MUTED),
                            );
                        });
                        ui.add_space(12.0);
                        return;
                    }

                    for (index, &row) in visible_rows.iter().enumerate() {
                        match row {
                            VisibleRow::Category {
                                category,
                                node_count,
                                is_expanded,
                            } => {
                                self.show_category_row(
                                    ui,
                                    index,
                                    category,
                                    node_count,
                                    is_expanded,
                                    pointer_moved,
                                );
                            }
                            VisibleRow::Node { entry, indented } => {
                                self.show_node_row(
                                    ui,
                                    index,
                                    entry,
                                    query,
                                    indented,
                                    pointer_moved,
                                    picked_entry,
                                );
                            }
                        }
                    }
                });
        });
    }

    fn show_category_row(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        category: NodeCategory,
        node_count: usize,
        is_expanded: bool,
        pointer_moved: bool,
    ) {
        let is_highlighted = index == self.highlighted_index;
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), ROW_HEIGHT),
            egui::Sense::click(),
        );

        if pointer_moved && response.hovered() {
            self.highlighted_index = index;
        }
        if is_highlighted && self.scroll_highlighted_into_view {
            let align = (index == 0).then_some(egui::Align::TOP);
            ui.scroll_to_rect(rect.expand2(egui::vec2(0.0, 6.0)), align);
        }
        if response.clicked() {
            self.highlighted_index = index;
            self.toggle_category(category);
        }

        let (fill, stroke) = row_background(is_highlighted, response.hovered());
        let painter = ui.painter();
        painter.rect(rect, 5.0, fill, stroke, egui::StrokeKind::Inside);

        let chevron = if is_expanded { "v" } else { ">" };
        painter.text(
            egui::pos2(rect.left() + 11.0, rect.center().y),
            egui::Align2::CENTER_CENTER,
            chevron,
            egui::FontId::proportional(10.0),
            TEXT_MUTED,
        );

        painter.circle_filled(
            egui::pos2(rect.left() + 23.0, rect.center().y),
            3.0,
            category.accent_color(),
        );

        let label_color = if is_highlighted {
            egui::Color32::WHITE
        } else {
            TEXT_PRIMARY
        };
        painter.text(
            egui::pos2(rect.left() + 32.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            category.label(),
            egui::FontId::proportional(12.0),
            label_color,
        );

        painter.text(
            egui::pos2(rect.right() - 8.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            node_count.to_string(),
            egui::FontId::proportional(10.0),
            TEXT_MUTED,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn show_node_row(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        entry: &'static NodeCatalogEntry,
        query: &str,
        indented: bool,
        pointer_moved: bool,
        picked_entry: &mut Option<&'static NodeCatalogEntry>,
    ) {
        let is_highlighted = index == self.highlighted_index;
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), ROW_HEIGHT),
            egui::Sense::click(),
        );

        if pointer_moved && response.hovered() {
            self.highlighted_index = index;
        }
        if is_highlighted && self.scroll_highlighted_into_view {
            let align = (index == 0).then_some(egui::Align::TOP);
            ui.scroll_to_rect(rect.expand2(egui::vec2(0.0, 6.0)), align);
        }
        if response.clicked() {
            *picked_entry = Some(entry);
        }

        let (fill, stroke) = row_background(is_highlighted, response.hovered());
        let painter = ui.painter();
        painter.rect(rect, 5.0, fill, stroke, egui::StrokeKind::Inside);

        let text_left = if indented {
            rect.left() + 24.0
        } else {
            let accent_rect = egui::Rect::from_center_size(
                egui::pos2(rect.left() + 9.0, rect.center().y),
                egui::vec2(2.5, 12.0),
            );
            painter.rect_filled(accent_rect, 1.25, entry.category.accent_color());
            rect.left() + 17.0
        };

        let name_color = if is_highlighted {
            egui::Color32::WHITE
        } else {
            TEXT_PRIMARY
        };
        let name_job = build_highlighted_name_job(entry.name, query, name_color);
        let name_galley = ui.fonts_mut(|fonts| fonts.layout_job(name_job));
        let name_pos = egui::pos2(text_left, rect.center().y - name_galley.size().y * 0.5);
        painter.galley(name_pos, name_galley, name_color);

        if !indented {
            let tag_text_color = if is_highlighted {
                SELECTED_TAG_TEXT
            } else {
                TEXT_MUTED
            };
            let tag_fill = if is_highlighted {
                SELECTED_TAG_FILL
            } else {
                TAG_FILL
            };
            let tag_galley = painter.layout_no_wrap(
                entry.category.short_label().to_owned(),
                egui::FontId::proportional(9.5),
                tag_text_color,
            );
            let tag_size = tag_galley.size() + egui::vec2(10.0, 3.0);
            let tag_rect = egui::Rect::from_min_size(
                egui::pos2(
                    rect.right() - tag_size.x - 6.0,
                    rect.center().y - tag_size.y * 0.5,
                ),
                tag_size,
            );
            painter.rect_filled(tag_rect, 4.0, tag_fill);
            painter.galley(
                tag_rect.min + egui::vec2(5.0, 1.5),
                tag_galley,
                tag_text_color,
            );
        }

        response.on_hover_text(entry.description);
    }
}

fn list_content_height_for_rows(row_count: usize) -> f32 {
    if row_count == 0 {
        48.0
    } else {
        row_count as f32 * ROW_HEIGHT
            + (row_count.saturating_sub(1)) as f32 * ROW_SPACING
            + LIST_VERTICAL_PADDING
    }
}

fn row_background(is_highlighted: bool, is_hovered: bool) -> (egui::Color32, egui::Stroke) {
    if is_highlighted {
        (SELECTED_FILL, egui::Stroke::new(1.0, SELECTED_STROKE))
    } else if is_hovered {
        (ROW_HOVER_FILL, egui::Stroke::NONE)
    } else {
        (egui::Color32::TRANSPARENT, egui::Stroke::NONE)
    }
}

fn draw_horizontal_divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(PICKER_WIDTH, 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, DIVIDER_COLOR);
}

fn build_highlighted_name_job(
    name: &str,
    lowercase_query: &str,
    base_color: egui::Color32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let font_id = egui::FontId::proportional(12.0);

    if lowercase_query.is_empty() {
        job.append(name, 0.0, egui::TextFormat::simple(font_id, base_color));
        return job;
    }

    let name_lower = name.to_lowercase();
    if let Some(start) = name_lower.find(lowercase_query) {
        let end = start + lowercase_query.len();
        if start > 0 {
            job.append(
                &name[..start],
                0.0,
                egui::TextFormat::simple(font_id.clone(), base_color),
            );
        }
        job.append(
            &name[start..end],
            0.0,
            egui::TextFormat::simple(font_id.clone(), MATCH_HIGHLIGHT_TEXT),
        );
        if end < name.len() {
            job.append(
                &name[end..],
                0.0,
                egui::TextFormat::simple(font_id, base_color),
            );
        }
    } else {
        job.append(name, 0.0, egui::TextFormat::simple(font_id, base_color));
    }

    job
}

fn build_visible_rows(
    lowercase_query: &str,
    expanded_categories: &[bool; NodeCategory::ALL.len()],
) -> Vec<VisibleRow> {
    if lowercase_query.is_empty() {
        let mut rows = Vec::new();
        for &category in NodeCategory::ALL {
            let entries: Vec<_> = NODE_CATALOG
                .iter()
                .filter(|entry| entry.category == category)
                .collect();
            if entries.is_empty() {
                continue;
            }
            let is_expanded = expanded_categories[category.index()];
            rows.push(VisibleRow::Category {
                category,
                node_count: entries.len(),
                is_expanded,
            });
            if is_expanded {
                for entry in entries {
                    rows.push(VisibleRow::Node {
                        entry,
                        indented: true,
                    });
                }
            }
        }
        return rows;
    }

    filter_and_order_entries(lowercase_query)
        .into_iter()
        .map(|entry| VisibleRow::Node {
            entry,
            indented: false,
        })
        .collect()
}

fn filter_and_order_entries(lowercase_query: &str) -> Vec<&'static NodeCatalogEntry> {
    let mut scored: Vec<(u8, &'static NodeCatalogEntry)> = NODE_CATALOG
        .iter()
        .filter_map(|entry| score_entry(entry, lowercase_query).map(|score| (score, entry)))
        .collect();

    scored.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| left.1.name.cmp(right.1.name))
    });

    scored.into_iter().map(|(_, entry)| entry).collect()
}

fn score_entry(entry: &NodeCatalogEntry, lowercase_query: &str) -> Option<u8> {
    let name_lower = entry.name.to_lowercase();
    if name_lower.starts_with(lowercase_query) {
        return Some(100);
    }
    if name_lower
        .split_whitespace()
        .skip(1)
        .any(|word| word.starts_with(lowercase_query))
    {
        return Some(85);
    }
    if name_lower.contains(lowercase_query) {
        return Some(70);
    }
    if entry
        .keywords
        .iter()
        .any(|keyword| keyword.starts_with(lowercase_query))
    {
        return Some(60);
    }
    if entry
        .category
        .label()
        .to_lowercase()
        .contains(lowercase_query)
    {
        return Some(50);
    }
    if entry
        .keywords
        .iter()
        .any(|keyword| keyword.contains(lowercase_query))
    {
        return Some(45);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browse_mode_starts_collapsed_and_expands_selected_category() {
        let mut expanded = [false; NodeCategory::ALL.len()];
        let collapsed_rows = build_visible_rows("", &expanded);
        assert_eq!(collapsed_rows.len(), NodeCategory::ALL.len());
        assert!(collapsed_rows.iter().all(|row| matches!(
            row,
            VisibleRow::Category {
                is_expanded: false,
                ..
            }
        )));

        expanded[NodeCategory::Math.index()] = true;
        let expanded_rows = build_visible_rows("", &expanded);
        assert_eq!(expanded_rows.len(), NodeCategory::ALL.len() + 2);
    }

    #[test]
    fn search_ranks_prefix_matches_above_substring_matches() {
        let entries = filter_and_order_entries("ma");
        let names: Vec<_> = entries.iter().map(|entry| entry.name).collect();
        assert_eq!(names[0], "Math Function");
        assert!(names[1..].contains(&"Image"));
    }

    #[test]
    fn search_matches_keywords_and_categories() {
        let if_matches = filter_and_order_entries("if");
        assert_eq!(if_matches.first().map(|e| e.name), Some("Branch"));

        let delay_matches = filter_and_order_entries("delay");
        assert_eq!(delay_matches.first().map(|e| e.name), Some("Wait"));

        let plot_matches = filter_and_order_entries("plot");
        assert_eq!(plot_matches.first().map(|e| e.name), Some("Visualize"));

        let float_matches = filter_and_order_entries("float");
        assert_eq!(float_matches.first().map(|e| e.name), Some("Number"));

        let var_matches: Vec<_> = filter_and_order_entries("var")
            .iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(var_matches, vec!["Get Variable", "Set Variable"]);

        let values_matches: Vec<_> = filter_and_order_entries("values")
            .iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(
            values_matches,
            vec![
                "Get Variable",
                "Image",
                "List",
                "Number",
                "Set Variable",
                "Text"
            ]
        );
    }

    #[test]
    fn highlighted_match_uses_color_without_background_padding() {
        let job = build_highlighted_name_job("Branch", "a", TEXT_PRIMARY);
        assert_eq!(job.text, "Branch");
        assert_eq!(job.sections.len(), 3);
        assert!(
            job.sections
                .iter()
                .all(|section| section.format.background == egui::Color32::TRANSPARENT)
        );
        assert_eq!(job.sections[1].format.color, MATCH_HIGHLIGHT_TEXT);
    }

    #[test]
    fn keyboard_unfolds_category_picks_node_and_resets_on_reopen() {
        let mut picker = NodePicker::new();
        picker.open(egui::pos2(200.0, 200.0));

        let context = egui::Context::default();
        let window_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mut actions = VecDeque::new();

        let send_key = |picker: &mut NodePicker, actions: &mut VecDeque<_>, key: egui::Key| {
            let mut input = egui::RawInput {
                screen_rect: Some(window_rect),
                ..Default::default()
            };
            input.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
            let _ = context.run_ui(input, |ui| {
                picker.show(ui, "main", actions, egui::pos2(100.0, 50.0));
            });
        };

        // Right arrow expands Values (index 0).
        send_key(&mut picker, &mut actions, egui::Key::ArrowRight);
        assert!(picker.expanded_categories[NodeCategory::Values.index()]);
        assert!(actions.is_empty());

        // Down twice moves from Values (0) -> Number (1) -> Text (2).
        send_key(&mut picker, &mut actions, egui::Key::ArrowDown);
        send_key(&mut picker, &mut actions, egui::Key::ArrowDown);
        assert_eq!(picker.highlighted_index, 2);

        // Enter picks Text and closes the picker.
        send_key(&mut picker, &mut actions, egui::Key::Enter);
        assert!(!picker.is_open());
        assert_eq!(actions.len(), 1);
        assert!(matches!(
            actions.front(),
            Some(GraphViewportAction::PickNode { node_kind, .. }) if node_kind.name() == "text"
        ));

        // Reopening resets categories to collapsed.
        picker.open(egui::pos2(200.0, 200.0));
        assert!(picker.expanded_categories.iter().all(|&is_open| !is_open));
    }

    #[test]
    fn escape_closes_picker() {
        let mut picker = NodePicker::new();
        picker.open(egui::pos2(200.0, 200.0));

        let context = egui::Context::default();
        let window_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mut escape_input = egui::RawInput {
            screen_rect: Some(window_rect),
            ..Default::default()
        };
        escape_input.events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let mut actions = VecDeque::new();
        let _ = context.run_ui(escape_input, |ui| {
            picker.show(ui, "main", &mut actions, egui::Pos2::ZERO);
        });
        assert!(!picker.is_open());
        assert!(actions.is_empty());
    }

    #[test]
    fn left_click_outside_closes_picker() {
        let mut picker = NodePicker::new();
        picker.open(egui::pos2(200.0, 200.0));

        let context = egui::Context::default();
        let window_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mut actions = VecDeque::new();

        // First frame renders the picker and clears opened_this_frame.
        let initial_input = egui::RawInput {
            screen_rect: Some(window_rect),
            ..Default::default()
        };
        let _ = context.run_ui(initial_input, |ui| {
            picker.show(ui, "main", &mut actions, egui::Pos2::ZERO);
        });
        assert!(picker.is_open());

        // Press and release far outside the picker rect.
        let outside_pos = egui::pos2(750.0, 550.0);
        let mut press_input = egui::RawInput {
            screen_rect: Some(window_rect),
            ..Default::default()
        };
        press_input
            .events
            .push(egui::Event::PointerMoved(outside_pos));
        press_input.events.push(egui::Event::PointerButton {
            pos: outside_pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        let _ = context.run_ui(press_input, |ui| {
            picker.show(ui, "main", &mut actions, egui::Pos2::ZERO);
        });

        let mut release_input = egui::RawInput {
            screen_rect: Some(window_rect),
            ..Default::default()
        };
        release_input
            .events
            .push(egui::Event::PointerMoved(outside_pos));
        release_input.events.push(egui::Event::PointerButton {
            pos: outside_pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        let _ = context.run_ui(release_input, |ui| {
            picker.show(ui, "main", &mut actions, egui::Pos2::ZERO);
        });

        assert!(!picker.is_open());
    }

    #[test]
    fn expanding_near_bottom_only_grows_downward_and_never_shifts_top_upward() {
        let mut picker = NodePicker::new();
        let window_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let max_bottom = window_rect.bottom() - WINDOW_MARGIN;
        let area_id = egui::Id::new(("main", "node_picker"));

        // Open near the bottom so collapsed picker fits with some room below,
        // but expanding categories would exceed the window bottom if unconstrained.
        picker.open(egui::pos2(300.0, 390.0));

        let context = egui::Context::default();
        let mut actions = VecDeque::new();

        let run_frame = |picker: &mut NodePicker, actions: &mut VecDeque<_>| {
            let input = egui::RawInput {
                screen_rect: Some(window_rect),
                ..Default::default()
            };
            let _ = context.run_ui(input, |ui| {
                picker.show(ui, "main", actions, egui::Pos2::ZERO);
            });
            context
                .memory(|memory| memory.area_rect(area_id))
                .expect("node picker area rect should be recorded")
        };

        let collapsed_rect = run_frame(&mut picker, &mut actions);

        // Expand two categories so desired list height exceeds remaining space to the window bottom.
        picker.expanded_categories[NodeCategory::Values.index()] = true;
        picker.expanded_categories[NodeCategory::FlowControl.index()] = true;

        // Run two frames so egui layout settles after expansion.
        let _ = run_frame(&mut picker, &mut actions);
        let expanded_rect = run_frame(&mut picker, &mut actions);

        assert_eq!(
            expanded_rect.top(),
            collapsed_rect.top(),
            "picker top edge must stay fixed and never expand upward"
        );
        assert!(
            expanded_rect.bottom() > collapsed_rect.bottom(),
            "picker should expand downward into available space"
        );
        assert!(
            expanded_rect.bottom() <= max_bottom + 2.0,
            "picker bottom ({}) should stay within window bottom margin ({max_bottom})",
            expanded_rect.bottom()
        );
    }

    #[test]
    fn opening_at_window_bottom_stays_anchored_when_expanded() {
        let mut picker = NodePicker::new();
        let window_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let max_bottom = window_rect.bottom() - WINDOW_MARGIN;
        let area_id = egui::Id::new(("main", "node_picker"));

        // Open right at the bottom edge of the window.
        picker.open(egui::pos2(300.0, 595.0));

        let context = egui::Context::default();
        let mut actions = VecDeque::new();

        let run_frame = |picker: &mut NodePicker, actions: &mut VecDeque<_>| {
            let input = egui::RawInput {
                screen_rect: Some(window_rect),
                ..Default::default()
            };
            let _ = context.run_ui(input, |ui| {
                picker.show(ui, "main", actions, egui::Pos2::ZERO);
            });
            context
                .memory(|memory| memory.area_rect(area_id))
                .expect("node picker area rect should be recorded")
        };

        let collapsed_rect = run_frame(&mut picker, &mut actions);

        picker.expanded_categories[NodeCategory::FlowControl.index()] = true;
        let _ = run_frame(&mut picker, &mut actions);
        let expanded_rect = run_frame(&mut picker, &mut actions);

        assert_eq!(
            expanded_rect.top(),
            collapsed_rect.top(),
            "picker top edge must not shift upward when expanded at the window bottom"
        );
        assert!(
            expanded_rect.bottom() <= max_bottom + 2.0,
            "picker bottom ({}) should stay within window bottom margin ({max_bottom})",
            expanded_rect.bottom()
        );
    }
}
