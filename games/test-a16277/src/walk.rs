use glam::{Quat, Vec3};
use rinne::character::Character;
use rinne::parkour::{MoveIntent, tick};
use rinne::platform::{KeyCode, RawInput};
use rinne::render::{Color, DebugDraw, DebugLine};
use rinne::world::{Entity, PrevTransform, Transform, World, interpolated};

pub(super) struct WalkTick {
    pub step: bool,
    pub walked: u32,
}

pub(super) fn driving(frame: &rinne::input::InputFrame) -> bool {
    frame.held.contains(rinne::input::Action::Sprint) && frame.move_axis.y > 0.0
}

pub(super) fn sample(frame: &rinne::input::InputFrame, walked: u32) -> WalkTick {
    counted(walked, driving(frame))
}

pub(super) fn sample_forward(frame: &rinne::input::InputFrame, walked: u32) -> WalkTick {
    counted(walked, frame.move_axis.y > 0.0)
}

fn counted(walked: u32, driving_now: bool) -> WalkTick {
    if walked >= 120 {
        return WalkTick {
            step: false,
            walked,
        };
    }
    WalkTick {
        step: true,
        walked: if driving_now {
            walked.saturating_add(1)
        } else {
            walked
        },
    }
}

pub(super) fn hold_sprint(input: &mut rinne::input::Input) {
    input.set_focused(true);
    input.handle(&RawInput::Key {
        code: KeyCode::KeyW,
        pressed: true,
    });
    input.handle(&RawInput::Key {
        code: KeyCode::ShiftLeft,
        pressed: true,
    });
}

pub(super) fn hold_forward(input: &mut rinne::input::Input) {
    input.set_focused(true);
    input.handle(&RawInput::Key {
        code: KeyCode::KeyW,
        pressed: true,
    });
}

pub(super) fn driven_step(
    ctx: &mut rinne::Ctx,
    player: Entity,
    center_y: f32,
    walked: u32,
    sprint: bool,
) -> u32 {
    let decision = if sprint {
        sample(&ctx.input_frame, walked)
    } else {
        sample_forward(&ctx.input_frame, walked)
    };
    if !decision.step {
        return decision.walked;
    }
    if sprint {
        hold_sprint(&mut ctx.input);
    } else {
        hold_forward(&mut ctx.input);
    }
    step(ctx, player, center_y);
    decision.walked
}

pub(super) fn step(ctx: &mut rinne::Ctx, player: Entity, center_y: f32) {
    rinne::scope!("parkour.tick");
    let (pos, facing) = {
        let Ok(mut character) = ctx.world.ecs.get::<&mut Character>(player) else {
            return;
        };
        let intent = MoveIntent::from_input(&ctx.input_frame);
        tick(
            &mut character,
            &intent,
            &ctx.tuning.values.ground,
            ctx.time.tick_dt,
        );
        (character.pos, character.facing)
    };
    let Ok(mut transform) = ctx.world.ecs.get::<&mut Transform>(player) else {
        return;
    };
    transform.pos = pos + Vec3::Y * center_y;
    transform.rot = Quat::from_rotation_y((-facing.x).atan2(-facing.z));
}

pub(super) fn record_frame(ctx: &mut rinne::Ctx, player: Entity) {
    let time = ctx.time;
    record_at(&ctx.world, &mut ctx.render_api.debug, &time, player);
}

fn record_at(world: &World, debug: &mut DebugDraw, time: &rinne::time::Time, player: Entity) {
    record_player(world, debug, player, time.alpha);
}

pub(super) fn prepare_probe(ctx: &mut rinne::Ctx, player: Entity) {
    assert_eq!(
        ctx.render_api.debug.lines().len(),
        0,
        "debug lines carried into the next frame"
    );
    ctx.time.alpha = 0.5;
    let previous = Transform {
        rot: Quat::IDENTITY,
        pos: Vec3::new(0.0, 0.9, 2.0),
        scale: Vec3::ONE,
    };
    let current = Transform {
        rot: Quat::IDENTITY,
        pos: Vec3::new(1.0, 0.9, 2.0),
        scale: Vec3::ONE,
    };
    if let Ok(mut character) = ctx.world.ecs.get::<&mut Character>(player) {
        character.pos = Vec3::new(1.0, 0.0, 2.0);
        character.vel = Vec3::new(4.0, 0.0, 0.0);
        character.facing = Vec3::NEG_Z;
    }
    if let Ok(mut transform) = ctx.world.ecs.get::<&mut Transform>(player) {
        *transform = current;
    }
    if let Ok(mut transform) = ctx.world.ecs.get::<&mut PrevTransform>(player) {
        *transform = PrevTransform(previous);
    }
}

