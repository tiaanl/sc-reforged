use std::marker::PhantomData;

use ahash::HashMap;
use bevy_ecs::component::Component;
use generational_arena::{Arena, Index};

#[derive(Component)]
pub struct Handle<T>(Index, PhantomData<fn() -> T>);

impl<T> Handle<T> {
    /// Returns the handle's index without its type.
    pub(in crate::engine) fn to_index(self) -> Index {
        self.0
    }

    /// Restores a handle from an index returned by [`Handle::to_index`] for the same type.
    pub(in crate::engine) fn from_index(index: Index) -> Self {
        Self(index, PhantomData)
    }
}

impl<T> Clone for Handle<T> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Handle<T> {}

impl<T> std::fmt::Debug for Handle<T> {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Id").field(&self.0).finish()
    }
}

impl<T> std::fmt::Display for Handle<T> {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.0, f)
    }
}

impl<T> Eq for Handle<T> {}

impl<T> std::hash::Hash for Handle<T> {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<T> Ord for Handle<T> {
    #[inline]
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

impl<T> PartialEq for Handle<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        // Ignore [PhantomData].
        self.0 == other.0
    }
}

impl<T> PartialOrd for Handle<T> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

pub struct Storage<T, Stored = T> {
    arena: Arena<Stored>,
    _marker: PhantomData<fn() -> T>,
}

impl<T, Stored> Storage<T, Stored> {
    #[inline]
    pub fn get(&self, id: Handle<T>) -> Option<&Stored> {
        self.arena.get(id.0)
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.arena.len()
    }

    #[inline]
    pub fn get_mut(&mut self, id: Handle<T>) -> Option<&mut Stored> {
        self.arena.get_mut(id.0)
    }

    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = (Handle<T>, &Stored)> {
        self.arena.iter().map(|(i, s)| (Handle(i, PhantomData), s))
    }

    #[inline]
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Handle<T>, &mut Stored)> {
        self.arena
            .iter_mut()
            .map(|(i, s)| (Handle(i, PhantomData), s))
    }

    #[inline]
    pub fn clear(&mut self) {
        self.arena.clear()
    }

    #[inline]
    pub fn insert(&mut self, value: Stored) -> Handle<T> {
        Handle(self.arena.insert(value), PhantomData)
    }
}

impl<T, Stored> Default for Storage<T, Stored> {
    fn default() -> Self {
        Self {
            arena: Arena::default(),
            _marker: PhantomData,
        }
    }
}

pub struct StorageMap<K, T, Stored = T> {
    storage: Storage<T, Stored>,
    lookup: HashMap<K, Handle<T>>,
}

impl<K, T, Stored> Default for StorageMap<K, T, Stored> {
    fn default() -> Self {
        Self {
            storage: Storage::default(),
            lookup: HashMap::default(),
        }
    }
}

