use std::{
    collections::{HashMap, HashSet},
    ffi::OsStr,
    fs,
    path::{Component, Path, PathBuf},
    str::FromStr,
};

use crate::{node_graph::NodeGraph, scene::Scene};

pub type AssetId = i32;

const SCENE_FILE_EXTENSION: &str = ".scene";

mod asset_meta;
pub use asset_meta::AssetMeta;

mod asset_kind;
pub use asset_kind::AssetKind;

use image::{ImageBuffer, Rgba};
use serde::{Deserialize, Serialize};

mod loaded_assets;
pub use loaded_assets::LoadedAssets;

pub static ROOT_FOLDER_ASSET_ID: AssetId = 1;
pub static ASSET_FOLDER_ASSET_ID: AssetId = 2;

mod scene_files;
use scene_files::SceneSave;

fn validate_scene_filename(filename: &str) -> Result<(), String> {
    if filename.is_empty() {
        return Err("Scene filename cannot be empty".to_string());
    }
    if filename.contains('/') || filename.contains('\\') || filename.chars().any(char::is_control) {
        return Err(format!(
            "Scene filename '{}' contains invalid path or control characters",
            filename
        ));
    }

    let Some(stem) = filename.strip_suffix(SCENE_FILE_EXTENSION) else {
        return Err(format!(
            "Scene filename '{}' must end with '{}'",
            filename, SCENE_FILE_EXTENSION
        ));
    };

    if stem.trim().is_empty() || stem == "." || stem == ".." {
        return Err(format!("Scene filename '{}' has an invalid name", filename));
    }

    let mut components = Path::new(filename).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(component)), None) if component == OsStr::new(filename) => Ok(()),
        _ => Err(format!(
            "Scene filename '{}' must be a single flat filename",
            filename
        )),
    }
}

