use std::time::Instant;

use crate::camera::aim;
use crate::diag::latch_scope as scope;
use crate::render::{Renderer, extract};
use crate::world::store_prev;

#[cfg(debug_assertions)]
use super::glue;
use super::overlay;
use super::{Game, Loop};

impl<G: Game> Loop<G> {
    pub(super) fn step_frame(&mut self) {
        let now = Instant::now();
        let Loop {
            game,
            ctx,
            stepper,
            frame_start,
            captured,
            ui,
            #[cfg(debug_assertions)]
            feed_step,
            ..
        } = self;
        let Some(ctx) = ctx.as_mut() else {
            return;
        };
        #[cfg(debug_assertions)]
        let fed = *feed_step;
        #[cfg(debug_assertions)]
        if (1..=7).contains(&fed) {
            *feed_step = glue::take_feed(fed, ctx, captured);
        }
        #[cfg(debug_assertions)]
        if fed == 8 {
            *feed_step = 9;
        }
        #[cfg(debug_assertions)]
        if fed == 9 {
            glue::click_for_overlay(ctx, captured, false);
            *feed_step = 10;
        }
        let real_dt = match frame_start.replace(now) {
            Some(start) => now.saturating_duration_since(start).as_secs_f64(),
            None => 0.0,
        };
        let (yaw, pitch) = {
            scope!("frame");
            {
                scope!("frame.diag");
                ctx.diag.record_frame(real_dt as f32);
                ctx.diag.latch();
            }
            let show = ui.visible;
            overlay::apply_debug(&mut ctx.input, ui, &mut ctx.time, stepper);
            if ui.visible && !show {
                ctx.window.set_cursor_captured(false);
                *captured = false;
                tracing::info!("overlay_opened {}", u8::from(*captured));
            }
            #[cfg(debug_assertions)]
            if fed == 10 && ui.visible {
                glue::click_for_overlay(ctx, captured, ui.visible);
                *feed_step = 0;
            }
            ctx.render_api.debug.begin_frame(real_dt as f32);
            {
                scope!("frame.update");
                let look = ctx.input.frame_view().look_delta;
                aim(&mut ctx.world, *captured, look)
            }
        };
        let ticks = stepper.advance(&mut ctx.time, real_dt);
        #[cfg(feature = "parkour")]
        {
            scope!("frame");
            {
                scope!("frame.diag");
                ui.poll_tuning(&mut ctx.tuning);
            }
        }
        for _ in 0..ticks {
            ctx.diag.begin_tick_allocs();
            {
                scope!("tick");
                ctx.mem.tick.begin();
                ctx.input_frame = ctx.input.latch(yaw, pitch);
                {
                    scope!("tick.pre");
                    store_prev(&mut ctx.world);
                    game.fixed_update(ctx);
                }
                ctx.world.flush();
            }
            ctx.diag.end_tick_allocs();
        }
        {
            scope!("frame");
            ctx.mem.frame.begin();
            {
                scope!("frame.update");
                game.update(ctx);
                ctx.input.finish_frame();
                super::frame_camera(&mut ctx.world, &ctx.time, &mut ctx.render_api.camera);
            }
            #[cfg(debug_assertions)]
            if (1..=7).contains(&fed) {
                glue::log_sample(fed, yaw, ctx);
            }
            extract(
                &ctx.world,
                &ctx.render_api,
                ctx.time.alpha,
                &ctx.mem.frame,
                &mut ctx.frame,
            );
            Renderer::load_lines(&mut ctx.renderer, ctx.render_api.debug.lines());
            ctx.world.flush();
        }
    }
}
