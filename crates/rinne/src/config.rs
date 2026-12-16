//! Engine configuration: `EngineConfig` and the RON `load` and `save` helpers.
//!
//! Cold path. Everything here runs at startup or on an explicit save, so it may allocate.
//! Headless: this module does not import `render`, `audio` or `platform` (D35).

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::mem::MemBudgets;

/// The file version this build reads and writes. A file with another version is rejected.
pub const VERSION: u32 = 1;

/// Startup window. `size` is physical pixels. Each side must be in `1..=16_384`.
/// `vsync` defaults on. `fullscreen` defaults off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct WindowConfig {
    pub title: String,
    pub size: (u32, u32),
    #[serde(default = "default_vsync")]
    pub vsync: bool,
    #[serde(default)]
    pub fullscreen: bool,
}

// `bool`'s serde default is false. Vsync stays on when an old file omits the field.
fn default_vsync() -> bool {
    true
}

const MAX_WINDOW_SIDE: u32 = 16_384;

impl WindowConfig {
    pub(crate) fn check(&self) -> Result<(), (&'static str, u32)> {
        for value in [self.size.0, self.size.1] {
            if !(1..=MAX_WINDOW_SIDE).contains(&value) {
                return Err(("size", value));
            }
        }
        Ok(())
    }
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "rinne".to_string(),
            size: (1280, 720),
            vsync: default_vsync(),
            fullscreen: false,
        }
    }
}

/// The engine's startup settings. Missing fields take their `Default` value; unknown
/// fields are an error, so a typo never passes silently.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct EngineConfig {
    pub version: u32,
    /// A `tracing` filter directive. Checked by the game when it installs the subscriber.
    pub log_filter: String,
    pub window: WindowConfig,
    pub budgets: MemBudgets,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            version: VERSION,
            log_filter: "info".to_string(),
            window: WindowConfig::default(),
            budgets: MemBudgets::default(),
        }
    }
}

/// Config read by `EngineConfig::load_or_create`. `warning` is set only when the
/// file was missing and the directory refused the write. The caller prints it
/// and continues. Any other create failure is an error.
#[derive(Debug)]
pub struct LoadedConfig {
    pub config: EngineConfig,
    pub warning: Option<ConfigError>,
}

impl EngineConfig {
    /// Loads `path`. A missing file is created with the defaults. If the directory
    /// refuses that write, the defaults come back in `LoadedConfig::warning` and the
    /// file stays missing. A missing directory, a parse error, another `version`,
    /// a budget outside its range, or a window side outside `1..=16_384` is an
    /// error and leaves the path untouched.
    pub fn load_or_create(path: &Path) -> Result<LoadedConfig, ConfigError> {
        let text = match read_text(path) {
            Ok(text) => text,
            Err(err) if err.kind == ConfigErrorKind::NotFound => {
                return create_default(path);
            }
            Err(err) => return Err(err),
        };
        match parse::<Self>(path, &text) {
            Ok(config) if config.version == VERSION => {
                checked(path, config).map(|config| LoadedConfig {
                    config,
                    warning: None,
                })
            }
            Ok(config) => Err(version_error(path, config.version)),
            // A newer file may have fields this build does not know. Report its
            // version, not the first unknown field.
            Err(err) => match peek_version(&text) {
                Some(found) if found != VERSION => Err(version_error(path, found)),
                _ => Err(err),
            },
        }
    }
}

/// A load or save failure. `Display` is `path:line:col: msg` for a parse error and
/// `path: msg` otherwise.
#[derive(Debug)]
pub struct ConfigError {
    pub path: PathBuf,
    /// 1-based, for parse errors only.
    pub line: Option<usize>,
    pub col: Option<usize>,
    pub kind: ConfigErrorKind,
    pub msg: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigErrorKind {
    NotFound,
    Parse,
    Io,
    Version,
    Range,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.line, self.col) {
            (Some(line), Some(col)) if line > 0 => {
                write!(f, "{}:{line}:{col}: {}", self.path.display(), self.msg)
            }
            _ => write!(f, "{}: {}", self.path.display(), self.msg),
        }
    }
}

impl std::error::Error for ConfigError {}

