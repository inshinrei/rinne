use std::mem::{align_of, size_of};

use glam::Vec3;

use crate::physics::Queries;

use super::GroundParams;
use super::depen::overlapping;
use super::{Body, Motor};

pub const DEPEN_MAX: f32 = 0.10;
pub const STUCK_TICKS: u32 = 30;
pub const KILL_Y: f32 = -50.0;
const SAFE_PERIOD: f32 = 0.5;
const RING: usize = 8;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SafePositions {
    ring: [Vec3; RING],
    next: usize,
    timer: f32,
    len: u8,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Recover {
    pub safe: SafePositions,
    pub stuck: u32,
}

const _: () = assert!(size_of::<Vec3>() == 12);
const _: () = assert!(align_of::<Vec3>() == 4);
const _: () = assert!(size_of::<SafePositions>() == 112);
const _: () = assert!(align_of::<SafePositions>() == 8);
const _: () = assert!(size_of::<SafePositions>() == 12 * RING + size_of::<usize>() + 4 + 1 + 3);
const _: () = assert!(size_of::<Recover>() == 120);
const _: () = assert!(align_of::<Recover>() == 8);
const _: () = assert!(size_of::<Recover>() == size_of::<SafePositions>() + 4 + 4);

impl Default for SafePositions {
    fn default() -> Self {
        Self {
            ring: [Vec3::ZERO; RING],
            next: 0,
            timer: 0.0,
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
        Some(self.ring[index])
    }

    fn push(&mut self, pos: Vec3) {
        self.ring[self.next] = pos;
        self.next = (self.next + 1) % RING;
        self.len = self.len.saturating_add(1).min(RING as u8);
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
    let (pos, _) = Motor::depenetrate(q, body, pos, DEPEN_MAX);
    if overlapping(q, body, pos) {
        recover.stuck = recover.stuck.saturating_add(1);
        if recover.stuck >= STUCK_TICKS {
            let spawned = respawn(recover, pos, vel);
            recover.stuck = 0;
            return spawned;
        }
    } else {
        recover.stuck = 0;
    }
    recover.safe.timer += dt;
    if recover.safe.timer >= SAFE_PERIOD {
        recover.safe.timer = 0.0;
        let ground = Motor::probe_ground(q, body, &GroundParams::default(), pos);
        if ground.grounded && !overlapping(q, body, pos) {
            recover.safe.push(pos);
        }
    }
    (pos, vel)
}

fn respawn(recover: &mut Recover, pos: Vec3, vel: Vec3) -> (Vec3, Vec3) {
    match recover.safe.last() {
        Some(safe) => (safe, Vec3::ZERO),
        None => (pos, vel),
    }
}
