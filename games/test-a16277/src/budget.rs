use super::TestGame;

pub(super) fn frame(game: &mut TestGame, ctx: &mut rinne::Ctx) {
    game.frames = game.frames.saturating_add(1);
    if game.frames < 8 {
        ctx.window.request_redraw();
        return;
    }
    let counters = &ctx.diag.counters;
    let ours = counters[rinne::diag::Counter::FrameAllocsOurs as usize] as u64;
    let ui = counters[rinne::diag::Counter::FrameAllocsUi as usize] as u64;
    let audio = counters[rinne::diag::Counter::AudioAllocs as usize] as u64;
    tracing::info!("frame_allocs_ours {ours}");
    tracing::info!("frame_allocs_ui {ui}");
    tracing::info!("frame_allocs_audio {audio}");
    ctx.request_close();
}
