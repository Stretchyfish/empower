mod layout;
use std::{collections::VecDeque, path::PathBuf};

use empower_engine::{
    assets::AssetId,
    compiler::{self, CompileResult, CompileSettings},
    distribution,
    executor::{Executor, ExecutorSettings},
    project::{Project, ProjectState},
};
use layout::Layout;

mod request;
use once_cell::sync::Lazy;
use request::Request;

mod windows;
pub use windows::Windows;

mod settings;
pub use settings::Settings;

mod cache;
pub use cache::{Cache, RuntimeNodeError, TerminalEntry};

mod logging;
pub use logging::Log;
pub use logging::LogLevel;

pub mod theme;

use crate::docking_space::Viewport;

static CONFIG_DIRECTORY: Lazy<directories::ProjectDirs> = Lazy::new(|| {
    directories::ProjectDirs::from("com", "empower", "empower-studio")
        .expect("Could not find a config directory")
});

pub struct StudioContext {
    project: Project,

    layout: Layout,
    settings: Settings,

    executor_settings: ExecutorSettings,
    executor: Option<Executor>,

    compile_result: Option<CompileResult>,

    windows: Windows,

    dragged_asset: Option<AssetId>,

    logs: VecDeque<Log>,

    cache: Cache,
    requests: VecDeque<Request>,
}

impl StudioContext {
    pub fn new() -> Self {
        let project = Project::new();
        StudioContext {
            layout: Layout::load(&project.assets),

            project,
            settings: Settings::new(),

            executor_settings: ExecutorSettings::new_debug_mode(),
            executor: None,
            compile_result: None,

            windows: Windows::new(),

            dragged_asset: None,

            logs: VecDeque::new(),

            cache: Cache::load(),
            requests: VecDeque::new(),
        }
    }

    pub fn new_headless() -> Self {
        let project = Project::new();
        StudioContext {
            layout: Layout::default_layout(&project.assets),

            project,
            settings: Settings::new(),

            executor_settings: ExecutorSettings::new_debug_mode(),
            executor: None,
            compile_result: None,

            windows: Windows::new(),

            dragged_asset: None,

            logs: VecDeque::new(),

            cache: Cache::new(),
            requests: VecDeque::new(),
        }
    }

    pub fn get_layout_clone(&self) -> Layout {
        self.layout.clone()
    }

