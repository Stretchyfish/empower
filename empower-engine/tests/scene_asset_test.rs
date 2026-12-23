use std::fs;

use empower_engine::{
    assets::{ASSET_FOLDER_ASSET_ID, AssetKind, LoadedAssets, ROOT_FOLDER_ASSET_ID},
    project::{Project, ProjectState},
    scene::{Quat, Scene, Shape2D, ShapeRenderer2D, Transform, Vec3},
};

fn populate_sample_scene(scene: &mut Scene, label: &str) {
    let ball = scene.add_object(label).unwrap();
    let object = scene.get_object_mut(ball).unwrap();
    object.transform = Transform {
        position: Vec3::new(1.5, -2.0, 0.25),
        rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_4),
        scale: Vec3::new(2.0, 0.5, 1.0),
    };
    object
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 0.75 },
            color: [10, 120, 240, 255],
        })
        .unwrap();
}

#[test]
fn scene_creation_access_and_modification_tracking() {
    let temp = tempfile::tempdir().unwrap();
    let mut project = Project::with_name("scene_tracking");

    let main_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "main")
        .unwrap();
    let hud_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "hud.scene")
        .unwrap();

    assert_eq!(AssetKind::Scene.to_string(), "scene");
    assert_eq!(project.assets.meta[&main_id].kind, AssetKind::Scene);
    assert_eq!(project.assets.meta[&main_id].name, "main.scene");
    assert_eq!(project.assets.meta[&hud_id].name, "hud.scene");
    assert!(
        project
            .assets
            .loaded_assets
            .loaded_scenes
            .contains_key(&main_id)
    );
    assert!(
        project
            .assets
            .loaded_assets
            .loaded_scenes
            .contains_key(&hud_id)
    );
    assert!(project.assets.modified_assets.contains(&main_id));
    assert!(project.assets.modified_assets.contains(&hud_id));

    project.save(Some(temp.path().to_path_buf())).unwrap();
    assert!(project.assets.modified_assets.is_empty());

    // Read-only access must not mark the scene modified.
    assert_eq!(
        project.assets.get_scene(&main_id).unwrap().objects().len(),
        0
    );
    assert!(project.assets.modified_assets.is_empty());

    // Mutable access on a missing ID must not pollute modified_assets.
    let missing_id = 9999;
    assert!(project.assets.get_scene_mut(&missing_id).is_none());
    assert!(!project.assets.modified_assets.contains(&missing_id));

    // Mutable access on an existing scene marks it modified.
    project
        .assets
        .get_scene_mut(&main_id)
        .unwrap()
        .add_object("Player")
        .unwrap();
    assert!(project.assets.modified_assets.contains(&main_id));
    assert!(!project.assets.modified_assets.contains(&hud_id));
}

