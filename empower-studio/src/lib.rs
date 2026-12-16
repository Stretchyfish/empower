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
