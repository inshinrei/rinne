use std::alloc::Layout;
use std::fmt::{self, Write};
use std::marker::PhantomData;
use std::mem::size_of;

use arrayvec::ArrayVec;
use bumpalo::Bump;
use serde::{Deserialize, Serialize};

const _: () = assert!(size_of::<Handle<u32>>() == 8);
const _: () = assert!(size_of::<Handle<[u8; 64]>>() == 8);

/// Bump arena reset once per tick or frame. Only `Copy` values go in, so a reset drops nothing.
#[derive(Debug)]
pub struct FrameArena {
    bump: Bump,
    capacity: usize,
    high_water: usize,
    label: &'static str,
    after_slack: usize,
}

impl FrameArena {
    /// Creates an arena that can hold `bytes`, including alignment padding.
    ///
    /// The first chunk is touched here, then reset, so a new arena has no user bytes.
    /// An allocation past `bytes` panics in every build.
    pub fn with_capacity(label: &'static str, bytes: usize) -> Self {
        let mut bump = Bump::with_capacity(bytes);
        let full = bump.chunk_capacity();
        if full > 0 {
            // Touch the pages once. `reset` keeps this chunk, so later frames do not fault them in.
            let _touched = bump.alloc_slice_fill_copy(full, 0u8);
        }
        bump.reset();
        // The limit is the chunk's own size. A smaller limit makes bumpalo report no
        // remaining budget, and it treats that as unlimited when allocating a new chunk.
        let chunk = bump.allocated_bytes();
        bump.set_allocation_limit(Some(chunk));
        let mut arena = Self {
            bump,
            capacity: bytes,
            high_water: 0,
            label,
            after_slack: 0,
        };
        arena.reserve_slack();
        arena
    }

    /// Records the high-water mark, then resets the arena.
    ///
    /// The mark is the most user bytes seen since the previous reset. A reference from
    /// `alloc`, `slice_fill`, `vec`, or `fmt` cannot be held across this call.
    ///
    /// ```compile_fail,E0499
    /// let mut arena = rinne::mem::FrameArena::with_capacity("tick", 64);
    /// let kept = arena.alloc(1u32);
    /// arena.begin();
    /// let _ = kept;
    /// ```
    pub fn begin(&mut self) {
        let used = self.user_bytes();
        if used > self.high_water {
            self.high_water = used;
        }
        self.bump.reset();
        self.reserve_slack();
    }

    #[inline]
    #[track_caller]
    pub fn alloc<T: Copy>(&self, value: T) -> &mut T {
        match self.bump.try_alloc(value) {
            Ok(value) => value,
            Err(_) => self.exhausted(),
        }
    }

    #[inline]
    #[track_caller]
    pub fn slice_fill<T: Copy>(&self, n: usize, value: T) -> &mut [T] {
        match self.bump.try_alloc_slice_fill_copy(n, value) {
            Ok(slice) => slice,
            Err(_) => self.exhausted(),
        }
    }

    /// A short list. Growth leaves the old buffer in the arena, so use [`Self::vec_with_capacity`] when the length is known.
    #[inline]
    pub fn vec<T: Copy>(&self) -> bumpalo::collections::Vec<'_, T> {
        bumpalo::collections::Vec::new_in(&self.bump)
    }

    #[inline]
    #[track_caller]
    pub fn vec_with_capacity<T: Copy>(&self, n: usize) -> bumpalo::collections::Vec<'_, T> {
        let mut vec = bumpalo::collections::Vec::new_in(&self.bump);
        if vec.try_reserve_exact(n).is_err() {
            self.exhausted();
        }
        vec
    }

    #[track_caller]
    pub fn fmt(&self, args: std::fmt::Arguments<'_>) -> &str {
        let mut buf = bumpalo::collections::Vec::new_in(&self.bump);
        let mut writer = FmtBuf { buf: &mut buf };
        if writer.write_fmt(args).is_err() {
            self.exhausted();
        }
        let bytes = buf.into_bump_slice();
        std::str::from_utf8(bytes).expect("formatted text is utf-8")
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// The most user bytes [`begin`](Self::begin) has recorded. A new arena returns 0.
    #[inline]
    pub fn high_water(&self) -> usize {
        self.high_water
    }

    /// The chunk bumpalo created can be larger than `capacity`. Move the bump
    /// pointer past that extra space, so the chunk's remaining room is the
    /// configured budget. The allocation limit set in `with_capacity` then refuses
    /// a second chunk, and an allocation that does not fit fails.
    fn reserve_slack(&mut self) {
        let full = self.bump.chunk_capacity();
        let slack = full.saturating_sub(self.capacity);
        if slack > 0 {
            let layout = Layout::from_size_align(slack, 1).expect("slack fits in a layout");
            let _ = self.bump.alloc_layout(layout);
        }
        self.after_slack = self.bump.chunk_capacity();
        debug_assert!(self.after_slack <= self.capacity);
    }

    #[inline]
    fn user_bytes(&self) -> usize {
        self.after_slack.saturating_sub(self.bump.chunk_capacity())
    }

    #[inline]
    #[track_caller]
    fn exhausted(&self) -> ! {
        panic!(
            "frame arena {} exceeded capacity of {} bytes",
            self.label, self.capacity
        );
    }
}

