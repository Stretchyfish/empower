use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use egui::epaint::ClippedShape;
use empower_engine::scene::{
    Camera, Component, Projection, Quat, Renderer, Scene, Shape2D, ShapeRenderer2D, Transform, Vec3,
};
use serde::{Deserialize, Serialize};

const EPSILON: f32 = 1e-4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Tag {
    value: String,
}

#[typetag::serde]
impl Component for Tag {
    fn name(&self) -> &str {
        "Tag"
    }
}

fn camera_at(position: [f32; 2], scale: f32) -> Camera {
    Camera {
        transform: Transform::from_2d(position, 0.0, [1.0, 1.0]),
        projection: Projection::Orthographic { scale },
    }
}

fn assert_pair_near(actual: [f32; 2], expected: [f32; 2], tolerance: f32) {
    assert!(
        (actual[0] - expected[0]).abs() <= tolerance
            && (actual[1] - expected[1]).abs() <= tolerance,
        "expected {expected:?} within {tolerance}, got {actual:?}"
    );
}

fn assert_pos_near(actual: egui::Pos2, expected: egui::Pos2, tolerance: f32) {
    assert_pair_near([actual.x, actual.y], [expected.x, expected.y], tolerance);
}

fn signed_area_screen_space(points: &[egui::Pos2]) -> f32 {
    let mut doubled_area = 0.0;
    for index in 0..points.len() {
        let current = points[index];
        let next = points[(index + 1) % points.len()];
        doubled_area += current.x * next.y - next.x * current.y;
    }
    doubled_area * 0.5
}

fn render_shapes(
    scene: &Scene,
    camera: &Camera,
    viewport: egui::Rect,
    parent_clip: Option<egui::Rect>,
) -> Vec<ClippedShape> {
    let context = egui::Context::default();
    let raw_input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(2000.0, 2000.0),
        )),
        ..Default::default()
    };

    let output = context.run_ui(raw_input, |ui| {
        let base_painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("scene_2d_render_test"),
        ));
        let painter = match parent_clip {
            Some(clip_rect) => base_painter.with_clip_rect(clip_rect),
            None => base_painter,
        };
        Renderer::render(scene, camera, &painter, viewport);
    });

    output.shapes
}

#[test]
fn transform_point_applies_scale_ccw_rotation_and_translation_in_order() {
    let identity = Transform::default();
    let point = Vec3::new(2.5, -1.25, 0.0);
    assert_eq!(identity.transform_point(point), point);

    let rotated = Transform::from_2d([0.0, 0.0], FRAC_PI_2, [1.0, 1.0]);
    assert!(
        rotated
            .transform_point(Vec3::X)
            .abs_diff_eq(Vec3::Y, EPSILON)
    );
    assert!(
        rotated
            .transform_point(Vec3::Y)
            .abs_diff_eq(-Vec3::X, EPSILON)
    );

    let full = Transform::from_2d([3.0, 4.0], FRAC_PI_2, [2.0, 0.5]);
    let point = full.transform_point(Vec3::new(1.0, 2.0, 0.0));
    assert!(point.abs_diff_eq(Vec3::new(2.0, 6.0, 0.0), EPSILON));

    let reflected = Transform::from_2d([1.0, -1.0], 0.0, [-2.0, 3.0]);
    let point = reflected.transform_point(Vec3::new(1.5, 2.0, 0.0));
    assert!(point.abs_diff_eq(Vec3::new(-2.0, 5.0, 0.0), EPSILON));
}

#[test]
fn camera_defaults_conventions_and_round_trip_conversion() {
    let default_camera = Camera::default();
    assert_eq!(default_camera.transform.position, Vec3::ZERO);
    assert_eq!(default_camera.zoom(), 100.0);
    assert!(default_camera.validate().is_ok());

    let viewport_size = [800.0, 600.0];
    // World origin maps to viewport center.
    assert_pair_near(
        default_camera
            .world_to_screen(Vec3::ZERO, viewport_size)
            .unwrap(),
        [400.0, 300.0],
        EPSILON,
    );
    // +X maps right, +Y maps up (smaller screen Y).
    assert_pair_near(
        default_camera
            .world_to_screen(Vec3::new(1.5, 2.0, 0.0), viewport_size)
            .unwrap(),
        [550.0, 100.0],
        EPSILON,
    );

    let camera = camera_at([-3.25, 1.75], 42.5);
    for world_point in [[0.0, 0.0], [-3.25, 1.75], [4.5, -2.25], [-12.0, 8.5]] {
        let world_point = Vec3::new(world_point[0], world_point[1], 0.0);
        let screen = camera.world_to_screen(world_point, viewport_size).unwrap();
        let recovered = camera.screen_to_world(screen, viewport_size).unwrap();
        assert!(recovered.abs_diff_eq(world_point, 1e-3));
    }
}

