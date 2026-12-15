use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};

use rinne::mem::FrameArena;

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

criterion_group!(benches, arena_alloc);
criterion_main!(benches);
