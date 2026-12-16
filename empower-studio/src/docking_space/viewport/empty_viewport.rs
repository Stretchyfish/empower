use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct EmptyViewport {}

impl EmptyViewport {
    pub fn new() -> Self {
        Self {}
    }
}
