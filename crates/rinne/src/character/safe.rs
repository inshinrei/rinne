use std::mem::{align_of, size_of};

use glam::Vec3;

use crate::physics::Queries;

use super::GroundParams;
use super::{Body, Motor};

pub const DEPEN_MAX: f32 = 0.10;
pub const STUCK_TICKS: u32 = 30;
pub const KILL_Y: f32 = -50.0;
const SAFE_PERIOD: f32 = 0.5;
const RING: u8 = 8;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SafePositions {
    ring: [Vec3; 8],
    timer: f32,
    next: u8,
    len: u8,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Recover {
    pub safe: SafePositions,
    pub stuck: u32,
}

const _: () = assert!(size_of::<Vec3>() == 12);
const _: () = assert!(align_of::<Vec3>() == 4);
const _: () = assert!(size_of::<SafePositions>() == 104);
const _: () = assert!(align_of::<SafePositions>() == 4);
const _: () = assert!(size_of::<SafePositions>() == 12 * 8 + 4 + 1 + 1 + 2);
const _: () = assert!(size_of::<Recover>() == 108);
const _: () = assert!(align_of::<Recover>() == 4);
const _: () = assert!(size_of::<Recover>() == size_of::<SafePositions>() + 4);

impl Default for SafePositions {
    fn default() -> Self {
        Self {
            ring: [Vec3::ZERO; 8],
            timer: 0.0,
            next: 0,
            len: 0,
        }
    }
}

impl SafePositions {
    pub fn last(self) -> Option<Vec3> {
        if self.len == 0 {
            return None;
        }
        let index = if self.next == 0 {
            RING - 1
        } else {
            self.next - 1
        };
        Some(self.ring[index as usize])
    }

    pub(super) fn push(&mut self, pos: Vec3) {
        self.ring[self.next as usize] = pos;
        self.next = (self.next + 1) % RING;
        self.len = self.len.saturating_add(1).min(RING);
    }
}

pub fn tick_recover(
    q: &mut Queries<'_>,
    body: &Body,
    recover: &mut Recover,
    pos: Vec3,
    vel: Vec3,
    dt: f32,
    reset: bool,
) -> (Vec3, Vec3) {
    if reset || (pos.is_finite() && pos.y < KILL_Y) {
        return respawn(recover, pos, vel);
    }
    if !dt.is_finite() || dt < 0.0 {
        return (pos, vel);
    }
    let (pos, _, overlapping) = Motor::depenetrate_checked(q, body, pos, DEPEN_MAX);
    if overlapping {
        recover.stuck = recover.stuck.saturating_add(1);
        if recover.stuck >= STUCK_TICKS {
            return respawn(recover, pos, vel);
        }
    } else {
        recover.stuck = 0;
    }
    recover.safe.timer += dt;
    if recover.safe.timer >= SAFE_PERIOD {
        recover.safe.timer = 0.0;
        let ground = Motor::probe_ground(q, body, &GroundParams::default(), pos);
        if ground.grounded && !overlapping {
            recover.safe.push(pos);
        }
    }
    (pos, vel)
}

fn respawn(recover: &mut Recover, pos: Vec3, vel: Vec3) -> (Vec3, Vec3) {
    recover.stuck = 0;
    match recover.safe.last() {
        Some(safe) => (safe, Vec3::ZERO),
        None => (pos, vel),
    }
}
