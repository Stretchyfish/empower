use glam::Vec3;

use super::{Camera, Scene, ShapeRenderer2D, Transform};

mod shape_2d;
pub use shape_2d::Shape2D;

const MIN_ELLIPSE_SEGMENTS: usize = 32;
const MAX_ELLIPSE_SEGMENTS: usize = 256;

/// Draws shapes in each object's local XY plane using an orthographic camera.
pub struct Renderer;

impl Renderer {
    /// Paints in scene and component order, independent of depth. Drawing is clipped
    /// to the intersection of the viewport and the parent painter's clip rectangle.
    pub fn render(scene: &Scene, camera: &Camera, painter: &egui::Painter, viewport: egui::Rect) {
        if camera.validate().is_err() || !is_valid_rect(viewport) {
            return;
        }

        let clip_rect = painter.clip_rect().intersect(viewport);
        if !is_valid_rect(clip_rect) {
            return;
        }

        let painter = painter.with_clip_rect(clip_rect);
        for (_, object) in scene.objects() {
            let Some(plane) = ProjectedPlane::new(&object.transform, camera, viewport) else {
                continue;
            };
            for component in object.components() {
                if let Some(renderer) = component.as_any().downcast_ref::<ShapeRenderer2D>() {
                    plane.paint(renderer, &painter);
                }
            }
        }
    }
}

/// Orthographic projection is affine, so the center and two projected unit
/// vectors suffice for every vertex of every shape attached to this object.
struct ProjectedPlane {
    center: egui::Pos2,
    x_axis: egui::Vec2,
    y_axis: egui::Vec2,
}

impl ProjectedPlane {
    fn new(transform: &Transform, camera: &Camera, viewport: egui::Rect) -> Option<Self> {
        transform.validate().ok()?;
        let size = [viewport.width(), viewport.height()];
        let [x, y] = camera.world_to_screen(transform.position, size)?;
        let center = viewport.min + egui::vec2(x, y);
        let project_axis = |axis| {
            let vector = camera.project_vector(transform.transform_vector(axis));
            egui::vec2(vector.x, vector.y)
        };
        let x_axis = project_axis(Vec3::X);
        let y_axis = project_axis(Vec3::Y);
        if !center.is_finite() || !x_axis.is_finite() || !y_axis.is_finite() {
            return None;
        }
        Some(Self {
            center,
            x_axis,
            y_axis,
        })
    }

    fn paint(&self, renderer: &ShapeRenderer2D, painter: &egui::Painter) {
        let [red, green, blue, alpha] = renderer.color;
        if alpha == 0 || renderer.shape.validate().is_err() {
            return;
        }
        let color = egui::Color32::from_rgba_unmultiplied(red, green, blue, alpha);
        match renderer.shape {
            Shape2D::Circle { radius } => self.paint_circle(radius, painter, color),
            Shape2D::Rectangle { width, height } => {
                let x = self.x_axis * (width * 0.5);
                let y = self.y_axis * (height * 0.5);
                let points = vec![
                    self.center - x + y,
                    self.center + x + y,
                    self.center + x - y,
                    self.center - x - y,
                ];
                paint_polygon(points, painter, color);
            }
        }
    }

    fn paint_circle(&self, radius: f32, painter: &egui::Painter, color: egui::Color32) {
        let x = self.x_axis * radius;
        let y = self.y_axis * radius;
        let (radius_x, radius_y) = (x.length(), y.length());
        if !is_positive_finite(radius_x) || !is_positive_finite(radius_y) {
            return;
        }

        // Tilt can produce equally long axes that are not perpendicular.
        let max_radius = radius_x.max(radius_y);
        if (radius_x - radius_y).abs() <= f32::EPSILON * max_radius
            && x.dot(y).abs() <= f32::EPSILON * radius_x * radius_y
        {
            painter.circle_filled(self.center, radius_x, color);
            return;
        }

        let segment_count = ellipse_segment_count(max_radius);
        let angle_step = std::f32::consts::TAU / segment_count as f32;
        let mut points = Vec::with_capacity(segment_count);
        for index in 0..segment_count {
            let (sin, cos) = (-(index as f32) * angle_step).sin_cos();
            points.push(self.center + x * cos + y * sin);
        }
        paint_polygon(points, painter, color);
    }
}

fn paint_polygon(mut points: Vec<egui::Pos2>, painter: &egui::Painter, color: egui::Color32) {
    // Reflections and views from behind flip winding. Rounding can also
    // collapse edges. egui needs a convex clockwise loop for antialiasing.
    let mut previous = points[points.len() - 2];
    let mut current = points[points.len() - 1];
    let mut winding = 0.0;
    for &next in &points {
        let incoming = current - previous;
        let outgoing = next - current;
        let turn = incoming.x * outgoing.y - incoming.y * outgoing.x;
        if !turn.is_finite() || turn == 0.0 || (winding != 0.0 && turn.signum() != winding) {
            return;
        }
        winding = turn.signum();
        previous = current;
        current = next;
    }
    if winding < 0.0 {
        points.reverse();
    }

    painter.add(egui::Shape::convex_polygon(
        points,
        color,
        egui::Stroke::NONE,
    ));
}

fn ellipse_segment_count(max_screen_radius: f32) -> usize {
    let estimated = (5.0 * max_screen_radius.sqrt()).ceil();
    if !estimated.is_finite() {
        return MAX_ELLIPSE_SEGMENTS;
    }
    (estimated as usize).clamp(MIN_ELLIPSE_SEGMENTS, MAX_ELLIPSE_SEGMENTS)
}

fn is_positive_finite(value: f32) -> bool {
    value.is_finite() && value > 0.0
}

fn is_valid_rect(rect: egui::Rect) -> bool {
    rect.min.x.is_finite()
        && rect.min.y.is_finite()
        && rect.max.x.is_finite()
        && rect.max.y.is_finite()
        && rect.width() > 0.0
        && rect.height() > 0.0
}