fn normalize_scene_filename(name: &str) -> Result<String, String> {
    let filename = if name.ends_with(SCENE_FILE_EXTENSION) {
        name.to_string()
    } else {
        format!("{name}{SCENE_FILE_EXTENSION}")
    };
    validate_scene_filename(&filename)?;
    Ok(filename)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Assets {
    #[serde(skip)]
    pub loaded_assets: LoadedAssets,

    #[serde(skip)]
    pub modified_assets: HashSet<AssetId>,

    // Only paths from a successful save or load belong to this project.
    #[serde(skip)]
    persisted_scene_files: HashMap<PathBuf, AssetId>,

    pub meta: HashMap<AssetId, AssetMeta>,
}

impl Assets {
    pub fn new(project_name: &str) -> Self {
        let mut meta = HashMap::new();

        meta.insert(
            ROOT_FOLDER_ASSET_ID,
            AssetMeta {
                id: ROOT_FOLDER_ASSET_ID,
                name: project_name.to_owned(),
                parent: None,
                kind: AssetKind::Folder,
            },
        );
        meta.insert(
            ASSET_FOLDER_ASSET_ID,
            AssetMeta {
                id: ASSET_FOLDER_ASSET_ID,
                name: "assets".to_string(),
                parent: Some(ROOT_FOLDER_ASSET_ID),
                kind: AssetKind::Folder,
            },
        );

        let mut modified_assets = HashSet::new();
        modified_assets.insert(ROOT_FOLDER_ASSET_ID);
        modified_assets.insert(ASSET_FOLDER_ASSET_ID);

        Self {
            loaded_assets: LoadedAssets::new(),
            modified_assets,
            persisted_scene_files: HashMap::new(),

            meta,
        }
    }

    fn has_conflicting_file_asset(
        &self,
        filename: &str,
        excluded_asset_id: Option<AssetId>,
    ) -> bool {
        self.meta.values().any(|meta| {
            meta.kind != AssetKind::Folder
                && Some(meta.id) != excluded_asset_id
                && meta.name == filename
        })
    }

    pub fn rename_asset(&mut self, asset_id: &AssetId, new_name: &str) -> bool {
        let Some(asset_kind) = self.meta.get(asset_id).map(|meta| meta.kind.clone()) else {
            return false;
        };

        if asset_kind == AssetKind::Scene {
            let Ok(normalized_name) = normalize_scene_filename(new_name) else {
                return false;
            };

            if self
                .meta
                .get(asset_id)
                .is_some_and(|meta| meta.name == normalized_name)
            {
                return true;
            }

            if self.has_conflicting_file_asset(&normalized_name, Some(*asset_id)) {
                return false;
            }

            if let Some(asset_meta) = self.meta.get_mut(asset_id) {
                asset_meta.name = normalized_name;
            }
            self.modified_assets.insert(*asset_id);
            return true;
        }

        if asset_kind != AssetKind::Folder && new_name.ends_with(SCENE_FILE_EXTENSION) {
            return false;
        }
        let asset_meta = self.meta.get_mut(asset_id).unwrap();
        asset_meta.name = new_name.to_string();

        if asset_meta.kind == AssetKind::NodeGraph
            && let Some(node_graph) = self.loaded_assets.loaded_node_graphs.get_mut(asset_id)
        {
            node_graph.name = new_name.to_string();
        }

        // @TODO, this approach doesn't rename the files, which can cause problem laters

        true
    }

    /// Removes a scene or empty virtual folder. Scene files are removed on save.
    pub fn delete_asset(&mut self, asset_id: &AssetId) -> Result<(), String> {
        if *asset_id == ROOT_FOLDER_ASSET_ID || *asset_id == ASSET_FOLDER_ASSET_ID {
            return Err("Cannot delete protected project folder".to_string());
        }

        let Some(asset_kind) = self.meta.get(asset_id).map(|meta| meta.kind.clone()) else {
            return Err(format!(
                "Cannot delete asset with id {}, because it does not exist",
                asset_id
            ));
        };

        if asset_kind == AssetKind::Folder
            && self
                .meta
                .values()
                .any(|meta| meta.parent == Some(*asset_id))
        {
            return Err(format!(
                "Cannot delete non-empty folder with id {}",
                asset_id
            ));
        }

        if !matches!(asset_kind, AssetKind::Scene | AssetKind::Folder) {
            return Err("Only scenes and empty folders can be deleted".to_string());
        }
        self.meta.remove(asset_id);
        self.modified_assets.remove(asset_id);
        self.loaded_assets.loaded_scenes.remove(asset_id);

        Ok(())
    }

    pub fn create_asset(
        &mut self,
        parent: Option<AssetId>,
        asset_kind: AssetKind,
        name: &str,
    ) -> Result<AssetId, String> // @TODO, not sure if the optional name is ever used in this case, but might be usefull in the future, so leaving it for now.
    {
        let asset_id = self.get_asset_id();

        let asset_creation_result = match asset_kind {
            AssetKind::NodeGraph => self.create_node_graph(&parent, asset_id, name),
            AssetKind::Image => todo!(),
            AssetKind::Json => self.create_json(&parent, asset_id, name),
            AssetKind::Folder => self.create_folder(&parent, asset_id, name),
            AssetKind::Scene => self.create_scene(&parent, asset_id, name),
        };

        let meta = asset_creation_result?;

        self.meta.insert(asset_id, meta);
        self.modified_assets.insert(asset_id);

        Ok(asset_id)
    }

    pub fn create_entry_graph(
        &mut self,
        parent: Option<AssetId>,
        name: &'static str,
    ) -> Result<AssetId, String> {
        let asset_id = self.get_asset_id();
        let meta = self.create_node_graph_with(&parent, asset_id, name, NodeGraph::new(name))?;
        self.meta.insert(asset_id, meta);
        self.modified_assets.insert(asset_id);
        Ok(asset_id)
    }

    fn create_node_graph(
        &mut self,
        parent: &Option<AssetId>,
        asset_id: AssetId,
        name: &str,
    ) -> Result<AssetMeta, String> {
        self.create_node_graph_with(parent, asset_id, name, NodeGraph::new_sub_graph(name))
    }

    fn create_node_graph_with(
        &mut self,
        parent: &Option<AssetId>,
        asset_id: AssetId,
        name: &str,
        node_graph: NodeGraph,
    ) -> Result<AssetMeta, String> {
        let name_with_affix = String::from(name) + ".graph";

        if self
            .meta
            .values()
            .any(|m| m.kind == AssetKind::NodeGraph && m.name == name)
        {
            return Err(format!(
                "Cannot create node graph with name ({}), because node graph with said name already exists",
                name
            ));
        }

        self.loaded_assets
            .loaded_node_graphs
            .insert(asset_id, node_graph);

        Ok(AssetMeta {
            id: asset_id,
            name: name_with_affix,
            parent: *parent,
            kind: AssetKind::NodeGraph,
        })
    }

    fn create_json(
        &mut self,
        parent: &Option<AssetId>,
        asset_id: AssetId,
        name: &str,
    ) -> Result<AssetMeta, String> {
        let name_with_affix = String::from(name) + ".json";

        if self
            .meta
            .values()
            .any(|m| m.kind == AssetKind::Json && m.name == name)
        {
            return Err(format!(
                "Cannot create json with name ({}), because json with said name already exists",
                name
            ));
        }

        self.loaded_assets
            .loaded_json
            .insert(asset_id, String::new());

        Ok(AssetMeta {
            id: asset_id,
            name: name_with_affix,
            parent: *parent,
            kind: AssetKind::Json,
        })
    }

    fn create_folder(
        &mut self,
        parent: &Option<AssetId>,
        asset_id: AssetId,
        name: &str,
    ) -> Result<AssetMeta, String> {
        if self
            .meta
            .values()
            .any(|m| m.kind == AssetKind::Folder && m.parent == *parent && m.name.as_str() == name)
        {
            return Err(format!(
                "Cannot create folder with name ({}), because folder with said name already exists in current folder",
                name
            ));
        }

        Ok(AssetMeta {
            id: asset_id,
            name: name.to_string(),
            parent: *parent,
            kind: AssetKind::Folder,
        })
    }

    fn create_scene(
        &mut self,
        parent: &Option<AssetId>,
        asset_id: AssetId,
        name: &str,
    ) -> Result<AssetMeta, String> {
        let filename = normalize_scene_filename(name)?;

        if self.has_conflicting_file_asset(&filename, None) {
            return Err(format!(
                "Cannot create scene with name ({}), because an asset with filename ({}) already exists",
                name, filename
            ));
        }

        self.loaded_assets
            .loaded_scenes
            .insert(asset_id, Scene::new());

        Ok(AssetMeta {
            id: asset_id,
            name: filename,
            parent: *parent,
            kind: AssetKind::Scene,
        })
    }

    pub fn get_node_graph(&self, id: &AssetId) -> Option<&NodeGraph> // @TODO, this idea needs a second look
    {
        self.loaded_assets.loaded_node_graphs.get(id)
    }

    pub fn get_node_graph_mut(&mut self, id: &AssetId) -> Option<&mut NodeGraph> {
        self.modified_assets.insert(*id); // Its assumed that if it is being accessed mut, then its modified
        self.loaded_assets.loaded_node_graphs.get_mut(id)
    }

    pub fn get_scene(&self, id: &AssetId) -> Option<&Scene> {
        self.loaded_assets.loaded_scenes.get(id)
    }

    /// Marks the scene for saving when a mutable borrow succeeds.
    pub fn get_scene_mut(&mut self, id: &AssetId) -> Option<&mut Scene> {
        let scene = self.loaded_assets.loaded_scenes.get_mut(id)?;
        self.modified_assets.insert(*id);
        Some(scene)
    }

    fn get_asset_id(&self) -> AssetId {
        self.meta.keys().max().unwrap_or(&0) + 1
    }

    /// Saves content edits in place. Scene additions, renames and deletions in a
    /// saved project require Project::save so project.json stays in sync.
    pub fn save_assets(&mut self, project_location: &Path) -> Result<(), String> {
        if project_location
            .join("project.json")
            .try_exists()
            .map_err(|error| error.to_string())?
        {
            let scenes = self
                .meta
                .values()
                .filter(|meta| meta.kind == AssetKind::Scene);
            if scenes.count() != self.persisted_scene_files.len()
                || self.persisted_scene_files.iter().any(|(path, id)| {
                    self.meta.get(id).is_none_or(|meta| {
                        meta.kind != AssetKind::Scene
                            || path.file_name() != Some(OsStr::new(&meta.name))
                    })
                })
            {
                return Err("Use Project::save to update scene metadata and files together".into());
            }
        }
        self.save_with_config(project_location, false, || Ok(()))
    }

    pub(crate) fn save_with_config(
        &mut self,
        project_location: &Path,
        is_new_location: bool,
        save_config: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let directory = project_location
            .canonicalize()
            .map_err(|error| error.to_string())?
            .join("assets");
        if !is_new_location
            && self
                .persisted_scene_files
                .keys()
                .any(|path| path.parent() != Some(&directory))
        {
            return Err("Scene files belong to a different project directory".into());
        }
        match fs::create_dir(&directory) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if !directory
                    .symlink_metadata()
                    .map_err(|error| error.to_string())?
                    .is_dir()
                {
                    return Err(format!("Invalid assets directory: {}", directory.display()));
                }
            }
            Err(error) => return Err(format!("Cannot create assets directory: {error}")),
        }

        let scenes = SceneSave::prepare(self, &directory, is_new_location)?;
        if is_new_location {
            for id in self.meta.keys() {
                self.save_asset(id, &directory)?;
            }
        } else {
            for id in &self.modified_assets {
                self.save_asset(id, &directory)?;
            }
        }

        self.persisted_scene_files = scenes.write(&directory, save_config)?;
        self.modified_assets.clear();
        Ok(())
    }

    fn save_asset(
        &self,
        asset_id: &AssetId,
        asset_directory_location: &Path,
    ) -> Result<(), String> {
        let asset_meta = self.meta.get(asset_id);

        if asset_meta.is_none() {
            return Err(format!(
                "Cannot save modified asset with id {}, because it is not in assets",
                asset_id
            ));
        }

        let asset_meta = asset_meta.unwrap();
        let asset_path = asset_directory_location.join(&asset_meta.name);

        match asset_meta.kind {
            AssetKind::Folder => {
                return Ok(());
            } // Completely ignore folder right now
            AssetKind::NodeGraph => {
                let node_graph = self.loaded_assets.loaded_node_graphs.get(asset_id);

                if node_graph.is_none() {
                    return Err(format!(
                        "NodeGraph with id {} is not in loaded_node_graphs, and therefore cannot be saved",
                        asset_meta.id
                    ));
                }

                let node_graph_json = node_graph.unwrap().to_json();

                let write_node_graph_result = std::fs::write(asset_path, node_graph_json);

                if write_node_graph_result.is_err() {
                    return Err(format!(
                        "Unable to write to node graph with id: {}, cannot save due to {}",
                        asset_id,
                        write_node_graph_result.err().unwrap().kind()
                    ));
                }
            }
            AssetKind::Image => {
                let image = self.loaded_assets.loaded_images.get(asset_id);

                if image.is_none() {
                    return Err(format!(
                        "Image with id {} is not in loaded_images, and therefore cannot be saved",
                        asset_meta.id
                    ));
                }

                let image = image.unwrap();

                // @TODO, find a more generalized / safe approach to save images

                let pixels: Vec<u8> = image
                    .pixels
                    .iter()
                    .flat_map(|color| color.to_array())
                    .collect();
                let savable_image: ImageBuffer<Rgba<u8>, Vec<u8>> =
                    ImageBuffer::from_raw(image.width() as u32, image.height() as u32, pixels)
                        .unwrap();

                let saving_image_result = savable_image.save(asset_path);

                if saving_image_result.is_err() {
                    return Err(format!(
                        "Unable to save image with id: {}, because : {}",
                        asset_id,
                        saving_image_result.err().unwrap()
                    ));
                }
            }
            AssetKind::Json => return Err("Saving JSON assets is not implemented".into()),
            AssetKind::Scene => {} // Staged together by SceneSave.
        }

        Ok(())
    }

    pub fn import_asset(&mut self, path: &PathBuf) -> Result<AssetId, String> {
        if !path.exists() {
            return Err(format!(
                "Cannot import asset with path path {}, because it doesn't exist",
                path.to_string_lossy()
            ));
        }

        let Some(file_name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            return Err(format!(
                "Cannot import asset with path {}, because it has no filename",
                path.to_string_lossy()
            ));
        };

        let asset_kind = if file_name.ends_with(SCENE_FILE_EXTENSION) {
            if self.has_conflicting_file_asset(&file_name, None) {
                return Err(format!(
                    "Cannot import scene '{}', because an asset with that filename already exists",
                    file_name
                ));
            }
            Some(AssetKind::Scene)
        } else if file_name.contains(".png") {
            Some(AssetKind::Image)
        } else if file_name.contains(".graph") {
            Some(AssetKind::NodeGraph)
        } else {
            None
        };

        let Some(asset_kind) = asset_kind else {
            return Err(format!(
                "Cannot import asset with path {}, because it is not compatible",
                path.to_string_lossy()
            ));
        };

        let new_asset_id = self.get_asset_id();
        self.load_asset(&new_asset_id, path)?;

        self.meta.insert(
            new_asset_id,
            AssetMeta {
                id: new_asset_id,
                name: file_name,
                parent: Some(ASSET_FOLDER_ASSET_ID),
                kind: asset_kind,
            },
        );
        self.modified_assets.insert(new_asset_id);

        Ok(new_asset_id)
    }

    fn load_scene_asset(
        &mut self,
        asset_id: &AssetId,
        asset_location: &Path,
    ) -> Result<(), String> {
        if !asset_location.is_file() {
            return Err(format!(
                "Cannot load scene at path {}, because it is not a file",
                asset_location.to_string_lossy()
            ));
        }

        let scene_json = std::fs::read_to_string(asset_location).map_err(|error| {
            format!(
                "Cannot read scene at path ({}), because: ({})",
                asset_location.to_string_lossy(),
                error
            )
        })?;

        let scene = Scene::from_json(&scene_json).map_err(|error| {
            format!(
                "Cannot load scene at path ({}), because: ({})",
                asset_location.to_string_lossy(),
                error
            )
        })?;

        self.loaded_assets.loaded_scenes.insert(*asset_id, scene);
        Ok(())
    }

    pub fn load_asset(
        &mut self,
        asset_id: &AssetId,
        asset_location: &PathBuf,
    ) -> Result<(), String> {
        if !asset_location.exists() {
            return Err(format!(
                "Cannot load asset with path path {}, because it doesn't exist",
                asset_location.to_string_lossy()
            ));
        }

        let Some(file_name) = asset_location
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            return Err(format!(
                "Cannot load asset at path {}, because it has no filename",
                asset_location.to_string_lossy()
            ));
        };

        if file_name.ends_with(SCENE_FILE_EXTENSION) {
            validate_scene_filename(&file_name)?;
            return self.load_scene_asset(asset_id, asset_location);
        }

        if file_name.contains(".graph") {
            let node_graph_file = std::fs::read_to_string(asset_location);

            if node_graph_file.is_err() {
                return Err(format!(
                    "cannot convert node_graph at path ({}) to string, because: ({})",
                    asset_location.to_string_lossy(),
                    node_graph_file.err().unwrap()
                ));
            }

            let node_graph = NodeGraph::from_json(&node_graph_file.unwrap());

            if node_graph.is_err() {
                return Err("cannot convert node_graph_json to node graph".to_string());
            }

            self.loaded_assets
                .loaded_node_graphs
                .insert(*asset_id, node_graph.unwrap());

            return Ok(());
        }

        if file_name.contains(".png") {
            let image = image::open(asset_location);

            if image.is_err() {
                return Err(image.err().unwrap().to_string());
            }

            let image = image.unwrap().to_rgba8();
            let (image_width, image_height) = image.dimensions();

            let color_image = egui::ColorImage::from_rgba_unmultiplied(
                [image_width as usize, image_height as usize],
                image.as_raw(),
            );

            self.loaded_assets
                .loaded_images
                .insert(*asset_id, color_image);

            return Ok(());
        }

        Err(format!(
            "Cannot import, asset at path ({}) imcompatible file type.",
            file_name
        ))
    }

    pub fn load_all_assets(&mut self, project_location: &Path) -> Result<(), String> {
        let directory = project_location
            .canonicalize()
            .map_err(|error| error.to_string())?
            .join("assets");
        let mut persisted_scene_files = HashMap::new();
        for (id, meta) in self.meta.clone() {
            if meta.kind == AssetKind::Folder {
                continue;
            }

            if meta.id != id
                || (meta.kind == AssetKind::Scene) != meta.name.ends_with(SCENE_FILE_EXTENSION)
            {
                return Err(format!("Inconsistent asset metadata for '{}'", meta.name));
            }
            let path = directory.join(&meta.name);
            if meta.kind == AssetKind::Scene {
                validate_scene_filename(&meta.name)?;
                if persisted_scene_files.insert(path.clone(), id).is_some() {
                    return Err(format!("Duplicate scene filename '{}'", meta.name));
                }
            }
            self.load_asset(&id, &path)?;
        }

        self.persisted_scene_files = persisted_scene_files;
        Ok(())
    }

    pub fn get_asset_global_path(
        &self,
        asset_id: &AssetId,
        project_location: &Path,
    ) -> Result<PathBuf, &'static str> {
        let mut global_path = project_location.to_path_buf();
        let relative_path = self.get_asset_relative_path(asset_id)?;
        global_path.push(relative_path);

        Ok(global_path)
    }

    pub fn get_asset_relative_path(&self, asset_id: &AssetId) -> Result<PathBuf, &'static str> {
        if *asset_id == ROOT_FOLDER_ASSET_ID {
            return Ok(PathBuf::new());
        }

        // Scene folders are virtual. On disk, all scene files live directly under assets/.
        if let Some(meta) = self.meta.get(asset_id)
            && meta.kind == AssetKind::Scene
        {
            validate_scene_filename(&meta.name).map_err(|_| "Invalid scene filename")?;
            return Ok(Path::new("assets").join(&meta.name));
        }

        let mut asset_relative_path = PathBuf::new();

        let mut next_asset_id = *asset_id;
        while next_asset_id != ROOT_FOLDER_ASSET_ID {
            let asset_meta = self.meta.get(&next_asset_id);

            let Some(asset_meta) = asset_meta else {
                return Err("Unable to retrieve asset meta of asset id");
            };
            let Ok(mut relative_path_to_parrent) = PathBuf::from_str(&asset_meta.name);

            relative_path_to_parrent.push(asset_relative_path);
            asset_relative_path = relative_path_to_parrent; // This is a bit of a hack to get around reversing the paths

            next_asset_id = asset_meta.parent.unwrap(); // This should be safe, as only the root is ever none
        }

        Ok(asset_relative_path)
    }
}
