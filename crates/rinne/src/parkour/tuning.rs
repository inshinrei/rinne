use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;

use super::{TUNING_VERSION, Tunables};
use crate::config::{self, ConfigError, ConfigErrorKind};

#[derive(Clone, Copy)]
pub(crate) struct FieldBound {
    pub name: &'static str,
    pub unit: &'static str,
    pub min: f32,
    pub max: f32,
}

pub(crate) const GROUND_FIELDS: [FieldBound; 7] = [
    FieldBound {
        name: "walk_speed",
        unit: " m/s",
        min: 0.0,
        max: 20.0,
    },
    FieldBound {
        name: "sprint_speed",
        unit: " m/s",
        min: 0.0,
        max: 30.0,
    },
    FieldBound {
        name: "accel",
        unit: " 1/s",
        min: 0.0,
        max: 40.0,
    },
    FieldBound {
        name: "friction",
        unit: " 1/s",
        min: 0.0,
        max: 40.0,
    },
    FieldBound {
        name: "stop_speed",
        unit: " m/s",
        min: 0.0,
        max: 10.0,
    },
    FieldBound {
        name: "turn_rate",
        unit: " deg/s",
        min: 0.0,
        max: 1440.0,
    },
    FieldBound {
        name: "sprint_cone",
        unit: " deg",
        min: 0.0,
        max: 180.0,
    },
];

#[derive(Debug)]
pub struct TuningFile {
    path: Option<PathBuf>,
    seen: Option<SystemTime>,
    failed: Option<SystemTime>,
    pub values: Tunables,
    error: Option<String>,
}

impl TuningFile {
    pub fn memory(values: Tunables) -> Self {
        Self {
            path: None,
            seen: None,
            failed: None,
            values,
            error: None,
        }
    }

    pub fn load_or_create(path: &Path) -> Result<Self, ConfigError> {
        match read_tunables(path) {
            Err(err) if err.kind == ConfigErrorKind::NotFound => {
                let values = Tunables::default();
                config::save(path, &values)?;
                Ok(Self::open(path, values))
            }
            Ok(values) => Ok(Self::open(path, values)),
            Err(err) => Err(err),
        }
    }

    pub fn save(&mut self) -> Result<(), ConfigError> {
        let Some(path) = self.path.clone() else {
            return Err(self.note(memory_fault()));
        };
        if let Err(err) = config::save(&path, &self.values) {
            return Err(self.note(err));
        }
        self.failed = None;
        self.error = None;
        self.seen = mtime(&path);
        Ok(())
    }

    pub fn reload(&mut self) -> Result<(), ConfigError> {
        let Some(path) = self.path.clone() else {
            return Err(self.note(memory_fault()));
        };
        let values = match read_tunables(&path) {
            Ok(values) => values,
            Err(err) => return Err(self.note(err)),
        };
        self.values = values;
        self.failed = None;
        self.error = None;
        self.seen = mtime(&path);
        Ok(())
    }

    pub fn reset_defaults(&mut self) {
        self.values = Tunables::default();
        self.error = None;
    }

    pub(crate) fn error_str(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn poll(&mut self) -> bool {
        let Some(path) = self.path.as_deref() else {
            return false;
        };
        let Some(mtime) = mtime(path) else {
            return false;
        };
        if self.seen == Some(mtime) || self.failed == Some(mtime) {
            return false;
        }
        match read_tunables(path) {
            Ok(values) => {
                self.values = values;
                self.seen = Some(mtime);
                self.failed = None;
                self.error = None;
                true
            }
            Err(err) => {
                tracing::warn!("{err}");
                self.failed = Some(mtime);
                false
            }
        }
    }

    fn open(path: &Path, values: Tunables) -> Self {
        Self {
            path: Some(path.to_path_buf()),
            seen: mtime(path),
            failed: None,
            values,
            error: None,
        }
    }

    fn note(&mut self, err: ConfigError) -> ConfigError {
        self.error = Some(err.msg.clone());
        err
    }
}

fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path)
        .ok()
        .and_then(|meta| meta.modified().ok())
}

fn read_tunables(path: &Path) -> Result<Tunables, ConfigError> {
    match config::load::<Tunables>(path) {
        Ok(values) if values.version == TUNING_VERSION => check(path, values),
        Ok(values) => Err(version_fault(path, values.version)),
        Err(err) => match peeked_version(path) {
            Some(found) if found != TUNING_VERSION => Err(version_fault(path, found)),
            _ => Err(err),
        },
    }
}

