use glam::Vec3;

use super::load::{Stage, child_ids};
use super::{document, near};
use crate::level::{LoadError, reload_level, unload_level};
use crate::mem::MemBudgets;
use crate::physics::{QueryFilter, SurfaceTag};

#[test]
fn a_bad_parse_reload_keeps_the_spawned_level() {
    let mut stage = Stage::new();
    let mut level = stage.load(&two_boxes());
    let entities = stage.world.ecs.len();
    let colliders = level.colliders.len();
    let err = match reload_level(
        "(",
        &MemBudgets::default(),
        &mut stage.world,
        &mut stage.physics,
        &mut stage.cache,
        &mut stage.host,
        &mut level,
    ) {
        Ok(_) => panic!("parse"),
        Err(LoadError::Level(err)) => err,
        Err(LoadError::Host(err)) => match err {},
    };
    assert_eq!(err.kind, crate::level::LevelErrorKind::Parse);
    assert_eq!(stage.world.ecs.len(), entities);
    assert_eq!(level.colliders.len(), colliders);
}

#[test]
fn a_cylinder_tag_is_stored_on_the_collider() {
    let mut stage = Stage::new();
    let text = document(
        "(0.0, 8.0, 0.0)",
        "",
        r#"Cylinder(at: (0.0, 1.0, -8.0), r: 0.4, h: 1.0, mat: "grey", tag: (climbable: true))"#,
    );
    let level = stage.load(&text);
    assert_eq!(
        stage.physics.tag(level.colliders[0]),
        SurfaceTag {
            climbable: true,
            ..SurfaceTag::default()
        }
    );
}

#[test]
fn a_second_load_reuses_the_cuboid_mesh() {
    let mut stage = Stage::new();
    let first = stage.load(&two_boxes());
    let mesh = mesh_of(&stage, first.root);
    unload_level(&mut stage.world, &mut stage.physics, &mut stage.host, first);
    let second = stage.load(&two_boxes());
    assert_eq!(mesh_of(&stage, second.root), mesh);
    assert_eq!(stage.host.mesh_count(), 1);
}

#[test]
fn reloading_away_from_stairs_drops_the_stair_mesh() {
    let mut stage = Stage::new();
    let stairs = document(
        "(0.0, 8.0, 0.0)",
        "",
        r#"Stairs(at: (0.0, 0.0, -8.0), steps: 4, step_h: 0.2, step_d: 0.3, width: 1.0, yaw_deg: 0.0, mat: "grey", smooth_collider: true)"#,
    );
    let mut level = stage.load(&stairs);
    assert_eq!(stage.host.mesh_count(), 1);
    reload_level(
        &two_boxes(),
        &MemBudgets::default(),
        &mut stage.world,
        &mut stage.physics,
        &mut stage.cache,
        &mut stage.host,
        &mut level,
    )
    .expect("reload");
    assert_eq!(stage.host.mesh_count(), 1);
    assert!(level.stair_meshes.is_empty());
}

#[test]
fn color_edits_do_not_keep_the_old_materials() {
    let mut stage = Stage::new();
    let mut level = stage.load(&colored(0.2));
    for index in 1..20 {
        reload_level(
            &colored(index as f32 / 20.0),
            &MemBudgets::default(),
            &mut stage.world,
            &mut stage.physics,
            &mut stage.cache,
            &mut stage.host,
            &mut level,
        )
        .expect("color");
    }
    assert_eq!(stage.host.material_count(), 1);
}

#[test]
fn a_third_load_counts_entities_already_in_the_world() {
    let budgets = MemBudgets {
        max_entities: 3,
        ..MemBudgets::default()
    };
    let mut stage = Stage::new();
    let text = two_boxes();
    stage.load_with(&text, &budgets).expect("first");
    assert_eq!(stage.world.ecs.len(), 3);
    let err = match load_again(&mut stage, &text, &budgets) {
        Ok(_) => panic!("second"),
        Err(LoadError::Level(err)) => err,
        Err(LoadError::Host(err)) => match err {},
    };
    assert_eq!(err.kind, crate::level::LevelErrorKind::Budget);
    assert_eq!(stage.world.ecs.len(), 3);
}

#[test]
fn a_reload_fits_because_the_outgoing_level_is_subtracted() {
    let budgets = MemBudgets {
        max_entities: 3,
        ..MemBudgets::default()
    };
    let mut stage = Stage::new();
    let text = two_boxes();
    let mut level = stage.load_with(&text, &budgets).expect("first");
    assert_eq!(stage.world.ecs.len(), 3);
    reload_level(
        &text,
        &budgets,
        &mut stage.world,
        &mut stage.physics,
        &mut stage.cache,
        &mut stage.host,
        &mut level,
    )
    .expect("reload");
    assert_eq!(stage.world.ecs.len(), 3);
}

#[test]
fn smooth_stairs_rise_toward_positive_z() {
    let mut stage = Stage::new();
    let text = document(
        "(0.0, 8.0, 0.0)",
        "",
        r#"Stairs(at: (0.0, 0.0, 0.0), steps: 4, step_h: 0.25, step_d: 0.5, width: 2.0, yaw_deg: 0.0, mat: "grey", smooth_collider: true)"#,
    );
    stage.load(&text);
    let low = hit_y(&mut stage, -0.75);
    let high = hit_y(&mut stage, 0.75);
    assert!(high > low + 0.2, "high {high} low {low}");
}

fn two_boxes() -> String {
    document(
        "(0.0, 8.0, 0.0)",
        "",
        r#"
            Box(at: (0.0, 1.0, -8.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey"),
            Box(at: (2.0, 1.0, -8.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey"),
        "#,
    )
}

fn colored(red: f32) -> String {
    format!(
        r#"(
            version: 1,
            name: "range",
            spawn: (pos: (0.0, 8.0, 0.0), yaw_deg: 15.0),
            sun: (dir: (0.0, -1.0, 0.0), color: (0.2, 0.3, 0.4), intensity: 2.0),
            materials: {{ "paint": (base_color: ({red}, 0.2, 0.2, 1.0)) }},
            entries: [Box(at: (0.0, 1.0, -8.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "paint")],
        )"#
    )
}

fn mesh_of(
    stage: &Stage,
    root: crate::world::Entity,
) -> crate::mem::Handle<crate::assets::MeshData> {
    let child = child_ids(&stage.world, root)[0];
    stage
        .world
        .ecs
        .get::<&crate::render::MeshRenderer>(child)
        .unwrap()
        .mesh
}

fn hit_y(stage: &mut Stage, z: f32) -> f32 {
    let hit = stage
        .physics
        .queries()
        .raycast(
            Vec3::new(0.0, 5.0, z),
            Vec3::new(0.0, -1.0, 0.0),
            20.0,
            QueryFilter::default(),
        )
        .expect("ray");
    near(hit.point, Vec3::new(0.0, hit.point.y, z));
    hit.point.y
}

impl Stage {
    fn load_with(
        &mut self,
        text: &str,
        budgets: &MemBudgets,
    ) -> Result<crate::level::LevelHandle, LoadError<std::convert::Infallible>> {
        crate::level::load_level(
            text,
            budgets,
            &mut self.world,
            &mut self.physics,
            &mut self.cache,
            &mut self.host,
        )
    }
}

fn load_again(
    stage: &mut Stage,
    text: &str,
    budgets: &MemBudgets,
) -> Result<crate::level::LevelHandle, LoadError<std::convert::Infallible>> {
    stage.load_with(text, budgets)
}
