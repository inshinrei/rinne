use std::path::PathBuf;
use std::time::SystemTime;

use glam::Vec3;
use rinne::level::{GreyboxCache, LevelHandle, LoadError, load_level, parse_level, reload_level};
use rinne::render::RenderError;

pub(super) struct Session {
    path: Option<PathBuf>,
    seen: Option<SystemTime>,
    failed: Option<SystemTime>,
    cache: GreyboxCache,
    level: Option<LevelHandle>,
    error: Option<String>,
    watch: Option<rinne::assets::LevelWatch>,
}

impl Session {
    pub(super) fn new() -> Self {
        Self {
            path: None,
            seen: None,
            failed: None,
            cache: GreyboxCache::default(),
            level: None,
            error: None,
            watch: None,
        }
    }

    pub(super) fn boot(&mut self, ctx: &mut rinne::Ctx) -> Result<(), rinne::RinneError> {
        let Some(path) = chosen_path() else {
            return Ok(());
        };
        let text = std::fs::read_to_string(&path)
            .map_err(|err| rinne::RinneError::Level(format!("{}: {err}", path.display())))?;
        self.install(ctx, path, &text)
    }

    pub(super) fn poll(&mut self, ctx: &mut rinne::Ctx) {
        let changed = self
            .watch
            .as_mut()
            .is_some_and(|watch| !watch.poll_reload().is_empty());
        if changed {
            self.reload(ctx);
        }
    }

    pub(super) fn ui(&self, egui: &egui::Context) {
        rinne::level::show_error(egui, self.error.as_deref());
    }

    fn install(
        &mut self,
        ctx: &mut rinne::Ctx,
        path: PathBuf,
        text: &str,
    ) -> Result<(), rinne::RinneError> {
        let handle = load_new(ctx, &mut self.cache, text)?;
        apply_sun(ctx, text);
        self.seen = file_mtime(&path);
        self.watch = Some(rinne::assets::LevelWatch::open(&path));
        self.path = Some(path);
        self.failed = None;
        self.error = None;
        log_count(ctx, &handle);
        self.level = Some(handle);
        Ok(())
    }

    fn reload(&mut self, ctx: &mut rinne::Ctx) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let mtime = file_mtime(&path);
        if already_handled(self.seen, self.failed, mtime) {
            return;
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => self.swap(ctx, &text, mtime),
            Err(err) => self.note_failure(ctx, mtime, err.to_string()),
        }
    }

    fn swap(&mut self, ctx: &mut rinne::Ctx, text: &str, mtime: Option<SystemTime>) {
        match reload_into(ctx, &mut self.cache, self.level.as_mut(), text) {
            Ok(()) => {
                self.seen = mtime;
                self.failed = None;
                self.error = None;
                apply_sun(ctx, text);
                if let Some(level) = self.level.as_ref() {
                    log_count(ctx, level);
                }
            }
            Err(message) => self.note_failure(ctx, mtime, message),
        }
    }

    fn note_failure(&mut self, ctx: &mut rinne::Ctx, mtime: Option<SystemTime>, message: String) {
        self.failed = mtime;
        tracing::info!("level_error {message}");
        self.error = Some(message);
        ctx.show_debug_overlay();
    }
}

pub(super) fn keep_redrawing(ctx: &mut rinne::Ctx) {
    ctx.window.request_redraw();
}

fn load_new(
    ctx: &mut rinne::Ctx,
    cache: &mut GreyboxCache,
    text: &str,
) -> Result<LevelHandle, rinne::RinneError> {
    let rinne::Ctx {
        config,
        world,
        physics,
        renderer,
        ..
    } = ctx;
    load_level(text, &config.budgets, world, physics, cache, renderer).map_err(boot_fault)
}

fn reload_into(
    ctx: &mut rinne::Ctx,
    cache: &mut GreyboxCache,
    level: Option<&mut LevelHandle>,
    text: &str,
) -> Result<(), String> {
    let Some(level) = level else {
        return Err("level is not loaded".to_string());
    };
    let rinne::Ctx {
        config,
        world,
        physics,
        renderer,
        ..
    } = ctx;
    reload_level(
        text,
        &config.budgets,
        world,
        physics,
        cache,
        renderer,
        level,
    )
    .map_err(|err| err.to_string())
}

fn boot_fault(err: LoadError<RenderError>) -> rinne::RinneError {
    match err {
        LoadError::Level(err) => rinne::RinneError::Level(err.to_string()),
        LoadError::Host(err) => rinne::RinneError::Render(err),
    }
}

fn apply_sun(ctx: &mut rinne::Ctx, text: &str) {
    let Ok(desc) = parse_level(text) else {
        return;
    };
    ctx.render_api.sun.dir = Vec3::from(desc.sun.dir);
    ctx.render_api.sun.color = Vec3::from(desc.sun.color);
    ctx.render_api.sun.intensity = desc.sun.intensity;
}

fn log_count(ctx: &rinne::Ctx, level: &LevelHandle) {
    let children = match ctx.world.ecs.get::<&rinne::world::Children>(level.root) {
        Ok(kids) => kids.0.len(),
        Err(_) => 0,
    };
    let count = 1 + children;
    tracing::info!("level_entities {count}");
}

fn already_handled(
    seen: Option<SystemTime>,
    failed: Option<SystemTime>,
    mtime: Option<SystemTime>,
) -> bool {
    let Some(mtime) = mtime else {
        return false;
    };
    seen == Some(mtime) || failed == Some(mtime)
}

fn chosen_path() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("RINNE_LEVEL")
        && !value.is_empty()
    {
        return Some(PathBuf::from(value));
    }
    let path = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/levels/range.ron"
    ));
    path.is_file().then_some(path)
}

fn file_mtime(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

#[cfg(test)]
mod tests {
    use super::chosen_path;

    #[test]
    fn range_sun_matches_the_render_default() {
        let text = include_str!("../assets/levels/range.ron");
        let desc = rinne::level::parse_level(text).expect("range.ron");
        let sun = rinne::render::Sun::default();
        assert_eq!(glam::Vec3::from(desc.sun.dir), sun.dir);
        assert_eq!(glam::Vec3::from(desc.sun.color), sun.color);
        assert_eq!(desc.sun.intensity, sun.intensity);
        rinne::level::plan_level(&desc, &rinne::mem::MemBudgets::default()).expect("plan");
        if std::env::var("RINNE_LEVEL")
            .ok()
            .is_none_or(|value| value.is_empty())
        {
            let path = chosen_path().expect("range.ron");
            assert!(
                path.ends_with("assets/levels/range.ron"),
                "{}",
                path.display()
            );
        }
    }
}
