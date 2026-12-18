use glam::{Quat, Vec3, Vec4};

use super::{RenderApi, extract, rows_of, run_len};
use crate::assets::MeshData;
use crate::mem::{FrameArena, Handle, MemBudgets, Pool};
use crate::render::{DrawItem, Material, MeshRenderer, ModelRows, RenderFrame, cube_scene};
use crate::time::{FixedStepper, Time};
use crate::world::{
    GlobalTransform, PrevTransform, Static, Transform, World, propagate_transforms, store_prev,
};

fn world_with(max_entities: u32) -> World {
    World::with_capacity(&MemBudgets {
        max_entities,
        ..MemBudgets::default()
    })
}

fn empty_mesh() -> MeshData {
    MeshData {
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
    }
}

fn flat_material() -> Material {
    Material {
        base_color: Vec4::ONE,
        unlit: false,
        grid: None,
    }
}

fn renderer(mesh: Handle<MeshData>, material: Handle<Material>) -> MeshRenderer {
    MeshRenderer {
        mesh,
        material,
        cast_shadow: false,
    }
}

fn one_pair() -> (Handle<MeshData>, Handle<Material>) {
    let mut meshes = Pool::with_capacity(1);
    let mut materials = Pool::with_capacity(1);
    (
        meshes.insert(empty_mesh()),
        materials.insert(flat_material()),
    )
}

fn pose(rot: Quat, pos: Vec3, scale: Vec3) -> Transform {
    Transform { rot, pos, scale }
}

fn identity_at(pos: Vec3) -> Transform {
    pose(Quat::IDENTITY, pos, Vec3::ONE)
}

fn rows_from_matrix(matrix: glam::Mat4) -> ModelRows {
    let cols = matrix.to_cols_array_2d();
    ModelRows {
        rows: [
            [cols[0][0], cols[1][0], cols[2][0], cols[3][0]],
            [cols[0][1], cols[1][1], cols[2][1], cols[3][1]],
            [cols[0][2], cols[1][2], cols[2][2], cols[3][2]],
        ],
    }
}

fn assert_rows(actual: ModelRows, expected: ModelRows) {
    for (left, right) in actual.rows.iter().zip(expected.rows.iter()) {
        for (a, b) in left.iter().zip(right.iter()) {
            assert!((a - b).abs() <= 1.0e-4, "{actual:?} {expected:?}");
        }
    }
}

fn rows_differ(actual: ModelRows, other: ModelRows) -> bool {
    actual
        .rows
        .iter()
        .zip(other.rows.iter())
        .any(|(left, right)| {
            left.iter()
                .zip(right.iter())
                .any(|(a, b)| (a - b).abs() > 1.0e-3)
        })
}

fn pull(world: &World, alpha: f32) -> RenderFrame {
    let mut frame = RenderFrame::with_capacity(8);
    let arena = FrameArena::with_capacity("frame", 64 * 1024);
    extract(world, &RenderApi::default(), alpha, &arena, &mut frame);
    frame
}

fn stepped_model(real_dt: f64) -> (ModelRows, f32, u32) {
    let mut world = world_with(16);
    let (mesh, material) = one_pair();
    let start = identity_at(Vec3::ZERO);
    let entity = world.spawn((
        start,
        PrevTransform(start),
        GlobalTransform(glam::Affine3A::IDENTITY),
        renderer(mesh, material),
    ));
    let mut time = Time::new(120);
    let mut stepper = FixedStepper::new(8);
    let ran = stepper.advance(&mut time, real_dt);
    for _ in 0..ran {
        store_prev(&mut world);
        let mut transform = world.ecs.get::<&mut Transform>(entity).expect("cube");
        transform.pos.x += 1.0;
        transform.rot = Quat::from_rotation_y(0.2) * transform.rot;
    }
    propagate_transforms(&mut world);
    let frame = pull(&world, time.alpha);
    (frame.draws.as_slice()[0].model, time.alpha, ran)
}

#[test]
fn one_tick_extracts_the_halfway_pose() {
    let (model, alpha, ran) = stepped_model(1.5 / 120.0);
    assert_eq!(ran, 1);
    assert!((alpha - 0.5).abs() < 1.0e-4, "{alpha}");
    let halfway = crate::render::model_rows(
        Quat::from_rotation_y(0.1),
        Vec3::ONE,
        Vec3::new(0.5, 0.0, 0.0),
    );
    let tick = crate::render::model_rows(
        Quat::from_rotation_y(0.2),
        Vec3::ONE,
        Vec3::new(1.0, 0.0, 0.0),
    );
    assert_rows(model, halfway);
    assert!(rows_differ(model, tick));
}

