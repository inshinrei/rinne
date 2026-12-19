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
        self.pitch -= delta.y * LOOK_PER_PIXEL;
        self.pitch = self.pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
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
}