#[test]
fn project_save_and_load_round_trip_preserves_scenes_and_folder_metadata() {
    let temp = tempfile::tempdir().unwrap();
    let save_as_temp = tempfile::tempdir().unwrap();

    let mut project = Project::with_name("scene_round_trip");
    let levels_folder_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Folder, "levels")
        .unwrap();
    let scene_id = project
        .assets
        .create_asset(Some(levels_folder_id), AssetKind::Scene, "level_1")
        .unwrap();

    let (hero_id, retired_id) = {
        let scene = project.assets.get_scene_mut(&scene_id).unwrap();
        populate_sample_scene(scene, "Hero");
        let hero_id = scene.objects().next().unwrap().0;
        let retired_id = scene.add_object("Temporary").unwrap();
        scene.remove_object(retired_id).unwrap();
        (hero_id, retired_id)
    };

    let saved_path = project.save(Some(temp.path().to_path_buf())).unwrap();
    let scene_file_path = saved_path.join("assets").join("level_1.scene");
    assert!(scene_file_path.is_file());
    assert_eq!(
        project
            .assets
            .get_asset_global_path(&scene_id, &saved_path)
            .unwrap(),
        scene_file_path
    );

    // Verify file on disk is valid Scene JSON.
    let disk_json = fs::read_to_string(&scene_file_path).unwrap();
    let parsed_scene = Scene::from_json(&disk_json).unwrap();
    assert_eq!(parsed_scene.objects().len(), 1);

    // Reload project and verify everything round-tripped cleanly.
    let mut loaded = Project::load(&saved_path).unwrap();
    assert!(loaded.assets.modified_assets.is_empty());
    let loaded_meta = loaded.assets.meta.get(&scene_id).unwrap();
    assert_eq!(loaded_meta.kind, AssetKind::Scene);
    assert_eq!(loaded_meta.name, "level_1.scene");
    assert_eq!(loaded_meta.parent, Some(levels_folder_id));

    let loaded_scene = loaded.assets.get_scene(&scene_id).unwrap();
    let hero = loaded_scene.get_object(hero_id).unwrap();
    assert_eq!(hero.name, "Hero");
    assert_eq!(
        hero.get_component::<ShapeRenderer2D>(),
        Some(&ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 0.75 },
            color: [10, 120, 240, 255],
        })
    );
    assert!(loaded_scene.get_object(retired_id).is_none());

    // Save As to a new parent directory produces a complete, independent loadable project.
    let save_as_path = loaded
        .save(Some(save_as_temp.path().to_path_buf()))
        .unwrap();
    assert_ne!(save_as_path, saved_path);
    assert!(save_as_path.join("assets").join("level_1.scene").is_file());
    assert!(
        save_as_path
            .join("assets")
            .join("entry_graph.graph")
            .is_file()
    );
    let reloaded_copy = Project::load(&save_as_path).unwrap();
    assert_eq!(
        reloaded_copy
            .assets
            .get_scene(&scene_id)
            .unwrap()
            .get_object(hero_id)
            .unwrap()
            .name,
        "Hero"
    );
}

#[test]
fn import_scene_asset_round_trip_and_validation() {
    let temp = tempfile::tempdir().unwrap();
    let external_dir = temp.path().join("external");
    fs::create_dir_all(&external_dir).unwrap();

    let mut source_scene = Scene::new();
    populate_sample_scene(&mut source_scene, "ImportedBall");
    let valid_scene_path = external_dir.join("imported.scene");
    fs::write(&valid_scene_path, source_scene.to_json().unwrap()).unwrap();

    let mut project = Project::with_name("scene_import_project");
    let imported_id = project.assets.import_asset(&valid_scene_path).unwrap();

    assert_eq!(project.assets.meta[&imported_id].kind, AssetKind::Scene);
    assert_eq!(project.assets.meta[&imported_id].name, "imported.scene");
    assert!(project.assets.modified_assets.contains(&imported_id));
    assert_eq!(
        project
            .assets
            .get_scene(&imported_id)
            .unwrap()
            .objects()
            .next()
            .unwrap()
            .1
            .name,
        "ImportedBall"
    );

    // Duplicate filename import must fail without mutating meta.
    let meta_count_before = project.assets.meta.len();
    assert!(project.assets.import_asset(&valid_scene_path).is_err());
    assert_eq!(project.assets.meta.len(), meta_count_before);

    // Invalid JSON .scene import must fail cleanly without dangling metadata.
    let corrupt_path = external_dir.join("corrupt.scene");
    fs::write(&corrupt_path, "{ not valid json").unwrap();
    assert!(project.assets.import_asset(&corrupt_path).is_err());
    assert_eq!(project.assets.meta.len(), meta_count_before);
    assert_eq!(project.assets.loaded_assets.loaded_scenes.len(), 1);

    // Semantically invalid .scene import (negative radius) must fail cleanly.
    let mut invalid_json = serde_json::to_value(&source_scene).unwrap();
    *invalid_json
        .pointer_mut("/objects/0/object/components/0/ShapeRenderer2D/shape/Circle/radius")
        .unwrap() = (-2.0).into();
    let invalid_scene_path = external_dir.join("invalid_radius.scene");
    fs::write(&invalid_scene_path, invalid_json.to_string()).unwrap();
    assert!(project.assets.import_asset(&invalid_scene_path).is_err());
    assert_eq!(project.assets.meta.len(), meta_count_before);

    // Incompatible extension, directory named *.scene, and missing file must fail.
    let wrong_ext_path = external_dir.join("fake.scene.txt");
    fs::write(&wrong_ext_path, source_scene.to_json().unwrap()).unwrap();
    assert!(project.assets.import_asset(&wrong_ext_path).is_err());

    let dir_scene_path = external_dir.join("dir.scene");
    fs::create_dir(&dir_scene_path).unwrap();
    assert!(project.assets.import_asset(&dir_scene_path).is_err());
    assert!(
        project
            .assets
            .import_asset(&external_dir.join("missing.scene"))
            .is_err()
    );

    // Save and reload project with the imported scene.
    let project_path = project.save(Some(temp.path().to_path_buf())).unwrap();
    assert!(project_path.join("assets").join("imported.scene").is_file());
    let reloaded = Project::load(&project_path).unwrap();
    assert_eq!(
        reloaded
            .assets
            .get_scene(&imported_id)
            .unwrap()
            .objects()
            .next()
            .unwrap()
            .1
            .name,
        "ImportedBall"
    );
}