#[test]
fn camera_zoom_around_pointer_keeps_anchor_world_point_fixed() {
    let viewport_size = [960.0, 640.0];
    let pointer_local = [710.0, 180.0];
    let mut camera = camera_at([1.2, -0.8], 100.0);

    let anchor_world = camera
        .screen_to_world(pointer_local, viewport_size)
        .unwrap();
    camera.projection = Projection::Orthographic { scale: 240.0 };
    let world_after_zoom = camera
        .screen_to_world(pointer_local, viewport_size)
        .unwrap();
    camera.transform.position += anchor_world - world_after_zoom;

    let projected_after = camera.world_to_screen(anchor_world, viewport_size).unwrap();
    assert_pair_near(projected_after, pointer_local, 1e-3);
}

#[test]
fn camera_rejects_invalid_zoom_and_nonfinite_inputs() {
    let viewport_size = [400.0, 300.0];
    for invalid_camera in [
        camera_at([0.0, 0.0], 0.0),
        camera_at([0.0, 0.0], -50.0),
        camera_at([0.0, 0.0], f32::NAN),
        camera_at([0.0, 0.0], f32::INFINITY),
        camera_at([f32::NAN, 0.0], 100.0),
        camera_at([0.0, f32::NEG_INFINITY], 100.0),
    ] {
        assert!(invalid_camera.validate().is_err());
        assert!(
            invalid_camera
                .world_to_screen(Vec3::ZERO, viewport_size)
                .is_none()
        );
        assert!(
            invalid_camera
                .screen_to_world([200.0, 150.0], viewport_size)
                .is_none()
        );
    }

    let valid_camera = Camera::default();
    assert!(
        valid_camera
            .world_to_screen(Vec3::new(f32::NAN, 0.0, 0.0), viewport_size)
            .is_none()
    );
    assert!(
        valid_camera
            .screen_to_world([0.0, f32::INFINITY], viewport_size)
            .is_none()
    );
    assert!(
        valid_camera
            .world_to_screen(Vec3::ZERO, [-10.0, 100.0])
            .is_none()
    );
    assert!(
        valid_camera
            .world_to_screen(Vec3::ZERO, [100.0, f32::NAN])
            .is_none()
    );
    assert!(
        valid_camera
            .world_to_screen(Vec3::new(f32::MAX, 0.0, 0.0), viewport_size)
            .is_none()
    );
}

#[test]
fn renderer_maps_viewport_offset_and_respects_parent_clip_rect() {
    let mut scene = Scene::new();
    let id = scene.add_object("Ball").unwrap();
    let object = scene.get_object_mut(id).unwrap();
    object.transform.position = Vec3::new(1.0, 0.5, 0.0);
    object
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 0.5 },
            color: [100, 150, 200, 128],
        })
        .unwrap();

    let camera = camera_at([0.0, 0.0], 100.0);
    let viewport = egui::Rect::from_min_size(egui::pos2(120.0, 80.0), egui::vec2(400.0, 200.0));
    let parent_clip = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(250.0, 180.0));
    let expected_clip = parent_clip.intersect(viewport);

    let shapes = render_shapes(&scene, &camera, viewport, Some(parent_clip));
    assert_eq!(shapes.len(), 1);
    assert_eq!(shapes[0].clip_rect, expected_clip);

    match &shapes[0].shape {
        egui::Shape::Circle(circle) => {
            // Viewport center is (120 + 200, 80 + 100) = (320, 180).
            // World (1.0, 0.5) at zoom 100 maps to (320 + 100, 180 - 50) = (420, 130).
            assert_pos_near(circle.center, egui::pos2(420.0, 130.0), EPSILON);
            assert!((circle.radius - 50.0).abs() <= EPSILON);
            assert_eq!(
                circle.fill,
                egui::Color32::from_rgba_unmultiplied(100, 150, 200, 128)
            );
        }
        other => panic!("expected Circle shape, got {other:?}"),
    }

    // When parent clip is larger than viewport, shapes are clipped to viewport itself.
    let unclipped_shapes = render_shapes(&scene, &camera, viewport, None);
    assert_eq!(unclipped_shapes.len(), 1);
    assert_eq!(unclipped_shapes[0].clip_rect, viewport);

    // Disjoint parent clip emits nothing.
    let disjoint_clip = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(50.0, 50.0));
    assert!(render_shapes(&scene, &camera, viewport, Some(disjoint_clip)).is_empty());
}

