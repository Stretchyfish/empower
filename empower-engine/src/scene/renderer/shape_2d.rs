use serde::{Deserialize, Serialize};

/// Geometry centered on the local origin, before applying the object's transform.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape2D {
    Circle { radius: f32 },
    Rectangle { width: f32, height: f32 },
}

impl Shape2D {
    /// Dimensions must be finite and strictly positive.
    pub fn validate(&self) -> Result<(), &'static str> {
        let valid = |length: f32| length.is_finite() && length > 0.0;
        match *self {
            Self::Circle { radius } if valid(radius) => Ok(()),
            Self::Rectangle { width, height } if valid(width) && valid(height) => Ok(()),
            _ => Err("Shape dimensions must be finite and positive"),
        }
    }
}