#[test]
fn renaming_scenes_updates_files_on_disk_safely() {
    let temp = tempfile::tempdir().unwrap();
    let mut project = Project::with_name("scene_rename_project");

    let first_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "alpha")
        .unwrap();
    let second_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "second")
        .unwrap();
    populate_sample_scene(project.assets.get_scene_mut(&first_id).unwrap(), "AlphaObj");
    populate_sample_scene(
        project.assets.get_scene_mut(&second_id).unwrap(),
        "SecondObj",
    );

    let project_path = project.save(Some(temp.path().to_path_buf())).unwrap();
    let assets_dir = project_path.join("assets");
    assert!(assets_dir.join("alpha.scene").is_file());
    assert!(assets_dir.join("second.scene").is_file());

    // Chained rename before saving: alpha -> beta -> gamma.scene
    assert!(project.assets.rename_asset(&first_id, "beta"));
    assert_eq!(project.assets.meta[&first_id].name, "beta.scene");
    assert!(project.assets.rename_asset(&first_id, "gamma.scene"));
    assert_eq!(project.assets.meta[&first_id].name, "gamma.scene");

    // Duplicate rename must fail without changing metadata.
    assert!(!project.assets.rename_asset(&first_id, "second"));
    assert!(!project.assets.rename_asset(&first_id, "second.scene"));
    assert_eq!(project.assets.meta[&first_id].name, "gamma.scene");

    // Renaming to same name (with or without .scene) succeeds as a no-op.
    assert!(project.assets.rename_asset(&first_id, "gamma"));
    assert!(project.assets.rename_asset(&first_id, "gamma.scene"));

    project.save(None).unwrap();
    assert!(!assets_dir.join("alpha.scene").exists());
    assert!(!assets_dir.join("beta.scene").exists());
    assert!(assets_dir.join("gamma.scene").is_file());

    // Rename back and forth (gamma -> temp -> gamma) keeps gamma.scene intact.
    assert!(project.assets.rename_asset(&first_id, "temp_name"));
    assert!(project.assets.rename_asset(&first_id, "gamma"));
    project.save(None).unwrap();
    assert!(assets_dir.join("gamma.scene").is_file());
    assert!(!assets_dir.join("temp_name.scene").exists());

    // Swap two scene names before saving: gamma <-> second.
    assert!(project.assets.rename_asset(&first_id, "swap_tmp"));
    assert!(project.assets.rename_asset(&second_id, "gamma"));
    assert!(project.assets.rename_asset(&first_id, "second"));
    project.save(None).unwrap();

    let reloaded = Project::load(&project_path).unwrap();
    assert_eq!(reloaded.assets.meta[&first_id].name, "second.scene");
    assert_eq!(reloaded.assets.meta[&second_id].name, "gamma.scene");
    assert_eq!(
        reloaded
            .assets
            .get_scene(&first_id)
            .unwrap()
            .objects()
            .next()
            .unwrap()
            .1
            .name,
        "AlphaObj"
    );
    assert_eq!(
        reloaded
            .assets
            .get_scene(&second_id)
            .unwrap()
            .objects()
            .next()
            .unwrap()
            .1
            .name,
        "SecondObj"
    );

    // Renaming an unsaved scene must not delete an unrelated file on disk that had its old name.
    let unrelated_path = assets_dir.join("unsaved_old.scene");
    fs::write(&unrelated_path, "unrelated content").unwrap();
    let mut reloaded = reloaded;
    let unsaved_id = reloaded
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "unsaved_old")
        .unwrap();
    assert!(reloaded.assets.rename_asset(&unsaved_id, "unsaved_new"));
    reloaded.save(None).unwrap();
    assert_eq!(
        fs::read_to_string(&unrelated_path).unwrap(),
        "unrelated content"
    );
    assert!(assets_dir.join("unsaved_new.scene").is_file());
}

