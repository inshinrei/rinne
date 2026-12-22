use std::mem::size_of;

use glam::Vec3;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Character {
    pub pos: Vec3,
    pub vel: Vec3,
    pub facing: Vec3,
}

const _: () = assert!(size_of::<Character>() == 36);

impl Default for Character {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            facing: Vec3::NEG_Z,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::mem::size_of;

    use glam::Vec3;

    use super::Character;

    #[test]
    fn size_is_36() {
        assert_eq!(size_of::<Character>(), 36);
    }

    #[test]
    fn default_stands_at_the_origin_facing_neg_z() {
        let character = Character::default();
        assert_eq!(character.pos, Vec3::ZERO);
        assert_eq!(character.vel, Vec3::ZERO);
        assert_eq!(character.facing, Vec3::NEG_Z);
    }
}
