use super::NodeGraphKey;
use crate::assets::AssetId;

#[derive(Clone)]
pub struct NodeAddress {
    pub graph_id: AssetId,
    pub node_key: NodeGraphKey,
}
