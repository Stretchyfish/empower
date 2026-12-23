use std::collections::VecDeque;

use crate::{
    docking_space::{
        Viewport,
        viewport::{GraphViewport, TextEditorViewport},
    },
    studio_context::{Log, StudioContext},
    user_inputs::UserInputs,
};
use empower_engine::assets::{ASSET_FOLDER_ASSET_ID, AssetId, AssetKind, AssetMeta, Assets};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct ContentBrowserViewport {
    #[serde(skip, default = "default_content_browser_directory")]
    current_directory: AssetId,

    #[serde(skip)]
    hovered_asset: Option<AssetId>,

    #[serde(skip)]
    selected_asset: Option<AssetId>,

    #[serde(skip)]
    quick_menu: Option<egui::Pos2>,

    #[serde(skip)]
    renaming_file: Option<ViewportRenameState>,
}

fn default_content_browser_directory() -> AssetId {
    ASSET_FOLDER_ASSET_ID
}

impl ContentBrowserViewport {
    pub fn new() -> Self {
        Self {
            current_directory: default_content_browser_directory(),
            hovered_asset: None,
            selected_asset: None,
            quick_menu: None,

            renaming_file: None,
        }
    }
}

pub fn show(
    content_browser_viewport: &mut ContentBrowserViewport,
    ui: &mut egui::Ui,
    studio_context: &mut StudioContext,
    _: &String,
    user_inputs: &UserInputs,
) {
    let developer_mode = studio_context.get_settings().developer_mode;

    if ui.max_rect().contains(user_inputs.mouse_position) {
        content_browser_viewport.process_user_inputs(user_inputs);
    }

    let mut actions = Vec::new();

    content_browser_viewport.show_asset_import_and_directory_navigation(ui, studio_context);
    content_browser_viewport.show_breadcrum_path(ui, studio_context, &mut actions);
    ui.separator();

    content_browser_viewport.show_content_browser_elements_panel(
        ui,
        studio_context,
        user_inputs,
        &mut actions,
    );

    if developer_mode {
        show_content_browser_debug_info(content_browser_viewport, ui);
    }

    content_browser_viewport.process_actions(actions, studio_context);
}

impl ContentBrowserViewport {
    pub fn show_asset_import_and_directory_navigation(
        &self,
        ui: &mut egui::Ui,
        studio_context: &mut StudioContext,
    ) {
        ui.horizontal(|ui| {
            if ui.button("import asset").clicked() {
                studio_context.request_import_asset();
            }

            if ui.button("👈").clicked() {
                studio_context.add_log(Log::info("not implemented yet"));
            }

            if ui.button("👉").clicked() {
                studio_context.add_log(Log::info("not implemented yet"));
            }
        });
    }

    pub fn show_breadcrum_path(
        &self,
        ui: &mut egui::Ui,
        studio_context: &StudioContext,
        actions: &mut Vec<ContentBrowserViewportAction>,
    ) {
        let meta = &studio_context.get_project().assets.meta;

        ui.horizontal(|ui| {
            let mut clicked_breadcrum_path_button = None;

            let mut breadcrum_path_assets = VecDeque::new();

            let mut next_meta_to_check = meta
                .get(&self.current_directory)
                .expect("Tried to access current directory, but it doesn't exist");
            while next_meta_to_check.parent.is_some() {
                breadcrum_path_assets.push_front(next_meta_to_check);
                next_meta_to_check = meta.get(&next_meta_to_check.parent.unwrap()).unwrap();
            }
            breadcrum_path_assets.push_front(next_meta_to_check);

            for folder_asset in breadcrum_path_assets {
                let breadcrum_path_button =
                    egui::Button::new(folder_asset.name.clone()).frame(false);

                let breadcrum_path_response = ui.add(breadcrum_path_button);

                if breadcrum_path_response.clicked() {
                    clicked_breadcrum_path_button = Some(folder_asset.id);
                }

                ui.label("/");
            }

            if let Some(folder_id) = clicked_breadcrum_path_button {
                actions.push(ContentBrowserViewportAction::ChangeDirectory(folder_id));
            }
        });
    }

