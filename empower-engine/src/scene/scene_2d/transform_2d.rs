use serde::{Deserialize, Serialize};

/// World-space transform about the object's center. X points right and Y points up.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform2D {
    /// World units, independent of display resolution.
    pub position: [f32; 2],
    /// Counterclockwise angle in radians.
    pub rotation: f32,
    /// Local scale factors along X and Y.
    pub scale: [f32; 2],
}

impl Default for Transform2D {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0],
            rotation: 0.0,
            scale: [1.0, 1.0],
        }
    }
}
