use super::NodeId;
use crate::assets::AssetId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeAddress {
    pub graph_id: AssetId,
    pub node_id: NodeId,
}
