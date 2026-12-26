use std::mem::size_of;
use std::time::Instant;

use glam::{Quat, Vec2, Vec3};

use super::super::load::{spawn_plan, unload_level};
use super::super::{
    GreyboxCache, GreyboxHost, LevelErrorKind, LevelHandle, LoadError, load_level, reload_level,
};
use super::{document, near, same_rot};
use crate::assets::MeshData;
use crate::diag::{AllocTag, resident_bytes, thread_stats};
use crate::mem::{Handle, MemBudgets, Pool};
use crate::physics::{PhysicsWorld, QueryFilter};
use crate::render::primitives;
use crate::render::{Material, MeshRenderer};
use crate::world::{Children, Entity, PrevTransform, Static, Transform, Visible, World};

use crate::level::plan_level;

pub(super) struct Pools {
    meshes: Pool<MeshData>,
    materials: Pool<Material>,
}

impl Pools {
    fn new() -> Self {
        Self {
            meshes: Pool::with_capacity(8),
            materials: Pool::with_capacity(8),
        }
    }

    pub(super) fn retained_bytes(&self) -> u64 {
        self.meshes.iter().map(|(_, mesh)| cpu_bytes(mesh)).sum()
    }

    pub(super) fn mesh_count(&self) -> usize {
        self.meshes.iter().count()
    }

    pub(super) fn material_count(&self) -> usize {
        self.materials.iter().count()
    }
}

fn cpu_bytes(mesh: &MeshData) -> u64 {
    (mesh.positions.len() * size_of::<Vec3>()
        + mesh.normals.len() * size_of::<Vec3>()
        + mesh.uvs.len() * size_of::<Vec2>()
        + mesh.indices.len() * size_of::<u32>()) as u64
}

impl GreyboxHost for Pools {
    type Error = std::convert::Infallible;

    fn upload(&mut self, mesh: MeshData) -> Result<Handle<MeshData>, Self::Error> {
        drop(mesh);
        Ok(self.meshes.insert(MeshData {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            indices: Vec::new(),
        }))
    }

    fn material(&mut self, material: Material) -> Result<Handle<Material>, Self::Error> {
        Ok(self.materials.insert(material))
    }

    fn drop_mesh(&mut self, handle: Handle<MeshData>) {
        let _ = self.meshes.remove(handle);
    }

    fn drop_material(&mut self, handle: Handle<Material>) {
        let _ = self.materials.remove(handle);
    }
}

pub(super) struct Stage {
    pub(super) world: World,
    pub(super) physics: PhysicsWorld,
    pub(super) cache: GreyboxCache,
    pub(super) host: Pools,
}

impl Stage {
    pub(super) fn new() -> Self {
        let budgets = MemBudgets::default();
        Self {
            world: World::with_capacity(&budgets),
            physics: PhysicsWorld::with_capacity(&budgets),
            cache: GreyboxCache::default(),
            host: Pools::new(),
        }
    }

    pub(super) fn load(&mut self, text: &str) -> LevelHandle {
        must(load_level(
            text,
            &MemBudgets::default(),
            &mut self.world,
            &mut self.physics,
            &mut self.cache,
            &mut self.host,
        ))
    }
}

fn must(result: Result<LevelHandle, LoadError<std::convert::Infallible>>) -> LevelHandle {
    match result {
        Ok(level) => level,
        Err(LoadError::Level(err)) => panic!("{err}"),
        Err(LoadError::Host(err)) => match err {},
    }
}

pub(super) fn child_ids(world: &World, root: Entity) -> Vec<Entity> {
    world
        .ecs
        .get::<&Children>(root)
        .unwrap()
        .0
        .iter()
        .copied()
        .collect()
}

fn repeat_boxes(count: u32) -> String {
    document(
        "(0.0, 8.0, 0.0)",
        "",
        &format!(
            r#"Repeat(count: {count}, step: (1.5, 0.0, 0.0), entry: Box(at: (0.0, 1.0, -8.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey"))"#
        ),
    )
}

