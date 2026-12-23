use crate::{
    assets::{ASSET_FOLDER_ASSET_ID, AssetId, Assets},
    node_graph::{NodeId, node::node_kind::SubGraphNode},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

mod project_settings;
use project_settings::ProjectSettings;

mod project_state;
pub use project_state::ProjectState;

mod export_settings;
pub use export_settings::ExportSettings;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub state: ProjectState,

    pub assets: Assets,
    pub settings: ProjectSettings,

    pub entry_graph: AssetId,
}

impl Project {
    pub fn new() -> Self {
        Project::with_name("untitled")
    }

    pub fn with_name(name: &str) -> Self {
        let default_project_name = name.to_string();
        let mut assets = Assets::new(&default_project_name);
        let entry_graph_asset_id =
            assets.create_entry_graph(Some(ASSET_FOLDER_ASSET_ID), "entry_graph");

        Self {
            name: default_project_name,
            state: ProjectState::Temporary,
            assets,
            settings: ProjectSettings::new(),
            entry_graph: entry_graph_asset_id.expect("failed to create entry_graph"), // This should be safe in new projects
        }
    }

    pub fn save(&mut self, location: Option<PathBuf>) -> Result<PathBuf, String> // @TODO, find a way to make the modified assets optional
    {
        let (target_location, is_new_location) = match &self.state {
            ProjectState::Temporary => {
                let Some(parent_location) = location.as_ref() else {
                    return Err("cannot save temporary project without a path.".to_string());
                };
                (self.resolve_new_project_directory(parent_location)?, true)
            }
            ProjectState::Saved(saved_location) => match location.as_ref() {
                Some(parent_location) if parent_location != saved_location => {
                    (self.resolve_new_project_directory(parent_location)?, true)
                }
                _ => (saved_location.clone(), false),
            },
        };

        if is_new_location {
            fs::create_dir(&target_location)
                .map_err(|error| format!("Cannot create project directory: {error}"))?;
        }

        let previous_state = std::mem::replace(
            &mut self.state,
            ProjectState::Saved(target_location.clone()),
        );
        let result = self.save_at(&target_location, is_new_location);
        if let Err(error) = result {
            self.state = previous_state;
            if is_new_location && let Err(cleanup) = fs::remove_dir_all(&target_location) {
                return Err(format!("{error}. Cannot clean up new project: {cleanup}"));
            }
            return Err(error);
        }

        Ok(target_location)
    }

    fn resolve_new_project_directory(&self, location: &Path) -> Result<PathBuf, String> {
        if !location.is_dir() {
            return Err(format!(
                "cannot save temporary project at path ({}), because its not a directory.",
                location.to_string_lossy()
            ));
        }

        let project_location = location.join(&self.name);
        if fs::symlink_metadata(&project_location).is_ok() {
            return Err(format!(
                "Cannot create project directory: path ({}) already exists",
                project_location.to_string_lossy()
            ));
        }

        Ok(project_location)
    }

    fn save_at(&mut self, location: &Path, is_new_location: bool) -> Result<(), String> {
        let config = serde_json::to_string_pretty(self)
            .map_err(|error| format!("Cannot serialize project configuration: {error}"))?;
        let path = location.join("project.json");

        self.assets.save_with_config(location, is_new_location, || {
            use std::io::Write;

            match fs::read_to_string(&path) {
                Ok(previous) if previous == config => return Ok(()),
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(format!("Cannot read project configuration: {error}")),
            }

            // Replace the manifest only after the entire new file has been written.
            let mut file = tempfile::NamedTempFile::new_in(location)
                .map_err(|error| format!("Cannot create project configuration: {error}"))?;
            file.write_all(config.as_bytes())
                .map_err(|error| format!("Cannot write project configuration: {error}"))?;
            file.persist(path)
                .map_err(|error| format!("Cannot replace project configuration: {error}"))?;
            Ok(())
        })
    }

    pub fn load(project_location: &Path) -> Result<Self, String> {
        if !project_location.is_dir() {
            return Err(format!(
                "Cannot load project at path: {}, is not a directory",
                project_location.to_string_lossy()
            ));
        }

        let project_config_location = project_location.join("project.json");

        let project_config_read_result = std::fs::read_to_string(&project_config_location);

        if project_config_read_result.is_err() {
            return Err(format!(
                "Cannot load project at path: {}, project config file cannot be read because: {}",
                project_config_location.to_string_lossy(),
                project_config_read_result.err().unwrap()
            ));
        }

        let mut project: Project = serde_json::from_str(&project_config_read_result.unwrap())
            .map_err(|error| {
                format!(
                    "Cannot load project at path: {}, project config file is invalid JSON because: {}",
                    project_config_location.to_string_lossy(),
                    error
                )
            })?;

        let loaded_all_asset_result = project.assets.load_all_assets(project_location);

        if loaded_all_asset_result.is_err() {
            return Err(format!(
                "Could not load all assets because: {}",
                loaded_all_asset_result.err().unwrap()
            ));
        }

        project.state = ProjectState::Saved(project_location.to_path_buf());

        Ok(project)
    }

    pub fn sync_subgraph_nodes(&mut self, changed_graph_id: AssetId) -> Vec<AssetId> {
        let Some(target_graph) = self.assets.get_node_graph(&changed_graph_id).cloned() else {
            return Vec::new();
        };

        let mut updated_graph_ids = Vec::new();

        for (graph_id, graph) in &mut self.assets.loaded_assets.loaded_node_graphs {
            let matching_node_ids: Vec<NodeId> = graph
                .nodes
                .iter()
                .filter_map(|(node_id, node)| {
                    node.kind
                        .as_any()
                        .downcast_ref::<SubGraphNode>()
                        .filter(|sub_graph| sub_graph.graph_asset_id == Some(changed_graph_id))
                        .map(|_| *node_id)
                })
                .collect();

            if matching_node_ids.is_empty() {
                continue;
            }

            for node_id in matching_node_ids {
                let updated_node = SubGraphNode::from(changed_graph_id, &target_graph);
                if let Some(node) = graph.nodes.get_mut(&node_id)
                    && let Some(sub_graph_node) =
                        node.kind.as_any_mut().downcast_mut::<SubGraphNode>()
                {
                    *sub_graph_node = updated_node;
                }
                graph.refresh_node(&node_id);
            }

            updated_graph_ids.push(*graph_id);
        }

        for graph_id in &updated_graph_ids {
            self.assets.modified_assets.insert(*graph_id);
        }

        updated_graph_ids
    }
}

impl Default for Project {
    fn default() -> Self {
        Self::new()
    }
}
