use super::{CameraRig, PITCH_LIMIT, aim, ensure, update_camera};
use crate::diag::{AllocTag, NoAllocGuard, thread_stats};
use crate::mem::MemBudgets;
use crate::render::CameraView;
use crate::world::{Entity, GlobalTransform, Parent, PrevTransform, Static, Transform, World};
use glam::{Affine3A, Quat, Vec2, Vec3};

fn open_world() -> World {
    let budgets = MemBudgets {
        max_entities: 32,
        ..MemBudgets::default()
    };
    World::with_capacity(&budgets)
}

fn pose(pos: Vec3) -> Transform {
    Transform {
        rot: Quat::IDENTITY,
        pos,
        scale: Vec3::ONE,
    }
}

fn spawn_static(world: &mut World, pos: Vec3) -> Entity {
    world.spawn((pose(pos), Static))
}

fn spawn_rig(world: &mut World, yaw: f32, pitch: f32, target: Option<Entity>) -> Entity {
    let mut rig = CameraRig::new(yaw, pitch);
    rig.target = target;
    world.spawn((rig,))
}

fn arm(eye: Vec3, pivot: Vec3, forward: Vec3, distance: f32, shoulder: f32) {
    let offset = pivot - eye;
    assert!(
        (offset.dot(forward) - distance).abs() < 1.0e-4,
        "{offset:?} {forward:?}"
    );
    assert!(
        (offset.length() - distance.hypot(shoulder)).abs() < 1.0e-4,
        "{}",
        offset.length()
    );
}

#[test]
fn yaw_zero_pitch_zero_looks_down_neg_z() {
    let rig = CameraRig::new(0.0, 0.0);
    assert_eq!(rig.rotation() * Vec3::NEG_Z, Vec3::NEG_Z);
}

#[test]
fn mouse_right_looks_right_and_mouse_down_looks_down() {
    let ahead = Vec3::NEG_Z;
    let right = ahead.cross(Vec3::Y);
    let mut rig = CameraRig::new(0.0, 0.0);
    rig.apply_look(Vec2::new(1.0, 0.0));
    let turned = rig.rotation() * Vec3::NEG_Z;
    assert!(turned.dot(right) > 0.0, "{turned:?} {right:?}");
    assert!((turned.x - 0.002_f32.sin()).abs() < 1.0e-6, "{turned:?}");

    let mut rig = CameraRig::new(0.0, 0.0);
    rig.apply_look(Vec2::new(0.0, 1.0));
    let dipped = rig.rotation() * Vec3::NEG_Z;
    assert!(dipped.y < 0.0, "{dipped:?}");
    assert!((dipped.y + 0.002_f32.sin()).abs() < 1.0e-6, "{dipped:?}");
}

#[test]
fn pitch_clamps_at_the_limit_and_stays_there() {
    let mut rig = CameraRig::new(0.0, 0.0);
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

    let mut rig = CameraRig::new(0.0, 0.0);
    let _guard = NoAllocGuard::new("apply_look");
    rig.apply_look(Vec2::new(3000.0, 4000.0));
    assert!(rig.yaw.is_finite());
    assert_eq!(rig.pitch, -PITCH_LIMIT);
}

