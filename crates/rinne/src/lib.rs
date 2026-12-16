//! Rinne game engine.
//!
//! One crate, one module per subsystem, in five layers (docs/engine.md D1). A
//! module may use the same or a lower layer; `tests/layers.rs` enforces that,
//! and keeps `world`, `physics`, `character`, `parkour`, and `config` free of
//! `render`, `audio`, and `platform` so the simulation runs headless.

// L0
pub mod config;
pub mod diag;
pub mod math;
pub mod mem;
pub mod platform;
pub mod time;

// L1
pub mod assets;
pub mod input;
pub mod world;

// L2
pub mod audio;
pub mod camera;
pub mod physics;
pub mod render;

// L3
pub mod animation;
pub mod character;
#[cfg(feature = "parkour")]
pub mod parkour;

// L4
pub mod app;
pub mod level;
pub mod tooling;
pub mod ui;

pub use app::{Ctx, Game, RinneError, run};

#[cfg(test)]
#[global_allocator]
static TEST_ALLOC: diag::CountingAlloc = diag::CountingAlloc;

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
