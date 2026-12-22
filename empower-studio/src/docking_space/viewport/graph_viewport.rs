use std::collections::VecDeque;

use crate::{
    studio_context::{Cache, Log, StudioContext},
    user_inputs::UserInputs,
};

use empower_engine::{
    assets::{AssetId, AssetKind, AssetMeta},
    node_graph::{
        NodeGraph, NodeGraphKey, Port,
        node::{
            NodeKind,
            node_kind::{ImageNode, InputsNode, OutputsNode, SubGraphNode},
        },
        port::{PortDirection, PortKind},
    },
    value::{BaseType, ValueType},
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const GRID_SPACING: f32 = 40.0;
const GRID_DOT_COLOR: egui::Color32 = egui::Color32::from_gray(50);
const GRID_DOT_RADIUS: f32 = 1.5;
const MIN_GRID_SPACING_SCREEN: f32 = 8.0;

mod node_widget;
pub use node_widget::EditablePortValue;

mod connection_widget;

mod area_select;
use area_select::AreaSelect;

mod node_picker;
use node_picker::NodePicker;

mod selected_nodes_quick_menu;
use selected_nodes_quick_menu::SelectedNodesQuickMenu;

mod variables_menu;
use variables_menu::VariablesMenu;

#[derive(Clone, Serialize, Deserialize)]
pub struct GraphViewport {
    pub graph_asset_id: AssetId,
    scene_rect: egui::Rect,

    #[serde(skip)]
    mouse_scene_position_last_frame: egui::Pos2,

    #[serde(skip)]
    mouse_scene_delta_last_frame: egui::Vec2,

    #[serde(skip)]
    selected_nodes: HashSet<NodeGraphKey>,

    #[serde(skip)]
    selected_port: Option<NodeGraphKey>,

    #[serde(skip)]
    area_select: Option<AreaSelect>,

    #[serde(skip)]
    node_picker: NodePicker,

    #[serde(skip)]
    selected_nodes_quick_menu: SelectedNodesQuickMenu,

    #[serde(skip)]
    variables_menu: VariablesMenu,

    #[serde(skip)]
    variables_menu_captured_pointer: bool,
}

impl GraphViewport {
    pub fn new(graph_asset_id: AssetId) -> Self {
        Self {
            graph_asset_id,

            scene_rect: egui::Rect {
                min: egui::Pos2 {
                    x: -650.0,
                    y: -650.0,
                },
                max: egui::Pos2 { x: 650.0, y: 650.0 },
            },

            mouse_scene_position_last_frame: egui::Pos2::ZERO,
            mouse_scene_delta_last_frame: egui::Vec2::ZERO,
            selected_nodes: HashSet::new(),
            selected_port: None,
            area_select: None,
            node_picker: NodePicker::new(),
            selected_nodes_quick_menu: SelectedNodesQuickMenu::new(),
            variables_menu: VariablesMenu::new(),
            variables_menu_captured_pointer: false,
        }
    }
}

fn clear_cached_ports(
    port_keys: &[NodeGraphKey],
    cached_port_positions: &mut HashMap<NodeGraphKey, egui::Pos2>,
    cached_editable_port_values: &mut HashMap<NodeGraphKey, EditablePortValue>,
    selected_port: &mut Option<NodeGraphKey>,
) {
    for port_key in port_keys {
        cached_port_positions.remove(port_key);
        cached_editable_port_values.remove(port_key);
    }
    if let Some(current_selected_port) = *selected_port
        && port_keys.contains(&current_selected_port)
    {
        *selected_port = None;
    }
}

fn snap_position_to_grid(position: egui::Pos2) -> egui::Pos2 {
    egui::pos2(
        (position.x / GRID_SPACING).round() * GRID_SPACING,
        (position.y / GRID_SPACING).round() * GRID_SPACING,
    )
}

// Round the pointer positions, rather than each frame's delta, so slow motion is preserved.
fn snapped_mouse_delta(current: egui::Pos2, delta: egui::Vec2) -> egui::Vec2 {
    snap_position_to_grid(current) - snap_position_to_grid(current - delta)
}

fn show_scene_grid(scene_ui: &egui::Ui) {
    let visible_scene_rect = scene_ui.clip_rect();
    let scene_to_screen = scene_ui
        .ctx()
        .layer_transform_from_global(scene_ui.painter().layer_id())
        .map(|global_to_scene| 1.0 / global_to_scene.scaling)
        .unwrap_or(1.0);

    // Do not render grid if the camera is too far zoomed out and there will be too many dots
    if GRID_SPACING * scene_to_screen < MIN_GRID_SPACING_SCREEN {
        return;
    }

    let painter = scene_ui.painter();

    let first_x = (visible_scene_rect.left() / GRID_SPACING).floor() as i32;
    let last_x = (visible_scene_rect.right() / GRID_SPACING).ceil() as i32;
    let first_y = (visible_scene_rect.top() / GRID_SPACING).floor() as i32;
    let last_y = (visible_scene_rect.bottom() / GRID_SPACING).ceil() as i32;

    for x_index in first_x..=last_x {
        for y_index in first_y..=last_y {
            painter.circle_filled(
                egui::pos2(x_index as f32 * GRID_SPACING, y_index as f32 * GRID_SPACING),
                GRID_DOT_RADIUS,
                GRID_DOT_COLOR,
            );
        }
    }
}

pub fn show(
    graph_viewport: &mut GraphViewport,
    ui: &mut egui::Ui,
    studio_context: &mut StudioContext,
    viewport_name: &String,
    user_inputs: &UserInputs,
) {
    let developer_mode = studio_context.get_settings().developer_mode;

    if developer_mode {
        show_graph_viewport_debug_info(graph_viewport, ui);
    }

    let (project, cache) = studio_context.get_project_mut_and_cache_mut();

    let mut graph_viewport_actions = VecDeque::new(); // To simplify behavior, its beneficial to delay execution using actions

    let node_graph = project
        .assets
        .loaded_assets
        .loaded_node_graphs
        .get_mut(&graph_viewport.graph_asset_id);

    if node_graph.is_none() {
        ui.label("unable to find node graph");
        return;
    }

    let node_graph = node_graph.unwrap();
    graph_viewport.selected_nodes_quick_menu.show(
        ui,
        viewport_name,
        &graph_viewport.selected_nodes,
        &mut graph_viewport_actions,
    );

    graph_viewport.show_canvas(
        ui,
        &mut graph_viewport_actions,
        node_graph,
        user_inputs,
        cache,
        viewport_name,
        &project.assets.meta,
        &developer_mode,
    );

    if ui.ui_contains_pointer() && !graph_viewport.variables_menu_captured_pointer {
        graph_viewport.process_effect_of_global_actions(
            user_inputs,
            studio_context,
            &mut graph_viewport_actions,
        );
        graph_viewport
            .apply_mouse_delta_to_selected_nodes(studio_context, user_inputs.holding_ctrl);
    }

    graph_viewport.process_graph_viewport_actions(
        studio_context,
        user_inputs,
        graph_viewport_actions,
        viewport_name,
    );
}

impl GraphViewport {
    #[allow(clippy::too_many_arguments)]
    fn show_canvas(
        &mut self,
        ui: &mut egui::Ui,
        graph_viewport_actions: &mut VecDeque<GraphViewportAction>,
        node_graph: &mut NodeGraph,
        user_inputs: &UserInputs,
        cache: &mut Cache,
        viewport_name: &String,
        asset_meta: &HashMap<AssetId, AssetMeta>,
        developer_mode: &bool,
    ) {
        let mut drag_pan_button = egui::DragPanButtons::PRIMARY;
        if user_inputs.holding_shift
        // This is done to disable dragging of the scene during node area select
        {
            drag_pan_button = egui::DragPanButtons::empty();
        }

        let mouse_is_inside_viewport = ui.ui_contains_pointer();
        let viewport_rect = ui.max_rect();

        let variables_change =
            self.variables_menu
                .show(ui, viewport_rect, viewport_name, node_graph, asset_meta);
        self.variables_menu_captured_pointer = variables_change.pointer_over_ui;
        if variables_change.modified_graph {
            graph_viewport_actions.push_back(GraphViewportAction::VariablesModified);
        }
        if variables_change.pointer_over_ui {
            drag_pan_button = egui::DragPanButtons::empty();
        }

        let cached_port_positions = &mut cache.session.cached_port_positions;
        let cached_editable_port_values = &mut cache.session.cached_editable_port_value;
        // Evict stale port caches immediately before rendering the Scene in the same frame so
        // removing or retyping a variable cannot leave `selected_port` or cached editors dangling.
        if !variables_change.stale_port_keys.is_empty() {
            clear_cached_ports(
                &variables_change.stale_port_keys,
                cached_port_positions,
                cached_editable_port_values,
                &mut self.selected_port,
            );
        }

        let mut scene_rect = self.scene_rect; // This is needed to avoid borrow issues
        egui::Scene::new()
            .zoom_range(0.01..=2.0)
            .drag_pan_buttons(drag_pan_button)
            .show(ui, &mut scene_rect, |scene_ui| {
                let mouse_scene_position =
                    self.screen_position_to_scene_position(&user_inputs.mouse_position, scene_ui);
                let placement_screen_position = viewport_rect.clamp(user_inputs.mouse_position);
                let placement_scene_position =
                    self.screen_position_to_scene_position(&placement_screen_position, scene_ui);
                let picker_was_open = self.node_picker.is_open();
                self.node_picker.show(
                    scene_ui,
                    viewport_name,
                    graph_viewport_actions,
                    placement_scene_position,
                );
                if matches!(
                    graph_viewport_actions.back(),
                    Some(GraphViewportAction::PickNode { .. })
                ) {
                    // Placement already uses the current pointer position, including movement over the picker.
                    self.mouse_scene_position_last_frame = mouse_scene_position;
                }

                let layouts: HashMap<_, _> = node_graph
                    .nodes
                    .iter_mut()
                    .map(|(key, node)| {
                        let title = if *developer_mode {
                            format!("{} [{}]", node.kind.name(), key)
                        } else {
                            node.kind.name().to_owned()
                        };
                        (
                            *key,
                            node_widget::NodeLayout::measure(scene_ui, node.kind.as_mut(), &title),
                        )
                    })
                    .collect();
                // Refresh endpoints before drawing connections so resizing takes effect in the same frame.
                for (key, node) in &node_graph.nodes {
                    let layout = &layouts[key];
                    for (ports, direction) in [
                        (&node.input_port_keys, PortDirection::Input),
                        (&node.output_port_keys, PortDirection::Output),
                    ] {
                        for (index, port_key) in ports.iter().enumerate() {
                            cached_port_positions.insert(
                                *port_key,
                                node.position + layout.port_offset(direction, index),
                            );
                        }
                    }
                }

                show_scene_grid(scene_ui);

                let active_drag_port = self
                    .selected_port
                    .and_then(|port_key| node_graph.ports.get(&port_key).cloned());

                for connection in &node_graph.connections_in {
                    connection_widget::show(
                        scene_ui,
                        connection.1,
                        connection.0,
                        node_graph,
                        cached_port_positions,
                        developer_mode,
                        active_drag_port.as_ref(),
                    );
                }

                // @TODO, extract this like cache_port_positions
                if let Some(node_address) = cache.session.instruction_highlighted_nodes.as_ref()
                    && node_address.graph_id == self.graph_asset_id
                {
                    node_widget::highlight(
                        scene_ui,
                        &node_address.node_key,
                        node_graph,
                        egui::Color32::BLUE,
                        &layouts[&node_address.node_key],
                    );
                }

                for highlighed_node_address in &cache.session.debug_highlighted_nodes {
                    if highlighed_node_address.graph_id == self.graph_asset_id
                        && let Some(layout) = layouts.get(&highlighed_node_address.node_key)
                    {
                        node_widget::highlight(
                            scene_ui,
                            &highlighed_node_address.node_key,
                            node_graph,
                            egui::Color32::GREEN,
                            layout,
                        );
                    }
                }

                if let Some(runtime_error) = cache.session.runtime_error.as_ref()
                    && let Some(error_node_address) = runtime_error.node_address.as_ref()
                    && error_node_address.graph_id == self.graph_asset_id
                    && let Some(layout) = layouts.get(&error_node_address.node_key)
                {
                    node_widget::highlight(
                        scene_ui,
                        &error_node_address.node_key,
                        node_graph,
                        egui::Color32::from_rgb(220, 45, 45),
                        layout,
                    );
                }

                let mut node_keys: Vec<NodeGraphKey> = node_graph.nodes.keys().copied().collect();
                node_keys.sort_unstable();

                for node_key in node_keys {
                    if self.selected_nodes.contains(&node_key) {
                        node_widget::highlight(
                            scene_ui,
                            &node_key,
                            node_graph,
                            egui::Color32::ORANGE,
                            &layouts[&node_key],
                        );
                    }

                    if self.area_select.is_some()
                        && self
                            .area_select
                            .as_ref()
                            .unwrap()
                            .nodes_inside_rect
                            .contains(&node_key)
                    {
                        node_widget::highlight(
                            scene_ui,
                            &node_key,
                            node_graph,
                            egui::Color32::ORANGE,
                            &layouts[&node_key],
                        );
                    }

                    node_widget::show(
                        scene_ui,
                        &node_key,
                        &self.graph_asset_id,
                        node_graph,
                        viewport_name,
                        graph_viewport_actions,
                        &mut self.area_select,
                        cached_port_positions,
                        cached_editable_port_values,
                        asset_meta,
                        developer_mode,
                        &layouts[&node_key],
                        active_drag_port.as_ref(),
                    );
                }

                if let Some(runtime_error) = cache.session.runtime_error.as_ref()
                    && let Some(error_node_address) = runtime_error.node_address.as_ref()
                    && error_node_address.graph_id == self.graph_asset_id
                    && let Some(layout) = layouts.get(&error_node_address.node_key)
                {
                    node_widget::show_runtime_error_callout(
                        scene_ui,
                        &error_node_address.node_key,
                        node_graph,
                        layout,
                        &runtime_error.message,
                    );
                }

                if let Some(selected_port) = self.selected_port.as_ref() {
                    connection_widget::search_show(
                        scene_ui,
                        selected_port,
                        node_graph,
                        &self.mouse_scene_position_last_frame,
                        cached_port_positions,
                    );
                }

                if let Some(area_select) = self.area_select.as_ref() {
                    scene_ui.painter().rect_filled(
                        area_select.rect,
                        0.5,
                        egui::Color32::from_rgba_unmultiplied(255, 140, 0, 70),
                    );
                }

                // Calculate the delta position and process background actions
                self.mouse_scene_delta_last_frame = egui::Vec2::ZERO;
                if !mouse_is_inside_viewport
                // No point in processing anything below if the mouse is not inside the viewport
                {
                    return;
                }

                let mouse_scene_position =
                    self.screen_position_to_scene_position(&user_inputs.mouse_position, scene_ui);
                self.mouse_scene_delta_last_frame =
                    mouse_scene_position - self.mouse_scene_position_last_frame;
                self.mouse_scene_position_last_frame = mouse_scene_position;

                if (!picker_was_open || user_inputs.clicked_secondary_mouse_button)
                    && !variables_change.pointer_over_ui
                {
                    self.process_canvas_background_user_inputs(user_inputs, graph_viewport_actions);
                }
            });

        self.scene_rect = scene_rect;
    }

    fn apply_mouse_delta_to_selected_nodes(
        &self,
        studio_context: &mut StudioContext,
        snap_to_grid: bool,
    ) {
        if self.selected_nodes_quick_menu.is_active() {
            return;
        }

        let node_graph = studio_context
            .get_project_mut()
            .assets
            .get_node_graph_mut(&self.graph_asset_id)
            .unwrap();
        let movement = if snap_to_grid {
            snapped_mouse_delta(
                self.mouse_scene_position_last_frame,
                self.mouse_scene_delta_last_frame,
            )
        } else {
            self.mouse_scene_delta_last_frame
        };

        for selected_node_key in &self.selected_nodes {
            let node = node_graph.nodes.get_mut(selected_node_key).unwrap();
            if snap_to_grid {
                node.position = snap_position_to_grid(node.position) + movement;
            } else {
                node.position += movement;
            }
        }
    }

    fn screen_position_to_scene_position(
        &self,
        scene_position: &egui::Pos2,
        ui: &egui::Ui,
    ) -> egui::Pos2 {
        ui.ctx()
            .layer_transform_from_global(ui.painter().layer_id())
            .unwrap()
            * *scene_position
    }

    fn process_canvas_background_user_inputs(
        &self,
        user_inputs: &UserInputs,
        graph_viewport_actions: &mut VecDeque<GraphViewportAction>,
    ) {
        if !graph_viewport_actions.is_empty()
        // If no actions has happened yet, it must mean that whatever happens now is happening on the background
        {
            return;
        }

        if user_inputs.holding_primary_mouse_button && user_inputs.holding_shift {
            graph_viewport_actions.push_back(GraphViewportAction::DragSelecting);
            return;
        }

        if (!user_inputs.holding_primary_mouse_button || !user_inputs.holding_shift)
            && self.area_select.is_some()
        {
            graph_viewport_actions.push_back(GraphViewportAction::StoppedDragSelecting);
            return;
        }

        if user_inputs.clicked_primary_mouse_button {
            graph_viewport_actions.push_back(GraphViewportAction::PrimaryClickedBackground);
        }

        if user_inputs.clicked_secondary_mouse_button {
            graph_viewport_actions.push_back(GraphViewportAction::SecondaryClickedBackground);
        }
    }

    fn process_effect_of_global_actions(
        &mut self,
        user_inputs: &UserInputs,
        studio_context: &mut StudioContext,
        graph_viewport_actions: &mut VecDeque<GraphViewportAction>,
    ) {
        if !user_inputs.wants_keyboard_input {
            if !self.node_picker.is_open()
                && user_inputs.clicked_space
                && !user_inputs.holding_ctrl
                && !user_inputs.holding_alt
            {
                self.node_picker.open(user_inputs.mouse_position);
            }

            if user_inputs.clicked_delete || user_inputs.clicked_backspace {
                graph_viewport_actions.push_back(GraphViewportAction::DeleteSelectedNodes);
            }
        }

        let dragged_asset = studio_context.get_dragged_asset();

        if user_inputs.released_primary_mouse_button && dragged_asset.is_some() {
            let asset_meta = studio_context
                .get_project()
                .assets
                .meta
                .get(dragged_asset.as_ref().unwrap())
                .unwrap()
                .clone();

            if asset_meta.id == self.graph_asset_id {
                studio_context.add_log(Log::info("cannot add own node graph to self"));
                return;
            }

            let node_kind: Box<dyn NodeKind> = match asset_meta.kind {
                AssetKind::NodeGraph => Box::new(SubGraphNode::from(
                    asset_meta.id,
                    studio_context
                        .get_project()
                        .assets
                        .get_node_graph(&asset_meta.id)
                        .unwrap(),
                )),
                AssetKind::Image => Box::new(ImageNode::from(asset_meta.id)),
                _ => {
                    studio_context.add_log(Log::info("cannot add this asset type to node graph"));
                    return;
                }
            };

            graph_viewport_actions.push_back(GraphViewportAction::AddNodeToGraph {
                node_kind,
                position: Some(self.mouse_scene_position_last_frame),
            });

            // @TODO, Stopping dragging is currently being handle in the content browser, is not a great long terms solution, but works for now.
        }
    }

    fn apply_node_settings_change(
        &mut self,
        studio_context: &mut StudioContext,
        node_key: NodeGraphKey,
    ) {
        let (project, cache) = studio_context.get_project_mut_and_cache_mut();

        let selected_graph_id = {
            let graph = project.assets.get_node_graph(&self.graph_asset_id).unwrap();
            graph
                .nodes
                .get(&node_key)
                .unwrap()
                .kind
                .as_ref()
                .as_any()
                .downcast_ref::<SubGraphNode>()
                .map(|node| node.graph_asset_id)
        };

        if let Some(selected_graph_id) = selected_graph_id {
            let new_node = if let Some(graph_id) = selected_graph_id {
                SubGraphNode::from(graph_id, project.assets.get_node_graph(&graph_id).unwrap())
            } else {
                SubGraphNode::new()
            };

            let graph = project
                .assets
                .get_node_graph_mut(&self.graph_asset_id)
                .unwrap();
            *graph
                .nodes
                .get_mut(&node_key)
                .unwrap()
                .kind
                .as_mut()
                .as_any_mut()
                .downcast_mut::<SubGraphNode>()
                .unwrap() = new_node;
        }

        let graph = project
            .assets
            .get_node_graph_mut(&self.graph_asset_id)
            .unwrap();

        let stale_variable_ports = graph.sync_variable_node(node_key);
        if !stale_variable_ports.is_empty() {
            clear_cached_ports(
                &stale_variable_ports,
                &mut cache.session.cached_port_positions,
                &mut cache.session.cached_editable_port_value,
                &mut self.selected_port,
            );
        } else {
            let node = graph.nodes.get(&node_key).unwrap();
            let expected_inputs = node.kind.input_port_definitions();
            let expected_outputs = node.kind.output_port_definitions();

            let inputs_match = node.input_port_keys.len() == expected_inputs.len()
                && node.input_port_keys.iter().zip(&expected_inputs).all(
                    |(port_key, definition)| {
                        graph
                            .ports
                            .get(port_key)
                            .unwrap()
                            .matches_definition(definition)
                    },
                );
            let outputs_match = node.output_port_keys.len() == expected_outputs.len()
                && node.output_port_keys.iter().zip(&expected_outputs).all(
                    |(port_key, definition)| {
                        graph
                            .ports
                            .get(port_key)
                            .unwrap()
                            .matches_definition(definition)
                    },
                );

            if !inputs_match || !outputs_match {
                let mut old_port_keys = node.input_port_keys.clone();
                old_port_keys.extend(node.output_port_keys.iter().copied());
                graph.refresh_node(&node_key);
                clear_cached_ports(
                    &old_port_keys,
                    &mut cache.session.cached_port_positions,
                    &mut cache.session.cached_editable_port_value,
                    &mut self.selected_port,
                );
            }
        }

        let is_interface_node = {
            let graph = project.assets.get_node_graph(&self.graph_asset_id).unwrap();
            graph.nodes.get(&node_key).is_some_and(|node| {
                node.kind.as_any().is::<InputsNode>() || node.kind.as_any().is::<OutputsNode>()
            })
        };

        if is_interface_node {
            let mut old_subgraph_port_keys = Vec::new();
            for graph in project.assets.loaded_assets.loaded_node_graphs.values() {
                for node in graph.nodes.values() {
                    if node
                        .kind
                        .as_any()
                        .downcast_ref::<SubGraphNode>()
                        .is_some_and(|sub_graph| {
                            sub_graph.graph_asset_id == Some(self.graph_asset_id)
                        })
                    {
                        old_subgraph_port_keys.extend(node.input_port_keys.iter().copied());
                        old_subgraph_port_keys.extend(node.output_port_keys.iter().copied());
                    }
                }
            }

            project.sync_subgraph_nodes(self.graph_asset_id);

            for port_key in old_subgraph_port_keys {
                cache.session.cached_port_positions.remove(&port_key);
                cache.session.cached_editable_port_value.remove(&port_key);
            }
        }

        if let Some(port_key) = self.selected_port
            && let Some(graph) = project.assets.get_node_graph(&self.graph_asset_id)
            && !graph.ports.contains_key(&port_key)
        {
            self.selected_port = None;
        }

        project.assets.modified_assets.insert(self.graph_asset_id);
    }

    fn process_graph_viewport_actions(
        &mut self,
        studio_context: &mut StudioContext,
        user_inputs: &UserInputs,
        graph_viewport_actions: VecDeque<GraphViewportAction>,
        _: &String,
    ) {
        for action in graph_viewport_actions {
            match action {
                GraphViewportAction::ClickedNodeTitle { node_key } => {
                    if self.selected_nodes.len() == 1 {
                        if self.selected_nodes.contains(&node_key) {
                            self.selected_nodes.clear();
                        } else {
                            self.selected_nodes.clear();
                            self.selected_nodes.insert(node_key);
                        }

                        break;
                    }

                    self.selected_nodes.insert(node_key);
                }
                GraphViewportAction::ClickedPort { port_key } => {
                    let node_graph = studio_context.get_project_mut().assets.get_node_graph_mut(&self.graph_asset_id).expect("graph viewport tried and failed to fetch node graph from assets in process graph viewport actions");

                    if node_graph.contains_connection(&port_key)
                    // Since this should only ever be true for input ports, we do not need to check their direction
                    {
                        let connected_output_port =
                            node_graph.remove_connection(&port_key).unwrap();

                        if self.selected_port.is_none() {
                            self.selected_port = Some(connected_output_port);
                            break;
                        }
                    }

                    if self.selected_port.is_none() {
                        self.selected_port = Some(port_key);
                        break;
                    }

                    if self.selected_port.unwrap() == port_key {
                        self.selected_port = None;
                        break;
                    }

                    let selected_port_direction;

                    {
                        selected_port_direction = node_graph
                            .ports
                            .get(&self.selected_port.unwrap())
                            .unwrap()
                            .direction;
                        let clicked_port_direction =
                            node_graph.ports.get(&port_key).unwrap().direction;

                        if selected_port_direction == clicked_port_direction
                        // If they are the same port direction, then they can't connect.
                        {
                            self.selected_port = None;
                            break;
                        }
                    }

                    let added_connection_result = match selected_port_direction {
                        PortDirection::Input => {
                            node_graph.add_connection(&port_key, &self.selected_port.unwrap())
                        }
                        PortDirection::Output => {
                            node_graph.add_connection(&self.selected_port.unwrap(), &port_key)
                        }
                    };

                    if let Err(error_text) = added_connection_result {
                        studio_context.add_log(Log::info(error_text));
                    }

                    self.selected_port = None;
                }
                GraphViewportAction::DragSelecting => {
                    if self.area_select.is_none() {
                        self.area_select =
                            Some(AreaSelect::new(self.mouse_scene_position_last_frame));
                        break;
                    }

                    let area_select = self.area_select.as_mut().unwrap();

                    area_select.determine_area_select_rect(&self.mouse_scene_position_last_frame);
                }
                GraphViewportAction::StoppedDragSelecting => {
                    if let Some(area_select) = self.area_select.as_ref() {
                        self.selected_nodes = area_select.nodes_inside_rect.clone();
                    }

                    self.area_select = None;
                }
                GraphViewportAction::PrimaryClickedBackground => {
                    self.selected_nodes.clear();

                    if self.selected_nodes_quick_menu.is_active() {
                        self.selected_nodes_quick_menu.off();
                    }

                    self.selected_port = None;
                }
                GraphViewportAction::SecondaryClickedBackground => {
                    if self.selected_nodes.is_empty() {
                        self.node_picker.toggle_show(&user_inputs.mouse_position);
                        return;
                    }

                    self.selected_nodes_quick_menu
                        .toggle_active(&user_inputs.mouse_position);
                }
                GraphViewportAction::PortEditWasChanged { port_key } =>
                // @TODO, change to editable port value
                {
                    let editable_port_value = studio_context
                        .get_cache()
                        .session
                        .cached_editable_port_value
                        .get(&port_key)
                        .unwrap()
                        .clone(); // Since this action doesn't happen so often, the clone here is not thaaat bad, but maybe find a way to simplify all of this in the future
                    let port = studio_context
                        .get_project_mut()
                        .assets
                        .get_node_graph_mut(&self.graph_asset_id)
                        .unwrap()
                        .ports
                        .get_mut(&port_key)
                        .unwrap();
                    port.value =
                        editable_port_value.attempt_to_convert_to_value(&port.compatible_types);

                    // studio_context.get_project_mut().assets.get_node_graph_mut(&self.graph_asset_id).unwrap().ports.get_mut(&port_key).unwrap().check_if_parseble(); // This has got to be the most questionable line of code I have ever written...
                }
                GraphViewportAction::NodeSettingsChanged { node_key } => {
                    self.apply_node_settings_change(studio_context, node_key);
                }
                GraphViewportAction::VariablesModified => {
                    studio_context
                        .get_project_mut()
                        .assets
                        .modified_assets
                        .insert(self.graph_asset_id);
                }
                GraphViewportAction::RequestNewGraphViewportOrFocus { graph_id } => {
                    studio_context.request_add_or_focus_graph_viewport(graph_id);
                }

                GraphViewportAction::CopySelectedNodes => {
                    let selected_nodes_copy = self.selected_nodes.clone();
                    self.selected_nodes.clear();
                    self.selected_nodes_quick_menu.off();

                    let graph = studio_context
                        .get_project_mut()
                        .assets
                        .get_node_graph_mut(&self.graph_asset_id)
                        .unwrap();

                    for node_key in &selected_nodes_copy {
                        if graph.is_protected_node(node_key) {
                            continue;
                        }
                        let new_node_key = graph.create_node_copy(node_key);
                        self.selected_nodes.insert(new_node_key);
                    }
                }

                GraphViewportAction::DeleteSelectedNodes => {
                    let mut removed_port_keys = Vec::new();
                    {
                        let graph = studio_context
                            .get_project_mut()
                            .assets
                            .get_node_graph_mut(&self.graph_asset_id)
                            .unwrap();

                        for node_key in &self.selected_nodes {
                            if graph.is_protected_node(node_key) {
                                continue;
                            }
                            if let Some(node) = graph.nodes.get(node_key) {
                                removed_port_keys.extend(node.input_port_keys.iter().copied());
                                removed_port_keys.extend(node.output_port_keys.iter().copied());
                            }
                            graph.remove_node(node_key);
                        }
                    }

                    let cache = studio_context.get_cache_mut();
                    for port_key in &removed_port_keys {
                        cache.session.cached_port_positions.remove(port_key);
                        cache.session.cached_editable_port_value.remove(port_key);
                    }

                    if let Some(selected_port) = self.selected_port
                        && removed_port_keys.contains(&selected_port)
                    {
                        self.selected_port = None;
                    }

                    self.selected_nodes.clear();
                }

                GraphViewportAction::PickNode {
                    node_kind,
                    position,
                } => {
                    let node_graph = studio_context
                        .get_project_mut()
                        .assets
                        .get_node_graph_mut(&self.graph_asset_id)
                        .unwrap();
                    let node_key = node_graph
                        .add_boxed_node(node_kind, Some(position))
                        .node_key;
                    self.selected_nodes.clear();
                    self.selected_nodes.insert(node_key);
                    self.selected_nodes_quick_menu.off();
                    self.selected_port = None;
                    self.area_select = None;
                }
                GraphViewportAction::AddNodeToGraph {
                    node_kind,
                    position,
                } => {
                    let node_graph = studio_context
                        .get_project_mut()
                        .assets
                        .get_node_graph_mut(&self.graph_asset_id)
                        .unwrap();
                    node_graph.add_boxed_node(node_kind, position);
                }
            }
        }
    }
}

pub enum GraphViewportAction {
    ClickedNodeTitle {
        node_key: NodeGraphKey,
    },
    ClickedPort {
        port_key: NodeGraphKey,
    },
    CopySelectedNodes,
    DeleteSelectedNodes,
    DragSelecting,
    StoppedDragSelecting,
    PrimaryClickedBackground,
    SecondaryClickedBackground,
    NodeSettingsChanged {
        node_key: NodeGraphKey,
    },
    VariablesModified,
    PortEditWasChanged {
        port_key: NodeGraphKey,
    },
    RequestNewGraphViewportOrFocus {
        graph_id: AssetId,
    },
    PickNode {
        node_kind: Box<dyn NodeKind>,
        position: egui::Pos2,
    },
    AddNodeToGraph {
        node_kind: Box<dyn NodeKind>,
        position: Option<egui::Pos2>,
    },
}

fn show_graph_viewport_debug_info(graph_viewport: &mut GraphViewport, ui: &mut egui::Ui) {
    let debug_layer = egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("graph_viewport_debug_info"), // @TODO, this id needs to be unique to viewport
    );

    let viewport_rect = ui.max_rect();

    let painter = ui.layer_painter(debug_layer).with_clip_rect(viewport_rect);

    let debug_info = format!(
        "\
        Graph Viewport
        Graph id: {}
        scene_rect: {:?}
        mouse_position_last_frame: {:?}
        mouse_position_delta_last_frame: {:?}
        selected nodes: {:?}
        selected_port: {:?}
        area_select: {:?}
        node_picker: {:?}
        selected_nodes_quick_menu: {:?}",
        graph_viewport.graph_asset_id,
        graph_viewport.scene_rect,
        graph_viewport.mouse_scene_position_last_frame,
        graph_viewport.mouse_scene_delta_last_frame,
        graph_viewport.selected_nodes,
        graph_viewport.selected_port,
        graph_viewport.area_select,
        graph_viewport.node_picker,
        graph_viewport.selected_nodes_quick_menu
    );

    painter.text(
        viewport_rect.left_top() + egui::vec2(10.0, 10.0),
        egui::Align2::LEFT_TOP,
        debug_info,
        egui::FontId::monospace(14.0),
        egui::Color32::RED,
    );
}

