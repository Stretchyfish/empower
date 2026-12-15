use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssetKind {
    Folder,
    NodeGraph,
    Image, // @TODO, this should probably be named Png, to seperate saving behavior between different image file types
    Json,
}

impl std::fmt::Display for AssetKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let label = match self {
            AssetKind::Folder => "folder",
            AssetKind::NodeGraph => "node_graph",
            AssetKind::Image => "image",
            AssetKind::Json => "json",
        };
        f.write_str(label)
    }
}
