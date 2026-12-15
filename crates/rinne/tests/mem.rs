use std::mem::size_of;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use rinne::config::{ConfigErrorKind, EngineConfig, load, save};
use rinne::mem::{Arenas, EventBuf, FrameArena, Handle, HandleMap, MemBudgets, Pool, Scratch};

fn scratch_dir(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rinne-r005-{name}-{n}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn stale_handle_reads_none_after_slot_reuse() {
    let mut pool = Pool::with_capacity(4);
    let mut map = HandleMap::new();
    let first = pool.insert(10u32);
    map.insert(first, "old");
    assert_eq!(pool.get(first), Some(&10));
    assert_eq!(pool.get_mut(first).copied(), Some(10));
    assert_eq!(map.get(first), Some(&"old"));
    assert_eq!(pool.remove(first), Some(10));
    assert_eq!(pool.get(first), None);
    assert_eq!(pool.get_mut(first).copied(), None);
    assert_eq!(pool.remove(first), None);

    let second = pool.insert(20);
    assert_eq!(first.index(), second.index());
    assert_eq!(pool.get(first), None);
    assert_eq!(pool.get(second), Some(&20));
    assert_eq!(map.get(first), Some(&"old"));
    assert_eq!(map.get(second), None);
    map.insert(second, "new");
    assert_eq!(map.get(first), None);
    assert_eq!(map.get(second), Some(&"new"));
    assert_eq!(map.remove(first), None);
    assert_eq!(map.remove(second), Some("new"));
    assert_eq!(pool.get(Handle::NONE), None);
    assert_eq!(pool.remove(Handle::NONE), None);
    map.insert(Handle::<u32>::NONE, "ignored");
    assert_eq!(map.get(Handle::NONE), None);

    let live: Vec<u32> = pool.iter().map(|(_, value)| *value).collect();
    assert_eq!(live, vec![20]);
}

#[test]
fn event_buf_push_past_capacity_counts_a_drop() {
    let mut buf = EventBuf::<u8, 2>::new();
    assert!(buf.push(1));
    assert!(buf.push(2));
    assert!(!buf.push(3));
    assert_eq!(buf.dropped(), 1);
    assert!(!buf.push(4));
    assert_eq!(buf.dropped(), 2);
    assert_eq!(buf.as_slice(), &[1, 2]);
    buf.clear();
    assert!(buf.as_slice().is_empty());
    assert_eq!(buf.dropped(), 0);
    assert!(buf.push(5));
    assert_eq!(buf.as_slice(), &[5]);
}

#[test]
fn scratch_push_within_frozen_capacity_keeps_the_value() {
    let mut scratch = Scratch::with_capacity(4);
    scratch.freeze();
    scratch.push(7u32);
    assert_eq!(scratch.as_slice(), &[7]);
    scratch.clear();
    assert!(scratch.as_slice().is_empty());
    scratch.push(8);
    assert_eq!(scratch.as_slice(), &[8]);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "frozen capacity")]
fn scratch_push_past_the_frozen_capacity_panics() {
    let mut scratch = Scratch::<u32>::with_capacity(0);
    scratch.freeze();
    scratch.clear();
    scratch.push(1);
}

#[test]
fn handle_is_eight_bytes() {
    assert_eq!(size_of::<Handle<u32>>(), 8);
    assert_eq!(size_of::<Handle<[u8; 64]>>(), 8);
    assert!(Handle::<u32>::NONE.is_none());
    assert_eq!(Handle::<u32>::NONE.index(), u32::MAX);
}

#[test]
fn alloc_at_the_configured_capacity_fits_and_begin_records_high_water() {
    let mut arena = FrameArena::with_capacity("tick", 32);
    assert_eq!(arena.high_water(), 0);
    arena.begin();
    assert_eq!(arena.high_water(), 0);
    {
        let bytes = arena.slice_fill(32, 1u8);
        assert_eq!(bytes, &[1u8; 32]);
    }
    arena.begin();
    assert_eq!(arena.high_water(), 32);
    {
        let value = arena.alloc(1u8);
        assert_eq!(*value, 1);
    }
    arena.begin();
    assert_eq!(arena.high_water(), 32);
}

#[test]
#[should_panic(expected = "exceeded capacity")]
fn alloc_past_the_configured_capacity_panics() {
    let arena = FrameArena::with_capacity("tick", 32);
    let _ = arena.slice_fill(33, 0u8);
}

#[test]
fn fmt_stores_text_in_the_arena() {
    let arena = FrameArena::with_capacity("tick", 256);
    assert_eq!(arena.fmt(format_args!("n={}", 3)), "n=3");
    let mut values = arena.vec();
    values.push(1u32);
    values.push(2);
    assert_eq!(&values[..], &[1, 2]);
}

