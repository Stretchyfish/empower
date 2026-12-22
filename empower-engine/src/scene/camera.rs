use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::Transform;

/// How camera-space coordinates map to the viewport.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Projection {
    Orthographic {
        /// Logical screen points per world unit.
        scale: f32,
    },
}

/// The camera looks along local -Z with +Y up. The viewport has +Y down.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    /// Camera position and orientation. Keep scale at one and use projection for zoom.
    pub transform: Transform,
    pub projection: Projection,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            transform: Transform::default(),
            projection: Projection::Orthographic { scale: 100.0 },
        }
    }
}

impl Camera {
    /// Logical screen points per world unit under orthographic projection.
    pub fn zoom(&self) -> f32 {
        match self.projection {
            Projection::Orthographic { scale } => scale,
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        self.transform.validate()?;
        if self.transform.scale != Vec3::ONE {
            return Err("Camera transform must have unit scale");
        }
        if !self.zoom().is_finite() || self.zoom() <= 0.0 {
            return Err("Camera zoom must be finite and positive");
        }
        Ok(())
    }

    /// Projects a world offset into screen points, independent of the viewport origin.
    pub(super) fn project_vector(&self, offset: Vec3) -> Vec2 {
        let local = self.transform.rotation.conjugate() * offset;
        Vec2::new(local.x, -local.y) * self.zoom()
    }

    /// Projects a world point into viewport-local coordinates, discarding camera-space depth.
    /// Returns None for an invalid camera, viewport or non-finite result.
    pub fn world_to_screen(&self, world_point: Vec3, viewport_size: [f32; 2]) -> Option<[f32; 2]> {
        self.validate().ok()?;
        let center = viewport_center(viewport_size)?;
        let screen = center + self.project_vector(world_point - self.transform.position);
        screen.is_finite().then_some(screen.to_array())
    }

    /// Returns the world point on the camera's local XY plane at the given screen position.
    /// Projection loses depth, so this is an inverse only for points on that plane.
    pub fn screen_to_world(&self, screen_point: [f32; 2], viewport_size: [f32; 2]) -> Option<Vec3> {
        self.validate().ok()?;
        let offset = (Vec2::from(screen_point) - viewport_center(viewport_size)?) / self.zoom();
        let world = self
            .transform
            .transform_point(Vec3::new(offset.x, -offset.y, 0.0));
        world.is_finite().then_some(world)
    }
}

fn viewport_center(size: [f32; 2]) -> Option<Vec2> {
    let size = Vec2::from(size);
    (size.is_finite() && size.min_element() >= 0.0).then_some(size * 0.5)
}
