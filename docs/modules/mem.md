# module: mem (arenas, pools, buffers, budgets)

Layer L0. Depends on: bumpalo, arrayvec, rustc-hash. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies). Added by D21; rules in `../performance.md`.

## Types
~~~rust
/// Bump arena reset once per tick or frame. bumpalo inside; only Copy data goes in (nothing is dropped on reset).
pub struct FrameArena { bump: bumpalo::Bump, capacity: usize, high_water: usize, label: &'static str }
impl FrameArena {
    pub fn with_capacity(label: &'static str, bytes: usize) -> Self;      // pre-touched at init
    pub fn begin(&mut self);                                              // &mut: proves no borrow from the last frame survives; records high water
    pub fn alloc<T: Copy>(&self, v: T) -> &mut T;
    pub fn slice_fill<T: Copy>(&self, n: usize, v: T) -> &mut [T];
    pub fn vec<T: Copy>(&self) -> bumpalo::collections::Vec<'_, T>;
    pub fn fmt(&self, args: core::fmt::Arguments<'_>) -> &str;            // overlay text only, when the overlay is visible
    pub fn high_water(&self) -> usize;                                    // gate: <= 50 % of capacity
}
pub struct Arenas { pub tick: FrameArena /* 256 KiB */, pub frame: FrameArena /* 4 MiB */ }   // field of Ctx

/// Generational handle: 8 bytes, Copy. Moved here from assets.
pub struct Handle<T> { index: u32, gen: u32, _t: PhantomData<fn() -> T> }
impl<T> Handle<T> { pub const NONE: Self; pub fn is_none(self) -> bool; pub fn index(self) -> u32; }

/// Slab with a free list and generations. Backs AssetStore, voices, GPU resource maps.
pub struct Pool<T> { slots: Vec<Slot<T>>, free: Vec<u32> }
impl<T> Pool<T> {
    pub fn with_capacity(n: usize) -> Self;
    pub fn insert(&mut self, v: T) -> Handle<T>;
    pub fn remove(&mut self, h: Handle<T>) -> Option<T>;                  // bumps generation
    pub fn get(&self, h: Handle<T>) -> Option<&T>;
    pub fn get_mut(&mut self, h: Handle<T>) -> Option<&mut T>;
    pub fn iter(&self) -> impl Iterator<Item = (Handle<T>, &T)>;
}
/// Side table keyed by a handle's index (generation checked). Replaces HashMap<Handle<T>, V>.
pub struct HandleMap<T, V> { slots: Vec<Option<(u32, V)>>, _t: PhantomData<fn() -> T> }
impl<T, V> HandleMap<T, V> { pub fn insert(&mut self, h: Handle<T>, v: V); pub fn get(&self, h: Handle<T>) -> Option<&V>; pub fn remove(&mut self, h: Handle<T>) -> Option<V>; }

/// Fixed-capacity event buffer: push returns false (and counts) when full instead of allocating.
pub struct EventBuf<T, const N: usize> { items: ArrayVec<T, N>, dropped: u32 }
impl<T: Copy, const N: usize> EventBuf<T, N> { pub fn push(&mut self, e: T) -> bool; pub fn as_slice(&self) -> &[T]; pub fn clear(&mut self); pub fn dropped(&self) -> u32; }

/// Vec with a capacity fixed after warm-up. Push beyond it panics in debug and tests, grows with one warning in release.
pub struct Scratch<T> { v: Vec<T>, frozen: Option<usize> }
impl<T> Scratch<T> { pub fn with_capacity(n: usize) -> Self; pub fn clear(&mut self); pub fn push(&mut self, t: T); pub fn freeze(&mut self); pub fn as_slice(&self) -> &[T]; }

#[derive(Clone, Serialize, Deserialize)] #[serde(deny_unknown_fields)]
pub struct MemBudgets {
    pub tick_arena_kib: u32,        // 256
    pub frame_arena_kib: u32,       // 4096
    pub max_entities: u32,          // 16384 (cap 4096 in the range)
    pub max_colliders: u32,         // 4096
    pub max_draw_items: u32,        // 4096
    pub max_debug_lines: u32,       // 16384
    pub max_events_per_frame: u32,  // 128
    pub max_voices: u32,            // 32
    pub texture_mib: u32,           // 48
    pub mesh_mib: u32,              // 16
    pub cpu_asset_mib: u32,         // 32
    pub audio_mib: u32,             // 24
}
~~~

## Responsibilities / invariants
- Nothing here depends on another Rinne module (L0). Every other module takes its capacities from `MemBudgets` (in `EngineConfig.budgets`).
- A pool slot reuse bumps the generation: a stale handle reads as absent, never as another object.
- `FrameArena` never grows silently: exceeding the configured capacity panics in every build.
- `EventBuf` and `Scratch` overflow is observable (counter `OverflowDrops` in the overlay).

## Performance & memory
- Hot path: arena bump allocation (a pointer add), pool/handle lookup (bounds check + generation compare), event push. All O(1), no syscalls.
- Allocation policy: this module is where the allocations of the others come from; it allocates only in `with_capacity` (init) and in `Pool::insert` when the slab is full (load time; budgets are sized so the steady state never hits it).
- Layout: `Handle<T>` 8 B; `Slot<T>` = generation + payload (hot payloads small); `HandleMap` is a dense Vec indexed by handle index, so lookups are one array read.
- Budget share: 0.00 ms of the frame (cost lives in callers). Sizes: arenas 4.25 MiB, pools sized per asset kind.
- Measured by: size asserts (`Handle`, `ActionSet` etc.), `high_water` counters in the overlay, benches `pool_insert_remove` and `arena_alloc` (≤ 10 ns per small alloc), miri on the pool tests (no unsafe expected; if any appears it needs a miri test).