#[test]
fn a_spawned_box_has_its_pose_and_stops_a_ray() {
    let mut stage = Stage::new();
    let text = document(
        "(0.0, 8.0, 0.0)",
        "",
        r#"Box(at: (1.0, 2.0, 3.0), size: (2.0, 4.0, 6.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey")"#,
    );
    let level = stage.load(&text);
    let child = child_ids(&stage.world, level.root)[0];
    let pose = *stage.world.ecs.get::<&Transform>(child).unwrap();
    near(pose.pos, Vec3::new(1.0, 2.0, 3.0));
    near(pose.scale, Vec3::new(2.0, 4.0, 6.0));
    let renderer = *stage.world.ecs.get::<&MeshRenderer>(child).unwrap();
    assert!(!renderer.cast_shadow);
    assert!(stage.world.ecs.get::<&Visible>(child).unwrap().0);
    assert!(stage.world.ecs.get::<&Static>(child).is_ok());
    assert!(stage.world.ecs.get::<&PrevTransform>(child).is_err());
    let hit = stage
        .physics
        .queries()
        .raycast(
            Vec3::new(1.0, 10.0, 3.0),
            Vec3::new(0.0, -1.0, 0.0),
            20.0,
            QueryFilter::default(),
        )
        .expect("ray");
    near(hit.point, Vec3::new(1.0, 4.0, 3.0));
}

#[test]
fn repeated_boxes_share_one_cuboid_and_keep_no_mesh_bytes() {
    let mut stage = Stage::new();
    let level = stage.load(&repeat_boxes(2000));
    assert_eq!(level.colliders.len(), 2000);
    assert_eq!(stage.world.ecs.len(), 2001);
    let ids = child_ids(&stage.world, level.root);
    let mesh = stage.world.ecs.get::<&MeshRenderer>(ids[0]).unwrap().mesh;
    assert!(ids.iter().all(|id| {
        stage.world.ecs.get::<&MeshRenderer>(*id).unwrap().mesh == mesh
            && stage.world.ecs.get::<&PrevTransform>(*id).is_err()
    }));
    let cuboid = primitives::cuboid(Vec3::ONE);
    let expect = cpu_bytes(&cuboid);
    assert_eq!(stage.cache.loaded_bytes(), expect);
    assert!(stage.cache.loaded_bytes() > 0);
    assert!(stage.host.retained_bytes() * 4 <= stage.cache.loaded_bytes());
}