#[test]
fn renderer_preserves_scene_and_component_order_and_ignores_unrelated_components() {
    let mut scene = Scene::new();

    let first_id = scene.add_object("First").unwrap();
    let first = scene.get_object_mut(first_id).unwrap();
    first
        .add_component(Tag {
            value: "ignored".into(),
        })
        .unwrap();
    first
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 0.4 },
            color: [10, 20, 30, 255],
        })
        .unwrap();
    first
        .add_component(Tag {
            value: "also ignored".into(),
        })
        .unwrap();
    first
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Rectangle {
                width: 1.0,
                height: 0.5,
            },
            color: [40, 50, 60, 200],
        })
        .unwrap();

    let empty_id = scene.add_object("Tag Only").unwrap();
    scene
        .get_object_mut(empty_id)
        .unwrap()
        .add_component(Tag {
            value: "no shape".into(),
        })
        .unwrap();

    let second_id = scene.add_object("Second").unwrap();
    scene
        .get_object_mut(second_id)
        .unwrap()
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 0.25 },
            color: [70, 80, 90, 255],
        })
        .unwrap();

    let viewport = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 400.0));
    let shapes = render_shapes(&scene, &Camera::default(), viewport, None);
    assert_eq!(shapes.len(), 3);

    let fills: Vec<egui::Color32> = shapes
        .iter()
        .map(|clipped| match &clipped.shape {
            egui::Shape::Circle(circle) => circle.fill,
            egui::Shape::Path(path) => path.fill,
            other => panic!("unexpected shape: {other:?}"),
        })
        .collect();

    assert_eq!(
        fills,
        [
            egui::Color32::from_rgba_unmultiplied(10, 20, 30, 255),
            egui::Color32::from_rgba_unmultiplied(40, 50, 60, 200),
            egui::Color32::from_rgba_unmultiplied(70, 80, 90, 255),
        ]
    );
}

#[test]
fn renderer_draws_rotated_and_scaled_rectangles_with_expected_corners_and_winding() {
    let mut scene = Scene::new();
    let id = scene.add_object("Box").unwrap();
    let object = scene.get_object_mut(id).unwrap();
    let transform = Transform::from_2d([0.5, -0.25], FRAC_PI_4, [2.0, 0.5]);
    object.transform = transform;
    object
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Rectangle {
                width: 1.0,
                height: 2.0,
            },
            color: [200, 120, 40, 180],
        })
        .unwrap();

    let camera = camera_at([0.0, 0.0], 80.0);
    let viewport = egui::Rect::from_min_size(egui::pos2(20.0, 30.0), egui::vec2(400.0, 300.0));
    let viewport_size = [viewport.width(), viewport.height()];
    let shapes = render_shapes(&scene, &camera, viewport, None);
    assert_eq!(shapes.len(), 1);

    let egui::Shape::Path(path) = &shapes[0].shape else {
        panic!("expected Path shape for rectangle");
    };
    assert!(path.closed);
    assert_eq!(path.points.len(), 4);
    assert_eq!(
        path.fill,
        egui::Color32::from_rgba_unmultiplied(200, 120, 40, 180)
    );
    assert!(
        signed_area_screen_space(&path.points) > 0.0,
        "polygon should be wound clockwise in screen space"
    );

    let expected_corners: Vec<egui::Pos2> = [[-0.5, 1.0], [0.5, 1.0], [0.5, -1.0], [-0.5, -1.0]]
        .into_iter()
        .map(|local_corner| {
            let world = transform.transform_point(Vec3::new(local_corner[0], local_corner[1], 0.0));
            let local_screen = camera.world_to_screen(world, viewport_size).unwrap();
            egui::pos2(
                viewport.min.x + local_screen[0],
                viewport.min.y + local_screen[1],
            )
        })
        .collect();

    for (actual, expected) in path.points.iter().zip(expected_corners.iter()) {
        assert_pos_near(*actual, *expected, 1e-3);
    }

    // Negative scale reflection still emits a valid clockwise polygon.
    scene.get_object_mut(id).unwrap().transform.scale = Vec3::new(-2.0, 0.5, 1.0);
    let reflected_shapes = render_shapes(&scene, &camera, viewport, None);
    assert_eq!(reflected_shapes.len(), 1);
    let egui::Shape::Path(reflected_path) = &reflected_shapes[0].shape else {
        panic!("expected Path shape for reflected rectangle");
    };
    assert!(signed_area_screen_space(&reflected_path.points) > 0.0);
}

