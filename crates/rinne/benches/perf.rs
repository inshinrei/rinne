use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};

use glam::{Affine3A, Quat, Vec3};

use rinne::character::{ANY_SLOPE, Body, GroundInfo, GroundParams, Motor, Step};
use rinne::diag::Diagnostics;
use rinne::mem::{FrameArena, MemBudgets, Pool};
use rinne::physics::{
    ColliderShape, ContactBuf, PhysicsWorld, QueryFilter, QueryShape, SurfaceTag,
};
use rinne::scope;

fn arena_alloc(c: &mut Criterion) {
    let mut arena = FrameArena::with_capacity("bench", 256 * 1024);
    let mut group = c.benchmark_group("arena_alloc");
    group.throughput(Throughput::Elements(1024));
    group.bench_function("arena_alloc", |b| {
        b.iter(|| {
            arena.begin();
            for _ in 0..1024 {
                let allocated = arena.alloc(black_box(1u32));
                let _ = black_box(allocated);
            }
        });
    });
    group.finish();
}

fn pool_insert_remove(c: &mut Criterion) {
    let mut group = c.benchmark_group("pool_insert_remove");
    group.bench_function("pool_insert_remove", |b| {
        let mut pool = Pool::<u32>::with_capacity(1);
        let handle = pool.insert(0);
        let _ = pool.remove(handle);
        b.iter(|| {
            let handle = pool.insert(black_box(1u32));
            let removed = pool.remove(handle);
            let _ = black_box(removed);
        });
    });
    group.finish();
}

fn pool_churn_1024(c: &mut Criterion) {
    let mut group = c.benchmark_group("pool_churn_1024");
    group.bench_function("pool_churn_1024", |b| {
        let mut pool = Pool::<u32>::with_capacity(1024);
        let mut handles: Vec<_> = (0..1024u32).map(|i| pool.insert(i)).collect();
        let mut at = 0usize;
        b.iter(|| {
            at = (at + 1) & 1023;
            let removed = pool.remove(handles[at]);
            handles[at] = pool.insert(black_box(1u32));
            let _ = black_box(removed);
        });
    });
    group.finish();
}

fn scope_overhead(c: &mut Criterion) {
    let diag = Diagnostics::new();
    let mut group = c.benchmark_group("scope_overhead");
    group.bench_function("scope_overhead", |b| {
        b.iter(|| {
            {
                scope!("tick");
            }
            black_box(diag.span(diag.span_len().saturating_sub(1)));
        });
    });
    group.finish();
}

fn query_range() -> PhysicsWorld {
    let mut world = PhysicsWorld::with_capacity(&MemBudgets::default());
    let mut placed = 0u32;
    'place: for z in 0..27 {
        for x in 0..26 {
            if placed == 700 {
                break 'place;
            }
            world.add_static(
                ColliderShape::Cuboid {
                    half: Vec3::splat(0.5),
                },
                Affine3A::from_translation(Vec3::new(x as f32 * 4.0, 0.0, z as f32 * 4.0)),
                SurfaceTag::default(),
            );
            placed += 1;
        }
    }
    assert_eq!(placed, 700);
    world.update_queries();
    world
}

