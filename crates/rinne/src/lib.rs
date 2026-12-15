//! Rinne game engine.
//!
//! Placeholder library. No subsystems are implemented yet. Approved decisions
//! are in the repository's docs/decisions.md.

/// Returns the engine name.
///
/// The test game calls this so the workspace dependency is real before any
/// subsystem exists.
pub fn name() -> &'static str {
    "rinne"
}

#[cfg(test)]
mod tests {
    use super::name;

    #[test]
    fn name_is_rinne() {
        assert_eq!(name(), "rinne");
    }
}
