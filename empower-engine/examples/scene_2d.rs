//! Interactive 2D scene rendering example for `empower-engine`.
//!
//! Run with:
//! ```text
//! cargo run -p empower-engine --example scene_2d
//! ```
//!
//! Controls:
//! - Mouse wheel: zoom around the pointer position.
//! - Middle-button drag: pan the camera across the scene.

use empower_engine::scene::{
    Camera, Projection, Renderer, Scene, Shape2D, ShapeRenderer2D, Transform, Vec3,
};

const WINDOW_SIZE: [f32; 2] = [960.0, 640.0];
const BACKGROUND_COLOR: egui::Color32 = egui::Color32::from_rgb(24, 28, 36);
const MIN_ZOOM: f32 = 5.0;
const MAX_ZOOM: f32 = 5_000.0;
const ZOOM_SENSITIVITY: f32 = 0.002;

fn main() -> eframe::Result {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Empower 2D Scene Example")
            .with_inner_size(WINDOW_SIZE),
        ..Default::default()
    };

    eframe::run_native(
        "Empower 2D Scene Example",
        native_options,
        Box::new(|_| Ok(Box::new(Scene2DExampleApp::new()))),
    )
}

struct Scene2DExampleApp {
    scene: Scene,
    camera: Camera,
}

impl Scene2DExampleApp {
    fn new() -> Self {
        Self {
            scene: build_demo_scene(),
            camera: Camera::default(),
        }
    }

    fn handle_camera_controls(
        &mut self,
        ui: &egui::Ui,
        viewport: egui::Rect,
        response: &egui::Response,
    ) {
        let viewport_size = [viewport.width(), viewport.height()];
        if viewport_size[0] <= 0.0 || viewport_size[1] <= 0.0 {
            return;
        }

        if response.dragged_by(egui::PointerButton::Middle) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let drag_delta = response.drag_delta();
            if drag_delta != egui::Vec2::ZERO && self.camera.validate().is_ok() {
                let offset = Vec3::new(-drag_delta.x, drag_delta.y, 0.0) / self.camera.zoom();
                self.camera.transform.position += self.camera.transform.rotation * offset;
            }
        }

        if response.hovered() {
            let (scroll_delta_y, hover_position) =
                ui.input(|input| (input.smooth_scroll_delta.y, input.pointer.hover_pos()));

            if scroll_delta_y != 0.0 && self.camera.validate().is_ok() {
                let zoom_factor = (scroll_delta_y * ZOOM_SENSITIVITY).exp();
                let new_zoom = (self.camera.zoom() * zoom_factor).clamp(MIN_ZOOM, MAX_ZOOM);
                let pointer_local = hover_position
                    .map(|position| [position.x - viewport.min.x, position.y - viewport.min.y])
                    .unwrap_or([viewport_size[0] * 0.5, viewport_size[1] * 0.5]);

                if let Some(world_before) =
                    self.camera.screen_to_world(pointer_local, viewport_size)
                {
                    self.camera.projection = Projection::Orthographic { scale: new_zoom };
                    if let Some(world_after) =
                        self.camera.screen_to_world(pointer_local, viewport_size)
                    {
                        self.camera.transform.position += world_before - world_after;
                    }
                }
            }
        }
    }
}

impl eframe::App for Scene2DExampleApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::bottom("scene_2d_controls").show_inside(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    "Controls: Mouse wheel to zoom around pointer | Middle-button drag to pan",
                );
                ui.separator();
                ui.label(format!(
                    "Camera: ({:.2}, {:.2}) | Zoom: {:.1} pt/unit",
                    self.camera.transform.position.x,
                    self.camera.transform.position.y,
                    self.camera.zoom()
                ));
            });
        });

        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(0.0))
            .show_inside(ui, |ui| {
                let (viewport, response) =
                    ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());

                self.handle_camera_controls(ui, viewport, &response);

                let painter = ui.painter();
                painter.rect_filled(viewport, 0.0, BACKGROUND_COLOR);
                Renderer::render(&self.scene, &self.camera, painter, viewport);
            });
    }
}

fn build_demo_scene() -> Scene {
    let mut scene = Scene::new();

    add_shape_object(
        &mut scene,
        "Rotated Amber Rectangle",
        Transform::from_2d([-1.1, -0.2], 0.45, [1.3, 0.9]),
        Shape2D::Rectangle {
            width: 2.2,
            height: 1.4,
        },
        [235, 170, 60, 255],
    );

    add_shape_object(
        &mut scene,
        "Blue Circle",
        Transform::from_2d([0.3, 0.55], 0.0, [1.0, 1.0]),
        Shape2D::Circle { radius: 1.05 },
        [64, 156, 255, 255],
    );

    add_shape_object(
        &mut scene,
        "Translucent Rotated Ellipse",
        Transform::from_2d([1.45, -0.35], -0.55, [1.7, 0.75]),
        Shape2D::Circle { radius: 0.85 },
        [235, 82, 112, 185],
    );

    add_shape_object(
        &mut scene,
        "Overlapping Translucent Circle",
        Transform::from_2d([-0.25, -0.75], 0.0, [1.0, 1.0]),
        Shape2D::Circle { radius: 0.75 },
        [72, 214, 156, 165],
    );

    scene
}

fn add_shape_object(
    scene: &mut Scene,
    name: &str,
    transform: Transform,
    shape: Shape2D,
    color: [u8; 4],
) {
    let id = scene.add_object(name).expect("demo scene IDs should fit");
    let object = scene
        .get_object_mut(id)
        .expect("newly added object should exist");
    object.transform = transform;
    object
        .add_component(ShapeRenderer2D { shape, color })
        .expect("demo shape dimensions should be valid");
}