fn queries(c: &mut Criterion) {
    let mut world = query_range();
    assert!(
        world
            .queries()
            .raycast(
                Vec3::new(0.0, 2.0, 0.0),
                Vec3::new(0.0, -1.0, 0.0),
                5.0,
                QueryFilter::default(),
            )
            .is_some()
    );
    assert!(
        world
            .queries()
            .shape_cast(
                QueryShape::Capsule {
                    radius: 0.3,
                    half_height: 0.5,
                },
                Vec3::new(0.0, 3.0, 0.0),
                Quat::IDENTITY,
                Vec3::new(0.0, -1.0, 0.0),
                5.0,
                QueryFilter::default(),
            )
            .is_some()
    );
    assert!(world.queries().overlap_any(
        QueryShape::Sphere { r: 0.4 },
        Vec3::new(0.0, 0.2, 0.0),
        Quat::IDENTITY,
        QueryFilter::default(),
    ));
    let mut probe = ContactBuf::new();
    world.queries().contacts(
        QueryShape::Sphere { r: 0.4 },
        Vec3::new(0.0, 0.2, 0.0),
        Quat::IDENTITY,
        0.05,
        &mut probe,
    );
    assert!(!probe.is_empty());

    let mut group = c.benchmark_group("queries");
    group.bench_function("raycast", |b| {
        b.iter(|| {
            let hit = world.queries().raycast(
                black_box(Vec3::new(0.0, 2.0, 0.0)),
                black_box(Vec3::new(0.0, -1.0, 0.0)),
                black_box(5.0),
                QueryFilter::default(),
            );
            black_box(hit)
        });
    });
    group.bench_function("capsule_cast", |b| {
        b.iter(|| {
            let hit = world.queries().shape_cast(
                QueryShape::Capsule {
                    radius: 0.3,
                    half_height: 0.5,
                },
                black_box(Vec3::new(0.0, 3.0, 0.0)),
                Quat::IDENTITY,
                black_box(Vec3::new(0.0, -1.0, 0.0)),
                black_box(5.0),
                QueryFilter::default(),
            );
            black_box(hit)
        });
    });
    group.bench_function("overlap", |b| {
        b.iter(|| {
            let hit = world.queries().overlap_any(
                QueryShape::Sphere { r: 0.4 },
                black_box(Vec3::new(0.0, 0.2, 0.0)),
                Quat::IDENTITY,
                QueryFilter::default(),
            );
            black_box(hit)
        });
    });
    group.bench_function("contacts", |b| {
        b.iter(|| {
            let mut out = ContactBuf::new();
            world.queries().contacts(
                QueryShape::Sphere { r: 0.4 },
                black_box(Vec3::new(0.0, 0.2, 0.0)),
                Quat::IDENTITY,
                black_box(0.05),
                &mut out,
            );
            black_box(out)
        });
    });
    group.finish();
}

fn slide_scene(solids: &[(Vec3, Vec3)]) -> PhysicsWorld {
    let mut world = PhysicsWorld::with_capacity(&MemBudgets {
        max_colliders: 64,
        ..MemBudgets::default()
    });
    for &(center, half) in solids {
        world.add_static(
            ColliderShape::Cuboid { half },
            Affine3A::from_translation(center),
            SurfaceTag::default(),
        );
    }
    world.update_queries();
    world
}

fn slide_body() -> Body {
    Body {
        radius: 0.35,
        height: 1.8,
        skin: 0.02,
    }
}

fn bench_slide(
    group: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>,
    name: &str,
    mut world: PhysicsWorld,
    start: Vec3,
    velocity: Vec3,
    dt: f32,
) {
    let body = slide_body();
    group.bench_function(name, |b| {
        b.iter(|| {
            let result = Motor::move_and_slide(
                &mut world.queries(),
                black_box(&body),
                black_box(4u32),
                black_box(ANY_SLOPE),
                black_box(Step::NONE),
                black_box(start),
                black_box(velocity),
                black_box(dt),
            );
            black_box(result)
        });
    });
}

