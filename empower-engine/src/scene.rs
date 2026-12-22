//! Static scenes and their objects, independent of the editor and display backend.
//!
//! ```
//! use empower_engine::scene::{Scene, Shape2D, ShapeRenderer2D, Vec3};
//!
//! let mut scene = Scene::new();
//! let ball = scene.add_object("Ball")?;
//! let object = scene.get_object_mut(ball).unwrap();
//! object.transform.position = Vec3::new(0.0, 3.0, 0.0);
//! object.add_component(ShapeRenderer2D {
//!     shape: Shape2D::Circle { radius: 0.5 },
//!     color: [0, 128, 255, 255],
//! })?;
//! # Ok::<(), &'static str>(())
//! ```

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

pub use glam::{Quat, Vec3};

mod camera;
pub use camera::{Camera, Projection};

pub mod component;
pub use component::{Component, ShapeRenderer2D};

mod renderer;
pub use renderer::{Renderer, Shape2D};

mod scene_object;
pub use scene_object::SceneObject;

mod scene_object_id;
pub use scene_object_id::SceneObjectId;

mod transform;
pub use transform::Transform;

// Keeping the ID outside the editable state lets callers replace an object's
// contents without changing its identity or duplicating another object's ID.
#[derive(Clone, Serialize, Deserialize)]
struct ObjectEntry {
    id: SceneObjectId,
    object: SceneObject,
}

/// A collection of objects in drawing order, back to front.
///
/// Use [`Scene::from_json`] and [`Scene::to_json`] for validated JSON.
/// When using Serde directly, call [`Scene::validate`] after loading and before saving.
#[derive(Clone, Serialize, Deserialize)]
pub struct Scene {
    next_object_id: u64,
    objects: Vec<ObjectEntry>,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

impl Scene {
    pub fn new() -> Self {
        Self {
            next_object_id: 1,
            objects: Vec::new(),
        }
    }

    /// Append an empty object with an identity transform. Deleted IDs are never reused.
    pub fn add_object(&mut self, name: impl Into<String>) -> Result<SceneObjectId, &'static str> {
        let id = SceneObjectId(self.next_object_id);
        self.next_object_id = self
            .next_object_id
            .checked_add(1)
            .ok_or("Scene object IDs exhausted")?;
        self.objects.push(ObjectEntry {
            id,
            object: SceneObject::new(name.into()),
        });
        Ok(id)
    }

    /// Iterate over the objects in drawing order, independent of their IDs.
    pub fn objects(&self) -> impl ExactSizeIterator<Item = (SceneObjectId, &SceneObject)> {
        self.objects.iter().map(|entry| (entry.id, &entry.object))
    }

    pub fn get_object(&self, id: SceneObjectId) -> Option<&SceneObject> {
        self.objects
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| &entry.object)
    }

    pub fn get_object_mut(&mut self, id: SceneObjectId) -> Option<&mut SceneObject> {
        self.objects
            .iter_mut()
            .find(|entry| entry.id == id)
            .map(|entry| &mut entry.object)
    }

    /// Remove an object without changing the order of the remaining objects.
    pub fn remove_object(&mut self, id: SceneObjectId) -> Option<SceneObject> {
        let index = self.objects.iter().position(|entry| entry.id == id)?;
        Some(self.objects.remove(index).object)
    }

    /// Checks object IDs, transforms and components without changing the scene.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.next_object_id == 0 {
            return Err("Next object ID must be positive");
        }
        let mut ids = HashSet::with_capacity(self.objects.len());
        for entry in &self.objects {
            if !(1..self.next_object_id).contains(&entry.id.0) {
                return Err("Object ID must be positive and below the next object ID");
            }
            if !ids.insert(entry.id) {
                return Err("Duplicate object ID");
            }
            entry.object.validate()?;
        }
        Ok(())
    }

    /// Parses JSON and validates the resulting scene.
    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        let scene: Self = serde_json::from_str(json)?;
        scene.validate().map_err(serde::de::Error::custom)?;
        Ok(scene)
    }

    /// Validates the scene before serializing it to JSON.
    pub fn to_json(&self) -> serde_json::Result<String> {
        self.validate().map_err(serde::ser::Error::custom)?;
        serde_json::to_string_pretty(self)
    }
}