fn hits(lines: &[DebugLine], point: Vec3) -> bool {
    lines
        .iter()
        .any(|line| (line.a - point).length() <= 1.0e-4 || (line.b - point).length() <= 1.0e-4)
}

pub(super) fn record_player(world: &World, debug: &mut DebugDraw, player: Entity, alpha: f32) {
    let Ok(character) = world.ecs.get::<&Character>(player) else {
        return;
    };
    let sim_feet = character.pos;
    let vel = Vec3::new(character.vel.x, 0.0, character.vel.z);
    let current = world
        .ecs
        .get::<&Transform>(player)
        .ok()
        .map(|transform| *transform);
    let previous = world
        .ecs
        .get::<&PrevTransform>(player)
        .ok()
        .map(|transform| transform.0);
    let center = match (current, previous) {
        (Some(current), Some(previous)) => interpolated(&previous, &current, alpha).pos,
        _ => sim_feet + Vec3::Y * 0.9,
    };
    let feet = center - Vec3::Y * 0.9;
    debug.capsule(feet, 1.1, 0.35, Color::rgba(255, 255, 255, 255));
    let len = vel.length();
    if !len.is_finite() || len <= 0.0 {
        return;
    }
    let dir = vel / len;
    let origin = center;
    let gold = Color::rgba(255, 220, 40, 255);
    debug.ray(origin, dir, len, gold);
    let tip = origin + dir * len;
    let side = Vec3::new(-dir.z, 0.0, dir.x);
    debug.line(tip, tip + (side - dir).normalize() * 0.2, gold);
    debug.line(tip, tip + (-side - dir).normalize() * 0.2, gold);
}

pub(super) fn overlay_probe(ctx: &mut rinne::Ctx, stage: &mut u32) {
    {
        let wire = ctx.render_api.debug.lines();
        assert!(hits(wire, Vec3::new(0.5, 0.0, 2.0)), "interpolated feet");
        assert!(hits(wire, Vec3::new(4.5, 0.9, 2.0)), "velocity tip");
    }
    let white = Color::rgba(255, 255, 255, 255);
    match *stage {
        0 => {
            *stage = 1;
            ctx.window.request_redraw();
        }
        1 => {
            let copied = ctx.diag.counters[rinne::diag::Counter::DebugLines as usize] as u32;
            tracing::info!("debug_lines {copied}");
            assert_eq!(copied, 68 + 3, "player wire was not uploaded");
            let budget = ctx.config.budgets.max_debug_lines as usize;
            let used = ctx.render_api.debug.lines().len();
            for _ in used..budget {
                ctx.render_api.debug.line(Vec3::ZERO, Vec3::X, white);
            }
            ctx.render_api.debug.line(Vec3::ZERO, Vec3::Y, white);
            *stage = 2;
            ctx.window.request_redraw();
        }
        _ => {
            let drops = ctx.diag.counters[rinne::diag::Counter::OverflowDrops as usize] as u32;
            tracing::info!("debug_overlay {drops}");
            ctx.request_close();
        }
    }
}

pub(super) fn reload_frame(ctx: &mut rinne::Ctx, frames: &mut u32) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static WROTE: AtomicBool = AtomicBool::new(false);
    static LOGGED: AtomicBool = AtomicBool::new(false);

    *frames = frames.saturating_add(1);
    ctx.input.set_focused(true);
    if *frames == 2 {
        toggle_ui(ctx, true);
    }
    if *frames == 3 {
        toggle_ui(ctx, false);
    }
    if *frames == 24 && !WROTE.swap(true, Ordering::Relaxed) {
        let path = super::paths::tuning_path().expect("tuning path");
        let values = rinne::parkour::Tunables {
            ground: rinne::parkour::GroundTun {
                walk_speed: 8.0,
                ..rinne::parkour::GroundTun::default()
            },
            ..rinne::parkour::Tunables::default()
        };
        rewrite_tuning(&path, &values);
    }
    let speed = ctx.tuning.values.ground.walk_speed;
    if (speed - 8.0).abs() <= 0.01 {
        if !LOGGED.swap(true, Ordering::Relaxed) {
            tracing::info!("tuning_hot {speed}");
        } else {
            ctx.request_close();
        }
    } else if *frames > 180 && !LOGGED.load(Ordering::Relaxed) {
        tracing::info!("tuning_stuck {speed}");
        ctx.request_close();
    }
    ctx.window.request_redraw();
}