fn check(path: &Path, values: Tunables) -> Result<Tunables, ConfigError> {
    let ground = values.ground;
    let samples = [
        ground.walk_speed,
        ground.sprint_speed,
        ground.accel,
        ground.friction,
        ground.stop_speed,
        ground.turn_rate,
        ground.sprint_cone,
    ];
    for (bound, value) in GROUND_FIELDS.iter().zip(samples) {
        if value.is_finite() && (bound.min..=bound.max).contains(&value) {
            continue;
        }
        return Err(range_fault(path, bound.name, value));
    }
    Ok(values)
}

fn range_fault(path: &Path, field: &str, value: f32) -> ConfigError {
    ConfigError {
        path: path.to_path_buf(),
        line: None,
        col: None,
        kind: ConfigErrorKind::Range,
        msg: format!("{field}: {value} out of range"),
    }
}

fn version_fault(path: &Path, found: u32) -> ConfigError {
    ConfigError {
        path: path.to_path_buf(),
        line: None,
        col: None,
        kind: ConfigErrorKind::Version,
        msg: format!("expected version {TUNING_VERSION}, found {found}"),
    }
}

fn peeked_version(path: &Path) -> Option<u32> {
    #[derive(Deserialize)]
    struct Header {
        version: u32,
    }
    let mut text = std::fs::read_to_string(path).ok()?;
    if text.starts_with('\u{feff}') {
        text.replace_range(..'\u{feff}'.len_utf8(), "");
    }
    ron::from_str::<Header>(&text)
        .ok()
        .map(|header| header.version)
}

