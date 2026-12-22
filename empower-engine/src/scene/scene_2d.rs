use std::collections::HashSet;

use serde::{Deserialize, Serialize, Serializer};

use super::SceneObjectId;

pub mod component_2d;
pub use component_2d::{Component2D, ShapeRenderer2D};

mod scene_object_2d;
pub use scene_object_2d::SceneObject2D;

mod shape_2d;
pub use shape_2d::Shape2D;

mod transform_2d;
pub use transform_2d::Transform2D;

// Keeping the ID outside the editable state lets callers replace an object's
// contents without changing its identity or duplicating another object's ID.
#[derive(Clone, Serialize, Deserialize)]
struct ObjectEntry {
    id: SceneObjectId,
    object: SceneObject2D,
}

/// A collection of objects in drawing order, back to front.
#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "StoredScene2D")]
pub struct Scene2D {
    next_object_id: u64,
    #[serde(serialize_with = "serialize_objects")]
    objects: Vec<ObjectEntry>,
}

impl Default for Scene2D {
    fn default() -> Self {
        Self::new()
    }
}

impl Scene2D {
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
            object: SceneObject2D::new(name.into()),
        });
        Ok(id)
    }

    /// Iterate over the objects in drawing order, independent of their IDs.
    pub fn objects(&self) -> impl ExactSizeIterator<Item = (SceneObjectId, &SceneObject2D)> {
        self.objects.iter().map(|entry| (entry.id, &entry.object))
    }

    pub fn get_object(&self, id: SceneObjectId) -> Option<&SceneObject2D> {
        self.objects
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| &entry.object)
    }

    pub fn get_object_mut(&mut self, id: SceneObjectId) -> Option<&mut SceneObject2D> {
        self.objects
            .iter_mut()
            .find(|entry| entry.id == id)
            .map(|entry| &mut entry.object)
    }

    /// Remove an object without changing the order of the remaining objects.
    pub fn remove_object(&mut self, id: SceneObjectId) -> Option<SceneObject2D> {
        let index = self.objects.iter().position(|entry| entry.id == id)?;
        Some(self.objects.remove(index).object)
    }
}

fn serialize_objects<S: Serializer>(
    objects: &[ObjectEntry],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    for entry in objects {
        entry.object.validate().map_err(serde::ser::Error::custom)?;
    }
    objects.serialize(serializer)
}

#[derive(Deserialize)]
struct StoredScene2D {
    next_object_id: u64,
    objects: Vec<ObjectEntry>,
}

impl TryFrom<StoredScene2D> for Scene2D {
    type Error = &'static str;

    fn try_from(scene: StoredScene2D) -> Result<Self, Self::Error> {
        if scene.next_object_id == 0 {
            return Err("Next object ID must be positive");
        }
        let mut ids = HashSet::with_capacity(scene.objects.len());
        for entry in &scene.objects {
            if !(1..scene.next_object_id).contains(&entry.id.0) {
                return Err("Object ID must be positive and below the next object ID");
            }
            if !ids.insert(entry.id) {
                return Err("Duplicate object ID");
            }
            entry.object.validate()?;
        }
        Ok(Self {
            next_object_id: scene.next_object_id,
            objects: scene.objects,
        })
    }
}