fn move_and_slide(c: &mut Criterion) {
    let mut stairs = PhysicsWorld::with_capacity(&MemBudgets {
        max_colliders: 64,
        ..MemBudgets::default()
    });
    for index in 0..3 {
        let step = index as f32;
        stairs.add_static(
            ColliderShape::Cuboid {
                half: Vec3::new(1.0, 0.1, 0.2),
            },
            Affine3A::from_translation(Vec3::new(0.0, 0.1 + step * 0.2, 1.2 + step * 0.4)),
            SurfaceTag::default(),
        );
    }
    stairs.update_queries();

    let mut group = c.benchmark_group("move_and_slide");
    bench_slide(
        &mut group,
        "open_floor",
        slide_scene(&[(Vec3::new(0.0, -0.5, 0.0), Vec3::new(8.0, 0.5, 8.0))]),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(4.0, 0.0, 0.0),
        0.25,
    );
    bench_slide(
        &mut group,
        "wall",
        slide_scene(&[(Vec3::new(2.0, 1.0, 0.0), Vec3::new(0.5, 2.0, 4.0))]),
        Vec3::ZERO,
        Vec3::new(4.0, 0.0, 4.0),
        0.5,
    );
    bench_slide(
        &mut group,
        "crease",
        slide_scene(&[
            (Vec3::new(2.0, 1.0, 0.0), Vec3::new(0.5, 2.0, 4.0)),
            (Vec3::new(0.0, 1.0, 2.0), Vec3::new(4.0, 2.0, 0.5)),
        ]),
        Vec3::ZERO,
        Vec3::new(4.0, 0.0, 4.0),
        1.0,
    );
    bench_slide(
        &mut group,
        "stairs",
        stairs,
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, 4.0),
        0.5,
    );
    group.finish();
}

fn probe_scene(angle_deg: Option<f32>) -> (PhysicsWorld, Vec3) {
    let mut world = PhysicsWorld::with_capacity(&MemBudgets {
        max_colliders: 64,
        ..MemBudgets::default()
    });
    let feet = match angle_deg {
        None => {
            world.add_static(
                ColliderShape::Cuboid {
                    half: Vec3::new(8.0, 0.5, 8.0),
                },
                Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)),
                SurfaceTag::default(),
            );
            Vec3::ZERO
        }
        Some(angle_deg) => {
            let angle = angle_deg.to_radians();
            let rot = Quat::from_rotation_x(-angle);
            let half = Vec3::new(3.0, 0.25, 3.0);
            let low = Vec3::new(0.0, -0.5, 1.0);
            let center = low - rot * Vec3::new(0.0, half.y, -half.z);
            world.add_static(
                ColliderShape::Cuboid { half },
                Affine3A::from_rotation_translation(rot, center),
                SurfaceTag::default(),
            );
            low + (rot * Vec3::Z) * 3.0
        }
    };
    world.update_queries();
    (world, feet)
}

fn bench_probe(
    group: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>,
    name: &str,
    mut world: PhysicsWorld,
    feet: Vec3,
) {
    let body = slide_body();
    let gp = GroundParams::default();
    let warm = Motor::probe_ground(&mut world.queries(), &body, &gp, feet);
    assert!(warm.collider.is_some(), "{name} cast missed");
    group.bench_function(name, |b| {
        b.iter(|| {
            let info: GroundInfo = Motor::probe_ground(
                &mut world.queries(),
                black_box(&body),
                black_box(&gp),
                black_box(feet),
            );
            black_box(info)
        });
    });
}

fn probe_ground(c: &mut Criterion) {
    let mut group = c.benchmark_group("probe_ground");
    let (flat, flat_feet) = probe_scene(None);
    bench_probe(&mut group, "flat", flat, flat_feet);
    let (slope, slope_feet) = probe_scene(Some(46.0));
    bench_probe(&mut group, "slope", slope, slope_feet);
    let (edge, edge_feet) = {
        let mut world = PhysicsWorld::with_capacity(&MemBudgets {
            max_colliders: 64,
            ..MemBudgets::default()
        });
        world.add_static(
            ColliderShape::Cuboid {
                half: Vec3::new(2.0, 0.05, 0.05),
            },
            Affine3A::from_translation(Vec3::new(0.0, -0.05, 0.0)),
            SurfaceTag::default(),
        );
        world.update_queries();
        (world, Vec3::ZERO)
    };
    bench_probe(&mut group, "edge", edge, edge_feet);
    group.finish();
}

criterion_group!(
    benches,
    arena_alloc,
    pool_insert_remove,
    pool_churn_1024,
    scope_overhead,
    queries,
    move_and_slide,
    probe_ground
);
criterion_main!(benches);
