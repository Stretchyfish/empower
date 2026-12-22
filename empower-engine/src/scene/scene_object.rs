use serde::{Deserialize, Serialize};

use super::{Component, Transform};

/// Editable state of a scene object. Every object has exactly one transform.
#[derive(Clone, Serialize, Deserialize)]
pub struct SceneObject {
    pub name: String,
    pub transform: Transform,
    components: Vec<Box<dyn Component>>,
}

impl SceneObject {
    pub(super) fn new(name: String) -> Self {
        Self {
            name,
            transform: Transform::default(),
            components: Vec::new(),
        }
    }

    /// Iterate over all components in attachment order, including repeated types.
    pub fn components(&self) -> impl ExactSizeIterator<Item = &dyn Component> {
        self.components.iter().map(Box::as_ref)
    }

    /// Append a component if its configuration is valid.
    pub fn add_component<T: Component + 'static>(
        &mut self,
        component: T,
    ) -> Result<(), &'static str> {
        component.validate()?;
        self.components.push(Box::new(component));
        Ok(())
    }

    /// Borrow the first component of this type.
    pub fn get_component<T: Component + 'static>(&self) -> Option<&T> {
        self.components()
            .find_map(|component| component.as_any().downcast_ref())
    }

    /// Mutably borrow the first component of this type.
    pub fn get_component_mut<T: Component + 'static>(&mut self) -> Option<&mut T> {
        self.components
            .iter_mut()
            .find_map(|component| component.as_any_mut().downcast_mut())
    }

    /// Remove the first component of this type, preserving the order of the rest.
    pub fn remove_component<T: Component + 'static>(&mut self) -> bool {
        let Some(index) = self
            .components()
            .position(|component| component.as_any().is::<T>())
        else {
            return false;
        };
        self.components.remove(index);
        true
    }

    pub(super) fn validate(&self) -> Result<(), &'static str> {
        self.transform.validate()?;
        for component in self.components() {
            component.validate()?;
        }
        Ok(())
    }
}
