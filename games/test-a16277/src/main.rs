use glam::{Affine3A, Quat, Vec3};
use rinne::camera::CameraRig;
use rinne::character::Character;
use rinne::config::EngineConfig;
use rinne::input::Input;
use rinne::render::{MeshRenderer, primitives};
use rinne::world::{Entity, GlobalTransform, PrevTransform, Static, Transform};

mod budget;
mod paths;
mod walk;

#[cfg(feature = "alloc-count")]
#[global_allocator]
static ALLOC: rinne::diag::CountingAlloc = rinne::diag::CountingAlloc;

fn main() {
    let path = match paths::config_path() {
        Ok(path) => path,
        Err(err) => fail(err),
    };
    let loaded = match EngineConfig::load_or_create(&path) {
        Ok(loaded) => loaded,
        Err(err) => fail(err),
    };
    if let Some(warning) = &loaded.warning {
        eprintln!("{warning}");
    }
    let input = match paths::input_path() {
        Ok(path) => match Input::load_or_create(&path) {
            Ok(input) => input,
            Err(err) => fail(err),
        },
        Err(err) => fail(err),
    };
    let tuning = match paths::tuning_path() {
        Ok(path) => match rinne::parkour::TuningFile::load_or_create(&path) {
            Ok(tuning) => tuning,
            Err(err) => fail(err),
        },
        Err(err) => fail(err),
    };
    init_logging(&loaded.config.log_filter);
    tracing::info!("test-a16277 running on {}", rinne::name());
    tracing::debug!("package version {}", env!("CARGO_PKG_VERSION"));
    let game = TestGame {
        mode: smoke_mode(),
        frames: 0,
        walked: 0,
        asked: false,
        resize_draw: None,
        cube: None,
        player: None,
        input: Some(input),
        tuning: Some(tuning),
    };
    if let Err(err) = rinne::run(loaded.config, game) {
        fail(err);
    }
}

struct TestGame {
    mode: Smoke,
    frames: u32,
    walked: u32,
    asked: bool,
    resize_draw: Option<u32>,
    cube: Option<Entity>,
    player: Option<Entity>,
    input: Option<Input>,
    tuning: Option<rinne::parkour::TuningFile>,
}

enum Smoke {
    Stay,
    Close,
    Resize,
    Surface,
    Alloc,
    Cursor,
    Look,
    Glue,
    Orbit,
    Bare,
    Walk,
    Pace,
    Reload,
    Debug,
    Overlay,
    Phases,
}

fn smoke_mode() -> Smoke {
    match std::env::var("RINNE_SMOKE") {
        Ok(value) if value == "1" => Smoke::Close,
        Ok(value) if value == "resize" => Smoke::Resize,
        Ok(value) if value == "surface" => Smoke::Surface,
        Ok(value) if value == "alloc" => Smoke::Alloc,
        Ok(value) if value == "cursor" => Smoke::Cursor,
        Ok(value) if value == "look" => Smoke::Look,
        Ok(value) if value == "glue" => Smoke::Glue,
        Ok(value) if value == "orbit" => Smoke::Orbit,
        Ok(value) if value == "bare" => Smoke::Bare,
        Ok(value) if value == "walk" => Smoke::Walk,
        Ok(value) if value == "pace" => Smoke::Pace,
        Ok(value) if value == "reload" => Smoke::Reload,
        Ok(value) if value == "debug" => Smoke::Debug,
        Ok(value) if value == "overlay" => Smoke::Overlay,
        Ok(value) if value == "phases" => Smoke::Phases,
        _ => Smoke::Stay,
    }
}

impl TestGame {
    fn surface_probe(&self, ctx: &mut rinne::Ctx) -> Result<(), rinne::RinneError> {
        ctx.renderer.draw(&ctx.frame)?;
        ctx.renderer.draw(&ctx.frame)?;
        let creations = ctx.renderer.frame_creations();
        tracing::info!("frame_creations {creations}");
        let (w, h) = ctx.renderer.configured_size();
        tracing::info!("configured_before {w}x{h}");
        ctx.renderer.resize((w, h));
        let same = ctx.renderer.frame_creations();
        tracing::info!("same_size_creations {same}");
        let next = if w < u32::MAX { w + 1 } else { w - 1 };
        ctx.renderer.resize((next, h));
        let changed = ctx.renderer.frame_creations();
        tracing::info!("new_size_creations {changed}");
        ctx.renderer.take_creations();
        ctx.renderer.resize((w, h));
        ctx.renderer.take_creations();
        ctx.renderer.resize((0, h));
        ctx.renderer.resize((w, 0));
        ctx.renderer.resize((0, 0));
        let (after_w, after_h) = ctx.renderer.configured_size();
        tracing::info!("configured_after {after_w}x{after_h}");
        ctx.renderer.draw(&ctx.frame)?;
        ctx.request_close();
        Ok(())
    }

