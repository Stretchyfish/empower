use empower_engine::scene::{
    Scene2D,
    scene_2d::{Component2D, Shape2D, ShapeRenderer2D, Transform2D},
};
use serde::{Deserialize, Serialize};

// A component defined outside the engine needs no downcasting or cloning boilerplate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Label {
    text: String,
}

#[typetag::serde]
impl Component2D for Label {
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
    let mut scene = Scene2D::new();
    assert_eq!(scene.objects().len(), 0);
    let id = scene.add_object("Ball").unwrap();
    let ball = scene.get_object(id).unwrap();
    assert_eq!(ball.name, "Ball");
    assert_eq!(ball.components().len(), 0);
    assert_eq!(ball.transform.position, [0.0, 0.0]);
    assert_eq!(ball.transform.rotation, 0.0);
    assert_eq!(ball.transform.scale, [1.0, 1.0]);
}

#[test]
fn removal_preserves_order_and_replacing_object_state_preserves_identity() {
    let mut scene = Scene2D::new();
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
    let mut scene = Scene2D::new();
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
    let mut scene = Scene2D::new();
    let id = scene.add_object("Player").unwrap();
    let object = scene.get_object_mut(id).unwrap();
    let transform = Transform2D {
        position: [-2.0, 3.0],
        rotation: std::f32::consts::FRAC_PI_2,
        scale: [0.5, 1.5],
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

    let mut loaded: Scene2D = serde_json::from_str(&serde_json::to_string(&copy).unwrap()).unwrap();
    let player = loaded.get_object(id).unwrap();
    assert_eq!(player.transform, transform);
    assert_eq!(player.get_component::<ShapeRenderer2D>(), Some(&circle));
    assert_eq!(player.get_component::<Label>().unwrap().text, "Copy");
    assert!(loaded.add_object("New").unwrap() > retired);
    assert!(loaded.get_object(retired).is_none());
}

#[test]
fn invalid_dimensions_and_nonfinite_transforms_cannot_be_saved() {
    let mut scene = Scene2D::new();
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
    assert!(serde_json::to_string(&scene).is_err());
    let object = scene.get_object_mut(id).unwrap();
    object.remove_component::<ShapeRenderer2D>();
    object.transform.position[0] = f32::NAN;
    assert!(serde_json::to_string(&scene).is_err());
}

#[test]
fn loading_preserves_draw_order_independently_of_ids() {
    let mut scene = Scene2D::new();
    let first = scene.add_object("First").unwrap();
    let second = scene.add_object("Second").unwrap();
    let mut saved = serde_json::to_value(&scene).unwrap();
    saved["objects"].as_array_mut().unwrap().reverse();

    let loaded: Scene2D = serde_json::from_value(saved).unwrap();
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
    let mut scene = Scene2D::new();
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
        assert!(
            serde_json::from_value::<Scene2D>(corrupted).is_err(),
            "{path}"
        );
    }
}

#[test]
fn id_exhaustion_fails_without_mutating_the_scene() {
    let mut scene: Scene2D = serde_json::from_value(serde_json::json!({
        "next_object_id": u64::MAX - 1, "objects": []
    }))
    .unwrap();
    let last = scene.add_object("Last").unwrap();
    assert!(scene.add_object("Overflow").is_err());
    assert_eq!(scene.objects().len(), 1);
    let mut loaded: Scene2D =
        serde_json::from_str(&serde_json::to_string(&scene).unwrap()).unwrap();
    assert!(loaded.add_object("Overflow").is_err());
    assert_eq!(loaded.get_object(last).unwrap().name, "Last");
}
