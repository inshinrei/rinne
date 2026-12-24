use std::f32::consts::{PI, TAU};
use std::mem::size_of;

use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::character::Character;
use crate::input::{Action, InputFrame};

pub(crate) mod tuning;

pub use tuning::TuningFile;

pub const TUNING_VERSION: u32 = 1;

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct MoveIntent {
    pub wish_dir: Vec3,
    pub wish_mag: f32,
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub crouch_pressed: bool,
    pub crouch_held: bool,
    pub sprint_held: bool,
    pub dash_pressed: bool,
    pub interact_pressed: bool,
    pub look_yaw: f32,
    pub look_pitch: f32,
}

impl MoveIntent {
    pub fn from_input(frame: &InputFrame) -> Self {
        let yaw = frame.look_yaw;
        let forward = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let planar = right * frame.move_axis.x + forward * frame.move_axis.y;
        let length = planar.length();
        let wish_dir = if length.is_finite() && length > 0.0 {
            planar / length
        } else {
            Vec3::ZERO
        };
        let wish_mag = if length.is_finite() {
            length.min(1.0)
        } else {
            0.0
        };
        Self {
            wish_dir,
            wish_mag,
            jump_pressed: frame.pressed.contains(Action::Jump),
            jump_held: frame.held.contains(Action::Jump),
            crouch_pressed: frame.pressed.contains(Action::Crouch),
            crouch_held: frame.held.contains(Action::Crouch),
            sprint_held: frame.held.contains(Action::Sprint),
            dash_pressed: frame.pressed.contains(Action::Dash),
            interact_pressed: frame.pressed.contains(Action::Interact),
            look_yaw: frame.look_yaw,
            look_pitch: frame.look_pitch,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct GroundTun {
    pub walk_speed: f32,
    pub sprint_speed: f32,
    pub accel: f32,
    pub friction: f32,
    pub stop_speed: f32,
    pub turn_rate: f32,
    pub sprint_cone: f32,
}

impl Default for GroundTun {
    fn default() -> Self {
        Self {
            walk_speed: 4.0,
            sprint_speed: 7.5,
            accel: 10.0,
            friction: 8.0,
            stop_speed: 1.5,
            turn_rate: 720.0,
            sprint_cone: 50.0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Tunables {
    pub version: u32,
    pub ground: GroundTun,
}

const _: () = assert!(size_of::<GroundTun>() == 28);
const _: () = assert!(size_of::<Tunables>() == 32);

impl Default for Tunables {
    fn default() -> Self {
        Self {
            version: TUNING_VERSION,
            ground: GroundTun::default(),
        }
    }
}

pub fn tick(character: &mut Character, intent: &MoveIntent, ground: &GroundTun, dt: f32) {
    if !dt.is_finite() || dt <= 0.0 {
        character.pos.y = 0.0;
        character.vel.y = 0.0;
        return;
    }
    let wish = planar_unit(intent.wish_dir);
    let wish_mag = if intent.wish_mag.is_finite() {
        intent.wish_mag.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if wish_mag > 0.0 && wish != Vec3::ZERO {
        character.facing = turn_toward(character.facing, wish, ground.turn_rate.to_radians() * dt);
    }
    if !character.facing.is_finite() || planar_unit(character.facing) == Vec3::ZERO {
        character.facing = Vec3::NEG_Z;
    }
    let sprint = intent.sprint_held
        && wish != Vec3::ZERO
        && character.facing.dot(wish) >= ground.sprint_cone.to_radians().cos();
    let base = if sprint {
        ground.sprint_speed
    } else {
        ground.walk_speed
    };
    let wishspeed = base * wish_mag;
    character.vel.y = 0.0;
    apply_friction(&mut character.vel, ground, dt);
    apply_accel(&mut character.vel, wish, wishspeed, ground.accel, dt);
    character.vel.y = 0.0;
    character.pos += character.vel * dt;
    character.pos.y = 0.0;
}

fn planar_unit(dir: Vec3) -> Vec3 {
    let flat = Vec3::new(dir.x, 0.0, dir.z);
    let len = flat.length();
    if len > 0.0 { flat / len } else { Vec3::ZERO }
}

fn turn_toward(facing: Vec3, wish: Vec3, max_step: f32) -> Vec3 {
    let current = yaw_of(facing);
    let delta = wrap_pi(yaw_of(wish) - current);
    facing_from_yaw(current + delta.clamp(-max_step, max_step))
}

fn yaw_of(dir: Vec3) -> f32 {
    (-dir.x).atan2(-dir.z)
}

fn facing_from_yaw(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}

fn wrap_pi(delta: f32) -> f32 {
    (delta + PI).rem_euclid(TAU) - PI
}

fn apply_friction(vel: &mut Vec3, ground: &GroundTun, dt: f32) {
    let speed = vel.length();
    if !speed.is_finite() || speed == 0.0 {
        vel.x = 0.0;
        vel.z = 0.0;
        return;
    }
    let drop = speed.max(ground.stop_speed) * ground.friction * dt;
    let scale = (speed - drop).max(0.0) / speed;
    vel.x *= scale;
    vel.z *= scale;
}

fn apply_accel(vel: &mut Vec3, wish_dir: Vec3, wishspeed: f32, accel: f32, dt: f32) {
    if wishspeed <= 0.0 || wish_dir == Vec3::ZERO {
        return;
    }
    let current = vel.x * wish_dir.x + vel.z * wish_dir.z;
    let cap = accel * wishspeed * dt;
    let add = (wishspeed - current).clamp(0.0, cap);
    vel.x += wish_dir.x * add;
    vel.z += wish_dir.z * add;
}

#[cfg(test)]
mod tests;