struct FmtBuf<'a, 'b> {
    buf: &'a mut bumpalo::collections::Vec<'b, u8>,
}

impl Write for FmtBuf<'_, '_> {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        if self.buf.try_reserve(text.len()).is_err() {
            return Err(std::fmt::Error);
        }
        self.buf.extend_from_slice(text.as_bytes());
        Ok(())
    }
}

#[derive(Debug)]
pub struct Arenas {
    pub tick: FrameArena,
    pub frame: FrameArena,
}

impl Arenas {
    pub fn from_budgets(budgets: &MemBudgets) -> Self {
        Self {
            tick: FrameArena::with_capacity("tick", kib_to_bytes(budgets.tick_arena_kib)),
            frame: FrameArena::with_capacity("frame", kib_to_bytes(budgets.frame_arena_kib)),
        }
    }
}

fn kib_to_bytes(kib: u32) -> usize {
    (kib as usize).saturating_mul(1024)
}

/// An 8-byte generational index. `NONE` is never a live slot.
///
/// `Copy` does not depend on `T`. The phantom only brands the handle.
pub struct Handle<T> {
    index: u32,
    generation: u32,
    _t: PhantomData<fn() -> T>,
}

impl<T> Handle<T> {
    /// A handle that is never a live slot. Its index is `u32::MAX`.
    pub const NONE: Self = Self {
        index: u32::MAX,
        generation: 0,
        _t: PhantomData,
    };

    #[inline]
    pub fn is_none(self) -> bool {
        self.index == u32::MAX
    }

    #[inline]
    pub fn index(self) -> u32 {
        self.index
    }

    #[inline]
    fn live(index: u32, generation: u32) -> Self {
        Self {
            index,
            generation,
            _t: PhantomData,
        }
    }
}

impl<T> Copy for Handle<T> {}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && self.generation == other.generation
    }
}

impl<T> Eq for Handle<T> {}

impl<T> std::hash::Hash for Handle<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.index.hash(state);
        self.generation.hash(state);
    }
}

impl<T> std::fmt::Debug for Handle<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Handle")
            .field("index", &self.index)
            .field("generation", &self.generation)
            .finish()
    }
}

#[derive(Debug)]
struct Slot<T> {
    generation: u32,
    value: Option<T>,
}

/// A slab of `T` addressed by [`Handle<T>`].
///
/// `remove` bumps the slot's generation before that slot can be reused.
/// The generation wraps, so after `2^32` reuses of one slot a very old handle can alias the live value.
#[derive(Debug)]
pub struct Pool<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
}

impl<T> Pool<T> {
    /// Reserves `n` slots so `n` inserts do not allocate.
    /// An insert past that reserve grows the free list with the slab, so `remove` does not allocate.
    pub fn with_capacity(n: usize) -> Self {
        let n = n.min(u32::MAX as usize);
        Self {
            slots: Vec::with_capacity(n),
            free: Vec::with_capacity(n),
        }
    }

