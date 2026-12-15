use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct EngineConfig {
    pub version: u32,
    pub log_filter: String,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            version: VERSION,
            log_filter: "info".to_string(),
        }
    }
}

impl EngineConfig {
    pub fn load_or_create(path: &Path) -> Result<Self, ConfigError> {
        match load::<Self>(path) {
            Ok(config) if config.version == VERSION => Ok(config),
            Ok(config) => Err(ConfigError {
                path: path.to_path_buf(),
                line: None,
                col: None,
                kind: ConfigErrorKind::Version,
                msg: format!("expected version {VERSION}, found {}", config.version),
            }),
            Err(err) if err.kind == ConfigErrorKind::NotFound => {
                let config = Self::default();
                save(path, &config)?;
                Ok(config)
            }
            Err(err) => Err(err),
        }
    }
}

#[derive(Debug)]
pub struct ConfigError {
    pub path: PathBuf,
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

pub fn load<T: DeserializeOwned>(path: &Path) -> Result<T, ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|err| from_io(path, err))?;
    ron::from_str(&text).map_err(|err| from_spanned(path, err))
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<(), ConfigError> {
    let body = ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
        .map_err(|err| from_ron(path, err))?;
    let tmp = tmp_path(path);
    std::fs::write(&tmp, body).map_err(|err| from_io(path, err))?;
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
            std::fs::remove_file(path).map_err(|err| from_io(path, err))?;
            std::fs::rename(&tmp, path).map_err(|err| from_io(path, err))
        }
        Err(err) => Err(from_io(path, err)),
    }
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
