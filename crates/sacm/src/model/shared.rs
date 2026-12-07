//! Storage that clones of a `Document` share until one of them writes (LIB-EDIT-027):
//! an edit copies only the chunk, element or shard it changes.
//!
//! Every write goes through [`Arc::make_mut`], which copies what another clone still
//! holds and writes in place what only this one holds. So a write never changes another
//! clone, and a clone costs a pointer per chunk and per shard. Neither type has an
//! iteration API that a caller could observe an order through.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Index;
use std::sync::Arc;

use super::ElementId;

/// The handles one chunk of an [`Arena`] holds.
const CHUNK: usize = 64;
/// The shards of a [`Shards`] map: one per value of a hash's low byte.
const SHARDS: usize = 256;

/// Elements by handle, each with its slot, in chunks that clones share until one writes.
///
/// A handle is the index of its entry, given out by [`push`](Self::push) in order and
/// never reused: [`free`](Self::free) empties an entry and keeps the rest where they are.
pub(super) struct Arena<T> {
    /// Chunks of `CHUNK` entries; only the last may hold fewer.
    chunks: Vec<Arc<Vec<Entry<T>>>>,
    /// The number of entries that hold an element.
    live: usize,
}

/// One handle of an [`Arena`].
struct Entry<T> {
    /// The element; `None` once deleted. A handle is never reused.
    element: Option<Arc<T>>,
    /// Its index among its parent's children, or among the roots (ADR 0036 D3).
    slot: usize,
}

impl<T> Clone for Entry<T> {
    /// Shares the element: no `T: Clone` is needed.
    fn clone(&self) -> Self {
        Self {
            element: self.element.clone(),
            slot: self.slot,
        }
    }
}

impl<T> Clone for Arena<T> {
    /// Shares every chunk: a pointer per `CHUNK` handles.
    fn clone(&self) -> Self {
        Self {
            chunks: self.chunks.clone(),
            live: self.live,
        }
    }
}

impl<T> Default for Arena<T> {
    /// An arena that has given out no handle.
    fn default() -> Self {
        Self {
            chunks: Vec::new(),
            live: 0,
        }
    }
}

impl<T> Arena<T> {
    /// The element of `handle`; `None` for a freed handle or one never given out.
    pub(super) fn get(&self, handle: usize) -> Option<&T> {
        self.entry(handle)?.element.as_deref()
    }

    /// The number of handles given out, freed ones included: the next handle.
    pub(super) fn handles(&self) -> usize {
        match self.chunks.split_last() {
            Some((last, full)) => full.len() * CHUNK + last.len(),
            None => 0,
        }
    }

    /// The number of handles that hold an element.
    pub(super) fn live(&self) -> usize {
        self.live
    }

    /// The slot of `handle`; 0 for a handle it does not hold.
    pub(super) fn slot(&self, handle: usize) -> usize {
        self.entry(handle)
            .filter(|entry| entry.element.is_some())
            .map_or(0, |entry| entry.slot)
    }

    /// The entry of `handle`, if it was given out.
    fn entry(&self, handle: usize) -> Option<&Entry<T>> {
        self.chunks.get(handle / CHUNK)?.get(handle % CHUNK)
    }
}

impl<T: Clone> Arena<T> {
    /// The element of `handle`, copied first if a clone shares it: its chunk, then the
    /// element itself. `None`, copying nothing, for a handle it does not hold.
    pub(super) fn get_mut(&mut self, handle: usize) -> Option<&mut T> {
        let chunk = self.chunks.get_mut(handle / CHUNK)?;
        // Read first: a handle it does not hold copies nothing.
        chunk.get(handle % CHUNK)?.element.as_ref()?;
        let entry = Arc::make_mut(chunk).get_mut(handle % CHUNK)?;
        entry.element.as_mut().map(Arc::make_mut)
    }

