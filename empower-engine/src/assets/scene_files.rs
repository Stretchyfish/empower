use std::{
    collections::HashMap,
    fs::{self, File},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

use super::{AssetId, AssetKind, Assets, SCENE_FILE_EXTENSION, validate_scene_filename};

/// Plan file changes by path, since names can be swapped and deleted IDs can be reused.
pub(super) struct SceneSave {
    live: HashMap<PathBuf, AssetId>,
    writes: Vec<(PathBuf, String)>,
    originals: Vec<PathBuf>,
}

impl SceneSave {
    pub(super) fn prepare(
        assets: &Assets,
        directory: &Path,
        is_new_location: bool,
    ) -> Result<Self, String> {
        let mut live = HashMap::new();
        let mut writes = Vec::new();
        let mut originals = Vec::new();

        for (id, meta) in &assets.meta {
            if meta.kind != AssetKind::Scene {
                if meta.kind != AssetKind::Folder && meta.name.ends_with(SCENE_FILE_EXTENSION) {
                    return Err(format!("Reserved scene filename '{}'", meta.name));
                }
                continue;
            }

            validate_scene_filename(&meta.name)?;
            let path = directory.join(&meta.name);
            if live.insert(path.clone(), *id).is_some() {
                return Err(format!("Duplicate scene filename '{}'", meta.name));
            }

            let owned = !is_new_location && assets.persisted_scene_files.contains_key(&path);
            if owned
                && assets.persisted_scene_files.get(&path) == Some(id)
                && !assets.modified_assets.contains(id)
            {
                continue;
            }

            let scene = assets
                .get_scene(id)
                .ok_or_else(|| format!("Missing scene '{}'", meta.name))?;
            let contents = scene
                .to_json()
                .map_err(|error| format!("Cannot save scene '{}': {error}", meta.name))?;
            if owned {
                originals.push(path.clone());
            }
            writes.push((path, contents));
        }

        if !is_new_location {
            originals.extend(
                assets
                    .persisted_scene_files
                    .keys()
                    .filter(|path| !live.contains_key(*path))
                    .cloned(),
            );
        }
        Ok(Self {
            live,
            writes,
            originals,
        })
    }

    /// Keep displaced files until the project metadata has been saved successfully.
    pub(super) fn write(
        self,
        directory: &Path,
        save_config: impl FnOnce() -> Result<(), String>,
    ) -> Result<HashMap<PathBuf, AssetId>, String> {
        if self.originals.is_empty() && self.writes.is_empty() {
            save_config()?;
            return Ok(self.live);
        }

        let backup = tempfile::tempdir_in(directory).map_err(|error| error.to_string())?;
        let mut moved = Vec::new();
        let mut created = Vec::new();
        let result = (|| {
            for path in &self.originals {
                match path.symlink_metadata() {
                    Ok(metadata) if metadata.is_file() => {}
                    Ok(_) => {
                        return Err(format!("Expected a regular scene file: {}", path.display()));
                    }
                    Err(error) if error.kind() == ErrorKind::NotFound => continue,
                    Err(error) => {
                        return Err(format!("Cannot inspect {}: {error}", path.display()));
                    }
                }
                let original = backup.path().join(moved.len().to_string());
                fs::rename(path, &original)
                    .map_err(|error| format!("Cannot back up {}: {error}", path.display()))?;
                moved.push((path, original));
            }

            for (path, contents) in &self.writes {
                // Refuse to overwrite any file outside the project's saved scene set.
                let mut file = File::create_new(path)
                    .map_err(|error| format!("Cannot create {}: {error}", path.display()))?;
                created.push(path);
                file.write_all(contents.as_bytes())
                    .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
            }
            save_config()
        })();

        if let Err(mut error) = result {
            for path in created {
                if let Err(failure) = fs::remove_file(path) {
                    error.push_str(&format!(". Cannot remove {}: {failure}", path.display()));
                }
            }
            let mut recovery_failed = false;
            for (path, original) in moved {
                if let Err(failure) = fs::rename(&original, path) {
                    recovery_failed = true;
                    error.push_str(&format!(
                        ". Cannot restore {} from {}: {failure}",
                        path.display(),
                        original.display()
                    ));
                }
            }
            if recovery_failed {
                error.push_str(&format!(
                    ". Backups retained in {}",
                    backup.keep().display()
                ));
            }
            return Err(error);
        }

        Ok(self.live)
    }
}
