use std::any::Any;

mod shape_renderer_2d;
pub use shape_renderer_2d::ShapeRenderer2D;

/// A serializable capability attached to a 2D object.
#[typetag::serde]
pub trait Component2D: Component2DSupport {
    fn name(&self) -> &str;

    /// Checked when attaching a component and when saving or loading a scene.
    fn validate(&self) -> Result<(), &'static str> {
        Ok(())
    }
}

/// Provides cloning and downcasting for every concrete, cloneable component.
pub trait Component2DSupport {
    fn clone_box(&self) -> Box<dyn Component2D>;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Component2D + Clone + 'static> Component2DSupport for T {
    fn clone_box(&self) -> Box<dyn Component2D> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Clone for Box<dyn Component2D> {
    fn clone(&self) -> Self {
        self.as_ref().clone_box()
    }
}
