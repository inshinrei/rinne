use super::super::show_error;

fn draw(ctx: &egui::Context, error: Option<&str>) -> egui::FullOutput {
    let mut output = ctx.run_pass(screen(), |ui| show_error(ui, error));
    output.textures_delta.clear();
    output
}

#[test]
fn the_level_window_shows_only_when_an_error_is_set() {
    let ctx = egui::Context::default();
    let _warm = draw(&ctx, None);
    let clear = draw(&ctx, None);
    assert!(text_pos(&clear.shapes, "Level").is_none());
    let message = "entries[0]: size must be finite and > 0";
    let _layout = draw(&ctx, Some(message));
    let shown = draw(&ctx, Some(message));
    assert!(text_pos(&shown.shapes, "entries[0]").is_some());
    assert!(text_pos(&shown.shapes, "Level").is_some());
}

fn screen() -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 600.0),
        )),
        ..Default::default()
    }
}

fn text_pos(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<egui::Pos2> {
    shapes
        .iter()
        .find_map(|clipped| shape_pos(&clipped.shape, needle))
}

fn shape_pos(shape: &egui::Shape, needle: &str) -> Option<egui::Pos2> {
    match shape {
        egui::Shape::Text(text) if text.galley.text().contains(needle) => {
            Some(text.pos + text.galley.rect.center().to_vec2())
        }
        egui::Shape::Vec(list) => list.iter().find_map(|item| shape_pos(item, needle)),
        _ => None,
    }
}