#[test]
fn deleting_scenes_removes_owned_files_without_touching_unrelated_files() {
    let temp = tempfile::tempdir().unwrap();
    let mut project = Project::with_name("scene_delete_project");

    let saved_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "to_delete")
        .unwrap();
    let renamed_then_deleted_id = project
        .assets
        .create_asset(
            Some(ASSET_FOLDER_ASSET_ID),
            AssetKind::Scene,
            "renamed_delete",
        )
        .unwrap();
    let recreated_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "recreated")
        .unwrap();
    populate_sample_scene(
        project.assets.get_scene_mut(&recreated_id).unwrap(),
        "OldVersion",
    );

    let project_path = project.save(Some(temp.path().to_path_buf())).unwrap();
    let assets_dir = project_path.join("assets");

    // Create unrelated files on disk to verify they are never deleted.
    let unrelated_unsaved_path = assets_dir.join("unsaved_match.scene");
    fs::write(&unrelated_unsaved_path, "keep me 1").unwrap();
    let unrelated_renamed_target = assets_dir.join("unrelated_target.scene");
    fs::write(&unrelated_renamed_target, "keep me 2").unwrap();

    // 1. Delete a saved scene directly.
    project.assets.delete_asset(&saved_id).unwrap();
    assert!(!project.assets.meta.contains_key(&saved_id));
    assert!(project.assets.get_scene(&saved_id).is_none());
    assert!(!project.assets.modified_assets.contains(&saved_id));

    // 2. Rename a saved scene to match an unrelated file name, then delete it before saving.
    // Only the original persisted file should be deleted, NOT unrelated_target.scene.
    assert!(
        project
            .assets
            .rename_asset(&renamed_then_deleted_id, "unrelated_target")
    );
    project
        .assets
        .delete_asset(&renamed_then_deleted_id)
        .unwrap();

    // 3. Create an unsaved scene matching an unrelated file name and delete it before saving.
    let unsaved_id = project
        .assets
        .create_asset(
            Some(ASSET_FOLDER_ASSET_ID),
            AssetKind::Scene,
            "unsaved_match",
        )
        .unwrap();
    project.assets.delete_asset(&unsaved_id).unwrap();

    // 4. Delete a saved scene and recreate a new scene with the same name before saving.
    project.assets.delete_asset(&recreated_id).unwrap();
    let replacement_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "recreated")
        .unwrap();
    populate_sample_scene(
        project.assets.get_scene_mut(&replacement_id).unwrap(),
        "NewVersion",
    );

    project.save(None).unwrap();

    assert!(!assets_dir.join("to_delete.scene").exists());
    assert!(!assets_dir.join("renamed_delete.scene").exists());
    assert_eq!(
        fs::read_to_string(&unrelated_unsaved_path).unwrap(),
        "keep me 1"
    );
    assert_eq!(
        fs::read_to_string(&unrelated_renamed_target).unwrap(),
        "keep me 2"
    );
    assert!(assets_dir.join("recreated.scene").is_file());

    let reloaded = Project::load(&project_path).unwrap();
    assert_eq!(reloaded.assets.loaded_assets.loaded_scenes.len(), 1);
    assert!(
        !reloaded
            .assets
            .meta
            .values()
            .any(|meta| meta.name == "to_delete.scene" || meta.name == "renamed_delete.scene")
    );
    assert_eq!(
        reloaded.assets.meta[&replacement_id].name,
        "recreated.scene"
    );
    assert_eq!(
        reloaded
            .assets
            .get_scene(&replacement_id)
            .unwrap()
            .objects()
            .next()
            .unwrap()
            .1
            .name,
        "NewVersion"
    );

    // Protected folders, non-empty folders, and missing IDs cannot be deleted; empty folders can.
    let mut project = reloaded;
    assert!(project.assets.delete_asset(&ROOT_FOLDER_ASSET_ID).is_err());
    assert!(project.assets.delete_asset(&ASSET_FOLDER_ASSET_ID).is_err());
    assert!(project.assets.delete_asset(&99999).is_err());

    let folder_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Folder, "temp_dir")
        .unwrap();
    let child_scene_id = project
        .assets
        .create_asset(Some(folder_id), AssetKind::Scene, "child")
        .unwrap();
    assert!(project.assets.delete_asset(&folder_id).is_err());
    project.assets.delete_asset(&child_scene_id).unwrap();
    project.assets.delete_asset(&folder_id).unwrap();
}

