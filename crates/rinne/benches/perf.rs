use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};

use glam::{Affine3A, Quat, Vec3};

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

criterion_group!(
    benches,
    arena_alloc,
    pool_insert_remove,
    pool_churn_1024,
    scope_overhead,
    queries
);
criterion_main!(benches);
