use super::TestGame;

const WARMUP: u32 = 8;
const SAMPLES: u32 = 4;

pub(super) fn frame(game: &mut TestGame, ctx: &mut rinne::Ctx) {
    game.frames = game.frames.saturating_add(1);
    if game.frames < WARMUP {
        ctx.window.request_redraw();
        return;
    }
    let counters = &ctx.diag.counters;
    let ours = counters[rinne::diag::Counter::FrameAllocsOurs as usize] as u64;
    let ui = counters[rinne::diag::Counter::FrameAllocsUi as usize] as u64;
    let audio = counters[rinne::diag::Counter::AudioAllocs as usize] as u64;
    // AppKit calls resetCursorRects on its own schedule. objc2 parses the method
    // encoding on that call, so one frame in a run can show a burst. The steady
    // frame is the minimum across the sample.
    game.ours_floor = game.ours_floor.min(ours);
    game.ui_floor = game.ui_floor.min(ui);
    game.audio_floor = game.audio_floor.min(audio);
    game.ours_spikes = game.ours_spikes.saturating_add(u32::from(ours > 0));
    game.ui_spikes = game.ui_spikes.saturating_add(u32::from(ui > 0));
    game.audio_spikes = game.audio_spikes.saturating_add(u32::from(audio > 0));
    if game.frames + 1 < WARMUP + SAMPLES {
        ctx.window.request_redraw();
        return;
    }
    tracing::info!("frame_allocs_ours {}", game.ours_floor);
    tracing::info!("frame_allocs_ui {}", game.ui_floor);
    tracing::info!("frame_allocs_audio {}", game.audio_floor);
    tracing::info!("frame_spikes_ours {}", game.ours_spikes);
    tracing::info!("frame_spikes_ui {}", game.ui_spikes);
    tracing::info!("frame_spikes_audio {}", game.audio_spikes);
    ctx.request_close();
}