fn memory_fault() -> ConfigError {
    ConfigError {
        path: PathBuf::from("tuning"),
        line: None,
        col: None,
        kind: ConfigErrorKind::Io,
        msg: "tuning has no file".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use glam::Vec3;

    use super::TuningFile;
    use crate::character::Character;
    use crate::config::{self, ConfigErrorKind};
    use crate::diag::{NoAllocGuard, testing};
    use crate::parkour::{GroundTun, MoveIntent, Tunables, tick};

    fn scratch(name: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("rinne-r032-{name}-{n}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("tuning.ron")
    }

    fn rewrite(path: &Path, values: &Tunables) {
        let before = std::fs::metadata(path)
            .ok()
            .and_then(|meta| meta.modified().ok());
        config::save(path, values).unwrap();
        let after = std::fs::metadata(path).unwrap().modified().unwrap();
        if before == Some(after) {
            std::thread::sleep(std::time::Duration::from_millis(20));
            config::save(path, values).unwrap();
        }
    }

    fn horizontal(character: &Character) -> f32 {
        Vec3::new(character.vel.x, 0.0, character.vel.z).length()
    }

    #[test]
    fn missing_file_is_created_with_the_defaults() {
        let path = scratch("missing");
        assert!(!path.exists());
        let file = TuningFile::load_or_create(&path).unwrap();
        assert!(path.is_file());
        assert_eq!(file.values.version, 1);
        assert_eq!(file.values.ground.walk_speed, 4.0);
    }

    #[test]
    fn save_then_load_keeps_walk_speed() {
        let path = scratch("roundtrip");
        let mut file = TuningFile::load_or_create(&path).unwrap();
        file.values.ground.walk_speed = 6.5;
        file.save().unwrap();
        let loaded = TuningFile::load_or_create(&path).unwrap();
        assert_eq!(loaded.values.ground.walk_speed, 6.5);
        assert_eq!(loaded.values.version, 1);
    }

    #[test]
    fn hot_poll_raises_walk_speed_and_the_next_tick_allocates_nothing() {
        let path = scratch("hot");
        let mut file = TuningFile::load_or_create(&path).unwrap();
        let mut edited = Tunables::default();
        edited.ground.walk_speed = 8.0;
        rewrite(&path, &edited);
        assert!(file.poll());
        assert_eq!(file.values.ground.walk_speed, 8.0);
        let intent = MoveIntent {
            wish_dir: Vec3::NEG_Z,
            wish_mag: 1.0,
            ..MoveIntent::default()
        };
        let dt = 1.0 / 120.0;
        let ground = file.values.ground;
        let mut fast = Character::default();
        let mut slow = Character::default();
        {
            let _guard = NoAllocGuard::new("tuned tick");
            tick(&mut fast, &intent, &ground, dt);
            tick(&mut slow, &intent, &GroundTun::default(), dt);
        }
        assert!(horizontal(&fast) > horizontal(&slow));
    }

    #[test]
    fn an_unchanged_poll_allocates_nothing() {
        let path = scratch("quiet");
        let mut file = TuningFile::load_or_create(&path).unwrap();
        testing::assert_zero_alloc("tuning poll", 1, 4, || {
            assert!(!file.poll());
        });
    }

    #[test]
    fn memory_poll_allocates_nothing_and_save_fails() {
        let mut file = TuningFile::memory(Tunables::default());
        {
            let _guard = NoAllocGuard::new("memory poll");
            assert!(!file.poll());
        }
        let err = file.save().unwrap_err();
        assert_eq!(err.kind, ConfigErrorKind::Io);
        assert!(file.error_str().is_some());
    }

    #[test]
    fn a_bad_version_with_an_unknown_field_is_version() {
        let path = scratch("version");
        std::fs::write(&path, "(version: 2, surprise: 1)\n").unwrap();
        let err = TuningFile::load_or_create(&path).unwrap_err();
        assert_eq!(err.kind, ConfigErrorKind::Version);
        assert_ne!(err.kind, ConfigErrorKind::Parse);
        assert!(err.msg.contains("found 2"), "{err}");
    }

    #[test]
    fn a_later_version_with_known_fields_is_version() {
        let path = scratch("version-known");
        std::fs::write(&path, "(version: 2, ground: (walk_speed: 6.0))\n").unwrap();
        let err = TuningFile::load_or_create(&path).unwrap_err();
        assert_eq!(err.kind, ConfigErrorKind::Version);
        assert_eq!(err.msg, "expected version 1, found 2");
    }

    #[test]
    fn an_unknown_field_on_version_1_is_parse() {
        let path = scratch("unknown");
        std::fs::write(&path, "(version: 1, surprise: 1)\n").unwrap();
        let err = TuningFile::load_or_create(&path).unwrap_err();
        assert_eq!(err.kind, ConfigErrorKind::Parse);
    }

    #[test]
    fn range_and_nan_keep_the_previous_walk_speed() {
        let _guard = warn_lock();
        let path = scratch("range");
        let mut file = TuningFile::load_or_create(&path).unwrap();
        let mut high = Tunables::default();
        high.ground.walk_speed = 21.0;
        rewrite(&path, &high);
        assert!(!file.poll());
        assert_eq!(file.values.ground.walk_speed, 4.0);
        assert!(!file.poll());
        assert_eq!(file.values.ground.walk_speed, 4.0);
        let err = TuningFile::load_or_create(&path).unwrap_err();
        assert_eq!(err.kind, ConfigErrorKind::Range);
        assert_eq!(err.line, None);
        assert_eq!(err.col, None);
        assert_eq!(err.msg, "walk_speed: 21 out of range");

        let mut nan = Tunables::default();
        nan.ground.walk_speed = f32::NAN;
        rewrite(&path, &nan);
        assert!(!file.poll());
        assert_eq!(file.values.ground.walk_speed, 4.0);
        let err = TuningFile::load_or_create(&path).unwrap_err();
        assert_eq!(err.kind, ConfigErrorKind::Range);
        assert_eq!(err.msg, "walk_speed: NaN out of range");
    }

    #[test]
    fn a_bad_file_warns_once_for_that_mtime() {
        let _guard = warn_lock();
        let path = scratch("warn-once");
        let mut file = TuningFile::load_or_create(&path).unwrap();
        replace(&path, "(version: 2, ground: (walk_speed: 6.0))\n");
        let count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let warns = Warns(std::sync::Arc::clone(&count));
        tracing::subscriber::with_default(warns, || {
            tracing::callsite::rebuild_interest_cache();
            assert!(!file.poll());
            assert!(!file.poll());
            assert_eq!(count.load(Ordering::SeqCst), 1);
        });
        assert_eq!(file.values.ground.walk_speed, 4.0);
    }

    fn replace(path: &Path, body: &str) {
        let before = std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok();
        std::fs::write(path, body).unwrap();
        let after = std::fs::metadata(path).unwrap().modified().unwrap();
        if before == Some(after) {
            std::thread::sleep(std::time::Duration::from_millis(20));
            std::fs::write(path, body).unwrap();
        }
    }

    /// The warn callsite is process-global, so bad polls run one test at a time.
    fn warn_lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|err| err.into_inner())
    }

    struct Warns(std::sync::Arc<std::sync::atomic::AtomicU32>);

    impl tracing::Subscriber for Warns {
        fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
            true
        }

        fn max_level_hint(&self) -> Option<tracing::level_filters::LevelFilter> {
            Some(tracing::level_filters::LevelFilter::TRACE)
        }

        fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
            tracing::span::Id::from_u64(1)
        }

        fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

        fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

        fn event(&self, event: &tracing::Event<'_>) {
            let meta = event.metadata();
            if *meta.level() == tracing::Level::WARN && meta.target() == "rinne::parkour::tuning" {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }

        fn enter(&self, _: &tracing::span::Id) {}

        fn exit(&self, _: &tracing::span::Id) {}
    }
}
