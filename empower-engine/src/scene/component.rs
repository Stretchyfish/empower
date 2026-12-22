use std::any::Any;

mod shape_renderer_2d;
pub use shape_renderer_2d::ShapeRenderer2D;

/// A serializable capability attached to a scene object.
#[typetag::serde]
pub trait Component: ComponentSupport {
    fn name(&self) -> &str;

    /// Checked when attaching a component and when saving or loading a scene.
    fn validate(&self) -> Result<(), &'static str> {
        Ok(())
    }
}

/// Provides cloning and downcasting for every concrete, cloneable component.
pub trait ComponentSupport {
    fn clone_box(&self) -> Box<dyn Component>;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Component + Clone + 'static> ComponentSupport for T {
    fn clone_box(&self) -> Box<dyn Component> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Clone for Box<dyn Component> {
    fn clone(&self) -> Self {
        self.as_ref().clone_box()
    }
}