    pub fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
    }

    pub fn request_default_layout(&mut self) {
        self.requests.push_back(Request::DefaultLayout);
    }

    pub fn request_new_viewport(&mut self, viewport: Viewport) {
        self.requests.push_back(Request::AddViewport { viewport });
    }

    pub fn request_new_viewport_at_first_docking_leaf(&mut self, viewport: Viewport) {
        self.requests
            .push_back(Request::AddViewportAtFirstLeaf { viewport });
    }

    pub fn request_add_or_focus_graph_viewport(&mut self, graph_id: AssetId) {
        self.requests
            .push_back(Request::AddOrFocusGraphViewport { graph_id });
    }

    fn save_studio(&mut self) {
        let created_config_directory = std::fs::create_dir(CONFIG_DIRECTORY.config_dir()); // In case there isn't already a config directory, one is created
        match created_config_directory {
            Ok(_) => {}
            Err(error) => match error.kind() {
                std::io::ErrorKind::AlreadyExists => {}
                _ => {
                    panic!("Failing to create config directory: {}", error.kind());
                }
            },
        }

        self.layout.save();
        self.cache.save();
    }

    fn load_studio(&mut self) {
        self.layout = Layout::load(&self.project.assets);
        self.cache = Cache::load();
    }

    pub fn request_save_studio(&mut self) {
        self.requests.push_back(Request::SaveStudio);
    }

    pub fn request_load_studio(&mut self) {
        self.requests.push_back(Request::LoadStudio);
    }

    pub fn get_project(&self) -> &Project {
        &self.project
    }

    pub fn get_project_mut(&mut self) -> &mut Project {
        &mut self.project
    }

    pub fn get_project_mut_and_cache_mut(&mut self) -> (&mut Project, &mut Cache) {
        (&mut self.project, &mut self.cache)
    }

    pub fn get_windows_mut(&mut self) -> &mut Windows {
        &mut self.windows
    }

    pub fn get_settings(&self) -> &Settings {
        &self.settings
    }

    pub fn get_settings_mut(&mut self) -> &mut Settings {
        &mut self.settings
    }

    pub fn get_windows(&mut self) -> &Windows {
        &self.windows
    }

    pub fn set_windows(&mut self, windows: Windows) {
        self.windows = windows;
    }

    pub fn request_compile(&mut self) {
        self.requests.push_back(Request::Compile);
    }

    pub fn is_executing(&self) -> bool {
        if let Some(executor) = self.executor.as_ref() {
            return executor.is_running();
        }

        false
    }

    pub fn request_compile_and_start_execute(&mut self) {
        self.requests.push_back(Request::Compile); // @TODO, need to add checks to make sure it even needs to compile!
        self.requests.push_back(Request::StartExecute);
    }

    pub fn request_stop_execute(&mut self) {
        self.requests.push_back(Request::StopExecute);
    }

    fn compile(&mut self) {
        self.compile_result = None;
        self.cache.session.runtime_error = None;
        self.cache.session.debug_highlighted_nodes.clear();
        let compile_result =
            compiler::compile(&mut self.project, &CompileSettings::new_with_meta());

        if let Err(e) = compile_result {
            println!("Failed to compile: {}", e);
            self.cache
                .session
                .outputs
                .push(TerminalEntry::Error(format!("Compile error: {}", e))); // @TODO, find a proper way to do logging
            return;
        }

        self.compile_result = Some(compile_result.unwrap());
    }

    pub fn get_compile_result(&self) -> &Option<CompileResult> {
        &self.compile_result
    }

    fn start_execution(&mut self) -> Result<(), String> {
        if self.compile_result.is_none() {
            // @TODO, find a proper solution for this
            // panic!("Tried to start execution without a compiled program");
            return Err("Tried to start execution without a compiled program".to_string());
        }

        self.cache.session.runtime_error = None;
        self.cache.session.debug_highlighted_nodes.clear();

        self.executor = Some(Executor::new(
            self.compile_result.as_ref().unwrap().program.clone(),
            self.executor_settings.clone(),
        )); // @TODO, decide if this is the desired behavior, or if it should ".take()" the program.

        Ok(())
    }

    fn stop_execution(&mut self) {
        self.executor = None;
    }

    pub fn get_executor_mut(&mut self) -> &mut Option<Executor> {
        &mut self.executor
    }

    pub fn get_executor_settings(&self) -> &ExecutorSettings {
        &self.executor_settings
    }

    pub fn get_executor_settings_mut(&mut self) -> &mut ExecutorSettings {
        &mut self.executor_settings
    }

    pub fn request_save_project(&mut self, location: Option<PathBuf>) {
        self.requests
            .push_back(Request::SaveProject { path: location });
    }

    pub fn request_save_project_as(&mut self) {
        self.requests.push_back(Request::SaveProjectAs);
    }

    pub fn request_load_project(&mut self) {
        self.requests.push_back(Request::LoadProject);
    }

    pub fn request_export_project(&mut self, config: distribution::ExportConfig) {
        self.requests.push_back(Request::ExportProject { config });
    }

    pub fn get_cache(&self) -> &Cache {
        &self.cache
    }

    pub fn get_cache_mut(&mut self) -> &mut Cache {
        &mut self.cache
    }

    pub fn request_load_specific_project(&mut self, project_path: PathBuf) {
        self.requests
            .push_back(Request::LoadSpecificProject { project_path });
    }

    pub fn add_log(&mut self, log: Log) {
        if self.logs.len() > 10 {
            self.logs.pop_front();
        }

        self.logs.push_back(log);
    }

    pub fn get_logs(&self) -> &VecDeque<Log> {
        &self.logs
    }

    pub fn request_import_asset(&mut self) {
        self.requests.push_back(Request::ImportAsset);
    }

    pub fn request_begin_dragging_asset(&mut self, asset_id: AssetId) {
        self.requests
            .push_back(Request::StartDraggingAsset { asset_id });
    }

    pub fn request_stop_dragging_asset(&mut self) {
        self.requests.push_back(Request::StopDraggingAsset);
    }

    pub fn get_dragged_asset(&self) -> &Option<AssetId> {
        &self.dragged_asset
    }

    pub fn process_requests(&mut self) {
        if self.requests.is_empty() {
            return;
        }

        let request_to_process = self.requests.pop_front().unwrap(); // Save to do, due to check above

        match request_to_process {
            Request::DefaultLayout => self.layout = Layout::default_layout(&self.project.assets),
            Request::AddViewport { viewport } => {
                self.layout.add_viewport(viewport, &self.project.assets);
            }
            Request::AddOrFocusGraphViewport { graph_id } => {
                self.layout
                    .add_or_focus_graph_viewport(graph_id, &self.project.assets);
            }
            Request::AddViewportAtFirstLeaf { viewport } => {
                self.layout
                    .add_viewport_at_first_leaf(viewport, &self.project.assets);
            }
            Request::SaveStudio => {
                self.save_studio();
            }
            Request::SaveProject { path } => {
                if self.project.state == ProjectState::Temporary && path.is_none() {
                    self.windows
                        .project_name_panel
                        .activate_show(self.project.name.clone());
                    return;
                }

                let save_result = self.project.save(path.clone()); // @TODO, this clone can be avoided with a bit of thinking

                match save_result {
                    Ok(_) => {
                        self.add_log(Log::news("project saved"));

                        if let Some(path) = path {
                            self.cache
                                .persistent
                                .add_previous_project(path.join(self.project.name.clone()));
                        }
                    }
                    Err(error) => {
                        self.add_log(Log::warning(error.as_str()));
                    }
                }
            }
            Request::SaveProjectAs => {
                self.windows
                    .project_name_panel
                    .activate_show(self.project.name.clone());
            } // This window will have the user set the projects name before calling regular save again
            Request::LoadProject => {
                self.windows.project_load_dialog.start_dialog();
            }
            Request::LoadSpecificProject { project_path } => {
                let load_project_result = Project::load(&project_path);

                match load_project_result {
                    Ok(project) => {
                        self.executor = None;
                        self.compile_result = None;
                        self.cache.session.runtime_error = None;
                        self.cache.session.debug_highlighted_nodes.clear();
                        self.project = project;
                        self.cache.persistent.add_previous_project(project_path);
                    }
                    Err(error) => {
                        self.add_log(Log::info(error.as_str()));
                    }
                }
            }
            Request::LoadStudio => {
                self.load_studio();
            }
            Request::Compile => {
                self.compile();
            }
            Request::StartExecute => {
                let _ = self.start_execution();
            }
            Request::StopExecute => {
                self.stop_execution();
            }
            Request::ExportProject { config } => {
                if self.project.state == ProjectState::Temporary {
                    self.add_log(Log::info("cannot export project because its not saved"));
                    self.windows
                        .project_name_panel
                        .activate_show(self.project.name.clone());
                    return;
                }

                let _ = self.project.save(None);

                if !config.valid_to_export() {
                    self.add_log(Log::info(
                        "cannot export project due to invalid export configuration",
                    ));
                    return;
                }

                self.compile(); // @TODO, double check, this behavior might appear twice

                if self.compile_result.is_none() {
                    self.add_log(Log::warning("Cannot export project, as it cannot compile"));
                    return;
                }

                let export_result =
                    distribution::export(&self.compile_result.as_ref().unwrap().program, &config);

                match export_result {
                    Ok(_) => {
                        self.add_log(Log::news("successfully exported project"));
                    }
                    Err(error_text) => {
                        self.add_log(Log::info(error_text));
                    }
                }
            }
            Request::ImportAsset => {
                self.windows.asset_import_dialog.start_dialog();
            }
            Request::StartDraggingAsset { asset_id } => {
                self.dragged_asset = Some(asset_id);
            }
            Request::StopDraggingAsset => {
                self.dragged_asset = None;
            }
        }
    }
}

impl Default for StudioContext {
    fn default() -> Self {
        Self::new()
    }
}
