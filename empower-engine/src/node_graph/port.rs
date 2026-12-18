use crate::node_graph::NodeGraphKey;
use crate::value::{Value, ValueType};
use serde::{Deserialize, Serialize};

mod port_definition;
pub use port_definition::PortDefinition;

mod port_kind;
pub use port_kind::PortKind;

mod port_direction;
pub use port_direction::PortDirection;

mod port_edit;
pub use port_edit::PortEdit;

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Port {
    pub key: NodeGraphKey,
    pub node_key: NodeGraphKey,
    pub direction: PortDirection,
    pub kind: PortKind,
    pub name: String,
    pub compatible_types: Vec<ValueType>,
    pub value: Option<Value>, // Is optional because of exec port
}

impl Port {
    pub fn new(key: NodeGraphKey, node_key: NodeGraphKey, port_definition: PortDefinition) -> Self {
        let value = port_definition.default_value.or_else(|| {
            port_definition
                .compatible_types
                .first()
                .map(|value_type| value_type.default_value())
        });

        Self {
            key,
            node_key,
            direction: port_definition.direction,
            kind: port_definition.kind,
            name: port_definition.name,
            compatible_types: port_definition.compatible_types,
            value,
        }
    }

    pub fn to_port_definitions(&self) -> PortDefinition {
        PortDefinition {
            name: self.name.clone(),
            direction: self.direction,
            kind: self.kind,
            compatible_types: self.compatible_types.clone(),
            default_value: self.value.clone(),
        }
    }

    pub fn matches_definition(&self, definition: &PortDefinition) -> bool {
        let output_value_matches = match self.direction {
            PortDirection::Output => {
                definition.default_value.is_none() || self.value == definition.default_value
            }
            PortDirection::Input => true,
        };

        self.name == definition.name
            && self.direction == definition.direction
            && self.kind == definition.kind
            && self.compatible_types == definition.compatible_types
            && output_value_matches
    }

    pub fn compatible_with(&self, port: &Port) -> bool {
        match (self.kind, port.kind) {
            (PortKind::Execution, PortKind::Execution) => true,
            (PortKind::Data, PortKind::Data) => self
                .compatible_types
                .iter()
                .any(|from_type| port.compatible_types.contains(from_type)),
            _ => false,
        }
    }
}
