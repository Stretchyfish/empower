use serde::{Deserialize, Serialize};

use crate::node_graph::{NodeId, PortId};

#[derive(Clone, Serialize, Deserialize)]
pub struct NodeHandle
// @TODO, maybe combine node address and node handle?
{
    pub node_id: NodeId,
    pub input_port_ids: Vec<PortId>,
    pub output_port_ids: Vec<PortId>,
}
