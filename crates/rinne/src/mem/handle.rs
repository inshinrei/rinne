use std::marker::PhantomData;
use std::mem::size_of;

const _: () = assert!(size_of::<Handle<u32>>() == 8);
const _: () = assert!(size_of::<Handle<[u8; 64]>>() == 8);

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