    fn alloc_probe(&self, ctx: &mut rinne::Ctx) -> Result<(), rinne::RinneError> {
        const WARMUP: u32 = 3;
        const SAMPLES: u32 = 100;
        for _ in 0..WARMUP {
            ctx.renderer.draw(&ctx.frame)?;
        }
        let mut ours_allocs = 0u64;
        let mut wgpu_allocs = 0u64;
        for _ in 0..SAMPLES {
            let before_ours = rinne::diag::thread_stats(rinne::diag::AllocTag::Ours);
            let before_wgpu = rinne::diag::thread_stats(rinne::diag::AllocTag::Wgpu);
            ctx.renderer.draw(&ctx.frame)?;
            let after_ours = rinne::diag::thread_stats(rinne::diag::AllocTag::Ours);
            let after_wgpu = rinne::diag::thread_stats(rinne::diag::AllocTag::Wgpu);
            ours_allocs =
                ours_allocs.saturating_add(after_ours.allocs.saturating_sub(before_ours.allocs));
            let sample = after_wgpu.allocs.saturating_sub(before_wgpu.allocs);
            if sample > wgpu_allocs {
                wgpu_allocs = sample;
            }
        }
        tracing::info!("ours_allocs {ours_allocs}");
        tracing::info!("wgpu_allocs {wgpu_allocs}");
        Ok(())
    }

    fn resize_frame(&mut self, ctx: &mut rinne::Ctx) {
        if !self.asked {
            ctx.window.request_physical_size((800, 600));
            self.asked = true;
        }
        self.frames = self.frames.saturating_add(1);
        let (w, h) = ctx.renderer.drawn_size();
        let draws = ctx.renderer.draws();
        let gpu_creations = ctx.diag.counters[rinne::diag::Counter::GpuCreations as usize] as u32;
        let settled = (w, h) == (800, 600)
            && matches!(self.resize_draw, Some(seen) if draws > seen)
            && gpu_creations == 0;
        if settled || self.frames >= 180 {
            tracing::info!("resized {w}x{h}");
            if (w, h) == (800, 600) {
                tracing::info!("drawn {w}x{h}");
                let present_mode = ctx.renderer.present_mode_name();
                tracing::info!("present_mode {present_mode}");
                tracing::info!("gpu_creations {gpu_creations}");
            }
            ctx.request_close();
            return;
        }
        if (w, h) == (800, 600) {
            self.resize_draw = Some(draws);
        }
        ctx.window.request_redraw();
    }

    fn cursor_frame(&mut self, ctx: &mut rinne::Ctx) {
        self.frames = self.frames.saturating_add(1);
        if self.frames < 2 {
            ctx.window.request_redraw();
            return;
        }
        grab_and_release(&mut ctx.window);
        ctx.request_close();
    }

    fn look_frame(&mut self, ctx: &mut rinne::Ctx) {
        self.frames = self.frames.saturating_add(1);
        if ctx.input_frame.tick > 0 || self.frames >= 180 {
            tracing::info!("look_yaw {}", ctx.input_frame.look_yaw);
            ctx.request_close();
            return;
        }
        ctx.window.request_redraw();
    }

    fn glue_frame(&mut self, ctx: &mut rinne::Ctx) {
        self.frames = self.frames.saturating_add(1);
        if self.frames >= 24 {
            ctx.request_close();
            return;
        }
        ctx.window.request_redraw();
    }

    fn orbit_frame(&mut self, ctx: &mut rinne::Ctx) {
        self.frames = self.frames.saturating_add(1);
        if self.frames < 2 {
            ctx.window.request_redraw();
            return;
        }
        let eye = ctx.render_api.camera.eye;
        tracing::info!("orbit_eye {} {} {}", eye.x, eye.y, eye.z);
        ctx.request_close();
    }

    fn bare_frame(&mut self, ctx: &mut rinne::Ctx) {
        self.frames = self.frames.saturating_add(1);
        if ctx.input_frame.tick == 0 && self.frames < 180 {
            ctx.window.request_redraw();
            return;
        }
        tracing::info!("bare_yaw {}", ctx.input_frame.look_yaw);
        ctx.request_close();
    }