#[test]
fn unsafe_scene_filenames_are_rejected_on_create_rename_and_load() {
    let temp = tempfile::tempdir().unwrap();
    let mut project = Project::with_name("unsafe_scene_names");

    let valid_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "valid")
        .unwrap();

    let invalid_names = [
        "",
        "   ",
        ".scene",
        "   .scene",
        ".",
        "..",
        "..scene",
        "...scene",
        "../escape",
        "../escape.scene",
        "sub/scene",
        "sub\\scene",
        "/abs/scene",
        "bad\0name",
        "bad\nname",
    ];

    let meta_count = project.assets.meta.len();
    for bad_name in invalid_names {
        assert!(
            project
                .assets
                .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, bad_name)
                .is_err(),
            "expected create_asset to reject {:?}",
            bad_name
        );
        assert!(
            !project.assets.rename_asset(&valid_id, bad_name),
            "expected rename_asset to reject {:?}",
            bad_name
        );
    }
    assert_eq!(project.assets.meta.len(), meta_count);
    assert_eq!(project.assets.meta[&valid_id].name, "valid.scene");

    // Duplicate scene filename across different virtual folders must be rejected.
    let sub_folder = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Folder, "sub")
        .unwrap();
    assert!(
        project
            .assets
            .create_asset(Some(sub_folder), AssetKind::Scene, "valid")
            .is_err()
    );

    // Tampered project.json with path traversal or non-.scene filename must fail Project::load.
    let project_path = project.save(Some(temp.path().to_path_buf())).unwrap();
    let outside_scene = project_path.join("outside.scene");
    fs::write(&outside_scene, Scene::new().to_json().unwrap()).unwrap();

    let config_path = project_path.join("project.json");
    let original_config = fs::read_to_string(&config_path).unwrap();

    for tampered_name in ["../outside.scene", "not_a_scene.txt", "sub/valid.scene"] {
        let mut config_json: serde_json::Value = serde_json::from_str(&original_config).unwrap();
        config_json["assets"]["meta"][valid_id.to_string()]["name"] = tampered_name.into();
        fs::write(
            &config_path,
            serde_json::to_string_pretty(&config_json).unwrap(),
        )
        .unwrap();
        assert!(
            Project::load(&project_path).is_err(),
            "expected Project::load to reject tampered scene filename {:?}",
            tampered_name
        );
    }
}