fn rewrite_tuning(path: &std::path::Path, values: &rinne::parkour::Tunables) {
    let before = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok();
    rinne::config::save(path, values).expect("rewrite tuning");
    let after = std::fs::metadata(path).expect("tuning metadata").modified();
    if before == after.ok() {
        std::thread::sleep(std::time::Duration::from_millis(20));
        rinne::config::save(path, values).expect("rewrite tuning");
    }
}

pub(super) fn overlay_frames(ctx: &mut rinne::Ctx, frames: &mut u32) {
    *frames = frames.saturating_add(1);
    let frame = *frames;
    match frame {
        1 => ctx.window.request_redraw(),
        2 => {
            ctx.input.set_focused(true);
            toggle_ui(ctx, true);
            ctx.window.request_redraw();
        }
        7 => toggle_ui(ctx, false),
        8 => {
            toggle_ui(ctx, true);
            ctx.window.request_redraw();
        }
        9 => {
            tracing::info!("overlay_closed");
            ctx.window.request_redraw();
        }
        10.. => {
            tracing::info!("overlay_done");
            ctx.request_close();
        }
        _ => {}
    }
}

fn toggle_ui(ctx: &mut rinne::Ctx, down: bool) {
    ctx.input.handle(&RawInput::Key {
        code: KeyCode::F1,
        pressed: down,
    });
}

pub(super) fn phases_frame(ctx: &mut rinne::Ctx, frames: &mut u32) {
    *frames = frames.saturating_add(1);
    if spans_have_tick_and_encode(ctx) {
        log_phases(ctx);
        ctx.request_close();
        return;
    }
    if *frames >= 30 {
        tracing::info!("phase missing");
        ctx.request_close();
        return;
    }
    ctx.window.request_redraw();
}

fn spans_have_tick_and_encode(ctx: &rinne::Ctx) -> bool {
    let mut tick = false;
    let mut encode = false;
    for index in 0..ctx.diag.span_len() {
        let Some(span) = ctx.diag.span(index) else {
            continue;
        };
        if span.name == "tick" {
            tick = true;
        }
        if span.name == "render.encode" {
            encode = true;
        }
    }
    tick && encode
}

fn log_phases(ctx: &rinne::Ctx) {
    for index in 0..ctx.diag.span_len() {
        let Some(span) = ctx.diag.span(index) else {
            continue;
        };
        tracing::info!(
            "phase {} {} {} {}",
            span.name,
            span.depth,
            span.start_ns,
            span.end_ns
        );
    }
}

