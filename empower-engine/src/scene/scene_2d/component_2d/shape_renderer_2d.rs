use serde::{Deserialize, Serialize};

use super::Component2D;
use crate::scene::scene_2d::Shape2D;

/// Describes a visible shape without tying it to a particular renderer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShapeRenderer2D {
    pub shape: Shape2D,
    /// Red, green, blue and alpha channels, each in the range 0–255.
    pub color: [u8; 4],
}

#[typetag::serde]
impl Component2D for ShapeRenderer2D {
    fn name(&self) -> &str {
        "Shape Renderer"
    }

    fn validate(&self) -> Result<(), &'static str> {
        self.shape.validate()
    }
}
