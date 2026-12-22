use serde::{Deserialize, Serialize};

/// Identifies an object within one scene. IDs remain stable across saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SceneObjectId(pub(super) u64);

impl std::fmt::Display for SceneObjectId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}