#[test]
fn two_boxes_share_the_cuboid_handle() {
    let mut stage = Stage::new();
    let text = document(
        "(0.0, 8.0, 0.0)",
        "",
        r#"
            Box(at: (0.0, 1.0, -8.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey"),
            Box(at: (3.0, 1.0, -8.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey"),
        "#,
    );
    let level = stage.load(&text);
    let ids = child_ids(&stage.world, level.root);
    let first = stage.world.ecs.get::<&MeshRenderer>(ids[0]).unwrap().mesh;
    let second = stage.world.ecs.get::<&MeshRenderer>(ids[1]).unwrap().mesh;
    assert_eq!(first, second);
}

#[test]
fn stairs_ramps_and_cylinders_insert_the_promised_colliders() {
    let mut stage = Stage::new();
    let text = document(
        "(0.0, 8.0, 0.0)",
        "",
        r#"
            Ramp(at: (3.0, 0.5, -8.0), size: (1.0, 1.0, 2.0), yaw_deg: 0.0, mat: "grey"),
            Cylinder(at: (-3.0, 1.0, -8.0), r: 0.5, h: 2.0, mat: "grey"),
            Stairs(at: (6.0, 0.0, -8.0), steps: 4, step_h: 0.2, step_d: 0.3, width: 1.0, yaw_deg: 0.0, mat: "grey", smooth_collider: false),
            Stairs(at: (8.0, 0.0, -8.0), steps: 4, step_h: 0.2, step_d: 0.3, width: 1.0, yaw_deg: 0.0, mat: "grey", smooth_collider: true),
        "#,
    );
    let level = stage.load(&text);
    assert_eq!(level.colliders.len(), 7);
    assert_eq!(level.stair_meshes.len(), 2);
    assert_eq!(child_ids(&stage.world, level.root).len(), 4);
}

#[test]
fn a_group_offset_and_yaw_90_land_on_the_entity() {
    let mut stage = Stage::new();
    let text = document(
        "(0.0, 8.0, 0.0)",
        "",
        r#"
            Group(name: "outer", offset: (10.0, 0.0, -4.0), entries: [
                Group(name: "inner", offset: (0.0, 2.0, 0.0), entries: [
                    Box(at: (1.0, 0.0, 3.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 90.0, 0.0), mat: "grey"),
                ]),
            ])
        "#,
    );
    let level = stage.load(&text);
    let child = child_ids(&stage.world, level.root)[0];
    let pose = *stage.world.ecs.get::<&Transform>(child).unwrap();
    near(pose.pos, Vec3::new(11.0, 2.0, -1.0));
    same_rot(pose.rot, Quat::from_rotation_y(90_f32.to_radians()));
    near(
        pose.rot * Vec3::new(0.0, 0.0, -1.0),
        Vec3::new(-1.0, 0.0, 0.0),
    );
}

#[test]
fn a_bad_reload_keeps_the_spawned_level() {
    let mut stage = Stage::new();
    let mut level = stage.load(&repeat_boxes(2));
    let entities = stage.world.ecs.len();
    let colliders = level.colliders.len();
    let broken = document(
        "(0.0, 8.0, 0.0)",
        "",
        r#"Box(at: (0.0, 1.0, -8.0), size: (0.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey")"#,
    );
    let err = reload_level(
        &broken,
        &MemBudgets::default(),
        &mut stage.world,
        &mut stage.physics,
        &mut stage.cache,
        &mut stage.host,
        &mut level,
    )
    .expect_err("range");
    let err = match err {
        LoadError::Level(err) => err,
        LoadError::Host(err) => match err {},
    };
    assert_eq!(err.kind, LevelErrorKind::Range);
    let unknown = document(
        "(0.0, 8.0, 0.0)",
        "",
        r#"Box(at: (0.0, 1.0, -8.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "missing")"#,
    );
    let err = reload_level(
        &unknown,
        &MemBudgets::default(),
        &mut stage.world,
        &mut stage.physics,
        &mut stage.cache,
        &mut stage.host,
        &mut level,
    )
    .expect_err("material");
    let err = match err {
        LoadError::Level(err) => err,
        LoadError::Host(err) => match err {},
    };
    assert_eq!(err.kind, LevelErrorKind::Material);
    assert_eq!(stage.world.ecs.len(), entities);
    assert_eq!(level.colliders.len(), colliders);
}

#[test]
fn a_player_outside_the_root_survives_reload() {
    let mut stage = Stage::new();
    let mut level = stage.load(&repeat_boxes(1));
    let player = stage.world.spawn((Transform {
        rot: Quat::IDENTITY,
        pos: Vec3::new(0.0, 0.9, 0.0),
        scale: Vec3::ONE,
    },));
    let old_root = level.root;
    reload_level(
        &repeat_boxes(2),
        &MemBudgets::default(),
        &mut stage.world,
        &mut stage.physics,
        &mut stage.cache,
        &mut stage.host,
        &mut level,
    )
    .expect("reload");
    assert!(stage.world.ecs.contains(player));
    assert!(!stage.world.ecs.contains(old_root));
    assert!(stage.world.ecs.contains(level.root));
    assert_eq!(level.colliders.len(), 2);
}

#[test]
fn two_thousand_boxes_load_in_the_release_budget() {
    let budgets = MemBudgets::default();
    let mut stage = Stage::new();
    let mut level = stage.load(&repeat_boxes(1));
    let _ = stage.world.ecs.get::<&Transform>(level.root);
    let _ = stage
        .physics
        .queries()
        .raycast(Vec3::Y, -Vec3::Y, 10.0, QueryFilter::default());
    let text = repeat_boxes(2000);
    let desc = crate::level::parse_level(&text).unwrap();
    let mut samples = [0.0f64; 5];
    for sample in &mut samples {
        let root = level.root;
        let spawn = level.spawn;
        let sun = level.sun;
        let old = std::mem::replace(
            &mut level,
            LevelHandle {
                root,
                colliders: Vec::new(),
                stair_meshes: Vec::new(),
                spawn,
                sun,
            },
        );
        unload_level(&mut stage.world, &mut stage.physics, &mut stage.host, old);
        let start = Instant::now();
        let plan = plan_level(&desc, &budgets).unwrap();
        level = must(spawn_plan(
            &plan,
            &mut stage.world,
            &mut stage.physics,
            &mut stage.cache,
            &mut stage.host,
        ));
        *sample = start.elapsed().as_secs_f64() * 1_000.0;
    }
    samples.sort_by(|left, right| left.total_cmp(right));
    assert_eq!(level.colliders.len(), 2000);
    eprintln!(
        "level 2000 ms min {:.3} median {:.3} max {:.3}",
        samples[0], samples[2], samples[4]
    );
    #[cfg(not(debug_assertions))]
    assert!(samples[2] <= 100.0, "median {:.3} ms", samples[2]);
}

fn live_allocs() -> i64 {
    let stats = thread_stats(AllocTag::Ours);
    stats.allocs as i64 - stats.deallocs as i64
}

#[test]
fn a_second_reload_of_two_thousand_boxes_does_not_grow_rss() {
    // Resident size is the whole process. Other tests in this run map pages
    // between the two reads, so the sample runs alone in a child process.
    if std::env::var_os("RINNE_RSS_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().expect("test exe"))
            .args([
                "--exact",
                "level::tests::load::a_second_reload_of_two_thousand_boxes_does_not_grow_rss",
                "--test-threads=1",
                "--nocapture",
            ])
            .env("RINNE_RSS_CHILD", "1")
            .output()
            .expect("rss child");
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success() && err.contains("level rss samples"),
            "status {} stdout {} stderr {err}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
        );
        return;
    }
    // `task_info` counts whole pages. The quietest trial stays inside two pages.
    // macOS CI mapped 573440 bytes on one trial while the live count stayed flat.
    // A solids-buffer leak maps about 384KB on every trial, so that trial still fails.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    const PAGE: i64 = 16384;
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    const PAGE: i64 = 4096;
    let budgets = MemBudgets::default();
    let text = repeat_boxes(2000);
    let mut reported = [(0i64, 0i64); 5];
    for trial in &mut reported {
        let mut stage = Stage::new();
        let mut level = stage.load(&text);
        reload_level(
            &text,
            &budgets,
            &mut stage.world,
            &mut stage.physics,
            &mut stage.cache,
            &mut stage.host,
            &mut level,
        )
        .expect("warmup");
        let live = live_allocs();
        let first = resident_bytes();
        reload_level(
            &text,
            &budgets,
            &mut stage.world,
            &mut stage.physics,
            &mut stage.cache,
            &mut stage.host,
            &mut level,
        )
        .expect("second reload");
        let second = resident_bytes();
        let delta = second as i64 - first as i64;
        assert_eq!(live_allocs(), live, "reload retained an allocation");
        assert_eq!(level.colliders.len(), 2000);
        *trial = (first as i64, delta);
    }
    let quiet = reported
        .iter()
        .map(|(_, delta)| *delta)
        .min()
        .expect("trial");
    assert!(quiet <= PAGE * 2, "{reported:?}");
    eprintln!("level rss samples {reported:?}");
}
