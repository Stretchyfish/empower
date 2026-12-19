use std::collections::VecDeque;

use empower_engine::node_graph::node::{
    NodeKind,
    node_kind::{
        BranchNode, FormulaNode, ImageNode, ListNode, LoopNode, PrintNode, ReadFileNode,
        SubGraphNode, VisualizeNode, WaitNode,
    },
};

use super::{GraphViewportAction, node_widget};

const PICKER_WIDTH: f32 = 286.0;
const LIST_MAX_HEIGHT: f32 = 268.0;
const ROW_HEIGHT: f32 = 26.0;

const POPUP_FILL: egui::Color32 = egui::Color32::from_rgb(36, 36, 38);
const POPUP_STROKE: egui::Color32 = egui::Color32::from_rgb(62, 62, 68);
const HEADER_FILL: egui::Color32 = egui::Color32::from_rgb(31, 31, 34);
const FOOTER_FILL: egui::Color32 = egui::Color32::from_rgb(27, 27, 30);
const DIVIDER_COLOR: egui::Color32 = egui::Color32::from_rgb(51, 51, 56);
const ROW_HOVER_FILL: egui::Color32 = egui::Color32::from_rgb(47, 47, 52);
const SELECTED_FILL: egui::Color32 = egui::Color32::from_rgb(80, 58, 40);
const SELECTED_STROKE: egui::Color32 = egui::Color32::from_rgb(165, 102, 43);
const MATCH_HIGHLIGHT_FILL: egui::Color32 = egui::Color32::from_rgb(110, 74, 42);
const MATCH_HIGHLIGHT_TEXT: egui::Color32 = egui::Color32::from_rgb(255, 215, 170);
const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(232, 232, 236);
const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(144, 144, 154);
const TEXT_DESCRIPTION: egui::Color32 = egui::Color32::from_rgb(180, 180, 190);
const TAG_FILL: egui::Color32 = egui::Color32::from_rgb(46, 46, 52);
const SELECTED_TAG_FILL: egui::Color32 = egui::Color32::from_rgb(104, 72, 42);
const SELECTED_TAG_TEXT: egui::Color32 = egui::Color32::from_rgb(247, 199, 151);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum NodeCategory {
    FlowControl,
    Math,
    DataAndIo,
    Media,
    Graph,
}