#[test]
fn renderer_draws_nonuniformly_scaled_and_rotated_ellipses() {
    let mut scene = Scene::new();
    let id = scene.add_object("Ellipse").unwrap();
    let object = scene.get_object_mut(id).unwrap();
    // Scale (2.0, 0.5) on radius 1.0 rotated 90 deg CCW -> semi-axes become 0.5 along X and 2.0 along Y.
    object.transform = Transform::from_2d([0.0, 0.0], FRAC_PI_2, [2.0, 0.5]);
    object
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 1.0 },
            color: [220, 80, 120, 190],
        })
        .unwrap();

    let camera = camera_at([0.0, 0.0], 100.0);
    let viewport = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 600.0));
    let shapes = render_shapes(&scene, &camera, viewport, None);
    assert_eq!(shapes.len(), 1);

    let egui::Shape::Path(path) = &shapes[0].shape else {
        panic!("expected Path shape for nonuniformly scaled circle");
    };
    assert!(path.closed);
    assert!((32..=256).contains(&path.points.len()));
    assert!(signed_area_screen_space(&path.points) > 0.0);

    let bounds = egui::Rect::from_points(&path.points);
    // Center is (300, 300); after 90 deg CCW rotation, X half-extent is 50 and Y half-extent is 200.
    assert!(
        (bounds.width() - 100.0).abs() < 2.0,
        "width={}",
        bounds.width()
    );
    assert!(
        (bounds.height() - 400.0).abs() < 2.0,
        "height={}",
        bounds.height()
    );
    assert_pos_near(bounds.center(), egui::pos2(300.0, 300.0), 1.0);

    // Extreme zoom keeps ellipse vertex count bounded.
    let extreme_camera = camera_at([0.0, 0.0], 1e6);
    let zoomed_shapes = render_shapes(&scene, &extreme_camera, viewport, None);
    assert_eq!(zoomed_shapes.len(), 1);
    let egui::Shape::Path(zoomed_path) = &zoomed_shapes[0].shape else {
        panic!("expected Path shape at extreme zoom");
    };
    assert!(zoomed_path.points.len() <= 256);

    // Reflected nonuniform scale still produces clockwise winding.
    scene.get_object_mut(id).unwrap().transform.scale = Vec3::new(-2.0, 0.5, 1.0);
    let reflected_shapes = render_shapes(&scene, &camera, viewport, None);
    assert_eq!(reflected_shapes.len(), 1);
    let egui::Shape::Path(reflected_path) = &reflected_shapes[0].shape else {
        panic!("expected Path shape for reflected ellipse");
    };
    assert!(signed_area_screen_space(&reflected_path.points) > 0.0);

    // Equal-magnitude opposite-sign scale renders as a uniform circle.
    scene.get_object_mut(id).unwrap().transform.scale = Vec3::new(-1.5, 1.5, 1.0);
    let uniform_reflected = render_shapes(&scene, &camera, viewport, None);
    assert_eq!(uniform_reflected.len(), 1);
    match &uniform_reflected[0].shape {
        egui::Shape::Circle(circle) => {
            assert!((circle.radius - 150.0).abs() <= EPSILON);
        }
        other => panic!("expected Circle shape for equal-magnitude scale, got {other:?}"),
    }
}

#[test]
fn renderer_skips_polygons_collapsed_by_screen_space_rounding() {
    let mut scene = Scene::new();
    for (shape, scale) in [
        (
            Shape2D::Rectangle {
                width: 1.0,
                height: 1.0,
            },
            [1e-10, 1e-10],
        ),
        (Shape2D::Circle { radius: 1.0 }, [1.0, 1e-10]),
    ] {
        let id = scene.add_object("Collapsed").unwrap();
        let object = scene.get_object_mut(id).unwrap();
        object.transform.scale = Vec3::new(scale[0], scale[1], 1.0);
        object
            .add_component(ShapeRenderer2D {
                shape,
                color: [255; 4],
            })
            .unwrap();
    }

    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 480.0));
    let shapes = render_shapes(&scene, &Camera::default(), viewport, None);
    assert!(
        shapes.is_empty(),
        "collapsed polygons reached the tessellator"
    );
}