    pub fn insert(&mut self, value: T) -> Handle<T> {
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.value = Some(value);
            return Handle::live(index, slot.generation);
        }
        assert!(self.slots.len() < u32::MAX as usize, "pool index exhausted");
        let index = self.slots.len() as u32;
        self.slots.push(Slot {
            generation: 0,
            value: Some(value),
        });
        let spare = self.slots.capacity() - self.free.len();
        self.free.reserve_exact(spare);
        Handle::live(index, 0)
    }

    /// Removes the live value for `handle`.
    ///
    /// A stale handle, a removed slot, and [`Handle::NONE`] return `None`.
    pub fn remove(&mut self, handle: Handle<T>) -> Option<T> {
        let slot = self.slot_mut(handle)?;
        if slot.generation != handle.generation {
            return None;
        }
        let value = slot.value.take()?;
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(handle.index);
        Some(value)
    }

    /// The live value for `handle`, if the generation matches.
    #[inline]
    pub fn get(&self, handle: Handle<T>) -> Option<&T> {
        let slot = self.slot(handle)?;
        if slot.generation != handle.generation {
            return None;
        }
        slot.value.as_ref()
    }

    /// The live value for `handle`, if the generation matches.
    #[inline]
    pub fn get_mut(&mut self, handle: Handle<T>) -> Option<&mut T> {
        let slot = self.slot_mut(handle)?;
        if slot.generation != handle.generation {
            return None;
        }
        slot.value.as_mut()
    }

    /// Live entries, in slot order.
    pub fn iter(&self) -> impl Iterator<Item = (Handle<T>, &T)> {
        self.slots.iter().enumerate().filter_map(|(index, slot)| {
            let value = slot.value.as_ref()?;
            let index = u32::try_from(index).expect("pool index fits in u32");
            Some((Handle::live(index, slot.generation), value))
        })
    }

    #[inline]
    fn slot(&self, handle: Handle<T>) -> Option<&Slot<T>> {
        if handle.is_none() {
            return None;
        }
        self.slots.get(handle.index as usize)
    }

    #[inline]
    fn slot_mut(&mut self, handle: Handle<T>) -> Option<&mut Slot<T>> {
        if handle.is_none() {
            return None;
        }
        self.slots.get_mut(handle.index as usize)
    }
}

/// A dense table of `V` keyed by a handle index, with the generation stored beside the value.
///
/// `get` and `remove` succeed only when the generation matches. Inserting [`Handle::NONE`] does nothing.
#[derive(Clone, Debug)]
pub struct HandleMap<T, V> {
    slots: Vec<Option<(u32, V)>>,
    _t: PhantomData<fn() -> T>,
}

impl<T, V> HandleMap<T, V> {
    pub const fn new() -> Self {
        Self {
            slots: Vec::new(),
            _t: PhantomData,
        }
    }

    pub fn with_capacity(n: usize) -> Self {
        Self {
            slots: Vec::with_capacity(n),
            _t: PhantomData,
        }
    }

    pub fn insert(&mut self, handle: Handle<T>, value: V) {
        if handle.is_none() {
            return;
        }
        let index = handle.index as usize;
        if index >= self.slots.len() {
            self.slots.resize_with(index + 1, || None);
        }
        self.slots[index] = Some((handle.generation, value));
    }

    pub fn get(&self, handle: Handle<T>) -> Option<&V> {
        if handle.is_none() {
            return None;
        }
        let (generation, value) = self.slots.get(handle.index as usize)?.as_ref()?;
        (*generation == handle.generation).then_some(value)
    }

    pub fn remove(&mut self, handle: Handle<T>) -> Option<V> {
        if handle.is_none() {
            return None;
        }
        let slot = self.slots.get_mut(handle.index as usize)?;
        let (generation, _) = slot.as_ref()?;
        if *generation != handle.generation {
            return None;
        }
        slot.take().map(|(_, value)| value)
    }
}

impl<T, V> Default for HandleMap<T, V> {
    fn default() -> Self {
        Self::new()
    }
}

/// A fixed buffer of `N` events. `push` does not allocate.
///
/// `T` is `Copy`, so clearing the buffer does not run a destructor that could allocate.
#[derive(Clone, Debug)]
pub struct EventBuf<T, const N: usize> {
    items: ArrayVec<T, N>,
    dropped: u32,
}

impl<T: Copy, const N: usize> EventBuf<T, N> {
    /// An empty buffer with a zero drop count.
    pub const fn new() -> Self {
        Self {
            items: ArrayVec::new_const(),
            dropped: 0,
        }
    }

    /// Appends `event`. Returns `false` and counts a drop when the buffer is full.
    #[must_use]
    pub fn push(&mut self, event: T) -> bool {
        if self.items.try_push(event).is_err() {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        true
    }

    #[inline]
    pub fn as_slice(&self) -> &[T] {
        self.items.as_slice()
    }

    /// Drops the stored events and resets the drop count.
    pub fn clear(&mut self) {
        self.items.clear();
        self.dropped = 0;
    }

    /// How many pushes have been refused since the last [`clear`](Self::clear).
    #[inline]
    pub fn dropped(&self) -> u32 {
        self.dropped
    }
}

impl<T: Copy, const N: usize> Default for EventBuf<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

/// A `Vec` whose capacity is frozen by [`freeze`](Self::freeze).
///
/// `push` past that capacity panics while debug assertions are on. In release it grows
/// and prints one warning per scratch to stderr. `clear` keeps the capacity and the freeze.
#[derive(Clone, Debug)]
pub struct Scratch<T> {
    items: Vec<T>,
    frozen: Option<usize>,
    #[cfg(not(debug_assertions))]
    warned: bool,
}

impl<T> Scratch<T> {
    pub fn with_capacity(n: usize) -> Self {
        Self {
            items: Vec::with_capacity(n),
            frozen: None,
            #[cfg(not(debug_assertions))]
            warned: false,
        }
    }

