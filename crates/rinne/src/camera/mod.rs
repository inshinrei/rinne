use std::f32::consts::{PI, TAU};
use std::mem::size_of;

use glam::{Quat, Vec2, Vec3};

use crate::render::CameraView;
use crate::world::{
    Entity, GlobalTransform, Parent, PrevTransform, Static, Transform, World, interpolated,
};

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ThirdPersonParams {
    pub pivot_offset: Vec3,
    pub distance: f32,
    pub shoulder: f32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CameraRig {
    pub tp: ThirdPersonParams,
    pub target: Option<Entity>,
    pub yaw: f32,
    pub pitch: f32,
}

const LOOK_PER_PIXEL: f32 = 0.002;

pub const PITCH_LIMIT: f32 = 89.0_f32.to_radians();

const _: () = assert!(size_of::<CameraRig>() == 36);

impl CameraRig {
    pub fn new(yaw: f32, pitch: f32) -> Self {
        Self {
            tp: ThirdPersonParams {
                pivot_offset: Vec3::new(0.0, 1.5, 0.0),
                distance: 4.0,
                shoulder: 0.4,
            },
            target: None,
            yaw,
            pitch,
        }
    }

    pub fn from_rotation(rot: Quat) -> Self {
        let forward = rot * Vec3::NEG_Z;
        let pitch = forward.y.asin().clamp(-PITCH_LIMIT, PITCH_LIMIT);
        let yaw = (-forward.x).atan2(-forward.z);
        Self::new(yaw, pitch)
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

pub fn ensure(world: &mut World, view_rot: Quat) {
    if read_rig(world).is_some() {
        return;
    }
    world.spawn((CameraRig::from_rotation(view_rot),));
}

pub fn aim(world: &mut World, captured: bool, look: Vec2) -> (f32, f32) {
    let mut count = 0u32;
    let mut aimed = (0.0, 0.0);
    for rig in world.ecs.query_mut::<&mut CameraRig>() {
        count += 1;
        if count == 1 {
            rig.aim(captured, look);
            aimed = (rig.yaw, rig.pitch);
        }
    }
    debug_assert!(count <= 1);
    aimed
}

pub fn update_camera(world: &World, alpha: f32, out: &mut CameraView) {
    let Some(rig) = read_rig(world) else {
        return;
    };
    out.rot = rig.rotation();
    let Some(position) = rig
        .target
        .and_then(|target| target_position(world, target, alpha))
    else {
        return;
    };
    let forward = out.rot * Vec3::NEG_Z;
    let right = out.rot * Vec3::X;
    let pivot = position + rig.tp.pivot_offset;
    out.eye = pivot - forward * rig.tp.distance + right * rig.tp.shoulder;
}

fn read_rig(world: &World) -> Option<CameraRig> {
    let mut found = None;
    let mut count = 0u32;
    let mut query = world.ecs.query::<&CameraRig>();
    for rig in query.iter() {
        count += 1;
        if count == 1 {
            found = Some(*rig);
        }
    }
    debug_assert!(count <= 1);
    found
}

fn target_position(world: &World, entity: Entity, alpha: f32) -> Option<Vec3> {
    let ecs = &world.ecs;
    if !ecs.contains(entity) {
        return None;
    }
    let dynamic = !ecs.satisfies::<&Static>(entity);
    if dynamic && ecs.satisfies::<&Parent>(entity) {
        return global_translation(world, entity);
    }
    if dynamic && let Some(previous) = ecs.get::<&PrevTransform>(entity).ok().map(|prev| prev.0) {
        let current = ecs.get::<&Transform>(entity).ok()?;
        return Some(interpolated(&previous, &current, alpha).pos);
    }
    global_translation(world, entity).or_else(|| {
        ecs.get::<&Transform>(entity)
            .ok()
            .map(|transform| transform.pos)
    })
}

fn global_translation(world: &World, entity: Entity) -> Option<Vec3> {
    world
        .ecs
        .get::<&GlobalTransform>(entity)
        .ok()
        .map(|global| Vec3::from(global.0.translation))
}

#[cfg(test)]
mod tests;