fn signed_step(before: f32, after: f32) -> f32 {
    (after - before + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn yaw_after_a_million(pixels: f32) -> (f32, f32) {
    let mut rig = CameraRig::new(0.0, 0.0);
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
    let mut still = CameraRig::new(0.0, 0.0);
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
    let mut free = CameraRig::new(0.0, 0.0);
    let stayed = free.aim(false, Vec2::new(1.0, 1.0));
    assert_eq!(free.yaw, 0.0);
    assert_eq!(free.pitch, 0.0);
    assert_eq!(stayed * Vec3::NEG_Z, Vec3::NEG_Z);

    let mut held = CameraRig::new(0.0, 0.0);
    let turned = held.aim(true, Vec2::new(1.0, 0.0));
    assert!((held.yaw + 0.002).abs() < 1.0e-6, "{}", held.yaw);
    assert_eq!(held.pitch, 0.0);
    let forward = turned * Vec3::NEG_Z;
    assert!((forward.x - 0.002_f32.sin()).abs() < 1.0e-6, "{forward:?}");
    assert_eq!(turned, held.rotation());
}

#[test]
fn defaults_at_yaw_zero_put_the_eye_behind_the_target() {
    let mut world = open_world();
    let target = spawn_static(&mut world, Vec3::ZERO);
    spawn_rig(&mut world, 0.0, 0.0, Some(target));
    let mut out = CameraView::default();
    update_camera(&world, 0.0, &mut out);
    assert_eq!(out.eye, Vec3::new(0.4, 1.5, 4.0));
    assert_eq!(out.rot * Vec3::NEG_Z, Vec3::NEG_Z);
}

#[test]
fn yaw_half_pi_puts_the_eye_on_positive_x() {
    let mut world = open_world();
    let target = spawn_static(&mut world, Vec3::ZERO);
    spawn_rig(&mut world, std::f32::consts::FRAC_PI_2, 0.0, Some(target));
    let mut out = CameraView::default();
    update_camera(&world, 0.0, &mut out);
    let rot = CameraRig::new(std::f32::consts::FRAC_PI_2, 0.0).rotation();
    let expect = Vec3::new(0.0, 1.5, 0.0) - rot * Vec3::NEG_Z * 4.0 + rot * Vec3::X * 0.4;
    assert_eq!(out.eye, expect);
    let miss = expect - Vec3::new(4.0, 1.5, -0.4);
    assert!(miss.length() < 1.0e-5, "{expect:?} {miss:?}");
}

#[test]
fn a_second_yaw_moves_the_eye_and_leaves_the_target() {
    let mut world = open_world();
    let target = spawn_static(&mut world, Vec3::ZERO);
    let rig = spawn_rig(&mut world, 0.0, 0.0, Some(target));
    let mut out = CameraView::default();
    update_camera(&world, 0.0, &mut out);
    let first = out.eye;
    world.ecs.get::<&mut CameraRig>(rig).expect("rig").yaw = std::f32::consts::FRAC_PI_2;
    update_camera(&world, 0.0, &mut out);
    let second = out.eye;
    assert_ne!(first, second);
    assert_eq!(
        world.ecs.get::<&Transform>(target).expect("target").pos,
        Vec3::ZERO
    );
    let pivot = Vec3::new(0.0, 1.5, 0.0);
    arm(first, pivot, Vec3::NEG_Z, 4.0, 0.4);
    let turned = CameraRig::new(std::f32::consts::FRAC_PI_2, 0.0).rotation() * Vec3::NEG_Z;
    arm(second, pivot, turned, 4.0, 0.4);
}

#[test]
fn a_missing_target_leaves_the_eye_and_writes_rot() {
    let mut world = open_world();
    spawn_rig(&mut world, 0.4, 0.0, None);
    let eye = Vec3::new(9.0, 8.0, 7.0);
    let mut out = CameraView {
        eye,
        rot: Quat::IDENTITY,
        ..CameraView::default()
    };
    update_camera(&world, 0.0, &mut out);
    assert_eq!(out.eye, eye);
    assert_eq!(out.rot, CameraRig::new(0.4, 0.0).rotation());
}

#[test]
fn a_despawned_target_leaves_the_eye() {
    let mut world = open_world();
    let target = spawn_static(&mut world, Vec3::ZERO);
    spawn_rig(&mut world, 0.4, 0.0, Some(target));
    world.despawn_recursive(target);
    let eye = Vec3::new(9.0, 8.0, 7.0);
    let mut out = CameraView {
        eye,
        rot: Quat::IDENTITY,
        ..CameraView::default()
    };
    update_camera(&world, 0.0, &mut out);
    assert_eq!(out.eye, eye);
    assert_eq!(out.rot, CameraRig::new(0.4, 0.0).rotation());
}

#[test]
fn an_unparented_dynamic_target_orbits_the_interpolated_point() {
    let mut world = open_world();
    let current = pose(Vec3::new(10.0, 0.0, 0.0));
    let target = world.spawn((
        current,
        PrevTransform(pose(Vec3::ZERO)),
        GlobalTransform(Affine3A::from_translation(Vec3::new(100.0, 100.0, 100.0))),
    ));
    spawn_rig(&mut world, 0.0, 0.0, Some(target));
    let mut out = CameraView::default();
    update_camera(&world, 0.5, &mut out);
    assert_eq!(out.eye, Vec3::new(5.4, 1.5, 4.0));
    assert_eq!(
        world.ecs.get::<&Transform>(target).expect("target").pos,
        current.pos
    );
}

#[test]
fn a_parented_dynamic_target_uses_the_global_translation() {
    let mut world = open_world();
    let parent = spawn_static(&mut world, Vec3::ZERO);
    let local = pose(Vec3::new(3.0, 4.0, 5.0));
    let target = world.spawn((
        local,
        PrevTransform(pose(Vec3::ZERO)),
        GlobalTransform(Affine3A::from_translation(Vec3::new(8.0, 0.0, 0.0))),
        Parent(parent),
    ));
    spawn_rig(&mut world, 0.0, 0.0, Some(target));
    let mut out = CameraView::default();
    update_camera(&world, 0.5, &mut out);
    assert_eq!(out.eye, Vec3::new(8.4, 1.5, 4.0));
    assert_eq!(
        world.ecs.get::<&Transform>(target).expect("target").pos,
        local.pos
    );
}

#[test]
fn no_rig_leaves_the_view_unchanged() {
    let world = open_world();
    let mut out = CameraView::default();
    let before = out;
    update_camera(&world, 0.5, &mut out);
    assert_eq!(out, before);
}

#[test]
fn camera_after_one_warmup_allocates_nothing() {
    let before = thread_stats(AllocTag::Ours);
    let _probe = Vec::<u8>::with_capacity(8);
    let after = thread_stats(AllocTag::Ours);
    assert!(
        after.allocs > before.allocs,
        "CountingAlloc is not installed for this test"
    );

    let mut world = open_world();
    let target = spawn_static(&mut world, Vec3::ZERO);
    spawn_rig(&mut world, 0.0, 0.0, Some(target));
    let mut out = CameraView::default();
    let _ = aim(&mut world, true, Vec2::ZERO);
    update_camera(&world, 0.0, &mut out);
    let _guard = NoAllocGuard::new("camera");
    let _ = aim(&mut world, true, Vec2::ZERO);
    update_camera(&world, 0.0, &mut out);
    assert_eq!(out.eye, Vec3::new(0.4, 1.5, 4.0));
}

#[test]
fn aim_on_the_world_turns_only_while_captured() {
    let mut world = open_world();
    spawn_rig(&mut world, 0.0, 0.0, None);
    assert_eq!(aim(&mut world, false, Vec2::new(1.0, 0.0)), (0.0, 0.0));
    let (yaw, pitch) = aim(&mut world, true, Vec2::new(1.0, 0.0));
    assert!((yaw + 0.002).abs() < 1.0e-6, "{yaw}");
    assert_eq!(pitch, 0.0);

    let mut empty = open_world();
    assert_eq!(aim(&mut empty, true, Vec2::new(4.0, 4.0)), (0.0, 0.0));
}

#[test]
fn ensure_keeps_a_spawned_rig() {
    let mut world = open_world();
    let mut rig = CameraRig::new(0.7, -0.2);
    rig.target = Some(Entity::DANGLING);
    world.spawn((rig,));
    ensure(&mut world, Quat::from_rotation_y(1.0));
    let mut query = world.ecs.query::<&CameraRig>();
    let mut iter = query.iter();
    let stored = *iter.next().expect("rig");
    assert!(iter.next().is_none());
    assert_eq!(stored.yaw, 0.7);
    assert_eq!(stored.pitch, -0.2);
    assert_eq!(stored.target, Some(Entity::DANGLING));
}

#[test]
fn a_downward_pitch_lifts_the_eye() {
    let mut world = open_world();
    let target = spawn_static(&mut world, Vec3::ZERO);
    spawn_rig(&mut world, 0.0, -0.5, Some(target));
    let mut out = CameraView::default();
    update_camera(&world, 0.0, &mut out);
    let eye = Vec3::new(0.4, 1.5 + 4.0 * 0.5_f32.sin(), 4.0 * 0.5_f32.cos());
    let miss = out.eye - eye;
    assert!(miss.length() < 1.0e-5, "{:?} {eye:?}", out.eye);
}

#[test]
fn ensure_spawns_one_rig_from_the_view() {
    let mut world = open_world();
    let rot = Quat::from_rotation_y(0.4) * Quat::from_rotation_x(-0.2);
    ensure(&mut world, rot);
    let expect = CameraRig::from_rotation(rot);
    let mut query = world.ecs.query::<&CameraRig>();
    let mut iter = query.iter();
    let stored = *iter.next().expect("rig");
    assert!(iter.next().is_none());
    assert_eq!(stored, expect);
}

#[test]
fn a_pose_without_a_global_uses_the_local_position() {
    let mut world = open_world();
    let target = world.spawn((pose(Vec3::new(2.0, 0.0, 0.0)),));
    spawn_rig(&mut world, 0.0, 0.0, Some(target));
    let mut out = CameraView {
        eye: Vec3::new(9.0, 8.0, 7.0),
        ..CameraView::default()
    };
    update_camera(&world, 0.0, &mut out);
    assert_eq!(out.eye, Vec3::new(2.4, 1.5, 4.0));
}