/// Reads and parses a RON file. A missing file is `ConfigErrorKind::NotFound`.
pub fn load<T: DeserializeOwned>(path: &Path) -> Result<T, ConfigError> {
    parse(path, &read_text(path)?)
}

fn read_text(path: &Path) -> Result<String, ConfigError> {
    let mut text = std::fs::read_to_string(path).map_err(|err| from_io(path, err))?;
    // U+FEFF is a UTF-8 BOM. Left in place, ron reports a missing `(`.
    if text.starts_with('\u{feff}') {
        text.replace_range(..'\u{feff}'.len_utf8(), "");
    }
    Ok(text)
}

fn parse<T: DeserializeOwned>(path: &Path, text: &str) -> Result<T, ConfigError> {
    ron::from_str(text).map_err(|err| from_spanned(path, err))
}

fn peek_version(text: &str) -> Option<u32> {
    #[derive(Deserialize)]
    struct Header {
        version: u32,
    }
    ron::from_str::<Header>(text)
        .ok()
        .map(|header| header.version)
}

fn version_error(path: &Path, found: u32) -> ConfigError {
    ConfigError {
        path: path.to_path_buf(),
        line: None,
        col: None,
        kind: ConfigErrorKind::Version,
        msg: format!("expected version {VERSION}, found {found}"),
    }
}

pub(crate) fn range_fault(path: impl Into<PathBuf>, field: &str, value: u32) -> ConfigError {
    ConfigError {
        path: path.into(),
        line: None,
        col: None,
        kind: ConfigErrorKind::Range,
        msg: format!("{field}: {value} out of range"),
    }
}

fn checked(path: &Path, config: EngineConfig) -> Result<EngineConfig, ConfigError> {
    config
        .budgets
        .check()
        .map_err(|fault| range_fault(path, fault.field, fault.value))?;
    if let Err((field, value)) = config.window.check() {
        return Err(range_fault(path, field, value));
    }
    Ok(config)
}

/// Writes pretty RON to a unique tmp file beside `path`, then renames it over `path`.
pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<(), ConfigError> {
    let body = ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
        .map_err(|err| from_ron(path, err))?;
    persist(path, body).map_err(|err| from_io(path, err))
}

fn create_default(path: &Path) -> Result<LoadedConfig, ConfigError> {
    let config = checked(path, EngineConfig::default())?;
    let body = ron::ser::to_string_pretty(&config, ron::ser::PrettyConfig::default())
        .map_err(|err| from_ron(path, err))?;
    match persist(path, body) {
        Ok(()) => Ok(LoadedConfig {
            config,
            warning: None,
        }),
        Err(err) if soft_create_failure(&err) => {
            let mut warning = from_io(path, err);
            warning.msg = format!(
                "could not create the file ({}); using defaults",
                warning.msg
            );
            Ok(LoadedConfig {
                config,
                warning: Some(warning),
            })
        }
        Err(err) => Err(from_io(path, err)),
    }
}

fn soft_create_failure(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem
    )
}

fn persist(path: &Path, body: impl AsRef<[u8]>) -> Result<(), io::Error> {
    let tmp = tmp_path(path);
    let written = std::fs::write(&tmp, body).and_then(|()| std::fs::rename(&tmp, path));
    if let Err(err) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

fn tmp_path(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(format!(".{}.{n}.tmp", std::process::id()));
    PathBuf::from(tmp)
}

fn from_io(path: &Path, err: io::Error) -> ConfigError {
    let kind = if err.kind() == io::ErrorKind::NotFound {
        ConfigErrorKind::NotFound
    } else {
        ConfigErrorKind::Io
    };
    ConfigError {
        path: path.to_path_buf(),
        line: None,
        col: None,
        kind,
        msg: err.to_string(),
    }
}

fn from_spanned(path: &Path, err: ron::error::SpannedError) -> ConfigError {
    ConfigError {
        path: path.to_path_buf(),
        line: Some(err.span.start.line),
        col: Some(err.span.start.col),
        kind: ConfigErrorKind::Parse,
        msg: err.code.to_string(),
    }
}

fn from_ron(path: &Path, err: ron::Error) -> ConfigError {
    ConfigError {
        path: path.to_path_buf(),
        line: None,
        col: None,
        kind: ConfigErrorKind::Parse,
        msg: err.to_string(),
    }
}
