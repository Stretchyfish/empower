use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    str::FromStr,
};

use crate::node_graph::NodeGraph;

pub type AssetId = i32;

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

#[derive(Clone, Serialize, Deserialize)]
pub struct Assets {
    #[serde(skip)]
    pub loaded_assets: LoadedAssets,

    #[serde(skip)]
    pub modified_assets: HashSet<AssetId>,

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

            meta,
        }
    }

    pub fn rename_asset(&mut self, asset_id: &AssetId, new_name: &str) -> bool {
        if !self.meta.contains_key(asset_id) {
            return false;
        }

        let asset_meta = self.meta.get_mut(asset_id).unwrap();
        asset_meta.name = new_name.to_string();

        if asset_meta.kind == AssetKind::NodeGraph {
            self.loaded_assets
                .loaded_node_graphs
                .get_mut(asset_id)
                .unwrap()
                .name = new_name.to_string();
        }

        // @TODO, this approach doesn't rename the files, which can cause problem laters

        true
    }

    pub fn create_asset(
        &mut self,
        parent: Option<AssetId>,
        asset_kind: AssetKind,
        name: &'static str,
    ) -> Result<AssetId, String> // @TODO, not sure if the optional name is ever used in this case, but might be usefull in the future, so leaving it for now.
    {
        let asset_id = self.get_asset_id();

        let asset_creation_result = match asset_kind {
            AssetKind::NodeGraph => self.create_node_graph(&parent, asset_id, name),
            AssetKind::Image => todo!(),
            AssetKind::Json => self.create_json(&parent, asset_id, name),
            AssetKind::Folder => self.create_folder(&parent, asset_id, name),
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
        name: &'static str,
    ) -> Result<AssetMeta, String> {
        self.create_node_graph_with(parent, asset_id, name, NodeGraph::new_sub_graph(name))
    }

    fn create_node_graph_with(
        &mut self,
        parent: &Option<AssetId>,
        asset_id: AssetId,
        name: &'static str,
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
        name: &'static str,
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
        name: &'static str,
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

    pub fn get_node_graph(&self, id: &AssetId) -> Option<&NodeGraph> // @TODO, this idea needs a second look
    {
        self.loaded_assets.loaded_node_graphs.get(id)
    }

    pub fn get_node_graph_mut(&mut self, id: &AssetId) -> Option<&mut NodeGraph> {
        self.modified_assets.insert(*id); // Its assumed that if it is being accessed mut, then its modified
        self.loaded_assets.loaded_node_graphs.get_mut(id)
    }

    fn get_asset_id(&self) -> AssetId {
        self.meta.keys().max().unwrap_or(&0) + 1
    }

    pub fn save_assets(&mut self, project_location: &Path) -> Result<(), String> {
        let location = project_location.join("assets");

        let create_asset_directory_result = std::fs::create_dir(&location);

        match create_asset_directory_result {
            Ok(_) => {}
            Err(error) => match error.kind() {
                std::io::ErrorKind::AlreadyExists => {}
                _ => return Err(error.kind().to_string()),
            },
        }

        for asset_id in &self.modified_assets {
            let save_asset_result = self.save_asset(asset_id, &location);

            if save_asset_result.is_err()
            // @TODO, in the future this should probably get changed, so even if it fails to save one asset, it can still save the rest
            {
                return Err(format!(
                    "Failed to save asset: {}",
                    save_asset_result.err().unwrap()
                ));
            }
        }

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
            AssetKind::Json => todo!(),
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

        let file_name = path.file_name().unwrap().to_string_lossy().to_string(); // I believe this is safe, due to the exists check above

        let mut asset_kind = None;
        if file_name.contains(".graph") {
            asset_kind = Some(AssetKind::NodeGraph);
        }

        if file_name.contains(".png") {
            asset_kind = Some(AssetKind::Image);
        }

        if asset_kind.is_none() {
            return Err(format!(
                "Cannot import asset with path {}, because it is not compatible",
                path.to_string_lossy()
            ));
        }

        let new_asset_id = self.get_asset_id();
        self.meta.insert(
            new_asset_id,
            AssetMeta {
                id: new_asset_id,
                name: file_name,
                parent: Some(ASSET_FOLDER_ASSET_ID),
                kind: asset_kind.unwrap(),
            },
        );

        let loaded_asset_result = self.load_asset(&new_asset_id, path);

        loaded_asset_result?;

        self.modified_assets.insert(new_asset_id);

        Ok(new_asset_id)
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

        let file_name = asset_location
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string(); // I believe this is safe, due to the exists check above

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
        let asset_directory_location = project_location.join("assets");
        let asset_metas = self.meta.clone();

        for (_, meta) in asset_metas {
            // Special case currenly, might change in the future
            if meta.kind == AssetKind::Folder {
                continue;
            }

            let asset_location = asset_directory_location.join(meta.name.clone());
            let load_asset_result = self.load_asset(&meta.id, &asset_location);

            load_asset_result?
        }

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