    /// Sets the slot of `handle`, which it holds. Writes, and so copies a shared chunk,
    /// only when `slot` differs from the one held.
    pub(super) fn set_slot(&mut self, handle: usize, slot: usize) {
        let Some(chunk) = self.chunks.get_mut(handle / CHUNK) else {
            return;
        };
        if chunk
            .get(handle % CHUNK)
            .is_some_and(|entry| entry.slot != slot)
        {
            if let Some(entry) = Arc::make_mut(chunk).get_mut(handle % CHUNK) {
                entry.slot = slot;
            }
        }
    }

    /// Adds `element` with `slot` under the next handle, and returns that handle.
    ///
    /// A new chunk has room for `CHUNK` entries, and so does the copy of a shared last
    /// chunk, so that the pushes that fill it do not grow it again.
    pub(super) fn push(&mut self, element: T, slot: usize) -> usize {
        let handle = self.handles();
        if handle % CHUNK == 0 {
            self.chunks.push(Arc::new(Vec::with_capacity(CHUNK)));
        }
        if let Some(last) = self.chunks.last_mut() {
            if Arc::get_mut(last).is_none() {
                let mut owned = Vec::with_capacity(CHUNK);
                owned.extend(last.iter().cloned());
                *last = Arc::new(owned);
            }
            Arc::make_mut(last).push(Entry {
                element: Some(Arc::new(element)),
                slot,
            });
            self.live += 1;
        }
        handle
    }

    /// Empties the entry of `handle` and returns its element; `None`, changing nothing,
    /// for a handle it does not hold. The handle is not reused, and no other moves.
    pub(super) fn free(&mut self, handle: usize) -> Option<Arc<T>> {
        let chunk = self.chunks.get_mut(handle / CHUNK)?;
        // Read first: a handle it does not hold copies nothing.
        chunk.get(handle % CHUNK)?.element.as_ref()?;
        let freed = Arc::make_mut(chunk).get_mut(handle % CHUNK)?.element.take();
        if freed.is_some() {
            self.live = self.live.saturating_sub(1);
        }
        freed
    }
}

#[cfg(test)]
impl<T> Arena<T> {
    /// Whether this arena and `other` share the element of `handle`, as clones do until
    /// one writes it: for the document's tests.
    pub(super) fn shares(&self, other: &Self, handle: usize) -> bool {
        let mine = self.entry(handle).and_then(|entry| entry.element.as_ref());
        let theirs = other.entry(handle).and_then(|entry| entry.element.as_ref());
        match (mine, theirs) {
            (Some(mine), Some(theirs)) => Arc::ptr_eq(mine, theirs),
            _ => false,
        }
    }
}

/// Reads only; there is no `IndexMut`, so a write cannot skip copy-on-write.
impl<T> Index<usize> for Arena<T> {
    type Output = T;

    /// The element of `handle`, which the arena holds.
    #[expect(
        clippy::expect_used,
        reason = "invariant: the document lists only handles it holds"
    )]
    fn index(&self, handle: usize) -> &T {
        self.get(handle)
            .expect("invariant: the document lists only handles it holds")
    }
}

/// A map by id, in `SHARDS` shards that clones share until one writes.
///
/// It is only looked up, never iterated, so nothing observable depends on the order of
/// its entries.
pub(super) struct Shards<V> {
    /// Exactly `SHARDS` maps; the shard of an id is `shard(id)`.
    shards: Vec<Arc<HashMap<ElementId, V>>>,
    /// The number of entries in all shards.
    len: usize,
}

impl<V> Clone for Shards<V> {
    /// Shares every shard: a pointer per shard.
    fn clone(&self) -> Self {
        Self {
            shards: self.shards.clone(),
            len: self.len,
        }
    }
}

impl<V> Default for Shards<V> {
    /// An empty map, whose shards share one empty map.
    fn default() -> Self {
        let empty = Arc::new(HashMap::new());
        Self {
            shards: (0..SHARDS).map(|_| Arc::clone(&empty)).collect(),
            len: 0,
        }
    }
}

