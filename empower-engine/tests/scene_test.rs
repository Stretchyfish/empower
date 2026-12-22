use empower_engine::scene::{Component, Quat, Scene, Shape2D, ShapeRenderer2D, Transform, Vec3};
use serde::{Deserialize, Serialize};

// A component defined outside the engine needs no downcasting or cloning boilerplate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Label {
    text: String,
}

#[typetag::serde]
impl Component for Label {
    fn name(&self) -> &str {
        "Label"
    }
}

fn renderer(shape: Shape2D) -> ShapeRenderer2D {
    ShapeRenderer2D {
        shape,
        color: [20, 40, 60, 128],
    }
}

#[test]
fn objects_start_empty_with_a_mandatory_identity_transform() {
    let mut scene = Scene::new();
    assert_eq!(scene.objects().len(), 0);
    let id = scene.add_object("Ball").unwrap();
    let ball = scene.get_object(id).unwrap();
    assert_eq!(ball.name, "Ball");
    assert_eq!(ball.components().len(), 0);
    assert_eq!(ball.transform.position, Vec3::ZERO);
    assert_eq!(ball.transform.rotation, Quat::IDENTITY);
    assert_eq!(ball.transform.scale, Vec3::ONE);
}

#[test]
fn removal_preserves_order_and_replacing_object_state_preserves_identity() {
    let mut scene = Scene::new();
    let first = scene.add_object("First").unwrap();
    let middle = scene.add_object("Middle").unwrap();
    let last = scene.add_object("Last").unwrap();
    assert_eq!(scene.remove_object(middle).unwrap().name, "Middle");
    assert!(scene.remove_object(middle).is_none());
    assert!(scene.get_object(middle).is_none());
    assert!(scene.get_object_mut(middle).is_none());

    *scene.get_object_mut(last).unwrap() = scene.get_object(first).unwrap().clone();
    assert_eq!(
        scene.objects().map(|(id, _)| id).collect::<Vec<_>>(),
        [first, last]
    );
    assert_eq!(scene.get_object(last).unwrap().name, "First");
}

#[test]
fn repeated_components_are_accessed_and_removed_in_attachment_order() {
    let mut scene = Scene::new();
    let id = scene.add_object("Shapes").unwrap();
    let object = scene.get_object_mut(id).unwrap();
    let circle = renderer(Shape2D::Circle { radius: 2.0 });
    let rectangle = renderer(Shape2D::Rectangle {
        width: 3.0,
        height: 4.0,
    });
    object.add_component(circle.clone()).unwrap();
    object
        .add_component(Label {
            text: "Demo".into(),
        })
        .unwrap();
    object.add_component(rectangle.clone()).unwrap();

    assert_eq!(object.get_component::<ShapeRenderer2D>(), Some(&circle));
    assert!(object.remove_component::<ShapeRenderer2D>());
    assert_eq!(object.get_component::<ShapeRenderer2D>(), Some(&rectangle));
    assert_eq!(
        object
            .components()
            .map(|component| component.name())
            .collect::<Vec<_>>(),
        ["Label", "Shape Renderer"]
    );
    assert!(object.remove_component::<ShapeRenderer2D>());
    assert!(!object.remove_component::<ShapeRenderer2D>());
    assert!(object.get_component_mut::<ShapeRenderer2D>().is_none());
    assert_eq!(object.components().len(), 1);
}

#[test]
fn cloning_and_json_round_trip_preserve_independent_components_and_retired_ids() {
    let mut scene = Scene::new();
    let id = scene.add_object("Player").unwrap();
    let object = scene.get_object_mut(id).unwrap();
    let transform = Transform {
        position: Vec3::new(-2.0, 3.0, 5.0),
        rotation: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        scale: Vec3::new(0.5, 1.5, 2.0),
    };
    object.transform = transform;
    let circle = renderer(Shape2D::Circle { radius: 0.25 });
    object.add_component(circle.clone()).unwrap();
    object
        .add_component(Label {
            text: "Original".into(),
        })
        .unwrap();
    let retired = scene.add_object("Temporary").unwrap();
    scene.remove_object(retired).unwrap();

    let mut copy = scene.clone();
    copy.get_object_mut(id)
        .unwrap()
        .get_component_mut::<Label>()
        .unwrap()
        .text = "Copy".into();
    assert_eq!(
        scene
            .get_object(id)
            .unwrap()
            .get_component::<Label>()
            .unwrap()
            .text,
        "Original"
    );

    let mut loaded = Scene::from_json(&copy.to_json().unwrap()).unwrap();
    let player = loaded.get_object(id).unwrap();
    assert_eq!(player.transform, transform);
    assert_eq!(player.get_component::<ShapeRenderer2D>(), Some(&circle));
    assert_eq!(player.get_component::<Label>().unwrap().text, "Copy");
    assert!(loaded.add_object("New").unwrap() > retired);
    assert!(loaded.get_object(retired).is_none());
}