    pub fn show_content_browser_elements_panel(
        &mut self,
        ui: &mut egui::Ui,
        studio_context: &mut StudioContext,
        user_inputs: &UserInputs,
        actions: &mut Vec<ContentBrowserViewportAction>,
    ) {
        egui::panel::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(0, 4)))
            .show_inside(ui, |ui| {
                if self.quick_menu.is_some() {
                    self.show_quick_feature_window(
                        ui,
                        &self.quick_menu.unwrap(),
                        studio_context,
                        actions,
                    );
                }

                let meta = &studio_context.get_project().assets.meta;

                // self.hovering_asset = None; // This will get set back to the actually hovered asset if the user is still hovering in show_asset
                let mut hovered_asset = false;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for asset_meta in meta.values() {
                            if asset_meta.parent == Some(self.current_directory) {
                                self.show_asset(
                                    ui,
                                    asset_meta,
                                    user_inputs,
                                    &mut hovered_asset,
                                    actions,
                                );
                            }
                        }
                    });
                });

                if self.hovered_asset.is_some() && !hovered_asset {
                    actions.push(ContentBrowserViewportAction::NoLongerHoveringAssets);
                }
            });

        if !ui.max_rect().contains(user_inputs.mouse_position) {}
    }

    fn show_asset(
        &mut self,
        ui: &mut egui::Ui,
        asset_meta: &AssetMeta,
        user_inputs: &UserInputs,
        hovered_asset: &mut bool,
        actions: &mut Vec<ContentBrowserViewportAction>,
    ) {
        let rename = self
            .renaming_file
            .as_mut()
            .filter(|state| state.id == asset_meta.id);
        let item_width = if rename.is_some() { 130.0 } else { 70.0 };
        ui.vertical(|ui| {
            ui.allocate_ui_with_layout(
                egui::Vec2::new(item_width, 0.0),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    let asset_icon = match asset_meta.kind {
                        AssetKind::Folder => String::from("📁"),
                        AssetKind::Image => String::from("📷"),
                        _ => String::from("📃"),
                    };

                    let asset_is_selected_or_hovered = Some(asset_meta.id) == self.selected_asset
                        || Some(asset_meta.id) == self.hovered_asset;

                    let selectable_label = egui::Button::selectable(
                        asset_is_selected_or_hovered,
                        egui::RichText::new(asset_icon.clone())
                            .font(egui::FontId::proportional(70.0)),
                    )
                    .sense(egui::Sense::click_and_drag());
                    let selectable_asset_response = ui
                        .add(selectable_label)
                        .on_hover_text(asset_meta.name.clone());

                    if let Some(rename_state) = rename {
                        let mut edit =
                            egui::TextEdit::singleline(&mut rename_state.potential_new_name)
                                .show(ui);

                        // Skip commit/cancel checks on the first frame so the click or key
                        // that opened inline rename does not immediately close it.
                        if rename_state.just_started {
                            edit.response.request_focus();
                            edit.response.scroll_to_me(None);
                            if asset_meta.kind == AssetKind::Scene {
                                use egui::text::{CCursor, CCursorRange};
                                let end = rename_state.potential_new_name.chars().count();
                                edit.state.cursor.set_char_range(Some(CCursorRange::two(
                                    CCursor::new(0),
                                    CCursor::new(end),
                                )));
                                edit.state.store(ui.ctx(), edit.response.id);
                            }
                            rename_state.just_started = false;
                        } else if user_inputs.clicked_enter {
                            actions.push(ContentBrowserViewportAction::CommitRename);
                        } else if user_inputs.clicked_esp || edit.response.clicked_elsewhere() {
                            actions.push(ContentBrowserViewportAction::CancelRename);
                        } else if !edit.response.has_focus() {
                            edit.response.request_focus();
                        }

                        return;
                    }

                    let potentially_shortened_asset_name =
                        shorten_text(asset_meta.name.clone(), 11);
                    ui.label(potentially_shortened_asset_name);

                    if selectable_asset_response.drag_started() {
                        actions.push(ContentBrowserViewportAction::StartedDraggingAsset(
                            asset_meta.id,
                        ));
                    }

                    if selectable_asset_response.drag_stopped() {
                        actions.push(ContentBrowserViewportAction::StoppedDraggingAsset);
                    }

                    if selectable_asset_response.hovered() {
                        actions.push(ContentBrowserViewportAction::HoveringAsset(asset_meta.id));
                        *hovered_asset = true;
                    }

                    if selectable_asset_response.clicked() {
                        actions.push(ContentBrowserViewportAction::SelectedAsset(asset_meta.id));
                    }

                    if selectable_asset_response.double_clicked() {
                        match asset_meta.kind {
                            AssetKind::Folder => {
                                actions.push(ContentBrowserViewportAction::ClearSelectedAsset);
                                actions.push(ContentBrowserViewportAction::ChangeDirectory(
                                    asset_meta.id,
                                ));
                            }
                            AssetKind::NodeGraph => {
                                actions.push(
                                    ContentBrowserViewportAction::RequestStudioToOpenViewport(
                                        Viewport::Graph {
                                            graph_viewport: GraphViewport::new(asset_meta.id),
                                        },
                                    ),
                                );
                            }
                            AssetKind::Image => {
                                actions.push(
                                    ContentBrowserViewportAction::RequestStudioToOpenViewport(
                                        Viewport::ImageViewer {
                                            image_asset_id: asset_meta.id,
                                        },
                                    ),
                                );
                            }
                            AssetKind::Json => {
                                actions.push(
                                    ContentBrowserViewportAction::RequestStudioToOpenViewport(
                                        Viewport::TextEditor {
                                            text_editor_viewport: TextEditorViewport::with_asset(
                                                asset_meta.id,
                                            ),
                                        },
                                    ),
                                );
                            }
                            AssetKind::Scene => {}
                        }
                    }
                },
            );
        });
    }

    pub fn process_user_inputs(&mut self, user_inputs: &UserInputs) {
        if user_inputs.clicked_secondary_mouse_button {
            if self.quick_menu.is_none() {
                self.quick_menu = Some(user_inputs.mouse_position);
                return;
            }

            self.quick_menu = None;
        }

        // @TODO, add back that left click can stop quick menu

        if self.quick_menu.is_none()
            && self.renaming_file.is_none()
            && (user_inputs.clicked_esp
                || user_inputs.clicked_primary_mouse_button
                || user_inputs.clicked_secondary_mouse_button)
            && self.selected_asset.is_some()
        {
            self.selected_asset = None;
        }
    }

    fn create_scene_asset(
        &mut self,
        studio_context: &mut StudioContext,
        scene_name: &str,
    ) -> Option<AssetId> {
        let scene_asset_id = match studio_context.get_project_mut().assets.create_asset(
            Some(self.current_directory),
            AssetKind::Scene,
            scene_name,
        ) {
            Ok(scene_asset_id) => scene_asset_id,
            Err(error) => {
                studio_context.add_log(Log::warning(error.as_str()));
                return None;
            }
        };

        let Some(asset_name) = studio_context
            .get_project()
            .assets
            .meta
            .get(&scene_asset_id)
            .map(|meta| meta.name.clone())
        else {
            studio_context.add_log(Log::warning("created scene metadata is missing"));
            return None;
        };

        self.renaming_file = Some(ViewportRenameState::new(asset_name, scene_asset_id));
        self.quick_menu = None;
        Some(scene_asset_id)
    }

    fn show_quick_feature_window(
        &mut self,
        ui: &mut egui::Ui,
        mouse_position_when_activated: &egui::Pos2,
        studio_context: &mut StudioContext,
        actions: &mut Vec<ContentBrowserViewportAction>,
    ) {
        egui::Window::new("")
            .current_pos(egui::Pos2 {
                x: mouse_position_when_activated.x - 100.0,
                y: mouse_position_when_activated.y - 15.0,
            })
            .min_size(egui::Vec2 { x: 200.0, y: 200.0 })
            .max_size(egui::Vec2 { x: 200.0, y: 200.0 })
            .title_bar(false)
            .show(ui.ctx(), |ui| {
                if ui
                    .add(
                        egui::Button::new("create folder")
                            .min_size(egui::Vec2 { x: 190.0, y: 20.0 }),
                    )
                    .clicked()
                {
                    let created_folder_result = studio_context
                        .get_project_mut()
                        .assets
                        .create_asset(Some(self.current_directory), AssetKind::Folder, "folder");

                    if created_folder_result.is_err() {
                        studio_context
                            .add_log(Log::info(created_folder_result.err().unwrap().as_str()));
                        return;
                    }

                    self.renaming_file = Some(ViewportRenameState::new(
                        String::new(),
                        created_folder_result.unwrap(),
                    ));
                    self.quick_menu = None;
                };

                if ui
                    .add(
                        egui::Button::new("create graph")
                            .min_size(egui::Vec2 { x: 190.0, y: 20.0 }),
                    )
                    .clicked()
                {
                    let created_node_graph_result = studio_context
                        .get_project_mut()
                        .assets
                        .create_asset(Some(self.current_directory), AssetKind::NodeGraph, "unamed");

                    if created_node_graph_result.is_err() {
                        studio_context
                            .add_log(Log::info(created_node_graph_result.err().unwrap().as_str()));
                        return;
                    }

                    let asset_meta = studio_context
                        .get_project()
                        .assets
                        .meta
                        .get(created_node_graph_result.as_ref().unwrap())
                        .unwrap();

                    self.renaming_file = Some(ViewportRenameState::new(
                        asset_meta.name.clone(),
                        created_node_graph_result.unwrap(),
                    ));
                    self.quick_menu = None;
                };

                if ui
                    .add(
                        egui::Button::new("create json").min_size(egui::Vec2 { x: 190.0, y: 20.0 }),
                    )
                    .clicked()
                {
                    let created_json_result = studio_context.get_project_mut().assets.create_asset(
                        Some(self.current_directory),
                        AssetKind::Json,
                        "text",
                    );

                    let Ok(json_asset_id) = created_json_result else {
                        studio_context
                            .add_log(Log::info(created_json_result.err().unwrap().as_str()));
                        return;
                    };

                    let asset_meta = studio_context
                        .get_project()
                        .assets
                        .meta
                        .get(&json_asset_id)
                        .unwrap();

                    self.renaming_file = Some(ViewportRenameState::new(
                        asset_meta.name.clone(),
                        json_asset_id,
                    ));
                    self.quick_menu = None;
                };

                if ui
                    .add(
                        egui::Button::new("create scene")
                            .min_size(egui::Vec2 { x: 190.0, y: 20.0 }),
                    )
                    .clicked()
                {
                    let default_scene_name =
                        next_default_scene_name(&studio_context.get_project().assets);
                    self.create_scene_asset(studio_context, &default_scene_name);
                };

                if let Some(selected_asset) = self.selected_asset
                    && ui
                        .add(
                            egui::Button::new("rename file")
                                .min_size(egui::Vec2 { x: 190.0, y: 20.0 }),
                        )
                        .clicked()
                {
                    let asset_meta = studio_context
                        .get_project()
                        .assets
                        .meta
                        .get(&selected_asset);

                    if asset_meta.is_none() {
                        studio_context
                            .add_log(Log::warning("cannot get asset_meta and rename file"));
                        return;
                    }

                    actions.push(ContentBrowserViewportAction::RenamingFile(
                        ViewportRenameState::new(asset_meta.unwrap().name.clone(), selected_asset),
                    ));

                    // self.renaming_file = Some( ViewportRenameState::new( asset_meta.unwrap().name.clone(), self.selected_asset.unwrap() ));
                    self.quick_menu = None;
                };
            });
    }

    pub fn process_actions(
        &mut self,
        actions: Vec<ContentBrowserViewportAction>,
        studio_context: &mut StudioContext,
    ) {
        for action in actions {
            match action {
                ContentBrowserViewportAction::ChangeDirectory(new_directory_asset_id) => {
                    self.current_directory = new_directory_asset_id;
                    self.renaming_file = None;
                }
                ContentBrowserViewportAction::HoveringAsset(hovered_asset_id) => {
                    self.hovered_asset = Some(hovered_asset_id);
                }
                ContentBrowserViewportAction::NoLongerHoveringAssets => {
                    self.hovered_asset = None;
                }
                ContentBrowserViewportAction::SelectedAsset(selected_asset_id) => {
                    self.selected_asset = Some(selected_asset_id);
                }
                ContentBrowserViewportAction::ClearSelectedAsset => {
                    self.selected_asset = None;
                }
                ContentBrowserViewportAction::RenamingFile(viewport_rename_state) => {
                    self.renaming_file = Some(viewport_rename_state);
                    self.quick_menu = None;
                }
                ContentBrowserViewportAction::CommitRename => {
                    if let Some(rename_state) = self.renaming_file.as_ref() {
                        let successfully_renamed_asset =
                            studio_context.get_project_mut().assets.rename_asset(
                                &rename_state.id,
                                rename_state.potential_new_name.as_str(),
                            );

                        if !successfully_renamed_asset {
                            studio_context.add_log(Log::warning("was unable to rename asset"));
                            continue;
                        }

                        self.renaming_file = None;
                    }
                }
                ContentBrowserViewportAction::CancelRename => {
                    self.renaming_file = None;
                }
                ContentBrowserViewportAction::RequestStudioToOpenViewport(viewport) => {
                    studio_context.request_new_viewport_at_first_docking_leaf(viewport);
                }
                ContentBrowserViewportAction::StartedDraggingAsset(asset_id) => {
                    studio_context.request_begin_dragging_asset(asset_id);
                }
                ContentBrowserViewportAction::StoppedDraggingAsset => {
                    studio_context.request_stop_dragging_asset();
                }
            }
        }
    }
}