/// The shard of `id`: the low byte of a fixed hash, which is the same in every clone.
fn shard(id: &str) -> usize {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    usize::from(hasher.finish().to_le_bytes()[0])
}

impl<V: Clone> Shards<V> {
    /// The number of entries.
    pub(super) fn len(&self) -> usize {
        self.len
    }

    /// The value of `id`, if the map holds it.
    pub(super) fn get(&self, id: &str) -> Option<&V> {
        self.shards.get(shard(id))?.get(id)
    }

    /// Whether the map holds `id`.
    pub(super) fn contains_key(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    /// The value of `id`, to change. Copies a shared shard only when it holds `id`.
    pub(super) fn get_mut(&mut self, id: &str) -> Option<&mut V> {
        let held = self.shards.get_mut(shard(id))?;
        if !held.contains_key(id) {
            return None;
        }
        Arc::make_mut(held).get_mut(id)
    }

    /// Sets the value of `id`, and returns the value it replaced.
    pub(super) fn insert(&mut self, id: ElementId, value: V) -> Option<V> {
        let replaced = Arc::make_mut(self.shard_mut(id.as_str())).insert(id, value);
        if replaced.is_none() {
            self.len += 1;
        }
        replaced
    }

    /// Removes `id`, and returns its value. Copies a shared shard only when it holds `id`.
    pub(super) fn remove(&mut self, id: &str) -> Option<V> {
        let held = self.shards.get_mut(shard(id))?;
        if !held.contains_key(id) {
            return None;
        }
        let removed = Arc::make_mut(held).remove(id);
        if removed.is_some() {
            self.len = self.len.saturating_sub(1);
        }
        removed
    }

    /// The value of `id`, to change, added as the default first if the map lacks it.
    pub(super) fn get_or_default(&mut self, id: &ElementId) -> &mut V
    where
        V: Default,
    {
        #[expect(
            clippy::expect_used,
            reason = "invariant: a map has a shard for every hash byte"
        )]
        let held = self
            .shards
            .get_mut(shard(id.as_str()))
            .expect("invariant: a map has a shard for every hash byte");
        let held = Arc::make_mut(held);
        if !held.contains_key(id.as_str()) {
            self.len += 1;
        }
        held.entry(id.clone()).or_default()
    }

    /// Every value, in no particular order: for the document's debug-only checks.
    #[cfg(debug_assertions)]
    pub(super) fn values(&self) -> impl Iterator<Item = &V> {
        self.shards.iter().flat_map(|held| held.values())
    }

    /// The shard of `id`, to change.
    #[expect(
        clippy::expect_used,
        reason = "invariant: a map has a shard for every hash byte"
    )]
    fn shard_mut(&mut self, id: &str) -> &mut Arc<HashMap<ElementId, V>> {
        self.shards
            .get_mut(shard(id))
            .expect("invariant: a map has a shard for every hash byte")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Arena, CHUNK, Shards};
    use crate::model::ElementId;

    /// An arena of `n` elements, the `i`-th `i * 10` in slot `i`.
    fn arena(n: usize) -> Arena<usize> {
        let mut arena = Arena::default();
        for i in 0..n {
            assert_eq!(arena.push(i * 10, i), i, "handles are given out in order");
        }
        arena
    }

    /// Whether the two arenas share the chunk that holds `handle`.
    fn share_chunk(a: &Arena<usize>, b: &Arena<usize>, handle: usize) -> bool {
        match (a.chunks.get(handle / CHUNK), b.chunks.get(handle / CHUNK)) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    #[test]
    fn a_write_to_one_clone_of_an_arena_leaves_the_other_unchanged() {
        let original = arena(CHUNK * 2 + 5);
        let mut edited = original.clone();
        assert!(share_chunk(&original, &edited, 0) && share_chunk(&original, &edited, CHUNK));

        if let Some(element) = edited.get_mut(3) {
            *element = 7;
        }
        edited.set_slot(CHUNK + 1, 99);
        let pushed = edited.push(1234, 0);
        assert_eq!(edited.free(4).as_deref(), Some(&40));

        assert_eq!((original.get(3), original.get(4)), (Some(&30), Some(&40)));
        assert_eq!(original.slot(CHUNK + 1), CHUNK + 1);
        assert_eq!(
            (original.handles(), original.live()),
            (CHUNK * 2 + 5, CHUNK * 2 + 5)
        );
        assert_eq!(original.get(pushed), None);
        assert_eq!((edited.get(3), edited.get(4)), (Some(&7), None));
        assert_eq!(
            (edited.slot(CHUNK + 1), edited.get(pushed)),
            (99, Some(&1234))
        );
        assert_eq!(
            (edited.handles(), edited.live()),
            (CHUNK * 2 + 6, CHUNK * 2 + 5)
        );
        // Only the chunks written were copied: the second chunk, holding the slot, and
        // the first and last ones, holding the element, the freed entry and the push.
        assert!(!share_chunk(&original, &edited, 0));
        assert!(!share_chunk(&original, &edited, CHUNK));
        assert!(!share_chunk(&original, &edited, 2 * CHUNK));
    }

    #[test]
    fn a_write_copies_only_the_chunk_and_the_element_it_changes() {
        let original = arena(CHUNK * 3);
        let mut edited = original.clone();
        if let Some(element) = edited.get_mut(CHUNK + 2) {
            *element += 1;
        }
        assert!(share_chunk(&original, &edited, 0));
        assert!(!share_chunk(&original, &edited, CHUNK));
        assert!(share_chunk(&original, &edited, 2 * CHUNK));
        // Within the copied chunk, the other elements are still shared.
        let (Some(before), Some(after)) = (original.chunks.get(1), edited.chunks.get(1)) else {
            panic!("LIB-EDIT-027: both arenas have a second chunk");
        };
        for (offset, (a, b)) in before.iter().zip(after.iter()).enumerate() {
            let (Some(a), Some(b)) = (&a.element, &b.element) else {
                panic!("LIB-EDIT-027: every element of the chunk is held");
            };
            assert_eq!(Arc::ptr_eq(a, b), offset != 2, "element {offset}");
        }
        assert_eq!(original.get(CHUNK + 2), Some(&((CHUNK + 2) * 10)));
        assert_eq!(edited.get(CHUNK + 2), Some(&((CHUNK + 2) * 10 + 1)));
    }

    #[test]
    fn set_slot_with_the_slot_held_copies_nothing() {
        let original = arena(CHUNK + 1);
        let mut edited = original.clone();
        for handle in 0..=CHUNK {
            edited.set_slot(handle, handle);
        }
        assert!(share_chunk(&original, &edited, 0) && share_chunk(&original, &edited, CHUNK));
        assert_eq!(original.chunks.first().map(Arc::strong_count), Some(2));
        // A different slot copies the one chunk, which no longer counts the clone.
        edited.set_slot(1, 5);
        assert_eq!(original.chunks.first().map(Arc::strong_count), Some(1));
        assert_eq!((original.slot(1), edited.slot(1)), (1, 5));
        assert!(share_chunk(&original, &edited, CHUNK));
    }

    #[test]
    fn free_keeps_every_other_handle_and_never_reuses_one() {
        let mut arena = arena(CHUNK + 3);
        assert_eq!(arena.free(1).as_deref(), Some(&10));
        assert_eq!(arena.free(1), None, "a freed handle is freed once");
        assert_eq!(arena.free(CHUNK * 9), None, "a handle never given out");
        assert_eq!((arena.handles(), arena.live()), (CHUNK + 3, CHUNK + 2));
        for handle in (0..CHUNK + 3).filter(|&handle| handle != 1) {
            assert_eq!(arena.get(handle), Some(&(handle * 10)), "handle {handle}");
            assert_eq!(arena.slot(handle), handle, "handle {handle}");
        }
        assert_eq!((arena.get(1), arena.slot(1)), (None, 0));
        assert_eq!(
            arena.get_mut(1),
            None,
            "a freed handle has nothing to change"
        );
        assert_eq!(
            arena.push(5, 0),
            CHUNK + 3,
            "the next handle, not the freed one"
        );
        assert_eq!(arena.get(1), None);
        assert_eq!(arena.live(), CHUNK + 3);
    }

    #[test]
    fn a_handle_the_arena_does_not_hold_copies_no_chunk() {
        let mut original = arena(3);
        assert_eq!(original.free(1).as_deref(), Some(&10));
        let mut edited = original.clone();
        assert_eq!(edited.get_mut(1), None);
        assert_eq!(edited.free(1), None);
        assert_eq!(edited.get_mut(CHUNK * 4), None);
        edited.set_slot(CHUNK * 4, 1);
        assert!(share_chunk(&original, &edited, 0), "a miss copies nothing");
        assert_eq!((edited.handles(), edited.live()), (3, 2));
    }

    #[test]
    fn a_shared_last_chunk_is_copied_with_room_for_a_whole_chunk() {
        let original = arena(3);
        let mut edited = original.clone();
        edited.push(30, 3);
        let capacity = edited.chunks.first().map(|chunk| chunk.capacity());
        assert_eq!(capacity, Some(CHUNK));
        assert_eq!(original.handles(), 3);
        assert_eq!(edited.handles(), 4);
    }

    /// Whether the two maps share every shard.
    fn share_all<V>(a: &Shards<V>, b: &Shards<V>) -> bool {
        a.shards.len() == b.shards.len()
            && a.shards
                .iter()
                .zip(&b.shards)
                .all(|(a, b)| Arc::ptr_eq(a, b))
    }

    /// How many shards the two maps do not share.
    fn copied<V>(a: &Shards<V>, b: &Shards<V>) -> usize {
        a.shards
            .iter()
            .zip(&b.shards)
            .filter(|(a, b)| !Arc::ptr_eq(a, b))
            .count()
    }

    #[test]
    fn a_write_to_one_clone_of_a_map_leaves_the_other_unchanged() {
        let mut original: Shards<usize> = Shards::default();
        for i in 0..1000 {
            original.insert(ElementId::new(format!("e{i}")), i);
        }
        let mut edited = original.clone();
        assert!(share_all(&original, &edited));

        if let Some(value) = edited.get_mut("e1") {
            *value = 7;
        }
        assert_eq!(copied(&original, &edited), 1);
        assert_eq!(edited.remove("e2"), Some(2));
        assert_eq!(edited.insert(ElementId::new("new"), 5), None);
        *edited.get_or_default(&ElementId::new("other")) += 3;

        assert_eq!(
            (original.get("e1"), original.get("e2")),
            (Some(&1), Some(&2))
        );
        assert!(!original.contains_key("new") && !original.contains_key("other"));
        assert_eq!(original.len(), 1000);
        assert_eq!((edited.get("e1"), edited.get("e2")), (Some(&7), None));
        assert_eq!(
            (edited.get("new"), edited.get("other")),
            (Some(&5), Some(&3))
        );
        assert_eq!(edited.len(), 1001);
        assert!(copied(&original, &edited) <= 4);
    }

    #[test]
    fn a_map_copies_no_shard_for_an_id_it_lacks() {
        let mut original: Shards<usize> = Shards::default();
        original.insert(ElementId::new("held"), 1);
        let mut edited = original.clone();
        assert_eq!(edited.get_mut("absent"), None);
        assert_eq!(edited.remove("absent"), None);
        assert!(share_all(&original, &edited), "a miss copies nothing");
        assert_eq!(edited.len(), 1);
        // A replaced value is not counted twice.
        assert_eq!(edited.insert(ElementId::new("held"), 2), Some(1));
        assert_eq!(*edited.get_or_default(&ElementId::new("held")), 2);
        assert_eq!(edited.len(), 1);
        assert_eq!(original.get("held"), Some(&1));
    }
}
