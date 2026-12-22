use std::any::Any;

use super::SettingsKind;
use crate::{
    assets::Assets,
    compiler::{CompilePlan, CompiledInput, RegisterAddress},
    node_graph::port::PortDefinition,
    project::ProjectState,
};

mod start_node;
pub use start_node::StartNode;
mod end_node;
pub use end_node::EndNode;
mod inputs_node;
pub use inputs_node::InputsNode;
mod outputs_node;
pub use outputs_node::OutputsNode;
mod print_node;
pub use print_node::PrintNode;
mod branch_node;
pub use branch_node::BranchNode;
mod sequence_node;
pub use sequence_node::SequenceNode;
mod loop_node;
pub use loop_node::LoopNode;
mod wait_node;
pub use wait_node::WaitNode;
mod list_node;
pub use list_node::ListNode;
mod image_node;
pub use image_node::ImageNode;
mod visualize_node;
pub use visualize_node::VisualizeNode;
mod sub_graph_node;
pub use sub_graph_node::SubGraphNode;
mod read_file_node;
pub use read_file_node::ReadFileNode;
mod formula_node;
pub use formula_node::FormulaNode;
mod number_node;
pub use number_node::NumberNode;
mod text_node;
pub use text_node::TextNode;
mod get_variable_node;
pub use get_variable_node::GetVariableNode;
mod set_variable_node;
pub use set_variable_node::SetVariableNode;

pub trait NodeKindClone {
    fn clone_box(&self) -> Box<dyn NodeKind>;
}

impl<T: NodeKind + Clone + 'static> NodeKindClone for T {
    fn clone_box(&self) -> Box<dyn NodeKind> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn NodeKind> {
    fn clone(&self) -> Self {
        self.as_ref().clone_box()
    }
}

pub trait NodeKindAny {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: NodeKind + Any> NodeKindAny for T {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[typetag::serde]
pub trait NodeKind: NodeKindClone + NodeKindAny {
    fn name(&self) -> &str;
    fn settings(&mut self) -> Vec<SettingsKind<'_>> {
        Vec::new()
    }
    fn input_port_definitions(&self) -> Vec<PortDefinition>;
    fn output_port_definitions(&self) -> Vec<PortDefinition>;
    fn compile(
        &self,
        inputs: &[CompiledInput],
        output_register_addresses: &[RegisterAddress],
        assets: &Assets,
        project_state: &ProjectState,
    ) -> Result<CompilePlan, String>;
}
