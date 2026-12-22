use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Local scale, rotation about the object origin, and world-space position.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub position: Vec3,
    /// Unit quaternion. Positive rotation about Z is counterclockwise in the XY plane.
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Transform {
    /// Places a shape in the XY plane, with rotation in radians and unit Z scale.
    pub fn from_2d(position: [f32; 2], rotation: f32, scale: [f32; 2]) -> Self {
        Self {
            position: Vec3::new(position[0], position[1], 0.0),
            rotation: Quat::from_rotation_z(rotation),
            scale: Vec3::new(scale[0], scale[1], 1.0),
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !self.position.is_finite() || !self.scale.is_finite() {
            return Err("Transform position and scale must be finite");
        }
        if !self.rotation.is_normalized() {
            return Err("Transform rotation must be a unit quaternion");
        }
        Ok(())
    }

    /// Maps a local direction or offset to world space without translation.
    pub fn transform_vector(&self, vector: Vec3) -> Vec3 {
        self.rotation * (self.scale * vector)
    }

    /// Maps a local point to world space.
    pub fn transform_point(&self, point: Vec3) -> Vec3 {
        self.position + self.transform_vector(point)
    }
}