#[test]
fn rendered_shapes_tessellate_cleanly_in_egui() {
    let mut scene = Scene::new();

    let circle_id = scene.add_object("Circle").unwrap();
    scene
        .get_object_mut(circle_id)
        .unwrap()
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 0.75 },
            color: [64, 156, 255, 255],
        })
        .unwrap();

    let ellipse_id = scene.add_object("Ellipse").unwrap();
    let ellipse = scene.get_object_mut(ellipse_id).unwrap();
    ellipse.transform = Transform::from_2d([1.0, 0.25], 0.6, [1.8, 0.6]);
    ellipse
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 0.5 },
            color: [235, 82, 112, 160],
        })
        .unwrap();

    let rect_id = scene.add_object("Rect").unwrap();
    let rect = scene.get_object_mut(rect_id).unwrap();
    rect.transform = Transform::from_2d([-0.8, -0.4], -0.4, [1.2, 0.8]);
    rect.add_component(ShapeRenderer2D {
        shape: Shape2D::Rectangle {
            width: 1.5,
            height: 1.0,
        },
        color: [235, 170, 60, 200],
    })
    .unwrap();

    let context = egui::Context::default();
    let viewport = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(640.0, 480.0));
    let output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(viewport),
            ..Default::default()
        },
        |ui| {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Middle,
                egui::Id::new("tessellation_test"),
            ));
            Renderer::render(&scene, &Camera::default(), &painter, viewport);
        },
    );

    let primitives = context.tessellate(output.shapes, output.pixels_per_point);
    assert!(!primitives.is_empty());
    let total_indices: usize = primitives
        .iter()
        .map(|primitive| match &primitive.primitive {
            egui::epaint::Primitive::Mesh(mesh) => {
                assert!(mesh.vertices.iter().all(|vertex| vertex.pos.is_finite()));
                mesh.indices.len()
            }
            egui::epaint::Primitive::Callback(_) => 0,
        })
        .sum();
    assert!(total_indices > 0);
}

#[test]
fn renderer_skips_invalid_cameras_viewports_transforms_and_degenerate_shapes() {
    let mut scene = Scene::new();

    // Non-finite transform
    let bad_transform = scene.add_object("BadTransform").unwrap();
    let object = scene.get_object_mut(bad_transform).unwrap();
    object.transform.position = Vec3::new(f32::NAN, 0.0, 0.0);
    object
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 1.0 },
            color: [255, 0, 0, 255],
        })
        .unwrap();

    // Zero scale circle
    let zero_scale_circle = scene.add_object("ZeroScaleCircle").unwrap();
    let object = scene.get_object_mut(zero_scale_circle).unwrap();
    object.transform.scale = Vec3::new(0.0, 1.0, 1.0);
    object
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 1.0 },
            color: [255, 0, 0, 255],
        })
        .unwrap();

    // Zero scale rectangle
    let zero_scale_rect = scene.add_object("ZeroScaleRect").unwrap();
    let object = scene.get_object_mut(zero_scale_rect).unwrap();
    object.transform.scale = Vec3::new(1.0, 0.0, 1.0);
    object
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Rectangle {
                width: 2.0,
                height: 2.0,
            },
            color: [255, 0, 0, 255],
        })
        .unwrap();

    // Mutated invalid shape dimensions
    let bad_shape = scene.add_object("BadShape").unwrap();
    let object = scene.get_object_mut(bad_shape).unwrap();
    object
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 1.0 },
            color: [255, 0, 0, 255],
        })
        .unwrap();
    object.get_component_mut::<ShapeRenderer2D>().unwrap().shape = Shape2D::Circle { radius: -2.0 };

    // Fully transparent shape
    let invisible = scene.add_object("Invisible").unwrap();
    scene
        .get_object_mut(invisible)
        .unwrap()
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 1.0 },
            color: [255, 255, 255, 0],
        })
        .unwrap();

    // Valid object at the end must still render.
    let valid = scene.add_object("Valid").unwrap();
    scene
        .get_object_mut(valid)
        .unwrap()
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 0.5 },
            color: [10, 200, 30, 255],
        })
        .unwrap();

    let viewport = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 400.0));
    let shapes = render_shapes(&scene, &Camera::default(), viewport, None);
    assert_eq!(shapes.len(), 1);
    match &shapes[0].shape {
        egui::Shape::Circle(circle) => {
            assert_eq!(
                circle.fill,
                egui::Color32::from_rgba_unmultiplied(10, 200, 30, 255)
            );
        }
        other => panic!("expected single valid Circle shape, got {other:?}"),
    }

    // Invalid cameras emit nothing.
    for invalid_zoom in [0.0, -10.0, f32::NAN, f32::INFINITY] {
        let camera = camera_at([0.0, 0.0], invalid_zoom);
        assert!(render_shapes(&scene, &camera, viewport, None).is_empty());
    }

    // Degenerate or non-finite viewports emit nothing.
    for invalid_viewport in [
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(0.0, 100.0)),
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 0.0)),
        egui::Rect::from_min_max(egui::pos2(100.0, 100.0), egui::pos2(50.0, 200.0)),
        egui::Rect::NOTHING,
        egui::Rect::from_min_max(egui::pos2(f32::NAN, 0.0), egui::pos2(100.0, 100.0)),
    ] {
        assert!(render_shapes(&scene, &Camera::default(), invalid_viewport, None).is_empty());
    }
}