impl NodeCategory {
    const ALL: &[Self] = &[
        Self::FlowControl,
        Self::Math,
        Self::DataAndIo,
        Self::Media,
        Self::Graph,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::FlowControl => "Flow Control",
            Self::Math => "Math",
            Self::DataAndIo => "Data & I/O",
            Self::Media => "Media",
            Self::Graph => "Graph",
        }
    }

    fn accent_color(self) -> egui::Color32 {
        match self {
            Self::FlowControl => egui::Color32::from_rgb(245, 158, 11),
            Self::Math => egui::Color32::from_rgb(96, 165, 250),
            Self::DataAndIo => egui::Color32::from_rgb(192, 132, 252),
            Self::Media => egui::Color32::from_rgb(74, 222, 128),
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
        name: "Branch",
        category: NodeCategory::FlowControl,
        keywords: &["if", "else", "condition", "bool"],
        description: "Routes execution based on a boolean condition.",
        constructor: || Box::new(BranchNode),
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
        category: NodeCategory::DataAndIo,
        keywords: &["log", "output", "console", "debug", "text"],
        description: "Prints a value to the terminal output.",
        constructor: || Box::new(PrintNode),
    },
    NodeCatalogEntry {
        name: "List",
        category: NodeCategory::DataAndIo,
        keywords: &["array", "vec", "collection"],
        description: "Creates or holds a list of values.",
        constructor: || Box::new(ListNode::new()),
    },
    NodeCatalogEntry {
        name: "Read File",
        category: NodeCategory::DataAndIo,
        keywords: &["load", "fs", "text", "asset", "io"],
        description: "Reads text content from a file or asset.",
        constructor: || Box::new(ReadFileNode::asset(None)),
    },
    NodeCatalogEntry {
        name: "Image",
        category: NodeCategory::Media,
        keywords: &["img", "picture", "png", "texture", "asset"],
        description: "Outputs an image asset.",
        constructor: || Box::new(ImageNode::new()),
    },
    NodeCatalogEntry {
        name: "Visualize",
        category: NodeCategory::Media,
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

#[derive(Clone, Default, Debug)]
pub struct NodePicker {
    is_open: bool,
    search_text: String,
    anchor_screen_position: egui::Pos2,
    highlighted_index: usize,
    focus_search_on_open: bool,
    scroll_highlighted_into_view: bool,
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
        self.highlighted_index = 0;
        self.focus_search_on_open = true;
        self.scroll_highlighted_into_view = false;
        self.opened_this_frame = true;
    }

    pub fn close(&mut self) {
        self.is_open = false;
        self.search_text.clear();
        self.highlighted_index = 0;
        self.focus_search_on_open = false;
        self.scroll_highlighted_into_view = false;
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
        viewport_rect: egui::Rect,
        graph_viewport_actions: &mut VecDeque<GraphViewportAction>,
        mouse_scene_position: egui::Pos2,
    ) {
        if !self.is_open {
            return;
        }

        let (pressed_escape, pressed_up, pressed_down, pressed_enter, pointer_moved) =
            ui.ctx().input_mut(|input| {
                let escape = input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
                let up = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
                let down = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
                let enter = input.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
                let moved = input.pointer.delta() != egui::Vec2::ZERO;
                (escape, up, down, enter, moved)
            });

        if pressed_escape {
            self.close();
            return;
        }

        let query = self.search_text.trim().to_lowercase();
        let visible_entries = filter_and_order_entries(&query);

        if visible_entries.is_empty() {
            self.highlighted_index = 0;
        } else {
            if self.highlighted_index >= visible_entries.len() {
                self.highlighted_index = 0;
            }
            if pressed_up {
                self.highlighted_index = if self.highlighted_index == 0 {
                    visible_entries.len() - 1
                } else {
                    self.highlighted_index - 1
                };
                self.scroll_highlighted_into_view = true;
            } else if pressed_down {
                self.highlighted_index = (self.highlighted_index + 1) % visible_entries.len();
                self.scroll_highlighted_into_view = true;
            }
        }

        let mut picked_entry: Option<&NodeCatalogEntry> = None;
        if pressed_enter && let Some(&entry) = visible_entries.get(self.highlighted_index) {
            picked_entry = Some(entry);
        }

        let initial_position = egui::pos2(
            self.anchor_screen_position.x - PICKER_WIDTH * 0.5,
            self.anchor_screen_position.y - 20.0,
        );
        let constrain_rect = viewport_rect.shrink(8.0);
        let popup_frame = egui::Frame::popup(ui.style())
            .fill(POPUP_FILL)
            .stroke(egui::Stroke::new(1.0, POPUP_STROKE))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::same(0));

        let area_response = egui::Area::new(egui::Id::new((viewport_name, "node_picker")))
            .order(egui::Order::Foreground)
            .fixed_pos(initial_position)
            .constrain_to(constrain_rect)
            .show(ui.ctx(), |area_ui| {
                popup_frame.show(area_ui, |frame_ui| {
                    frame_ui.set_width(PICKER_WIDTH);
                    frame_ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

                    self.show_search_bar(frame_ui, viewport_name);
                    draw_horizontal_divider(frame_ui);

                    self.show_entry_list(
                        frame_ui,
                        &query,
                        &visible_entries,
                        pointer_moved,
                        &mut picked_entry,
                    );

                    draw_horizontal_divider(frame_ui);
                    let description = visible_entries
                        .get(self.highlighted_index)
                        .map(|entry| entry.description)
                        .unwrap_or("Try searching by node name, category, or keyword.");
                    show_description_bar(frame_ui, description);

                    draw_horizontal_divider(frame_ui);
                    show_footer_hints(frame_ui);
                });
            });

        self.scroll_highlighted_into_view = false;

        if let Some(entry) = picked_entry {
            let mut node_kind = (entry.constructor)();
            let title = node_kind.name().to_owned();
            let layout = node_widget::NodeLayout::measure(ui, node_kind.as_mut(), &title);
            let position = mouse_scene_position - layout.title_center_offset();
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

    fn show_search_bar(&mut self, ui: &mut egui::Ui, viewport_name: &str) {
        egui::Frame::NONE
            .fill(HEADER_FILL)
            .inner_margin(egui::Margin::symmetric(10, 8))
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
                        22.0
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
                        self.scroll_highlighted_into_view = true;
                    }

                    if !self.search_text.is_empty()
                        && ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("×").size(13.0).color(TEXT_MUTED),
                                )
                                .frame(false),
                            )
                            .clicked()
                    {
                        self.search_text.clear();
                        self.highlighted_index = 0;
                        self.focus_search_on_open = true;
                    }
                });
            });
    }

    fn show_entry_list(
        &mut self,
        ui: &mut egui::Ui,
        query: &str,
        visible_entries: &[&'static NodeCatalogEntry],
        pointer_moved: bool,
        picked_entry: &mut Option<&'static NodeCatalogEntry>,
    ) {
        egui::ScrollArea::vertical()
            .max_height(LIST_MAX_HEIGHT)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(PICKER_WIDTH - 12.0);

                        if visible_entries.is_empty() {
                            ui.add_space(14.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "No nodes match \"{}\"",
                                        self.search_text.trim()
                                    ))
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                                );
                            });
                            ui.add_space(14.0);
                            return;
                        }

                        if query.is_empty() {
                            let mut current_category: Option<NodeCategory> = None;
                            for (index, entry) in visible_entries.iter().enumerate() {
                                if current_category != Some(entry.category) {
                                    if current_category.is_some() {
                                        ui.add_space(6.0);
                                    }
                                    show_category_header(ui, entry.category);
                                    current_category = Some(entry.category);
                                }
                                self.show_entry_row(
                                    ui,
                                    index,
                                    entry,
                                    "",
                                    false,
                                    pointer_moved,
                                    picked_entry,
                                );
                            }
                        } else {
                            for (index, entry) in visible_entries.iter().enumerate() {
                                self.show_entry_row(
                                    ui,
                                    index,
                                    entry,
                                    query,
                                    true,
                                    pointer_moved,
                                    picked_entry,
                                );
                            }
                        }
                    });
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn show_entry_row(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        entry: &'static NodeCatalogEntry,
        query: &str,
        show_category_tag: bool,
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
            response.scroll_to_me(None);
        }
        if response.clicked() {
            *picked_entry = Some(entry);
        }

        let (fill, stroke) = if is_highlighted {
            (SELECTED_FILL, egui::Stroke::new(1.0, SELECTED_STROKE))
        } else if response.hovered() {
            (ROW_HOVER_FILL, egui::Stroke::NONE)
        } else {
            (egui::Color32::TRANSPARENT, egui::Stroke::NONE)
        };

        let painter = ui.painter();
        painter.rect(rect, 5.0, fill, stroke, egui::StrokeKind::Inside);

        let accent_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 10.0, rect.center().y),
            egui::vec2(3.0, 14.0),
        );
        painter.rect_filled(accent_rect, 1.5, entry.category.accent_color());

        let name_color = if is_highlighted {
            egui::Color32::WHITE
        } else {
            TEXT_PRIMARY
        };
        let name_job = build_highlighted_name_job(entry.name, query, name_color);
        let name_galley = ui.fonts_mut(|fonts| fonts.layout_job(name_job));
        let name_pos = egui::pos2(
            rect.left() + 19.0,
            rect.center().y - name_galley.size().y * 0.5,
        );
        painter.galley(name_pos, name_galley, name_color);

        if show_category_tag {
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
                entry.category.label().to_owned(),
                egui::FontId::proportional(10.5),
                tag_text_color,
            );
            let tag_size = tag_galley.size() + egui::vec2(10.0, 4.0);
            let tag_rect = egui::Rect::from_min_size(
                egui::pos2(
                    rect.right() - tag_size.x - 6.0,
                    rect.center().y - tag_size.y * 0.5,
                ),
                tag_size,
            );
            painter.rect_filled(tag_rect, 4.0, tag_fill);
            painter.galley(
                tag_rect.min + egui::vec2(5.0, 2.0),
                tag_galley,
                tag_text_color,
            );
        }
    }
}

