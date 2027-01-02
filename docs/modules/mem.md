# module: mem (arenas, pools, buffers, budgets)

Layer L0. Depends on: bumpalo, arrayvec, rustc-hash. Status: APPROVED 2026-12-14 (see decisions.md). Implemented by R-005 (main `3a23f3b`, PR #7); the signatures below are the shipped API. Added by D21; rules in `../performance.md`.

R-045 keeps capsule contacts, `SafePositions` (112 B), and `Recover` (120 B) on the stack. `capsule_contacts_allocate_nothing` and `recover_tick_allocates_nothing` record 0.

## Types
~~~rust
// Shipped API on main 3a23f3b (R-005, PR #7). Signatures match crates/rinne/src/mem.rs.

/// Bump arena reset once per tick or frame. bumpalo inside; only `Copy` values go in, so a reset drops nothing.
/// `capacity` counts alignment padding. An allocation past it panics in every build, with the arena label.
#[derive(Debug)]
pub struct FrameArena { bump: bumpalo::Bump, capacity: usize, high_water: usize, label: &'static str, after_slack: usize }
impl FrameArena {
    pub fn with_capacity(label: &'static str, bytes: usize) -> Self;      // holds `bytes`, including alignment padding; first chunk pre-touched, then reset; no second chunk (allocation limit)
    pub fn begin(&mut self);                                              // &mut: proves no borrow from the last frame survives; records high water, then resets. compile_fail doctest pinned to E0499
    pub fn alloc<T: Copy>(&self, value: T) -> &mut T;                      // panics past capacity in every build
    pub fn slice_fill<T: Copy>(&self, n: usize, value: T) -> &mut [T];
    pub fn vec<T: Copy>(&self) -> bumpalo::collections::Vec<'_, T>;       // starts empty; growth leaves the old buffer in the arena, so use vec_with_capacity when the length is known
    pub fn vec_with_capacity<T: Copy>(&self, n: usize) -> bumpalo::collections::Vec<'_, T>;   // try_reserve_exact; panics past capacity. A zero-sized T never panics (it takes no bytes)
    pub fn fmt(&self, args: std::fmt::Arguments<'_>) -> &str;             // overlay text only; the writer grows with try_reserve (amortised); panics past capacity
    pub fn capacity(&self) -> usize;                                      // the configured budget in bytes
    pub fn high_water(&self) -> usize;                                    // most user bytes (padding included) seen since the previous reset; gate: <= 50 % of capacity
}
#[derive(Debug)]
pub struct Arenas { pub tick: FrameArena /* 256 KiB */, pub frame: FrameArena /* 4 MiB */ }   // field of Ctx
impl Arenas { pub fn from_budgets(budgets: &MemBudgets) -> Self; }         // KiB * 1024, saturating. Call `check` first so a KiB count cannot reach `Bump::with_capacity` as `u32::MAX`.

/// An 8-byte generational index. `Copy` does not depend on `T`; the phantom only brands the handle.
/// Copy, Clone, PartialEq, Eq, Hash (index and generation) and Debug are implemented by hand.
pub struct Handle<T> { index: u32, generation: u32, _t: PhantomData<fn() -> T> }
impl<T> Handle<T> { pub const NONE: Self; /* index u32::MAX */ pub fn is_none(self) -> bool; pub fn index(self) -> u32; }

/// Slab with a free list and generations. Backs AssetStore, voices, GPU resource maps.
/// `remove` bumps the slot's generation before that slot can be reused.
/// The generation wraps, so after 2^32 reuses of one slot a very old handle can alias the live value.
#[derive(Debug)]
pub struct Pool<T> { slots: Vec<Slot<T>>, free: Vec<u32> }                 // Slot<T> { generation: u32, value: Option<T> }, private
impl<T> Pool<T> {
    pub fn with_capacity(n: usize) -> Self;                               // reserves n slots (capped at u32::MAX) in both the slab and the free list
    pub fn insert(&mut self, value: T) -> Handle<T>;                      // reuses a free slot; a new slot past the reserve grows the free list with the slab, so remove does not allocate
    pub fn remove(&mut self, handle: Handle<T>) -> Option<T>;             // bumps generation (wrapping); stale handle, removed slot or NONE gives None
    pub fn get(&self, handle: Handle<T>) -> Option<&T>;
    pub fn get_mut(&mut self, handle: Handle<T>) -> Option<&mut T>;
    pub fn iter(&self) -> impl Iterator<Item = (Handle<T>, &T)>;          // live entries, in slot order
}
/// A dense table of V keyed by a handle index, with the generation stored beside the value.
/// `get` and `remove` succeed only when the generation matches. Inserting `Handle::NONE` does nothing.
/// Replaces HashMap<Handle<T>, V>.
#[derive(Clone, Debug)]
pub struct HandleMap<T, V> { slots: Vec<Option<(u32, V)>>, _t: PhantomData<fn() -> T> }
impl<T, V> HandleMap<T, V> {
    pub const fn new() -> Self;
    pub fn with_capacity(n: usize) -> Self;                               // reserves n entries without lengthening
    pub fn insert(&mut self, handle: Handle<T>, value: V);
    pub fn get(&self, handle: Handle<T>) -> Option<&V>;
    pub fn remove(&mut self, handle: Handle<T>) -> Option<V>;
}
impl<T, V> Default for HandleMap<T, V> { /* new() */ }

/// A fixed buffer of N events. `push` does not allocate; it returns false and counts a drop when full.
/// `T` is `Copy`, so clearing the buffer runs no destructor.
#[derive(Clone, Debug)]
pub struct EventBuf<T, const N: usize> { items: ArrayVec<T, N>, dropped: u32 }
impl<T: Copy, const N: usize> EventBuf<T, N> {
    pub const fn new() -> Self;
    #[must_use]
    pub fn push(&mut self, event: T) -> bool;                             // dropped saturates at u32::MAX
    pub fn as_slice(&self) -> &[T];
    pub fn clear(&mut self);                                              // drops the events and resets the drop count
    pub fn dropped(&self) -> u32;                                         // refused pushes since the last clear
}
impl<T: Copy, const N: usize> Default for EventBuf<T, N> { /* new() */ }

/// A `Vec` whose capacity is frozen by `freeze`. Push past it panics while debug assertions are on;
/// in release it grows and prints one warning per scratch to stderr (`eprintln!`). `clear` keeps the capacity and the freeze.
#[derive(Clone, Debug)]
pub struct Scratch<T> { items: Vec<T>, frozen: Option<usize>, /* release only: */ warned: bool }
impl<T> Scratch<T> { pub fn with_capacity(n: usize) -> Self; pub fn clear(&mut self); pub fn push(&mut self, value: T); pub fn freeze(&mut self); /* records the current capacity */ pub fn as_slice(&self) -> &[T]; }

/// Capacities for arenas, pools, events, and asset bytes.
/// A missing field takes `Default`. An unknown field is a parse error.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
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
/// A field `check` rejected. `field` is the struct field name.
pub struct BudgetFault { pub field: &'static str, pub value: u32 }
impl MemBudgets {
    pub fn check(&self) -> Result<(), BudgetFault>;  // one table, inclusive. Defaults pass.
    // tick_arena_kib, frame_arena_kib: 1..=65_536 (64 MiB). Arena KiB may not be 0.
    // max_entities 1..=16_384, max_colliders 1..=4_096, max_draw_items 1..=4_096,
    // max_debug_lines 1..=16_384, max_events_per_frame 1..=128, max_voices 1..=32.
    // Those caps are performance.md §2.5. texture_mib 0..=48, mesh_mib 0..=16,
    // cpu_asset_mib 0..=32, audio_mib 0..=24 (§3.3). Asset MiB may be 0.
}
~~~

## Responsibilities / invariants
- Nothing here depends on another Rinne module (L0). Every other module takes its capacities from `MemBudgets` (in `EngineConfig.budgets`).
- A pool slot reuse bumps the generation: a stale handle reads as absent, never as another object. The generation wraps (`wrapping_add`), so after 2^32 reuses of one slot a very old handle can alias the live value; accepted for this engine.
- `FrameArena` never grows silently: exceeding the configured capacity panics in every build, with the arena label. The capacity counts alignment padding.
- `EventBuf` and `Scratch` overflow is observable (counter `OverflowDrops` in the overlay). `EventBuf::dropped` counts refused pushes since the last `clear` (saturating). `Scratch` past its frozen capacity panics only with debug assertions on; in release it grows and warns once per scratch on stderr.

## Performance & memory
- Hot path: arena bump allocation (a pointer add), pool/handle lookup (bounds check + generation compare), event push. All O(1), no syscalls.
- Allocation policy: this module is where the allocations of the others come from; it allocates only in `with_capacity` (init) and in `Pool::insert` when the slab is full (load time; budgets are sized so the steady state never hits it). When the slab grows, `insert` grows the free list to the same capacity, so `Pool::remove` never allocates afterwards.
- Layout: `Handle<T>` 8 B; `Slot<T>` = generation + payload (hot payloads small); `HandleMap` is a dense Vec indexed by handle index, so lookups are one array read.
- Budget share: 0.00 ms of the frame (cost lives in callers). Sizes: arenas 4.25 MiB, pools sized per asset kind.
- Measured by: size asserts (`Handle`, `ActionSet` etc.), `high_water` counters in the overlay, benches `pool_insert_remove` and `arena_alloc` (≤ 10 ns per small alloc; `arena_alloc` exists since R-005 and reports throughput per 1024 allocs), miri on the pool tests (no unsafe expected; if any appears it needs a miri test).
