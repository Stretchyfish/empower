use super::AssetId;

use super::asset_kind::AssetKind;

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct AssetMeta {
    pub id: AssetId,
    pub name: String,
    pub parent: Option<AssetId>,
    pub kind: AssetKind,
}

impl std::fmt::Display for AssetMeta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}, {}, {:?}, {}",
            self.id, self.name, self.parent, self.kind
        )
    }
}