fn show_category_header(ui: &mut egui::Ui, category: NodeCategory) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 20.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.circle_filled(
        egui::pos2(rect.left() + 10.0, rect.center().y),
        3.0,
        category.accent_color(),
    );
    painter.text(
        egui::pos2(rect.left() + 19.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        category.label().to_uppercase(),
        egui::FontId::proportional(10.0),
        TEXT_MUTED,
    );
}

fn show_description_bar(ui: &mut egui::Ui, description: &str) {
    egui::Frame::NONE
        .fill(HEADER_FILL)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(PICKER_WIDTH - 20.0);
            ui.label(
                egui::RichText::new(description)
                    .size(11.0)
                    .color(TEXT_DESCRIPTION),
            );
        });
}

fn show_footer_hints(ui: &mut egui::Ui) {
    egui::Frame::NONE
        .fill(FOOTER_FILL)
        .inner_margin(egui::Margin::symmetric(10, 5))
        .corner_radius(egui::CornerRadius {
            nw: 0,
            ne: 0,
            sw: 8,
            se: 8,
        })
        .show(ui, |ui| {
            ui.set_width(PICKER_WIDTH - 20.0);
            ui.label(
                egui::RichText::new("Up/Down Move   Enter Add   Esc Close")
                    .size(10.5)
                    .color(TEXT_MUTED),
            );
        });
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
    let font_id = egui::FontId::proportional(12.5);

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
        let mut match_format = egui::TextFormat::simple(font_id.clone(), MATCH_HIGHLIGHT_TEXT);
        match_format.background = MATCH_HIGHLIGHT_FILL;
        job.append(&name[start..end], 0.0, match_format);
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

fn filter_and_order_entries(lowercase_query: &str) -> Vec<&'static NodeCatalogEntry> {
    if lowercase_query.is_empty() {
        let mut ordered = Vec::with_capacity(NODE_CATALOG.len());
        for &category in NodeCategory::ALL {
            for entry in NODE_CATALOG {
                if entry.category == category {
                    ordered.push(entry);
                }
            }
        }
        return ordered;
    }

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
    fn empty_query_returns_all_entries_grouped_by_category() {
        let entries = filter_and_order_entries("");
        assert_eq!(entries.len(), NODE_CATALOG.len());

        let mut seen_categories = Vec::new();
        for entry in entries {
            if seen_categories.last() != Some(&entry.category) {
                assert!(
                    !seen_categories.contains(&entry.category),
                    "category {:?} appeared non-contiguously",
                    entry.category
                );
                seen_categories.push(entry.category);
            }
        }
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

        let media_matches: Vec<_> = filter_and_order_entries("media")
            .iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(media_matches, vec!["Image", "Visualize"]);
    }

    #[test]
    fn empty_search_supports_keyboard_navigation_and_enter() {
        let mut picker = NodePicker::new();
        picker.open(egui::pos2(200.0, 200.0));

        let context = egui::Context::default();
        let viewport_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));

        // Down arrow moves from index 0 (Branch) to index 1 (Loop).
        let mut down_input = egui::RawInput::default();
        down_input.events.push(egui::Event::Key {
            key: egui::Key::ArrowDown,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let mut actions = VecDeque::new();
        let _ = context.run_ui(down_input, |ui| {
            picker.show(
                ui,
                "main",
                viewport_rect,
                &mut actions,
                egui::pos2(100.0, 50.0),
            );
        });
        assert!(picker.is_open());
        assert_eq!(picker.highlighted_index, 1);
        assert!(actions.is_empty());

        // Enter picks the highlighted node (Loop) and closes the picker.
        let mut enter_input = egui::RawInput::default();
        enter_input.events.push(egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let _ = context.run_ui(enter_input, |ui| {
            picker.show(
                ui,
                "main",
                viewport_rect,
                &mut actions,
                egui::pos2(100.0, 50.0),
            );
        });
        assert!(!picker.is_open());
        assert_eq!(actions.len(), 1);
        assert!(matches!(
            actions.front(),
            Some(GraphViewportAction::PickNode { node_kind, .. }) if node_kind.name() == "loop"
        ));
    }

    #[test]
    fn escape_closes_picker() {
        let mut picker = NodePicker::new();
        picker.open(egui::pos2(200.0, 200.0));

        let context = egui::Context::default();
        let viewport_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mut escape_input = egui::RawInput::default();
        escape_input.events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let mut actions = VecDeque::new();
        let _ = context.run_ui(escape_input, |ui| {
            picker.show(ui, "main", viewport_rect, &mut actions, egui::Pos2::ZERO);
        });
        assert!(!picker.is_open());
        assert!(actions.is_empty());
    }

    #[test]
    fn left_click_outside_closes_picker() {
        let mut picker = NodePicker::new();
        picker.open(egui::pos2(200.0, 200.0));

        let context = egui::Context::default();
        let viewport_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mut actions = VecDeque::new();

        // First frame renders the picker and clears opened_this_frame.
        let _ = context.run_ui(egui::RawInput::default(), |ui| {
            picker.show(ui, "main", viewport_rect, &mut actions, egui::Pos2::ZERO);
        });
        assert!(picker.is_open());

        // Press and release far outside the picker rect.
        let outside_pos = egui::pos2(750.0, 550.0);
        let mut press_input = egui::RawInput::default();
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
            picker.show(ui, "main", viewport_rect, &mut actions, egui::Pos2::ZERO);
        });

        let mut release_input = egui::RawInput::default();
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
            picker.show(ui, "main", viewport_rect, &mut actions, egui::Pos2::ZERO);
        });

        assert!(!picker.is_open());
    }
}
