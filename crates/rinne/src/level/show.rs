pub fn show_error(egui: &egui::Context, error: Option<&str>) {
    let Some(error) = error else {
        return;
    };
    egui::Window::new("Level")
        .default_pos([12.0, 12.0])
        .fade_in(false)
        .show(egui, |ui| {
            ui.label(error);
        });
}