#[test]
fn invalid_dimensions_and_nonfinite_transforms_cannot_be_saved() {
    let mut scene = Scene::new();
    let id = scene.add_object("Invalid").unwrap();
    let object = scene.get_object_mut(id).unwrap();
    for shape in [
        Shape2D::Circle { radius: 0.0 },
        Shape2D::Circle { radius: f32::NAN },
        Shape2D::Rectangle {
            width: -2.0,
            height: 1.0,
        },
        Shape2D::Rectangle {
            width: 1.0,
            height: f32::INFINITY,
        },
    ] {
        assert!(object.add_component(renderer(shape)).is_err());
    }
    assert_eq!(object.components().len(), 0);
    object
        .add_component(renderer(Shape2D::Circle { radius: 1.0 }))
        .unwrap();
    object.get_component_mut::<ShapeRenderer2D>().unwrap().shape = Shape2D::Circle { radius: -1.0 };
    assert!(scene.validate().is_err());
    assert!(scene.to_json().is_err());
    let object = scene.get_object_mut(id).unwrap();
    object.remove_component::<ShapeRenderer2D>();
    object.transform.position[0] = f32::NAN;
    assert!(scene.validate().is_err());
    assert!(scene.to_json().is_err());

    scene.get_object_mut(id).unwrap().transform = Transform::default();
    assert!(scene.validate().is_ok());
    assert!(scene.to_json().is_ok());
}

#[test]
fn loading_preserves_draw_order_independently_of_ids() {
    let mut scene = Scene::new();
    let first = scene.add_object("First").unwrap();
    let second = scene.add_object("Second").unwrap();
    let mut saved = serde_json::to_value(&scene).unwrap();
    saved["objects"].as_array_mut().unwrap().reverse();

    let loaded = Scene::from_json(&saved.to_string()).unwrap();
    assert_eq!(
        loaded
            .objects()
            .map(|(id, object)| (id, object.name.as_str()))
            .collect::<Vec<_>>(),
        [(second, "Second"), (first, "First")]
    );
}

#[test]
fn loading_rejects_bad_ids_and_invalid_geometry() {
    let mut scene = Scene::new();
    let id = scene.add_object("First").unwrap();
    scene.add_object("Second").unwrap();
    scene
        .get_object_mut(id)
        .unwrap()
        .add_component(renderer(Shape2D::Circle { radius: 1.0 }))
        .unwrap();
    let saved = serde_json::to_value(&scene).unwrap();
    for (path, value) in [
        ("/next_object_id", 0),
        ("/next_object_id", 2),
        ("/objects/0/id", 0),
        ("/objects/1/id", 1),
        (
            "/objects/0/object/components/0/ShapeRenderer2D/shape/Circle/radius",
            -1,
        ),
    ] {
        let mut corrupted = saved.clone();
        *corrupted.pointer_mut(path).unwrap() = value.into();
        let json = corrupted.to_string();
        let unchecked: Scene = serde_json::from_str(&json).unwrap();
        assert!(unchecked.validate().is_err(), "{path}");
        assert!(unchecked.to_json().is_err(), "{path}");
        assert!(Scene::from_json(&json).is_err(), "{path}");
    }
}

#[test]
fn id_exhaustion_fails_without_mutating_the_scene() {
    let saved = serde_json::json!({"next_object_id": u64::MAX - 1, "objects": []});
    let mut scene = Scene::from_json(&saved.to_string()).unwrap();
    let last = scene.add_object("Last").unwrap();
    assert!(scene.add_object("Overflow").is_err());
    assert_eq!(scene.objects().len(), 1);
    let mut loaded = Scene::from_json(&scene.to_json().unwrap()).unwrap();
    assert!(loaded.add_object("Overflow").is_err());
    assert_eq!(loaded.get_object(last).unwrap().name, "Last");
}

#[test]
fn scenes_reject_invalid_rotations_on_save_and_load() {
    let mut scene = Scene::new();
    let id = scene.add_object("Rotated").unwrap();
    let mut saved = serde_json::to_value(&scene).unwrap();
    for rotation in [
        Quat::from_xyzw(0.0, 0.0, 0.0, 0.0),
        Quat::from_xyzw(1.0, 2.0, 3.0, 4.0),
    ] {
        scene.get_object_mut(id).unwrap().transform.rotation = rotation;
        assert!(scene.to_json().is_err());
        saved["objects"][0]["object"]["transform"]["rotation"] = serde_json::json!(rotation);
        assert!(Scene::from_json(&saved.to_string()).is_err());
    }
    scene.get_object_mut(id).unwrap().transform.rotation = Quat::NAN;
    assert!(scene.to_json().is_err());
}

#[test]
fn scene_json_preserves_the_serde_format_and_reports_parse_errors() {
    let mut scene = Scene::new();
    scene.add_object("Ball").unwrap();
    let json = scene.to_json().unwrap();
    let saved: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(saved, serde_json::to_value(&scene).unwrap());
    assert!(Scene::from_json("{").is_err());
    assert!(Scene::from_json("{}").is_err());
}

#[test]
fn transform_scales_and_rotates_all_three_axes_before_translation() {
    let transform = Transform {
        position: Vec3::new(4.0, 5.0, 6.0),
        rotation: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        scale: Vec3::new(2.0, 3.0, 4.0),
    };
    let point = transform.transform_point(Vec3::ONE);
    assert!(point.abs_diff_eq(Vec3::new(6.0, 1.0, 9.0), 1e-5));
}