#[test]
fn unrelated_existing_scene_files_are_not_overwritten_and_work_is_preserved() {
    let temp = tempfile::tempdir().unwrap();
    let mut project = Project::with_name("collision_project");
    let existing_scene_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "existing")
        .unwrap();
    populate_sample_scene(
        project.assets.get_scene_mut(&existing_scene_id).unwrap(),
        "ExistingObj",
    );

    let project_path = project.save(Some(temp.path().to_path_buf())).unwrap();
    let assets_dir = project_path.join("assets");
    let config_path = project_path.join("project.json");
    let original_config = fs::read_to_string(&config_path).unwrap();

    let unrelated_path = assets_dir.join("unrelated.scene");
    fs::write(&unrelated_path, "do not overwrite me").unwrap();

    // Case A: Creating a new scene colliding with an unrelated file fails save without losing work.
    let new_scene_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "unrelated")
        .unwrap();
    populate_sample_scene(
        project.assets.get_scene_mut(&new_scene_id).unwrap(),
        "UnsavedWork",
    );

    assert!(project.save(None).is_err());
    assert_eq!(
        fs::read_to_string(&unrelated_path).unwrap(),
        "do not overwrite me"
    );
    assert_eq!(fs::read_to_string(&config_path).unwrap(), original_config);
    assert!(project.assets.modified_assets.contains(&new_scene_id));

    // Renaming to a free filename and retrying saves the work cleanly.
    assert!(project.assets.rename_asset(&new_scene_id, "safe_new"));
    project.save(None).unwrap();
    assert_eq!(
        fs::read_to_string(&unrelated_path).unwrap(),
        "do not overwrite me"
    );
    assert!(assets_dir.join("safe_new.scene").is_file());

    // Case B: Renaming an existing saved scene onto an unrelated file fails save without deleting original.
    let config_before_rename = fs::read_to_string(&config_path).unwrap();
    assert!(project.assets.rename_asset(&existing_scene_id, "unrelated"));
    assert!(project.save(None).is_err());
    assert_eq!(
        fs::read_to_string(&unrelated_path).unwrap(),
        "do not overwrite me"
    );
    assert!(assets_dir.join("existing.scene").is_file());
    assert_eq!(
        fs::read_to_string(&config_path).unwrap(),
        config_before_rename
    );

    // Renaming to a non-colliding filename and saving succeeds and cleans up existing.scene.
    assert!(
        project
            .assets
            .rename_asset(&existing_scene_id, "renamed_ok")
    );
    project.save(None).unwrap();
    assert!(!assets_dir.join("existing.scene").exists());
    assert!(assets_dir.join("renamed_ok.scene").is_file());
    assert_eq!(
        fs::read_to_string(&unrelated_path).unwrap(),
        "do not overwrite me"
    );
}

#[test]
fn invalid_scene_save_and_load_errors_are_propagated_without_losing_work() {
    let temp = tempfile::tempdir().unwrap();

    // 1. First save of a Temporary project with an invalid scene must fail cleanly.
    let mut project = Project::with_name("invalid_first_save");
    let scene_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "broken")
        .unwrap();
    let obj_id = project
        .assets
        .get_scene_mut(&scene_id)
        .unwrap()
        .add_object("BadTransform")
        .unwrap();
    project
        .assets
        .get_scene_mut(&scene_id)
        .unwrap()
        .get_object_mut(obj_id)
        .unwrap()
        .transform
        .position = Vec3::new(f32::NAN, 0.0, 0.0);

    assert!(project.save(Some(temp.path().to_path_buf())).is_err());
    assert_eq!(project.state, ProjectState::Temporary);
    assert!(!temp.path().join("invalid_first_save").exists());
    assert!(project.assets.modified_assets.contains(&scene_id));

    // Fix the scene and save again: must now succeed without losing any work.
    project
        .assets
        .get_scene_mut(&scene_id)
        .unwrap()
        .get_object_mut(obj_id)
        .unwrap()
        .transform = Transform::default();
    let project_path = project.save(Some(temp.path().to_path_buf())).unwrap();
    assert_eq!(project.state, ProjectState::Saved(project_path.clone()));
    assert!(project.assets.modified_assets.is_empty());

    // 2. Subsequent save with invalid scene (and rename) must fail and preserve disk state.
    let original_config = fs::read_to_string(project_path.join("project.json")).unwrap();
    let original_scene =
        fs::read_to_string(project_path.join("assets").join("broken.scene")).unwrap();

    project
        .assets
        .get_scene_mut(&scene_id)
        .unwrap()
        .get_object_mut(obj_id)
        .unwrap()
        .add_component(ShapeRenderer2D {
            shape: Shape2D::Circle { radius: 1.0 },
            color: [255, 255, 255, 255],
        })
        .unwrap();
    project
        .assets
        .get_scene_mut(&scene_id)
        .unwrap()
        .get_object_mut(obj_id)
        .unwrap()
        .get_component_mut::<ShapeRenderer2D>()
        .unwrap()
        .shape = Shape2D::Circle { radius: -5.0 };
    assert!(project.assets.rename_asset(&scene_id, "fixed_name"));

    assert!(project.save(None).is_err());
    assert_eq!(
        fs::read_to_string(project_path.join("project.json")).unwrap(),
        original_config
    );
    assert_eq!(
        fs::read_to_string(project_path.join("assets").join("broken.scene")).unwrap(),
        original_scene
    );
    assert!(
        !project_path
            .join("assets")
            .join("fixed_name.scene")
            .exists()
    );
    assert!(project.assets.modified_assets.contains(&scene_id));

    // Fix the radius and retry save: succeeds and completes the rename.
    project
        .assets
        .get_scene_mut(&scene_id)
        .unwrap()
        .get_object_mut(obj_id)
        .unwrap()
        .get_component_mut::<ShapeRenderer2D>()
        .unwrap()
        .shape = Shape2D::Circle { radius: 2.5 };
    project.save(None).unwrap();
    assert!(!project_path.join("assets").join("broken.scene").exists());
    assert!(
        project_path
            .join("assets")
            .join("fixed_name.scene")
            .is_file()
    );

    // 3. Project::save must propagate asset-saving errors for missing loaded assets too.
    let entry_graph_id = project.entry_graph;
    let saved_entry_graph = project
        .assets
        .loaded_assets
        .loaded_node_graphs
        .remove(&entry_graph_id)
        .unwrap();
    project.assets.modified_assets.insert(entry_graph_id);
    assert!(project.save(None).is_err());
    project
        .assets
        .loaded_assets
        .loaded_node_graphs
        .insert(entry_graph_id, saved_entry_graph);
    project.save(None).unwrap();

    // 4. Corrupt scene JSON, invalid scene semantics, missing scene file, and malformed project.json fail Project::load.
    let scene_file = project_path.join("assets").join("fixed_name.scene");
    let valid_scene_contents = fs::read_to_string(&scene_file).unwrap();

    fs::write(&scene_file, "{ malformed").unwrap();
    assert!(Project::load(&project_path).is_err());

    fs::write(&scene_file, r#"{"next_object_id": 0, "objects": []}"#).unwrap();
    assert!(Project::load(&project_path).is_err());

    fs::remove_file(&scene_file).unwrap();
    assert!(Project::load(&project_path).is_err());

    fs::write(&scene_file, valid_scene_contents).unwrap();
    assert!(Project::load(&project_path).is_ok());

    fs::write(project_path.join("project.json"), "{ invalid project json").unwrap();
    assert!(Project::load(&project_path).is_err());
}