pub(super) const EXECUTION_PORT_COLOR: egui::Color32 = egui::Color32::from_rgb(248, 250, 252);
pub(super) const NEUTRAL_PORT_COLOR: egui::Color32 = egui::Color32::from_rgb(148, 163, 184);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PortHighlight {
    Normal,
    Source,
    Compatible,
    Incompatible,
}

pub(super) fn classify_port_highlight(
    port: &Port,
    active_drag_port: Option<&Port>,
) -> PortHighlight {
    match active_drag_port {
        None => PortHighlight::Normal,
        Some(source) if source.key == port.key => PortHighlight::Source,
        Some(source)
            if source.direction != port.direction
                && source.node_key != port.node_key
                && source.compatible_with(port) =>
        {
            PortHighlight::Compatible
        }
        Some(_) => PortHighlight::Incompatible,
    }
}

pub(super) fn dim_color(color: egui::Color32) -> egui::Color32 {
    const DIM_TARGET: [f32; 3] = [26.0, 26.0, 26.0];
    const KEEP_FACTOR: f32 = 0.25;
    let blend = |channel: u8, target: f32| -> u8 {
        (channel as f32 * KEEP_FACTOR + target * (1.0 - KEEP_FACTOR)).round() as u8
    };
    egui::Color32::from_rgb(
        blend(color.r(), DIM_TARGET[0]),
        blend(color.g(), DIM_TARGET[1]),
        blend(color.b(), DIM_TARGET[2]),
    )
}

