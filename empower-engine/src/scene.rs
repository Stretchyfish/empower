//! Static scenes and their objects, independent of the editor and display backend.
//!
//! ```
//! use empower_engine::scene::{Scene2D, scene_2d::{Shape2D, ShapeRenderer2D}};
//!
//! let mut scene = Scene2D::new();
//! let ball = scene.add_object("Ball")?;
//! let object = scene.get_object_mut(ball).unwrap();
//! object.transform.position = [0.0, 3.0];
//! object.add_component(ShapeRenderer2D {
//!     shape: Shape2D::Circle { radius: 0.5 },
//!     color: [0, 128, 255, 255],
//! })?;
//! # Ok::<(), &'static str>(())
//! ```

pub mod scene_2d;
pub use scene_2d::Scene2D;

mod scene_object_id;
pub use scene_object_id::SceneObjectId;