    /// Drops the items. The capacity and the freeze stay.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    #[track_caller]
    pub fn push(&mut self, value: T) {
        if let Some(limit) = self.frozen
            && self.items.len() >= limit
        {
            self.over_capacity(limit);
        }
        self.items.push(value);
    }

    /// Records the current capacity. Later pushes past it follow the overflow rule.
    pub fn freeze(&mut self) {
        self.frozen = Some(self.items.capacity());
    }

    #[inline]
    pub fn as_slice(&self) -> &[T] {
        self.items.as_slice()
    }

    #[track_caller]
    fn over_capacity(&mut self, limit: usize) {
        #[cfg(debug_assertions)]
        {
            panic!("scratch push past frozen capacity {limit}");
        }
        #[cfg(not(debug_assertions))]
        if !self.warned {
            eprintln!("scratch push past frozen capacity {limit}");
            self.warned = true;
        }
    }
}

/// Capacities for arenas, pools, events, and asset bytes.
///
/// A missing field takes [`Default`]. An unknown field is a parse error.
/// [`MemBudgets::check`] rejects a value outside its inclusive range.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct MemBudgets {
    pub tick_arena_kib: u32,
    pub frame_arena_kib: u32,
    pub max_entities: u32,
    pub max_colliders: u32,
    pub max_draw_items: u32,
    pub max_debug_lines: u32,
    pub max_events_per_frame: u32,
    pub max_voices: u32,
    pub texture_mib: u32,
    pub mesh_mib: u32,
    pub cpu_asset_mib: u32,
    pub audio_mib: u32,
}

impl Default for MemBudgets {
    fn default() -> Self {
        Self {
            tick_arena_kib: 256,
            frame_arena_kib: 4096,
            max_entities: 16384,
            max_colliders: 4096,
            max_draw_items: 4096,
            max_debug_lines: 16384,
            max_events_per_frame: 128,
            max_voices: 32,
            texture_mib: 48,
            mesh_mib: 16,
            cpu_asset_mib: 32,
            audio_mib: 24,
        }
    }
}

/// 64 MiB. A larger KiB value must not reach `Bump::with_capacity`.
const MAX_ARENA_KIB: u32 = 64 * 1024;

/// A budget field outside the inclusive range in [`MemBudgets::check`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetFault {
    pub field: &'static str,
    pub value: u32,
}

impl fmt::Display for BudgetFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {} out of range", self.field, self.value)
    }
}

impl MemBudgets {
    /// The first field outside its inclusive range. Defaults pass.
    pub fn check(&self) -> Result<(), BudgetFault> {
        let rows = [
            ("tick_arena_kib", self.tick_arena_kib, 1, MAX_ARENA_KIB),
            ("frame_arena_kib", self.frame_arena_kib, 1, MAX_ARENA_KIB),
            ("max_entities", self.max_entities, 1, 16_384),
            ("max_colliders", self.max_colliders, 1, 4_096),
            ("max_draw_items", self.max_draw_items, 1, 4_096),
            ("max_debug_lines", self.max_debug_lines, 1, 16_384),
            ("max_events_per_frame", self.max_events_per_frame, 1, 128),
            ("max_voices", self.max_voices, 1, 32),
            ("texture_mib", self.texture_mib, 0, 48),
            ("mesh_mib", self.mesh_mib, 0, 16),
            ("cpu_asset_mib", self.cpu_asset_mib, 0, 32),
            ("audio_mib", self.audio_mib, 0, 24),
        ];
        for (field, value, min, max) in rows {
            if !(min..=max).contains(&value) {
                return Err(BudgetFault { field, value });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Pool;

    #[test]
    fn free_list_capacity_tracks_the_slab() {
        let mut pool = Pool::with_capacity(2);
        let handles: Vec<_> = (0..3).map(|i| pool.insert(i)).collect();
        assert!(pool.free.capacity() >= pool.slots.capacity());
        for handle in handles {
            pool.remove(handle);
        }
        assert!(pool.free.capacity() >= pool.slots.capacity());
    }
}