#[test]
fn other_asset_types_and_loaded_assets_backwards_compatibility_are_preserved() {
    let temp = tempfile::tempdir().unwrap();
    let mut project = Project::with_name("mixed_assets");

    let graph_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::NodeGraph, "helper")
        .unwrap();
    let scene_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "stage")
        .unwrap();
    populate_sample_scene(project.assets.get_scene_mut(&scene_id).unwrap(), "StageObj");

    let project_path = project.save(Some(temp.path().to_path_buf())).unwrap();
    let reloaded = Project::load(&project_path).unwrap();

    assert!(
        reloaded
            .assets
            .get_node_graph(&reloaded.entry_graph)
            .is_some()
    );
    assert!(reloaded.assets.get_node_graph(&graph_id).is_some());
    assert_eq!(
        reloaded
            .assets
            .get_scene(&scene_id)
            .unwrap()
            .objects()
            .next()
            .unwrap()
            .1
            .name,
        "StageObj"
    );

    // Older serialized LoadedAssets JSON without `loaded_scenes` must still deserialize cleanly.
    let legacy_json = r#"{
        "loaded_node_graphs": {},
        "loaded_images": {},
        "loaded_json": {}
    }"#;
    let loaded_assets: LoadedAssets = serde_json::from_str(legacy_json).unwrap();
    assert!(loaded_assets.loaded_scenes.is_empty());
}

