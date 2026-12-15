pub mod animation;
pub mod app;
pub mod assets;
pub mod audio;
pub mod camera;
pub mod character;
pub mod config;
pub mod diag;
pub mod input;
pub mod level;
pub mod math;
pub mod mem;
pub mod parkour;
pub mod physics;
pub mod platform;
pub mod render;
pub mod time;
pub mod tooling;
pub mod ui;
pub mod world;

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
