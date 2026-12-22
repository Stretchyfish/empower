pub const CANVAS_BG: egui::Color32 = egui::Color32::from_rgb(24, 24, 26);
pub const PANEL_BG: egui::Color32 = egui::Color32::from_rgb(31, 31, 34);
pub const FOOTER_BG: egui::Color32 = egui::Color32::from_rgb(27, 27, 30);
pub const SURFACE_BG: egui::Color32 = egui::Color32::from_rgb(36, 36, 38);
pub const WIDGET_BG: egui::Color32 = egui::Color32::from_rgb(44, 44, 49);
pub const WIDGET_HOVER_BG: egui::Color32 = egui::Color32::from_rgb(54, 54, 60);
pub const WIDGET_ACTIVE_BG: egui::Color32 = egui::Color32::from_rgb(64, 64, 71);

pub const BORDER_SUBTLE: egui::Color32 = egui::Color32::from_rgb(51, 51, 56);
pub const BORDER_STRONG: egui::Color32 = egui::Color32::from_rgb(66, 66, 74);

pub const ACCENT_FILL: egui::Color32 = egui::Color32::from_rgb(80, 58, 40);
pub const ACCENT_FILL_STRONG: egui::Color32 = egui::Color32::from_rgb(104, 72, 42);
pub const ACCENT_STROKE: egui::Color32 = egui::Color32::from_rgb(165, 102, 43);
pub const ACCENT_TEXT: egui::Color32 = egui::Color32::from_rgb(247, 199, 151);

pub const DANGER_FILL: egui::Color32 = egui::Color32::from_rgb(82, 42, 44);
pub const DANGER_STROKE: egui::Color32 = egui::Color32::from_rgb(132, 62, 66);
pub const DANGER_TEXT: egui::Color32 = egui::Color32::from_rgb(240, 190, 192);

pub const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(232, 232, 236);
pub const TEXT_SECONDARY: egui::Color32 = egui::Color32::from_rgb(180, 180, 190);
pub const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(144, 144, 154);

pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.global_style()).clone();
    let mut visuals = egui::Visuals::dark();

    visuals.panel_fill = PANEL_BG;
    visuals.window_fill = SURFACE_BG;
    visuals.window_stroke = egui::Stroke::new(1.0, BORDER_STRONG);
    visuals.window_corner_radius = egui::CornerRadius::same(8);
    visuals.menu_corner_radius = egui::CornerRadius::same(6);
    visuals.faint_bg_color = FOOTER_BG;
    visuals.extreme_bg_color = CANVAS_BG;

    visuals.selection.bg_fill = ACCENT_FILL;
    visuals.selection.stroke = egui::Stroke::new(1.0, ACCENT_STROKE);

    visuals.widgets.noninteractive.bg_fill = PANEL_BG;
    visuals.widgets.noninteractive.weak_bg_fill = PANEL_BG;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(5);

    visuals.widgets.inactive.bg_fill = WIDGET_BG;
    visuals.widgets.inactive.weak_bg_fill = WIDGET_BG;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(5);

    visuals.widgets.hovered.bg_fill = WIDGET_HOVER_BG;
    visuals.widgets.hovered.weak_bg_fill = WIDGET_HOVER_BG;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, BORDER_STRONG);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(5);

    visuals.widgets.active.bg_fill = WIDGET_ACTIVE_BG;
    visuals.widgets.active.weak_bg_fill = WIDGET_ACTIVE_BG;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, ACCENT_STROKE);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(5);

    visuals.widgets.open.bg_fill = WIDGET_HOVER_BG;
    visuals.widgets.open.weak_bg_fill = WIDGET_HOVER_BG;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, ACCENT_STROKE);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    visuals.widgets.open.corner_radius = egui::CornerRadius::same(5);

    style.visuals = visuals;
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.menu_margin = egui::Margin::same(6);

    ctx.set_global_style(style);
}

pub fn dock_style(egui_style: &egui::Style) -> egui_dock::Style {
    let tab_seam = egui::Color32::from_rgb(40, 40, 45);
    let mut style = egui_dock::Style::from_egui(egui_style);
    style.tab_bar.fill_tab_bar = true;
    style.tab_bar.bg_fill = PANEL_BG;
    style.tab_bar.hline_color = tab_seam;
    style.tab_bar.height = 28.0;

    style.tab.tab_body.bg_fill = CANVAS_BG;
    style.tab.tab_body.stroke = egui::Stroke::NONE;

    style.tab.active.bg_fill = FOOTER_BG;
    style.tab.active.text_color = TEXT_SECONDARY;
    style.tab.active.outline_color = tab_seam;

    style.tab.focused.bg_fill = FOOTER_BG;
    style.tab.focused.text_color = egui::Color32::WHITE;
    style.tab.focused.outline_color = tab_seam;

    style.tab.inactive.bg_fill = PANEL_BG;
    style.tab.inactive.text_color = TEXT_MUTED;
    style.tab.inactive.outline_color = tab_seam;

    style.tab.hovered.bg_fill = WIDGET_BG;
    style.tab.hovered.text_color = egui::Color32::WHITE;
    style.tab.hovered.outline_color = tab_seam;

    style.tab.active_with_kb_focus = style.tab.active.clone();
    style.tab.focused_with_kb_focus = style.tab.focused.clone();
    style.tab.inactive_with_kb_focus = style.tab.inactive.clone();

    style.separator.color_idle = BORDER_SUBTLE;
    style.separator.color_hovered = BORDER_STRONG;
    style.separator.color_dragged = ACCENT_STROKE;
    style
}