    fn walk_frame(&mut self, ctx: &mut rinne::Ctx) {
        self.frames = self.frames.saturating_add(1);
        if matches!(self.mode, Smoke::Pace) {
            walk::hold_forward(&mut ctx.input);
        } else {
            walk::hold_sprint(&mut ctx.input);
        }
        if self.walked < 120 && self.frames < 600 {
            ctx.window.request_redraw();
            return;
        }
        let (pos, speed) = walk::feet(ctx, self.player);
        tracing::info!("walk_feet {} {} {} {}", pos.x, pos.y, pos.z, speed);
        ctx.request_close();
    }
}

fn grab_and_release(window: &mut rinne::platform::Window) {
    struct Release<'a>(&'a mut rinne::platform::Window);
    impl Drop for Release<'_> {
        fn drop(&mut self) {
            self.0.set_cursor_captured(false);
        }
    }
    let release = Release(window);
    release.0.set_cursor_captured(true);
}

impl rinne::Game for TestGame {
    fn init(&mut self, ctx: &mut rinne::Ctx) -> Result<(), rinne::RinneError> {
        if let Some(input) = self.input.take() {
            ctx.input = input;
        }
        if let Some(tuning) = self.tuning.take() {
            ctx.tuning = tuning;
        }
        if matches!(self.mode, Smoke::Walk) {
            walk::hold_sprint(&mut ctx.input);
        } else if matches!(self.mode, Smoke::Pace) {
            walk::hold_forward(&mut ctx.input);
        }
        let scale = ctx.window.scale_factor();
        tracing::info!("scale_factor {scale}");
        let (w, h) = ctx.window.physical_size();
        tracing::info!("physical_size {w}x{h}");
        ctx.renderer.show_cube_on_plane(&mut ctx.frame)?;
        let (cube, player) = spawn_scene(ctx, !matches!(self.mode, Smoke::Bare))?;
        self.cube = Some(cube);
        self.player = Some(player);
        ctx.renderer.take_creations();
        if matches!(self.mode, Smoke::Surface) {
            self.surface_probe(ctx)?;
        }
        if matches!(self.mode, Smoke::Alloc) {
            self.alloc_probe(ctx)?;
        }
        Ok(())
    }

    fn fixed_update(&mut self, ctx: &mut rinne::Ctx) {
        if let Some(cube) = self.cube
            && let Ok(mut transform) = ctx.world.ecs.get::<&mut Transform>(cube)
        {
            let yaw = ctx.time.tick_dt * std::f32::consts::TAU;
            transform.rot = Quat::from_rotation_y(yaw) * transform.rot;
        }
        if let Some(player) = self.player {
            if matches!(self.mode, Smoke::Walk | Smoke::Pace) {
                let sprint = matches!(self.mode, Smoke::Walk);
                self.walked = walk::driven_step(ctx, player, CAPSULE_CENTER_Y, self.walked, sprint);
            } else {
                walk::step(ctx, player, CAPSULE_CENTER_Y);
            }
        }
    }

    fn update(&mut self, ctx: &mut rinne::Ctx) {
        if let Some(player) = self.player {
            if matches!(self.mode, Smoke::Debug) {
                walk::prepare_probe(ctx, player);
            }
            walk::record_frame(ctx, player);
        }
        match self.mode {
            Smoke::Stay => ctx.window.request_redraw(),
            Smoke::Close => ctx.request_close(),
            Smoke::Resize => self.resize_frame(ctx),
            Smoke::Surface => {}
            Smoke::Alloc => budget::frame(self, ctx),
            Smoke::Cursor => self.cursor_frame(ctx),
            Smoke::Look => self.look_frame(ctx),
            Smoke::Glue => self.glue_frame(ctx),
            Smoke::Orbit => self.orbit_frame(ctx),
            Smoke::Bare => self.bare_frame(ctx),
            Smoke::Walk | Smoke::Pace => self.walk_frame(ctx),
            Smoke::Reload => walk::reload_frame(ctx, &mut self.frames),
            Smoke::Debug => walk::overlay_probe(ctx, &mut self.frames),
            Smoke::Overlay => walk::overlay_frames(ctx, &mut self.frames),
            Smoke::Phases => walk::phases_frame(ctx, &mut self.frames),
        }
    }

    fn shutdown(&mut self, ctx: &mut rinne::Ctx) {
        let _ = ctx;
        tracing::info!("shutdown");
    }
}