impl<K, T, Stored> StorageMap<K, T, Stored>
where
    K: Eq + std::hash::Hash,
{
    #[inline]
    pub fn get(&self, handle: Handle<T>) -> Option<&Stored> {
        self.storage.get(handle)
    }

    #[inline]
    pub fn get_mut(&mut self, handle: Handle<T>) -> Option<&mut Stored> {
        self.storage.get_mut(handle)
    }

    /// Looks up a handle using a borrowed key, such as a string slice.
    pub fn get_handle_by_key<Q>(&self, key: &Q) -> Option<Handle<T>>
    where
        K: std::borrow::Borrow<Q>,
        Q: Eq + std::hash::Hash + ?Sized,
    {
        self.lookup.get(key).copied()
    }

    /// Looks up a stored value by key, accepting borrowed keys such as a string slice.
    pub fn get_by_key<Q>(&self, key: &Q) -> Option<&Stored>
    where
        K: std::borrow::Borrow<Q>,
        Q: Eq + std::hash::Hash + ?Sized,
    {
        self.lookup.get(key).and_then(|h| self.storage.get(*h))
    }

    /// Looks up a mutable value using a borrowed key, such as a string slice.
    pub fn get_by_key_mut<Q>(&mut self, key: &Q) -> Option<&mut Stored>
    where
        K: std::borrow::Borrow<Q>,
        Q: Eq + std::hash::Hash + ?Sized,
    {
        self.lookup.get(key).and_then(|h| self.storage.get_mut(*h))
    }

    /// Returns the handle for an existing key or inserts a new value.
    ///
    /// The second return value is `true` if a new entry was inserted.
    pub fn get_or_insert_with(
        &mut self,
        key: K,
        create: impl FnOnce() -> Stored,
    ) -> (Handle<T>, bool) {
        use std::collections::hash_map::Entry;
        match self.lookup.entry(key) {
            Entry::Occupied(entry) => (*entry.get(), false),
            Entry::Vacant(entry) => {
                let handle = self.storage.insert(create());
                entry.insert(handle);
                (handle, true)
            }
        }
    }

    /// Iterates over stored values and their handles in arena order.
    pub fn iter(&self) -> impl Iterator<Item = (Handle<T>, &Stored)> {
        self.storage.iter()
    }

    /// Inserts a value or replaces an equal key's value without changing its handle.
    pub fn insert(&mut self, key: K, value: Stored) -> Handle<T> {
        use std::collections::hash_map::Entry;

        match self.lookup.entry(key) {
            Entry::Occupied(entry) => {
                let handle = *entry.get();
                *self.storage.get_mut(handle).unwrap() = value;
                handle
            }
            Entry::Vacant(entry) => {
                let handle = self.storage.insert(value);
                entry.insert(handle);
                handle
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Handle, Storage, StorageMap};

    /// Equal values occupy distinct slots and can be changed independently.
    #[test]
    fn storage_assigns_independent_handles_to_equal_values() {
        let mut storage = Storage::<String>::default();
        assert_eq!(storage.len(), 0);
        assert_eq!(storage.iter().count(), 0);
        assert_eq!(storage.iter_mut().count(), 0);

        let first = storage.insert("item".into());
        let second = storage.insert("item".into());
        assert_ne!(first, second);
        assert_eq!(storage.len(), 2);

        storage.get_mut(first).unwrap().push_str(" A");
        assert_eq!(storage.get(first).unwrap(), "item A");
        assert_eq!(storage.get(second).unwrap(), "item");
    }

    /// Both iterators pair each value with its original handle even after growth.
    #[test]
    fn storage_iteration_preserves_handle_value_pairs() {
        let mut storage = Storage::<usize>::default();
        let handles: Vec<_> = (0..256).map(|i| storage.insert(i)).collect();

        for (handle, value) in storage.iter_mut() {
            assert_eq!(handle, handles[*value]);
            *value += 1;
        }

        let mut seen = std::collections::HashSet::new();
        for (handle, &value) in storage.iter() {
            assert!(seen.insert(handle));
            assert_eq!(handle, handles[value - 1]);
            assert_eq!(storage.get(handle), Some(&value));
        }
        assert_eq!(seen.len(), handles.len());
        for (index, handle) in handles.into_iter().enumerate() {
            assert_eq!(storage.get(handle), Some(&(index + 1)));
        }
    }

    /// Clearing drops stored values and stale handles cannot access reused slots.
    #[test]
    fn storage_clear_invalidates_handles_across_reuse() {
        let mut storage = Storage::<i32, Arc<i32>>::default();
        let value = Arc::new(10);
        let weak = Arc::downgrade(&value);
        let old = storage.insert(value);
        let other = storage.insert(Arc::new(20));

        storage.clear();
        assert!(weak.upgrade().is_none());
        assert_eq!(storage.len(), 0);
        assert!(storage.iter().next().is_none());
        assert!(storage.get(old).is_none());

        let new = storage.insert(Arc::new(30));
        storage.insert(Arc::new(40));
        for stale in [old, other] {
            assert!(storage.get(stale).is_none());
            assert!(storage.get_mut(stale).is_none());
        }
        assert_eq!(storage.get(new).map(Arc::as_ref), Some(&30));
    }

    /// Missing keys never create entries or affect existing values.
    #[test]
    fn map_missing_keys_leave_storage_unchanged() {
        let mut map = StorageMap::<String, i32>::default();
        assert!(map.iter().next().is_none());
        assert!(map.get_handle_by_key("missing").is_none());
        assert!(map.get_by_key("missing").is_none());
        assert!(map.get_by_key_mut("missing").is_none());

        let handle = map.insert("present".into(), 7);
        assert!(map.get_handle_by_key("missing").is_none());
        assert!(map.get_by_key("missing").is_none());
        assert!(map.get_by_key_mut("missing").is_none());
        assert_eq!(map.iter().collect::<Vec<_>>(), [(handle, &7)]);
    }

    /// Mutations through a borrowed name and through a handle share one value.
    #[test]
    fn mutable_lookup_accepts_a_string_slice() {
        let mut map = StorageMap::<String, i32>::default();
        let handle = map.insert("score".to_owned(), 10);

        assert_eq!(map.get_handle_by_key("score"), Some(handle));
        *map.get_by_key_mut("score").unwrap() += 5;
        assert_eq!(map.get(handle), Some(&15));

        *map.get_mut(handle).unwrap() *= 2;
        assert_eq!(map.get_by_key("score"), Some(&30));
    }

    /// Repeated replacements keep one live entry per key and release old values.
    #[test]
    fn map_replaces_values_in_place() {
        let mut map = StorageMap::<String, i32, Arc<i32>>::default();
        let original = Arc::new(1);
        let weak = Arc::downgrade(&original);
        let first = map.insert("first".into(), original);
        let second = map.insert("second".into(), Arc::new(2));

        for value in 3..=10 {
            let handle = map.insert("first".into(), Arc::new(value));
            assert_eq!(handle, first);
            assert_eq!(map.get_handle_by_key("first"), Some(first));
            assert_eq!(map.get(first).map(Arc::as_ref), Some(&value));
            assert_eq!(map.get_by_key("first").map(Arc::as_ref), Some(&value));
            assert_eq!(map.iter().count(), 2);
        }

        assert!(weak.upgrade().is_none());
        assert_eq!(map.get_handle_by_key("second"), Some(second));
        assert_eq!(map.get(second).map(Arc::as_ref), Some(&2));
    }

    /// Growing the map and replacing a subset of values preserves every key's handle.
    #[test]
    fn map_iteration_matches_lookups_after_growth_and_replacement() {
        let mut map = StorageMap::<usize, usize>::default();
        let mut handles = Vec::new();
        for key in 0..256 {
            handles.push(map.insert(key, key));
            if key % 2 == 1 {
                let previous = key - 1;
                assert_eq!(map.insert(previous, key), handles[previous]);
            }
        }

        let entries: std::collections::HashMap<_, _> =
            map.iter().map(|(handle, &value)| (handle, value)).collect();
        assert_eq!(entries.len(), handles.len());
        for (key, handle) in handles.into_iter().enumerate() {
            // Each pair of consecutive keys now shares the odd key's value.
            let expected = key | 1;
            assert_eq!(map.get_handle_by_key(&key), Some(handle));
            assert_eq!(map.get_by_key(&key), Some(&expected));
            assert_eq!(entries.get(&handle), Some(&expected));
        }
    }

    /// Borrowed keys also work for slices of non-string data.
    #[test]
    fn map_accepts_byte_slices_for_owned_byte_keys() {
        let mut map = StorageMap::<Vec<u8>, i32>::default();
        let handle = map.insert(vec![1, 2, 3], 10);
        let key: &[u8] = &[1, 2, 3];
        assert_eq!(map.get_handle_by_key(key), Some(handle));
        *map.get_by_key_mut(key).unwrap() += 1;
        assert_eq!(map.get_by_key(key), Some(&11));
        assert!(map.get_by_key(&key[..2]).is_none());
    }

    /// Asset handles can key a second collection without requiring traits on the asset.
    #[test]
    fn map_supports_typed_handles_as_keys() {
        struct Image;
        struct Texture;

        let mut images = Storage::<Image>::default();
        let mut textures = StorageMap::<Handle<Image>, Texture, String>::default();
        let first = images.insert(Image);
        let second = images.insert(Image);
        let texture: Handle<Texture> = textures.insert(first, "day".into());
        let other = textures.insert(second, "night".into());

        assert_ne!(texture, other);
        assert_eq!(textures.get_handle_by_key(&first), Some(texture));
        assert_eq!(textures.get_by_key(&second).unwrap(), "night");
        assert_eq!(textures.get(texture).unwrap(), "day");
    }
}
