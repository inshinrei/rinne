use std::f32::consts::{PI, TAU};
use std::mem::size_of;

use glam::{Quat, Vec2, Vec3};

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CameraRig {
    pub yaw: f32,
    pub pitch: f32,
}

const LOOK_PER_PIXEL: f32 = 0.002;

pub const PITCH_LIMIT: f32 = 89.0_f32.to_radians();

const _: () = assert!(size_of::<CameraRig>() == 8);

impl CameraRig {
    pub fn from_rotation(rot: Quat) -> Self {
        let forward = rot * Vec3::NEG_Z;
        let pitch = forward.y.asin().clamp(-PITCH_LIMIT, PITCH_LIMIT);
        let yaw = (-forward.x).atan2(-forward.z);
        Self { yaw, pitch }
    }

    pub fn rotation(self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch)
    }

    pub fn apply_look(&mut self, delta: Vec2) {
        self.yaw -= delta.x * LOOK_PER_PIXEL;
        self.yaw = (self.yaw + PI).rem_euclid(TAU) - PI;
        self.pitch -= delta.y * LOOK_PER_PIXEL;
        self.pitch = self.pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    pub(crate) fn aim(&mut self, captured: bool, look: Vec2) -> Quat {
        if captured {
            self.apply_look(look);
        }
        self.rotation()
    }
}

#[cfg(test)]
mod tests {
    use super::{CameraRig, PITCH_LIMIT};
    use crate::diag::{AllocTag, NoAllocGuard, thread_stats};
    use crate::render::CameraView;
    use glam::{Vec2, Vec3};

    #[test]
    fn yaw_zero_pitch_zero_looks_down_neg_z() {
        let rig = CameraRig {
            yaw: 0.0,
            pitch: 0.0,
        };
        assert_eq!(rig.rotation() * Vec3::NEG_Z, Vec3::NEG_Z);
    }

    #[test]
    fn mouse_right_looks_right_and_mouse_down_looks_down() {
        let ahead = Vec3::NEG_Z;
        let right = ahead.cross(Vec3::Y);
        let mut rig = CameraRig {
            yaw: 0.0,
            pitch: 0.0,
        };
        rig.apply_look(Vec2::new(1.0, 0.0));
        let turned = rig.rotation() * Vec3::NEG_Z;
        assert!(turned.dot(right) > 0.0, "{turned:?} {right:?}");
        assert!((turned.x - 0.002_f32.sin()).abs() < 1.0e-6, "{turned:?}");

        let mut rig = CameraRig {
            yaw: 0.0,
            pitch: 0.0,
        };
        rig.apply_look(Vec2::new(0.0, 1.0));
        let dipped = rig.rotation() * Vec3::NEG_Z;
        assert!(dipped.y < 0.0, "{dipped:?}");
        assert!((dipped.y + 0.002_f32.sin()).abs() < 1.0e-6, "{dipped:?}");
    }

    #[test]
    fn pitch_clamps_at_the_limit_and_stays_there() {
        let mut rig = CameraRig {
            yaw: 0.0,
            pitch: 0.0,
        };
        rig.apply_look(Vec2::new(0.0, -1.0e6));
        assert_eq!(rig.pitch, PITCH_LIMIT);
        rig.apply_look(Vec2::new(0.0, -1.0));
        assert_eq!(rig.pitch, PITCH_LIMIT);
        rig.apply_look(Vec2::new(0.0, 1.0e6));
        assert_eq!(rig.pitch, -PITCH_LIMIT);
        rig.apply_look(Vec2::new(0.0, 1.0));
        assert_eq!(rig.pitch, -PITCH_LIMIT);
    }

    #[test]
    fn from_rotation_round_trips_the_default_view_forward() {
        let rot = CameraView::default().rot;
        let forward = rot * Vec3::NEG_Z;
        let back = CameraRig::from_rotation(rot).rotation() * Vec3::NEG_Z;
        assert!((back - forward).length() < 1.0e-4, "{back:?} {forward:?}");
    }

    #[test]
    fn apply_look_of_a_few_thousand_pixels_allocates_nothing() {
        let before = thread_stats(AllocTag::Ours);
        let _probe = Vec::<u8>::with_capacity(8);
        let after = thread_stats(AllocTag::Ours);
        assert!(
            after.allocs > before.allocs,
            "CountingAlloc is not installed for this test"
        );

        let mut rig = CameraRig {
            yaw: 0.0,
            pitch: 0.0,
        };
        let _guard = NoAllocGuard::new("apply_look");
        rig.apply_look(Vec2::new(3000.0, 4000.0));
        assert!(rig.yaw.is_finite());
        assert_eq!(rig.pitch, -PITCH_LIMIT);
    }

    fn signed_step(before: f32, after: f32) -> f32 {
        (after - before + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI
    }

    fn yaw_after_a_million(pixels: f32) -> (f32, f32) {
        let mut rig = CameraRig {
            yaw: 0.0,
            pitch: 0.0,
        };
        for _ in 0..1_000_000 {
            rig.apply_look(Vec2::new(pixels, 0.0));
        }
        assert!(
            (-std::f32::consts::PI..std::f32::consts::PI).contains(&rig.yaw),
            "{}",
            rig.yaw
        );
        let before = rig.yaw;
        rig.apply_look(Vec2::new(pixels, 0.0));
        (before, rig.yaw)
    }

    #[test]
    fn one_pixel_still_steps_after_a_million_pixels() {
        let mut still = CameraRig {
            yaw: 0.0,
            pitch: 0.0,
        };
        still.apply_look(Vec2::ZERO);
        assert_eq!(still.yaw, 0.0);
        assert_eq!(still.pitch, 0.0);

        let (before, after) = yaw_after_a_million(1.0);
        let right = signed_step(before, after);
        assert!((right + 0.002).abs() < 1.0e-5, "{right}");

        let (before, after) = yaw_after_a_million(-1.0);
        let left = signed_step(before, after);
        assert!((left - 0.002).abs() < 1.0e-5, "{left}");
    }

    #[test]
    fn aim_turns_only_while_captured_and_returns_that_rotation() {
        let mut free = CameraRig {
            yaw: 0.0,
            pitch: 0.0,
        };
        let stayed = free.aim(false, Vec2::new(1.0, 1.0));
        assert_eq!(free.yaw, 0.0);
        assert_eq!(free.pitch, 0.0);
        assert_eq!(stayed * Vec3::NEG_Z, Vec3::NEG_Z);

        let mut held = CameraRig {
            yaw: 0.0,
            pitch: 0.0,
        };
        let turned = held.aim(true, Vec2::new(1.0, 0.0));
        assert!((held.yaw + 0.002).abs() < 1.0e-6, "{}", held.yaw);
        assert_eq!(held.pitch, 0.0);
        let forward = turned * Vec3::NEG_Z;
        assert!((forward.x - 0.002_f32.sin()).abs() < 1.0e-6, "{forward:?}");
        assert_eq!(turned, held.rotation());
    }
}
