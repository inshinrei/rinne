use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LevelError {
    pub path: String,
    pub kind: LevelErrorKind,
    detail: String,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum LevelErrorKind {
    Parse,
    Version,
    Range,
    Material,
    Spawn,
    Budget,
}

impl LevelError {
    pub(crate) fn new(
        path: impl Into<String>,
        kind: LevelErrorKind,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into(),
            kind,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for LevelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.detail)
    }
}

impl std::error::Error for LevelError {}
