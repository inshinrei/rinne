use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};

use rinne::mem::{FrameArena, Pool};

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

criterion_group!(benches, arena_alloc, pool_insert_remove);
criterion_main!(benches);
