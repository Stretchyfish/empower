pub mod studio_context;
pub use studio_context::StudioContext;

mod docking_space;
mod execution_space;
mod global_space;
mod menu_bar;

mod user_inputs;

pub struct EmpowerStudioApplication {
    pub studio_context: StudioContext,
}

impl EmpowerStudioApplication {
    pub fn new() -> Self {
        Self {
            studio_context: StudioContext::new(),
        }
    }

    pub fn new_headless() -> Self {
        Self {
            studio_context: StudioContext::new_headless(),
        }
    }

    pub fn show_ui(&mut self, ui: &mut egui::Ui) {
        let user_inputs = user_inputs::get_user_inputs(ui);

        menu_bar::show(ui, &mut self.studio_context);
        docking_space::show(ui, &mut self.studio_context, &user_inputs);
        global_space::show(ui, &mut self.studio_context, &user_inputs);
        execution_space::show(ui, &mut self.studio_context);

        self.studio_context.process_requests();
    }
}

impl Default for EmpowerStudioApplication {
    fn default() -> Self {
        Self::new()
    }
}

impl eframe::App for EmpowerStudioApplication {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.show_ui(ui);
    }

    fn on_exit(&mut self) {
        self.studio_context.request_save_studio();
        self.studio_context.process_requests(); // Ensures everything is shut down in the correct order
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio_context::TerminalEntry;
    use empower_engine::{
        node_graph::{
            NodeAddress,
            node::node_kind::{FormulaNode, PrintNode},
        },
        value::Value,
    };

    #[test]
    fn studio_records_runtime_error_and_renders_safely_after_deleting_failing_node() {
        let mut app = EmpowerStudioApplication::new_headless();
        app.studio_context
            .get_executor_settings_mut()
            .artificial_delay = None;

        let entry_graph_id = app.studio_context.get_project().entry_graph;
        let formula_node_key = {
            let graph = app
                .studio_context
                .get_project_mut()
                .assets
                .get_node_graph_mut(&entry_graph_id)
                .unwrap();
            let start = graph.get_node_handle(graph.start_node_key);
            let formula = graph.add_node(FormulaNode::from_expression("a / b"), None);
            let print = graph.add_node(PrintNode, None);

            graph
                .set_port_value(formula.input_port_keys[0], Value::Float(10.0))
                .unwrap();
            graph
                .set_port_value(formula.input_port_keys[1], Value::Float(0.0))
                .unwrap();
            graph
                .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
                .unwrap();
            graph
                .add_connection(&formula.output_port_keys[0], &print.input_port_keys[1])
                .unwrap();
            formula.node_key
        };

        app.studio_context.request_compile_and_start_execute();

        let context = egui::Context::default();
        for _ in 0..6 {
            let _ = context.run_ui(egui::RawInput::default(), |ui| {
                app.show_ui(ui);
            });
        }

        assert!(!app.studio_context.is_executing());
        let runtime_error = app
            .studio_context
            .get_cache()
            .session
            .runtime_error
            .as_ref()
            .expect("runtime error should be recorded in session cache");
        assert_eq!(
            runtime_error.node_address,
            Some(NodeAddress {
                graph_id: entry_graph_id,
                node_key: formula_node_key,
            })
        );
        assert!(runtime_error.message.contains("Division by zero"));
        assert!(app.studio_context.get_cache().session.outputs.iter().any(
            |entry| matches!(entry, TerminalEntry::Error(text) if text.contains("Division by zero"))
        ));

        // Deleting the failing node while the error is still active must render without panicking.
        app.studio_context
            .get_project_mut()
            .assets
            .get_node_graph_mut(&entry_graph_id)
            .unwrap()
            .remove_node(&formula_node_key);
        let _ = context.run_ui(egui::RawInput::default(), |ui| {
            app.show_ui(ui);
        });
    }
}