fn spawn_scene(
    ctx: &mut rinne::Ctx,
    with_rig: bool,
) -> Result<(Entity, Entity), rinne::RinneError> {
    let floor_draw = ctx.frame.draws.as_slice()[0];
    let cube_draw = ctx.frame.draws.as_slice()[1];
    let floor = Transform {
        rot: Quat::IDENTITY,
        pos: Vec3::new(0.0, -0.025, 0.0),
        scale: Vec3::new(8.0, 0.05, 8.0),
    };
    let cube = Transform {
        rot: Quat::IDENTITY,
        pos: Vec3::new(2.0, 0.5, 0.0),
        scale: Vec3::ONE,
    };
    ctx.world.spawn((
        floor,
        GlobalTransform(affine(floor)),
        MeshRenderer {
            mesh: floor_draw.mesh,
            material: floor_draw.material,
            cast_shadow: false,
        },
        Static,
    ));
    let cube_entity = ctx.world.spawn((
        cube,
        PrevTransform(cube),
        GlobalTransform(affine(cube)),
        MeshRenderer {
            mesh: cube_draw.mesh,
            material: cube_draw.material,
            cast_shadow: false,
        },
    ));
    let capsule = spawn_capsule(ctx, cube_draw.material)?;
    let nose_pose = Transform {
        rot: Quat::IDENTITY,
        pos: Vec3::new(0.0, 0.15, -0.7),
        scale: Vec3::splat(0.12),
    };
    let nose = ctx.world.spawn((
        nose_pose,
        PrevTransform(nose_pose),
        GlobalTransform(affine(nose_pose)),
        MeshRenderer {
            mesh: cube_draw.mesh,
            material: cube_draw.material,
            cast_shadow: false,
        },
    ));
    ctx.world.set_parent(nose, Some(capsule));
    if with_rig {
        let mut rig = CameraRig::from_rotation(ctx.render_api.camera.rot);
        rig.target = Some(capsule);
        rig.tp.pivot_offset.y = 1.5 - CAPSULE_CENTER_Y;
        ctx.world.spawn((rig,));
    }
    Ok((cube_entity, capsule))
}

const CAPSULE_CENTER_Y: f32 = 0.9;

fn spawn_capsule(
    ctx: &mut rinne::Ctx,
    material: rinne::mem::Handle<rinne::render::Material>,
) -> Result<Entity, rinne::RinneError> {
    let mesh = ctx
        .renderer
        .upload_mesh(primitives::capsule(0.35, 1.1, 12))?;
    let pose = Transform {
        rot: Quat::IDENTITY,
        pos: Vec3::new(0.0, CAPSULE_CENTER_Y, 0.0),
        scale: Vec3::ONE,
    };
    Ok(ctx.world.spawn((
        pose,
        PrevTransform(pose),
        GlobalTransform(affine(pose)),
        MeshRenderer {
            mesh,
            material,
            cast_shadow: false,
        },
        Character::default(),
    )))
}

fn affine(transform: Transform) -> Affine3A {
    Affine3A::from_scale_rotation_translation(transform.scale, transform.rot, transform.pos)
}

/// Prints `err` and exits 1. Used before the subscriber exists.
fn fail(err: impl std::fmt::Display) -> ! {
    eprintln!("{err}");
    std::process::exit(1);
}

/// Installs the log subscriber on stderr. `RUST_LOG` overrides `log_filter`, the filter
/// from `rinne.ron`. An unset, empty or blank `RUST_LOG` uses `log_filter`; an invalid one
/// prints a message and uses it too. An empty, blank or invalid `log_filter` prints a
/// message and uses `info`. Color is on only when stderr is a terminal. Runs once, before any
/// other output, and builds each filter once.
fn init_logging(log_filter: &str) {
    let filter = match rust_log_directive() {
        Some(directive) => {
            tracing_subscriber::EnvFilter::try_new(&directive).unwrap_or_else(|err| {
                let fallback = config_filter(log_filter);
                eprintln!("RUST_LOG={directive:?} is invalid ({err}); using \"{fallback}\"");
                fallback
            })
        }
        None => config_filter(log_filter),
    };
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stderr()))
        .init();
}

fn rust_log_directive() -> Option<String> {
    std::env::var("RUST_LOG")
        .ok()
        .filter(|value| !value.trim().is_empty())
}

fn config_filter(log_filter: &str) -> tracing_subscriber::EnvFilter {
    let trimmed = log_filter.trim();
    if trimmed.is_empty() {
        eprintln!("log_filter is empty; using \"info\"");
        return tracing_subscriber::EnvFilter::new("info");
    }
    tracing_subscriber::EnvFilter::try_new(trimmed).unwrap_or_else(|err| {
        eprintln!("log_filter {trimmed:?} is invalid ({err}); using \"info\"");
        tracing_subscriber::EnvFilter::new("info")
    })
}