#[test]
fn two_ticks_extract_halfway_between_them() {
    let (model, alpha, ran) = stepped_model(2.5 / 120.0);
    assert_eq!(ran, 2);
    assert!((alpha - 0.5).abs() < 1.0e-4, "{alpha}");
    let halfway = crate::render::model_rows(
        Quat::from_rotation_y(0.3),
        Vec3::ONE,
        Vec3::new(1.5, 0.0, 0.0),
    );
    let tick = crate::render::model_rows(
        Quat::from_rotation_y(0.4),
        Vec3::ONE,
        Vec3::new(2.0, 0.0, 0.0),
    );
    assert_rows(model, halfway);
    assert!(rows_differ(model, tick));
}

#[test]
fn dynamic_child_renders_at_the_interpolated_parent() {
    let mut world = world_with(16);
    let (mesh, material) = one_pair();
    let parent_prev = identity_at(Vec3::ZERO);
    let parent_cur = pose(
        Quat::from_rotation_y(0.4),
        Vec3::new(2.0, 0.0, 0.0),
        Vec3::ONE,
    );
    let parent = world.spawn((parent_cur, PrevTransform(parent_prev)));
    let child_pose = pose(
        Quat::IDENTITY,
        Vec3::new(0.0, 3.0, 0.0),
        Vec3::new(2.0, 1.0, 1.0),
    );
    let child = world.spawn((
        child_pose,
        PrevTransform(child_pose),
        GlobalTransform(glam::Affine3A::IDENTITY),
        renderer(mesh, material),
    ));
    world.set_parent(child, Some(parent));
    let before = world.ecs.get::<&GlobalTransform>(child).expect("global").0;
    let frame = pull(&world, 0.5);
    let after = world.ecs.get::<&GlobalTransform>(child).expect("global").0;
    assert_rows(rows_of(before), rows_of(after));
    let parent_half = glam::Mat4::from_scale_rotation_translation(
        Vec3::ONE,
        Quat::from_rotation_y(0.2),
        Vec3::new(1.0, 0.0, 0.0),
    );
    let child_local = glam::Mat4::from_scale_rotation_translation(
        child_pose.scale,
        child_pose.rot,
        child_pose.pos,
    );
    assert_rows(
        frame.draws.as_slice()[0].model,
        rows_from_matrix(parent_half * child_local),
    );
}

#[test]
fn static_child_keeps_the_spawn_global() {
    let mut world = world_with(16);
    let (mesh, material) = one_pair();
    let parent_pose = identity_at(Vec3::new(4.0, 0.0, 0.0));
    let parent = world.spawn((parent_pose, PrevTransform(parent_pose)));
    propagate_transforms(&mut world);
    let child_pose = pose(
        Quat::IDENTITY,
        Vec3::new(0.0, 2.0, 0.0),
        Vec3::new(1.0, 3.0, 1.0),
    );
    let child = world.spawn((
        child_pose,
        GlobalTransform(glam::Affine3A::IDENTITY),
        renderer(mesh, material),
        Static,
    ));
    world.set_parent(child, Some(parent));
    let expected = rows_from_matrix(
        glam::Mat4::from(affine_of_test(&parent_pose))
            * glam::Mat4::from(affine_of_test(&child_pose)),
    );
    {
        let mut current = world.ecs.get::<&mut Transform>(parent).expect("parent");
        current.pos.x = 40.0;
    }
    {
        let mut previous = world.ecs.get::<&mut PrevTransform>(parent).expect("prev");
        previous.0.pos.x = -10.0;
    }
    propagate_transforms(&mut world);
    let frame = pull(&world, 0.5);
    assert_rows(frame.draws.as_slice()[0].model, expected);
    let moved = rows_from_matrix(
        glam::Mat4::from_scale_rotation_translation(
            Vec3::ONE,
            Quat::IDENTITY,
            Vec3::new(15.0, 0.0, 0.0),
        ) * glam::Mat4::from(affine_of_test(&child_pose)),
    );
    assert!(rows_differ(frame.draws.as_slice()[0].model, moved));
}

