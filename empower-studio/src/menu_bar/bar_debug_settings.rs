use crate::studio_context::StudioContext;

pub fn show(ui: &mut egui::Ui, studio_context: &mut StudioContext) {
    {
        let settings = studio_context.get_settings_mut();

        ui.checkbox(&mut settings.debug_mode, "debug mode");

        if !settings.debug_mode {
            return;
        }
    }

    let executor_settings = studio_context.get_executor_settings_mut();

    let mut delay = if let Some(artificial_delay) = executor_settings.artificial_delay {
        artificial_delay.as_secs_f32()
    } else {
        0.0
    };

    ui.add(egui::Slider::new(&mut delay, 0.0..=10.0).text("delay"));

    executor_settings.set_artificial_delay(delay);
}
