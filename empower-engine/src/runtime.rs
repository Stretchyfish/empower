use crate::{
    compiler::Program,
    executor::{Executor, ExecutorSettings, RuntimeError},
};

pub fn run_cli(program: Program) {
    let mut executor = Executor::new(program, ExecutorSettings::new());

    while executor.is_running() {
        let output = executor.run(None);
        if let Some(error) = output.error {
            eprintln!("Runtime error: {}", error);
            break;
        }
    }
}

pub fn run_gui(program: Program) {
    let viewport_builder = egui::ViewportBuilder::default()
        .with_always_on_top()
        .with_active(true)
        .with_clamp_size_to_monitor_size(true)
        .with_inner_size(egui::Vec2 {
            x: 1920.0,
            y: 1080.0,
        })
        .with_maximized(true); // @TODO, improve the maximized approach

    let native_options = eframe::NativeOptions {
        vsync: false,
        viewport: viewport_builder,
        ..Default::default()
    };

    let _ = eframe::run_native(
        "empower app",
        native_options,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(EmpowerVisualizer::new(program)))
        }),
    );
}

pub struct EmpowerVisualizer {
    executor: Executor,
    runtime_error: Option<RuntimeError>,
}

impl EmpowerVisualizer {
    pub fn new(program: Program) -> Self {
        let settings = ExecutorSettings::new();

        Self {
            executor: Executor::new(program, settings),
            runtime_error: None,
        }
    }
}

fn show_runtime_error_panel(ui: &mut egui::Ui, error: &RuntimeError) {
    egui::CentralPanel::default().show_inside(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.heading(
                egui::RichText::new("Runtime Error").color(egui::Color32::from_rgb(230, 60, 60)),
            );
            ui.add_space(12.0);
            ui.label(egui::RichText::new(&error.message).size(16.0));
        });
    });
}

impl eframe::App for EmpowerVisualizer {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        if let Some(error) = &self.runtime_error {
            show_runtime_error_panel(ui, error);
            return;
        }

        if !self.executor.is_running() {
            // Implement termination behavior here
            return;
        }

        let output = self.executor.run(Some(ui));
        if let Some(error) = output.error {
            eprintln!("Runtime error: {}", error);
            show_runtime_error_panel(ui, &error);
            self.runtime_error = Some(error);
            ui.ctx().request_repaint();
        }
    }
}