fn get_base_type_color(base_type: BaseType) -> egui::Color32 {
    match base_type {
        BaseType::Bool => egui::Color32::from_rgb(248, 113, 113),
        BaseType::Integer => egui::Color32::from_rgb(45, 212, 191),
        BaseType::Float => egui::Color32::from_rgb(96, 165, 250),
        BaseType::Text => egui::Color32::from_rgb(244, 114, 182),
        BaseType::Image => egui::Color32::from_rgb(52, 211, 153),
        BaseType::Point2d => egui::Color32::from_rgb(251, 146, 60),
        BaseType::MathFunction => egui::Color32::from_rgb(167, 139, 250),
    }
}

pub(super) fn get_value_type_color(value_type: ValueType) -> egui::Color32 {
    get_base_type_color(value_type.base)
}

fn get_port_color(port: &Port) -> egui::Color32 {
    match port.kind {
        PortKind::Execution => EXECUTION_PORT_COLOR,
        PortKind::Data => port
            .single_compatible_type()
            .map(get_value_type_color)
            .unwrap_or(NEUTRAL_PORT_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_pointer_motion_advances_and_reverses_without_extra_state() {
        let mut position = egui::pos2(80.0, -40.0);
        for x in 1..=80 {
            position += snapped_mouse_delta(egui::pos2(x as f32, 0.0), egui::vec2(1.0, 0.0));
        }
        assert_eq!(position, egui::pos2(160.0, -40.0));
        for x in (0..80).rev() {
            position += snapped_mouse_delta(egui::pos2(x as f32, 0.0), egui::vec2(-1.0, 0.0));
        }
        assert_eq!(position, egui::pos2(80.0, -40.0));
    }

    #[test]
    fn snapping_uses_nearest_dot_in_both_directions() {
        assert_eq!(
            snap_position_to_grid(egui::pos2(19.0, 21.0)),
            egui::pos2(0.0, 40.0)
        );
        assert_eq!(
            snap_position_to_grid(egui::pos2(-19.0, -21.0)),
            egui::pos2(0.0, -40.0)
        );
        assert_eq!(
            snap_position_to_grid(egui::pos2(80.0, -120.0)),
            egui::pos2(80.0, -120.0)
        );
    }

    #[test]
    fn dim_color_produces_opaque_blended_color() {
        let dimmed = dim_color(EXECUTION_PORT_COLOR);
        assert_eq!(dimmed.a(), 255);
        assert!(dimmed.r() < EXECUTION_PORT_COLOR.r());
        assert_eq!(
            dim_color(egui::Color32::from_rgb(26, 26, 26)),
            egui::Color32::from_rgb(26, 26, 26)
        );
    }

    #[test]
    fn space_and_delete_hotkeys_respect_keyboard_input_focus() {
        let mut studio_context = StudioContext::new_headless();
        let entry_graph = studio_context.get_project().entry_graph;
        let mut viewport = GraphViewport::new(entry_graph);
        let mut actions = VecDeque::new();

        // While a text field has keyboard focus, Space and Backspace/Delete must not fire canvas actions.
        let typing_inputs = UserInputs {
            mouse_position: egui::pos2(240.0, 180.0),
            clicked_space: true,
            clicked_backspace: true,
            clicked_delete: true,
            wants_keyboard_input: true,
            ..Default::default()
        };
        viewport.process_effect_of_global_actions(
            &typing_inputs,
            &mut studio_context,
            &mut actions,
        );
        assert!(!viewport.node_picker.is_open());
        assert!(actions.is_empty());

        // Without keyboard focus, Space opens the node picker and Delete queues deletion.
        let canvas_inputs = UserInputs {
            mouse_position: egui::pos2(240.0, 180.0),
            clicked_space: true,
            clicked_delete: true,
            wants_keyboard_input: false,
            ..Default::default()
        };
        viewport.process_effect_of_global_actions(
            &canvas_inputs,
            &mut studio_context,
            &mut actions,
        );
        assert!(viewport.node_picker.is_open());
        assert!(matches!(
            actions.front(),
            Some(GraphViewportAction::DeleteSelectedNodes)
        ));
    }
}
