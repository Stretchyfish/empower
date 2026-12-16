use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub enum ProjectState {
    Temporary,
    Saved(PathBuf),
}

impl std::fmt::Display for ProjectState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProjectState::Temporary => f.write_str("Temporary"),
            ProjectState::Saved(path) => write!(f, "Saved ({})", path.to_string_lossy()),
        }
    }
}