pub(super) fn feet(ctx: &rinne::Ctx, player: Option<Entity>) -> (Vec3, f32) {
    player
        .and_then(|id| ctx.world.ecs.get::<&Character>(id).ok())
        .map(|character| {
            let vel = character.vel;
            (character.pos, Vec3::new(vel.x, 0.0, vel.z).length())
        })
        .unwrap_or((Vec3::ZERO, 0.0))
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec3};
    use rinne::character::Character;
    use rinne::input::Input;
    use rinne::mem::MemBudgets;
    use rinne::parkour::{GroundTun, MoveIntent, tick};
    use rinne::render::DebugDraw;
    use rinne::time::Time;
    use rinne::world::{PrevTransform, Transform, World};

    use super::{driving, hits, hold_sprint, record_at, record_player, sample};

    fn idle_frame() -> rinne::input::InputFrame {
        let mut input = Input::default();
        input.set_focused(false);
        input.latch(0.0, 0.0)
    }

    fn drive_frame() -> rinne::input::InputFrame {
        let mut input = Input::default();
        input.set_focused(false);
        hold_sprint(&mut input);
        input.latch(0.0, 0.0)
    }

    #[test]
    fn hold_sprint_drives_when_the_input_starts_unfocused() {
        let frame = drive_frame();
        assert!(driving(&frame));
        assert!(frame.move_axis.y > 0.0);
    }

    #[test]
    fn idle_ticks_do_not_consume_the_sprint_sample() {
        let idle = idle_frame();
        let drive = drive_frame();
        let ground = GroundTun::default();
        let dt = 1.0 / 120.0;
        let mut walked = 0;
        let mut character = Character::default();
        for frame in std::iter::repeat_n(&idle, 8).chain(std::iter::repeat_n(&drive, 120)) {
            let decision = sample(frame, walked);
            if decision.step {
                let intent = MoveIntent::from_input(frame);
                tick(&mut character, &intent, &ground, dt);
            }
            walked = decision.walked;
        }
        assert_eq!(walked, 120);
        assert!(!sample(&drive, walked).step);
        let mut expect = Character::default();
        let intent = MoveIntent::from_input(&drive);
        for _ in 0..120 {
            tick(&mut expect, &intent, &ground, dt);
        }
        let miss = (character.pos - expect.pos).length();
        assert!(miss < 1.0e-4, "{miss}");
    }

    #[test]
    fn record_player_draws_the_capsule_and_the_velocity_arrow() {
        let mut world = World::with_capacity(&MemBudgets::default());
        let player = world.spawn((Character {
            pos: Vec3::new(1.0, 0.0, 2.0),
            vel: Vec3::new(4.0, 0.0, 0.0),
            facing: Vec3::NEG_Z,
        },));
        let mut debug = DebugDraw::with_capacity(80);
        record_player(&world, &mut debug, player, 0.0);
        let lines = debug.lines();
        assert!(hits(lines, Vec3::new(1.0, 0.0, 2.0)), "feet");
        assert!(hits(lines, Vec3::new(1.0, 1.8, 2.0)), "top");
        assert!(hits(lines, Vec3::new(5.0, 0.9, 2.0)), "arrow tip");
    }

    #[test]
    fn record_player_follows_the_interpolated_mesh() {
        let mut world = World::with_capacity(&MemBudgets::default());
        let previous = Transform {
            rot: Quat::IDENTITY,
            pos: Vec3::new(0.0, 0.9, 2.0),
            scale: Vec3::ONE,
        };
        let current = Transform {
            rot: Quat::IDENTITY,
            pos: Vec3::new(1.0, 0.9, 2.0),
            scale: Vec3::ONE,
        };
        let player = world.spawn((
            Character {
                pos: Vec3::new(1.0, 0.0, 2.0),
                vel: Vec3::new(4.0, 0.0, 0.0),
                facing: Vec3::NEG_Z,
            },
            current,
            PrevTransform(previous),
        ));
        let mut debug = DebugDraw::with_capacity(80);
        record_player(&world, &mut debug, player, 0.5);
        let lines = debug.lines();
        assert_eq!(lines.len(), 68 + 3);
        assert!(hits(lines, Vec3::new(0.5, 0.0, 2.0)), "feet");
        assert!(hits(lines, Vec3::new(0.5, 1.8, 2.0)), "top");
        assert!(hits(lines, Vec3::new(4.5, 0.9, 2.0)), "arrow tip");
    }

    #[test]
    fn record_at_reads_the_time_alpha() {
        let mut world = World::with_capacity(&MemBudgets::default());
        let previous = Transform {
            rot: Quat::IDENTITY,
            pos: Vec3::new(0.0, 0.9, 2.0),
            scale: Vec3::ONE,
        };
        let current = Transform {
            rot: Quat::IDENTITY,
            pos: Vec3::new(1.0, 0.9, 2.0),
            scale: Vec3::ONE,
        };
        let player = world.spawn((
            Character {
                pos: Vec3::new(1.0, 0.0, 2.0),
                vel: Vec3::new(4.0, 0.0, 0.0),
                facing: Vec3::NEG_Z,
            },
            current,
            PrevTransform(previous),
        ));
        let mut debug = DebugDraw::with_capacity(80);
        let mut time = Time::new(60);
        time.alpha = 0.5;
        record_at(&world, &mut debug, &time, player);
        let lines = debug.lines();
        assert!(hits(lines, Vec3::new(0.5, 0.0, 2.0)), "feet");
        assert!(hits(lines, Vec3::new(4.5, 0.9, 2.0)), "arrow tip");
    }
}