#[test]
fn rotated_camera_recovers_points_on_its_own_plane_and_discards_depth() {
    let mut camera = Camera::default();
    camera.transform.position = Vec3::new(5.0, 2.0, 1.0);
    camera.transform.rotation = Quat::from_rotation_y(FRAC_PI_2);
    let viewport = [800.0, 600.0];
    let screen = [600.0, 200.0];
    // Looking along -X, camera right is -Z and camera up is +Y.
    for depth in [0.0, 2.0, 8.0] {
        let world = Vec3::new(5.0 - depth, 3.0, -1.0);
        assert_pair_near(
            camera.world_to_screen(world, viewport).unwrap(),
            screen,
            1e-3,
        );
    }
    let recovered = camera.screen_to_world(screen, viewport).unwrap();
    assert!(recovered.abs_diff_eq(Vec3::new(5.0, 3.0, -1.0), EPSILON));
    let loaded: Camera = serde_json::from_str(&serde_json::to_string(&camera).unwrap()).unwrap();
    assert_eq!(loaded, camera);
}

#[test]
fn invalid_camera_pose_cannot_be_used_for_projection() {
    for transform in [
        Transform {
            rotation: Quat::NAN,
            ..Transform::default()
        },
        Transform {
            scale: Vec3::splat(2.0),
            ..Transform::default()
        },
        Transform {
            position: Vec3::new(1.0, 2.0, f32::INFINITY),
            ..Transform::default()
        },
    ] {
        let camera = Camera {
            transform,
            ..Camera::default()
        };
        assert!(camera.validate().is_err());
        assert!(camera.world_to_screen(Vec3::ZERO, [100.0; 2]).is_none());
        assert!(camera.screen_to_world([0.0; 2], [100.0; 2]).is_none());
    }
}

#[test]
fn two_cameras_see_the_same_circle_face_on_and_tilted() {
    let mut scene = Scene::new();
    let id = scene.add_object("Disc").unwrap();
    let object = scene.get_object_mut(id).unwrap();
    object.transform.position.z = 2.0;
    object
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 1.0 },
            color: [255; 4],
        })
        .unwrap();

    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
    let front = render_shapes(&scene, &Camera::default(), viewport, None);
    let egui::Shape::Circle(circle) = &front[0].shape else {
        panic!("expected face-on circle")
    };
    assert_eq!(circle.center, viewport.center());
    assert_eq!(circle.radius, 100.0);

    let mut camera = Camera::default();
    camera.transform.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_3);
    let angled = render_shapes(&scene, &camera, viewport, None);
    let egui::Shape::Path(ellipse) = &angled[0].shape else {
        panic!("expected projected ellipse")
    };
    let bounds = egui::Rect::from_points(&ellipse.points);
    assert!((bounds.width() - 100.0).abs() < 1.0);
    assert!((bounds.height() - 200.0).abs() < 1.0);
    assert_pos_near(
        bounds.center(),
        egui::pos2(400.0 - 100.0 * 3.0_f32.sqrt(), 300.0),
        1.0,
    );

    // Rotating the object into the camera plane makes the disc circular again.
    scene.get_object_mut(id).unwrap().transform.rotation = camera.transform.rotation;
    let aligned = render_shapes(&scene, &camera, viewport, None);
    assert!(matches!(aligned[0].shape, egui::Shape::Circle(_)));
}
