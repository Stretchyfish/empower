pub struct Settings {
    pub developer_mode: bool,
    pub debug_mode: bool,
}

impl Settings {
    pub fn new() -> Self {
        Self {
            developer_mode: false,
            debug_mode: true,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::new()
    }
}