fn affine_of_test(transform: &Transform) -> glam::Affine3A {
    glam::Affine3A::from_scale_rotation_translation(transform.scale, transform.rot, transform.pos)
}

#[test]
fn cube_scene_at_alpha_zero_matches_its_models() {
    let mut meshes = Pool::with_capacity(1);
    let mut materials = Pool::with_capacity(2);
    let mesh = meshes.insert(empty_mesh());
    let plane = materials.insert(flat_material());
    let cube = materials.insert(flat_material());
    let (_, scene) = cube_scene(mesh, plane, cube);
    let mut world = world_with(8);
    let floor = pose(
        Quat::IDENTITY,
        Vec3::new(0.0, -0.025, 0.0),
        Vec3::new(8.0, 0.05, 8.0),
    );
    let box_pose = identity_at(Vec3::new(0.0, 0.5, 0.0));
    world.spawn((
        floor,
        GlobalTransform(affine_of_test(&floor)),
        renderer(scene[0].mesh, scene[0].material),
        Static,
    ));
    world.spawn((
        box_pose,
        PrevTransform(box_pose),
        GlobalTransform(affine_of_test(&box_pose)),
        renderer(scene[1].mesh, scene[1].material),
    ));
    let frame = pull(&world, 0.0);
    let draws = frame.draws.as_slice();
    assert_eq!(draws.len(), 2);
    assert_rows(draws[0].model, scene[0].model);
    assert_rows(draws[1].model, scene[1].model);
    assert_eq!(run_len(draws, 0, draws.len()), 1);
    assert_eq!(run_len(draws, 1, draws.len()), 1);
}

#[test]
fn identical_items_are_one_run() {
    let (mesh, material) = one_pair();
    let draw = DrawItem {
        model: rows_of(glam::Affine3A::IDENTITY),
        mesh,
        material,
        flags: 0,
        palette_base: 0,
    };
    let draws = vec![draw; 2000];
    assert_eq!(run_len(&draws, 0, draws.len()), 2000);
    assert_eq!(run_count(&draws), 1);
}

#[test]
fn sorted_materials_form_one_run_per_group() {
    let mut meshes = Pool::with_capacity(1);
    let mut materials = Pool::with_capacity(3);
    let mesh = meshes.insert(empty_mesh());
    let mut mats = [Handle::NONE, Handle::NONE, Handle::NONE];
    for slot in &mut mats {
        *slot = materials.insert(flat_material());
    }
    let mut world = world_with(8);
    let pose = identity_at(Vec3::ZERO);
    let global = GlobalTransform(affine_of_test(&pose));
    for index in [2usize, 0, 2, 1, 0] {
        world.spawn((pose, global, renderer(mesh, mats[index]), Static));
    }
    let frame = pull(&world, 0.0);
    let draws = frame.draws.as_slice();
    assert_eq!(run_groups(draws), vec![2, 1, 2]);
}

fn run_count(draws: &[DrawItem]) -> usize {
    run_groups(draws).len()
}

fn run_groups(draws: &[DrawItem]) -> Vec<usize> {
    let mut groups = Vec::new();
    let mut cursor = 0;
    while cursor < draws.len() {
        let run = run_len(draws, cursor, draws.len());
        assert!(run > 0);
        groups.push(run);
        cursor += run;
    }
    groups
}

#[test]
fn static_extract_does_not_allocate() {
    let mut world = world_with(2000);
    world.reserve::<(Transform, GlobalTransform, MeshRenderer, Static)>(2000);
    let (mesh, material) = one_pair();
    let pose = identity_at(Vec3::ZERO);
    let global = GlobalTransform(affine_of_test(&pose));
    let draw = renderer(mesh, material);
    for _ in 0..2000 {
        world.spawn((pose, global, draw, Static));
    }
    let mut frame = RenderFrame::with_capacity(2000);
    let mut arena = FrameArena::with_capacity("frame", 1024 * 1024);
    let api = RenderApi::default();
    store_prev(&mut world);
    propagate_transforms(&mut world);
    arena.begin();
    extract(&world, &api, 0.0, &arena, &mut frame);
    crate::diag::testing::assert_zero_alloc("static extract", 0, 1, || {
        for _ in 0..1000 {
            store_prev(&mut world);
        }
        for _ in 0..600 {
            arena.begin();
            propagate_transforms(&mut world);
            extract(&world, &api, 0.0, &arena, &mut frame);
        }
    });
}