#[test]
fn failed_config_write_restores_existing_scenes_and_allows_retry() {
    let temp = tempfile::tempdir().unwrap();
    let mut project = Project::with_name("rollback");
    let parent = Some(ASSET_FOLDER_ASSET_ID);
    let first = project
        .assets
        .create_asset(parent, AssetKind::Scene, "first")
        .unwrap();
    let second = project
        .assets
        .create_asset(parent, AssetKind::Scene, "second")
        .unwrap();
    populate_sample_scene(project.assets.get_scene_mut(&first).unwrap(), "First");
    populate_sample_scene(project.assets.get_scene_mut(&second).unwrap(), "Second");
    let path = project.save(Some(temp.path().to_owned())).unwrap();
    let config = path.join("project.json");
    let original_config = fs::read(&config).unwrap();
    let original_scene = fs::read(path.join("assets/first.scene")).unwrap();

    assert!(project.assets.rename_asset(&first, "third"));
    assert!(project.assets.rename_asset(&second, "first"));
    fs::remove_file(&config).unwrap();
    fs::create_dir(&config).unwrap();
    assert!(project.save(None).is_err());
    assert!(fs::read(path.join("assets/first.scene")).unwrap() == original_scene);
    assert!(!path.join("assets/third.scene").exists());
    assert!(project.assets.modified_assets.contains(&second));

    fs::remove_dir(&config).unwrap();
    fs::write(&config, original_config).unwrap();
    Project::load(&path).unwrap();
    project.save(None).unwrap();
    assert!(fs::read(path.join("assets/third.scene")).unwrap() == original_scene);
    Project::load(&path).unwrap();
}

#[test]
fn deleting_a_scene_cannot_remove_a_different_projects_file() {
    let temp = tempfile::tempdir().unwrap();
    let mut project = Project::with_name("source");
    let id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "stage")
        .unwrap();
    let path = project.save(Some(temp.path().to_owned())).unwrap();
    project.assets.delete_asset(&id).unwrap();

    let other = temp.path().join("other");
    fs::create_dir_all(other.join("assets")).unwrap();
    let unrelated = other.join("assets/stage.scene");
    fs::write(&unrelated, "unrelated").unwrap();
    assert!(project.assets.save_assets(&other).is_err());
    assert_eq!(fs::read_to_string(unrelated).unwrap(), "unrelated");
    project.save(None).unwrap();
    assert!(!path.join("assets/stage.scene").exists());
}

#[test]
fn scene_asset_deletion_protects_the_entry_graph() {
    let mut project = Project::new();
    assert!(project.assets.delete_asset(&project.entry_graph).is_err());
    assert!(
        project
            .assets
            .get_node_graph(&project.entry_graph)
            .is_some()
    );
}

#[test]
fn unsupported_json_asset_returns_a_save_error() {
    let temp = tempfile::tempdir().unwrap();
    let mut project = Project::new();
    let id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Json, "data")
        .unwrap();
    assert!(project.save(Some(temp.path().to_owned())).is_err());
    assert_eq!(project.state, ProjectState::Temporary);
    assert!(project.assets.modified_assets.contains(&id));
}

#[test]
fn compiled_program_preserves_loaded_scenes() {
    use empower_engine::compiler::{CompileSettings, Program, compile};

    let mut project = Project::new();
    let id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "stage")
        .unwrap();
    populate_sample_scene(project.assets.get_scene_mut(&id).unwrap(), "Hero");
    let program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    let loaded = Program::from_json(&program.to_json()).unwrap();
    assert_eq!(
        loaded.loaded_assets.loaded_scenes[&id].to_json().unwrap(),
        project.assets.get_scene(&id).unwrap().to_json().unwrap()
    );
}

#[test]
fn standalone_asset_saves_cannot_invalidate_the_project_manifest() {
    let temp = tempfile::tempdir().unwrap();
    let mut project = Project::new();
    let id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Scene, "old")
        .unwrap();
    let path = project.save(Some(temp.path().to_owned())).unwrap();
    populate_sample_scene(project.assets.get_scene_mut(&id).unwrap(), "Saved");
    project.assets.save_assets(&path).unwrap();
    assert_eq!(
        Project::load(&path)
            .unwrap()
            .assets
            .get_scene(&id)
            .unwrap()
            .objects()
            .len(),
        1
    );
    assert!(project.assets.rename_asset(&id, "new"));
    assert!(project.assets.save_assets(&path).is_err());
    Project::load(&path).unwrap();
    project.assets.delete_asset(&id).unwrap();
    assert!(project.assets.save_assets(&path).is_err());
    Project::load(&path).unwrap();
    project.save(None).unwrap();
    assert!(!path.join("assets/old.scene").exists());
}