fn next_default_scene_name(assets: &Assets) -> String {
    let filename_in_use = |candidate: &str| {
        assets
            .meta
            .values()
            .any(|meta| meta.kind != AssetKind::Folder && meta.name == candidate)
    };

    if !filename_in_use("scene.scene") {
        return String::from("scene.scene");
    }

    let mut suffix: usize = 2;
    loop {
        let candidate = format!("scene_{suffix}.scene");
        if !filename_in_use(&candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

fn shorten_text(mut text: String, max_letters: usize) -> String // @TODO, make this its own tool
{
    if let Some((offset, _)) = text.char_indices().nth(max_letters) {
        text.truncate(offset);
        text.push_str("...");
    }
    text
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct ViewportRenameState {
    potential_new_name: String,
    id: AssetId,
    #[serde(skip)]
    just_started: bool,
}

impl ViewportRenameState {
    pub fn new(name: String, asset_id: AssetId) -> Self {
        Self {
            potential_new_name: name,
            id: asset_id,
            just_started: true,
        }
    }
}

fn show_content_browser_debug_info(
    content_browser_viewport: &mut ContentBrowserViewport,
    ui: &mut egui::Ui,
) {
    let viewport_rect = ui.max_rect();

    let debug_layer = egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("content_browser_debug_info"), // @TODO, this id needs to be unique to viewport
    );

    let painter = ui.layer_painter(debug_layer).with_clip_rect(viewport_rect);

    let debug_info = format!(
        "\
        Content Browser Viewport
        current_directory: {:?}
        selected_asset: {:?}
        quick_menu: {:?}
        renaming_file: {:?}",
        content_browser_viewport.current_directory,
        content_browser_viewport.selected_asset,
        content_browser_viewport.quick_menu,
        content_browser_viewport.renaming_file
    );

    painter.text(
        viewport_rect.left_top() + egui::vec2(10.0, 10.0),
        egui::Align2::LEFT_TOP,
        debug_info,
        egui::FontId::monospace(14.0),
        egui::Color32::RED,
    );
}

#[derive(Clone)]
pub enum ContentBrowserViewportAction {
    ChangeDirectory(AssetId),
    HoveringAsset(AssetId),
    StartedDraggingAsset(AssetId),
    StoppedDraggingAsset,
    NoLongerHoveringAssets,
    SelectedAsset(AssetId),
    ClearSelectedAsset,
    RenamingFile(ViewportRenameState),
    CommitRename,
    CancelRename,
    RequestStudioToOpenViewport(Viewport),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{studio_context::LogLevel, user_inputs::get_user_inputs};
    use egui_kittest::kittest::Queryable;

    struct TestViewportState {
        viewport: ContentBrowserViewport,
        studio_context: StudioContext,
        viewport_name: String,
    }

    fn build_content_browser_harness() -> egui_kittest::Harness<'static, TestViewportState> {
        let state = TestViewportState {
            viewport: ContentBrowserViewport::new(),
            studio_context: StudioContext::new_headless(),
            viewport_name: String::from("content browser viewport"),
        };

        egui_kittest::Harness::builder()
            .with_size(egui::vec2(800.0, 500.0))
            .build_ui_state(
                |ui, state| {
                    egui::Panel::top("other_panel")
                        .exact_size(140.0)
                        .show_inside(ui, |ui| {
                            ui.label("top panel");
                        });

                    egui::CentralPanel::default().show_inside(ui, |ui| {
                        let user_inputs = get_user_inputs(ui);
                        show(
                            &mut state.viewport,
                            ui,
                            &mut state.studio_context,
                            &state.viewport_name,
                            &user_inputs,
                        );
                    });
                },
                state,
            )
    }

    fn right_click(
        harness: &mut egui_kittest::Harness<'static, TestViewportState>,
        pos: egui::Pos2,
    ) {
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(pos));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run_steps(2);
    }

    fn click_label(harness: &mut egui_kittest::Harness<'static, TestViewportState>, label: &str) {
        harness.get_by_label(label).click();
        harness.run_steps(2);
    }

    fn replace_focused_text(
        harness: &mut egui_kittest::Harness<'static, TestViewportState>,
        new_text: &str,
    ) {
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness.step();
        harness
            .input_mut()
            .events
            .push(egui::Event::Text(new_text.to_string()));
        harness.step();
    }

    fn scene_assets(studio_context: &StudioContext) -> Vec<AssetMeta> {
        let mut scenes: Vec<AssetMeta> = studio_context
            .get_project()
            .assets
            .meta
            .values()
            .filter(|meta| meta.kind == AssetKind::Scene)
            .cloned()
            .collect();
        scenes.sort_by_key(|meta| meta.id);
        scenes
    }

    #[test]
    fn quick_menu_create_scene_enters_inline_rename_and_commits_on_enter() {
        let mut harness = build_content_browser_harness();
        harness.step();

        right_click(&mut harness, egui::pos2(300.0, 260.0));
        assert!(harness.state().viewport.quick_menu.is_some());

        click_label(&mut harness, "create scene");

        let created_scene_id = {
            let state = harness.state();
            assert!(
                state.viewport.quick_menu.is_none(),
                "quick menu should close after creating scene"
            );

            let scenes = scene_assets(&state.studio_context);
            assert_eq!(scenes.len(), 1);
            assert_eq!(scenes[0].name, "scene.scene");
            assert_eq!(scenes[0].parent, Some(ASSET_FOLDER_ASSET_ID));
            assert!(
                state
                    .studio_context
                    .get_project()
                    .assets
                    .get_scene(&scenes[0].id)
                    .is_some()
            );

            let rename_state = state
                .viewport
                .renaming_file
                .as_ref()
                .expect("creating a scene should enter inline rename");
            assert_eq!(rename_state.id, scenes[0].id);
            assert_eq!(rename_state.potential_new_name, "scene.scene");
            scenes[0].id
        };

        // Clicking inside the inline rename text field must not cancel renaming.
        harness
            .get_by_role(egui::accesskit::Role::TextInput)
            .click();
        harness.run_steps(2);
        assert!(harness.state().viewport.renaming_file.is_some());

        replace_focused_text(&mut harness, "level_one");
        assert_eq!(
            harness
                .state()
                .viewport
                .renaming_file
                .as_ref()
                .unwrap()
                .potential_new_name,
            "level_one"
        );

        // Pressing Enter must commit the rename even if the pointer moved outside the viewport.
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(egui::pos2(50.0, 20.0)));
        harness.key_press(egui::Key::Enter);
        harness.step();

        let state = harness.state();
        assert!(state.viewport.renaming_file.is_none());
        assert_eq!(
            state
                .studio_context
                .get_project()
                .assets
                .meta
                .get(&created_scene_id)
                .unwrap()
                .name,
            "level_one.scene"
        );
    }

    #[test]
    fn new_scene_name_is_visible_and_ready_to_replace_in_a_short_panel() {
        let mut harness = build_content_browser_harness();
        harness.set_size(egui::vec2(800.0, 300.0));
        harness.step();
        right_click(&mut harness, egui::pos2(300.0, 240.0));
        click_label(&mut harness, "create scene");
        harness.run_steps(25);
        let field = harness.get_by_role(egui::accesskit::Role::TextInput);
        assert!(field.rect().bottom() <= 300.0);

        // The label's 11-character limit falls inside é if counted in bytes.
        harness.event(egui::Event::Text("abcdefghijé".into()));
        harness.key_press(egui::Key::Enter);
        harness.run_steps(3);
        let scenes = scene_assets(&harness.state().studio_context);
        assert_eq!(scenes[0].name, "abcdefghijé.scene");
        harness.get_by_label("abcdefghijé...");
    }

    #[test]
    fn quick_menu_create_scene_generates_unique_names_across_folders() {
        let mut harness = build_content_browser_harness();
        harness.step();

        // First scene in root assets folder -> scene.scene
        right_click(&mut harness, egui::pos2(300.0, 260.0));
        click_label(&mut harness, "create scene");
        harness.key_press(egui::Key::Enter);
        harness.step();

        // Second scene in root assets folder -> scene_2.scene, cancelled via Escape
        right_click(&mut harness, egui::pos2(300.0, 260.0));
        click_label(&mut harness, "create scene");
        assert_eq!(
            harness
                .state()
                .viewport
                .renaming_file
                .as_ref()
                .unwrap()
                .potential_new_name,
            "scene_2.scene"
        );
        harness.key_press(egui::Key::Escape);
        harness.step();
        assert!(harness.state().viewport.renaming_file.is_none());

        // Create a folder named "scene_3.scene" (folders must not block scene filenames)
        // and navigate into a subfolder "levels" to test the flat filename namespace.
        let levels_folder_id = {
            let state = harness.state_mut();
            let assets = &mut state.studio_context.get_project_mut().assets;
            assets
                .create_asset(
                    Some(ASSET_FOLDER_ASSET_ID),
                    AssetKind::Folder,
                    "scene_3.scene",
                )
                .unwrap();
            let levels_folder_id = assets
                .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Folder, "levels")
                .unwrap();
            state.viewport.current_directory = levels_folder_id;
            levels_folder_id
        };
        harness.step();

        // Third scene inside "levels" -> scene_3.scene (unique across folders)
        right_click(&mut harness, egui::pos2(300.0, 260.0));
        click_label(&mut harness, "create scene");

        let state = harness.state();
        let scenes = scene_assets(&state.studio_context);
        assert_eq!(scenes.len(), 3);
        assert_eq!(scenes[0].name, "scene.scene");
        assert_eq!(scenes[0].parent, Some(ASSET_FOLDER_ASSET_ID));
        assert_eq!(scenes[1].name, "scene_2.scene");
        assert_eq!(scenes[1].parent, Some(ASSET_FOLDER_ASSET_ID));
        assert_eq!(scenes[2].name, "scene_3.scene");
        assert_eq!(scenes[2].parent, Some(levels_folder_id));
        assert_eq!(
            state
                .viewport
                .renaming_file
                .as_ref()
                .unwrap()
                .potential_new_name,
            "scene_3.scene"
        );

        // Clicking outside the inline rename field cancels renaming while keeping the created scene.
        let outside = egui::pos2(600.0, 400.0);
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(outside));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();

        let state = harness.state();
        assert!(state.viewport.renaming_file.is_none());
        assert_eq!(scene_assets(&state.studio_context)[2].name, "scene_3.scene");
    }

    #[test]
    fn inline_rename_reports_conflict_and_allows_retry() {
        let mut harness = build_content_browser_harness();
        harness.step();

        // Create scene.scene and confirm it.
        right_click(&mut harness, egui::pos2(300.0, 260.0));
        click_label(&mut harness, "create scene");
        harness.key_press(egui::Key::Enter);
        harness.step();

        // Create scene_2.scene and attempt to rename it to conflicting "scene".
        right_click(&mut harness, egui::pos2(300.0, 260.0));
        click_label(&mut harness, "create scene");
        let second_scene_id = harness.state().viewport.renaming_file.as_ref().unwrap().id;

        replace_focused_text(&mut harness, "scene");
        harness.key_press(egui::Key::Enter);
        harness.step();

        {
            let state = harness.state();
            assert!(
                state.viewport.renaming_file.is_some(),
                "failed rename should keep inline rename active"
            );
            assert_eq!(
                state
                    .studio_context
                    .get_project()
                    .assets
                    .meta
                    .get(&second_scene_id)
                    .unwrap()
                    .name,
                "scene_2.scene"
            );
            assert!(state.studio_context.get_logs().iter().any(|log| {
                matches!(log.level, LogLevel::Warning)
                    && log.text.contains("was unable to rename asset")
            }));
        }

        // Step once so focus is restored after the failed Enter, then retry with a valid name.
        harness.step();
        replace_focused_text(&mut harness, "boss_arena");
        harness.key_press(egui::Key::Enter);
        harness.step();

        let state = harness.state();
        assert!(state.viewport.renaming_file.is_none());
        assert_eq!(
            state
                .studio_context
                .get_project()
                .assets
                .meta
                .get(&second_scene_id)
                .unwrap()
                .name,
            "boss_arena.scene"
        );
    }

    #[test]
    fn create_scene_asset_logs_warning_when_engine_rejects_name() {
        let mut viewport = ContentBrowserViewport::new();
        let mut studio_context = StudioContext::new_headless();

        let first_id = viewport
            .create_scene_asset(&mut studio_context, "scene.scene")
            .expect("initial scene creation should succeed");
        assert_eq!(
            studio_context
                .get_project()
                .assets
                .meta
                .get(&first_id)
                .unwrap()
                .name,
            "scene.scene"
        );

        viewport.renaming_file = None;
        viewport.quick_menu = Some(egui::pos2(100.0, 100.0));

        assert!(
            viewport
                .create_scene_asset(&mut studio_context, "scene.scene")
                .is_none()
        );
        assert!(
            viewport
                .create_scene_asset(&mut studio_context, "../escape")
                .is_none()
        );
        assert!(viewport.renaming_file.is_none());
        assert!(viewport.quick_menu.is_some());

        let warnings: Vec<&str> = studio_context
            .get_logs()
            .iter()
            .filter(|log| matches!(log.level, LogLevel::Warning))
            .map(|log| log.text.as_str())
            .collect();
        assert_eq!(warnings.len(), 2);
        assert!(warnings[0].contains("already exists"));
        assert!(warnings[1].contains("invalid"));
    }
}
