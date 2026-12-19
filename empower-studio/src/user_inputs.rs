#[derive(Default)]
pub struct UserInputs {
    pub mouse_position: egui::Pos2,
    pub clicked_primary_mouse_button: bool,
    pub holding_primary_mouse_button: bool,
    pub released_primary_mouse_button: bool,
    pub clicked_secondary_mouse_button: bool,
    pub holding_secondary_mouse_button: bool,
    pub released_secondary_mouse_button: bool,
    pub clicked_esp: bool,
    pub holding_ctrl: bool,
    pub holding_shift: bool,
    pub holding_alt: bool,
    pub clicked_a: bool,
    pub clicked_s: bool,
    pub clicked_d: bool,
    pub clicked_space: bool,
    pub clicked_enter: bool,
    pub clicked_up_arrow: bool,
    pub clicked_down_arrow: bool,
    pub clicked_delete: bool,
    pub clicked_backspace: bool,
    pub wants_keyboard_input: bool,
}

pub fn get_user_inputs(ui: &egui::Ui) -> UserInputs {
    let wants_keyboard_input = ui.ctx().egui_wants_keyboard_input();

    ui.input(|i| UserInputs {
        mouse_position: i.pointer.latest_pos().unwrap_or_default(),
        clicked_primary_mouse_button: i.pointer.primary_clicked(),
        holding_primary_mouse_button: i.pointer.primary_down(),
        released_primary_mouse_button: i.pointer.primary_released(),
        clicked_secondary_mouse_button: i.pointer.secondary_clicked(),
        holding_secondary_mouse_button: i.pointer.secondary_down(),
        released_secondary_mouse_button: i.pointer.secondary_released(),
        clicked_esp: i.key_pressed(egui::Key::Escape),
        holding_ctrl: i.modifiers.ctrl,
        holding_shift: i.modifiers.shift,
        holding_alt: i.modifiers.alt,
        clicked_a: i.key_pressed(egui::Key::A),
        clicked_s: i.key_pressed(egui::Key::S),
        clicked_d: i.key_pressed(egui::Key::D),
        clicked_space: i.key_pressed(egui::Key::Space),
        clicked_enter: i.key_pressed(egui::Key::Enter),
        clicked_up_arrow: i.key_pressed(egui::Key::ArrowUp),
        clicked_down_arrow: i.key_pressed(egui::Key::ArrowDown),
        clicked_delete: i.key_pressed(egui::Key::Delete),
        clicked_backspace: i.key_pressed(egui::Key::Backspace),
        wants_keyboard_input,
    })
}