#[test]
fn from_budgets_sizes_the_tick_arena_from_kib() {
    let budgets = MemBudgets {
        tick_arena_kib: 1,
        frame_arena_kib: 1,
        ..MemBudgets::default()
    };
    let arenas = Arenas::from_budgets(&budgets);
    assert_eq!(arenas.tick.slice_fill(1024, 0u8).len(), 1024);
    assert_eq!(arenas.frame.high_water(), 0);
}

#[test]
#[should_panic(expected = "exceeded capacity")]
fn from_budgets_tick_arena_rejects_a_byte_past_one_kib() {
    let budgets = MemBudgets {
        tick_arena_kib: 1,
        frame_arena_kib: 1,
        ..MemBudgets::default()
    };
    let arenas = Arenas::from_budgets(&budgets);
    let _ = arenas.tick.slice_fill(1025, 0u8);
}

#[test]
fn mem_budgets_defaults_match_the_spec() {
    let budgets = MemBudgets::default();
    assert_eq!(budgets.tick_arena_kib, 256);
    assert_eq!(budgets.frame_arena_kib, 4096);
    assert_eq!(budgets.max_entities, 16384);
    assert_eq!(budgets.max_colliders, 4096);
    assert_eq!(budgets.max_draw_items, 4096);
    assert_eq!(budgets.max_debug_lines, 16384);
    assert_eq!(budgets.max_events_per_frame, 128);
    assert_eq!(budgets.max_voices, 32);
    assert_eq!(budgets.texture_mib, 48);
    assert_eq!(budgets.mesh_mib, 16);
    assert_eq!(budgets.cpu_asset_mib, 32);
    assert_eq!(budgets.audio_mib, 24);
    assert_eq!(EngineConfig::default().budgets, budgets);
}

#[test]
fn missing_budgets_field_loads_the_default() {
    let path = scratch_dir("missing-budgets").join("engine.ron");
    std::fs::write(&path, "(version: 1, log_filter: \"info\")").unwrap();
    let loaded = load::<EngineConfig>(&path).unwrap();
    assert_eq!(loaded.budgets, MemBudgets::default());
    assert_eq!(loaded, EngineConfig::default());
}

#[test]
fn tick_arena_kib_round_trips() {
    let path = scratch_dir("round-trip").join("engine.ron");
    let mut config = EngineConfig::default();
    config.budgets.tick_arena_kib = 128;
    save(&path, &config).unwrap();
    let loaded = load::<EngineConfig>(&path).unwrap();
    assert_eq!(loaded.budgets.tick_arena_kib, 128);
    assert_eq!(loaded, config);
}

#[test]
fn unknown_budget_field_is_a_parse_error() {
    let path = scratch_dir("unknown-budget").join("engine.ron");
    let body = "(version: 1, log_filter: \"info\", budgets: (not_a_budget: 1))";
    std::fs::write(&path, body).unwrap();
    let err = load::<EngineConfig>(&path).unwrap_err();
    assert_eq!(err.kind, ConfigErrorKind::Parse);
}

#[test]
fn handle_hashes_and_handle_map_presizes() {
    let mut pool = Pool::with_capacity(2);
    let a = pool.insert(1u8);
    let b = pool.insert(2u8);
    let set: std::collections::HashSet<_> = [a, b, a].into_iter().collect();
    assert_eq!(set.len(), 2);
    let mut map = HandleMap::with_capacity(2);
    map.insert(b, "b");
    assert_eq!(map.get(b), Some(&"b"));
    assert_eq!(map.get(a), None);
    assert_eq!(FrameArena::with_capacity("t", 96).capacity(), 96);
}

#[test]
fn vec_with_capacity_holds_the_reserved_items() {
    let arena = FrameArena::with_capacity("tick", 64);
    let mut values = arena.vec_with_capacity::<u64>(4);
    for i in 0..4 {
        values.push(i);
    }
    assert_eq!(&values[..], &[0, 1, 2, 3]);
}

#[test]
#[should_panic(expected = "exceeded capacity")]
fn vec_with_capacity_past_the_arena_panics() {
    let arena = FrameArena::with_capacity("tick", 64);
    let _values = arena.vec_with_capacity::<u64>(100);
}

#[test]
#[should_panic]
fn arena_vec_growth_past_capacity_panics() {
    let arena = FrameArena::with_capacity("tick", 64);
    let mut values = arena.vec::<u64>();
    for i in 0..100 {
        values.push(i);
    }
}
