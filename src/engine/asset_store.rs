use std::{
    any::{Any, TypeId},
    borrow::Borrow,
    hash::Hash,
    sync::{Arc, RwLock},
};

use ahash::HashMap;

use crate::engine::{
    asset_loader::Asset,
    assets::AssetError,
    storage::{Handle, StorageMap},
};

/// The progress of an asset towards being usable.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadState {
    /// The asset was requested, but its data is not available yet.
    Loading,
    /// The asset's data is available.
    Ready,
    /// The asset could not be loaded.
    Failed,
}

/// The outcome of reserving a key in an [`AssetStore`].
#[derive(Debug)]
pub enum Reservation<T> {
    /// The key is new. The caller must arrange for the asset to be loaded.
    New(Handle<T>),
    /// The key was already reserved, so no further loading is needed.
    Existing(Handle<T>),
}

impl<T> Reservation<T> {
    /// Returns the reserved handle, whether or not it is new.
    pub fn handle(&self) -> Handle<T> {
        match self {
            Self::New(handle) | Self::Existing(handle) => *handle,
        }
    }
}

/// The contents of a single asset entry.
enum Slot<T> {
    /// Requested, but no loader has started on it.
    Queued,
    /// A loader is producing the asset.
    Running,
    Ready(Arc<T>),
    Failed(Arc<AssetError>),
}

/// Thread-safe storage for one type of asset.
///
/// A handle is available as soon as its key is reserved and stays valid while the asset
/// moves from loading to ready or failed. Once ready, an asset is never replaced.
pub struct AssetStore<K, T> {
    slots: RwLock<StorageMap<K, T, Slot<T>>>,
}

impl<K, T> Default for AssetStore<K, T> {
    fn default() -> Self {
        Self {
            slots: RwLock::new(StorageMap::default()),
        }
    }
}

impl<K: Eq + Hash, T> AssetStore<K, T> {
    /// Returns the handle for `key`, adding a loading entry if the key is new.
    ///
    /// When several threads reserve the same key, exactly one receives
    /// [`Reservation::New`].
    pub fn reserve(&self, key: K) -> Reservation<T> {
        if let Some(handle) = self.find(&key) {
            return Reservation::Existing(handle);
        }

        let mut slots = self.slots.write().unwrap();
        // Another thread may have reserved the key before the write lock was acquired.
        let (handle, inserted) = slots.get_or_insert_with(key, || Slot::Queued);

        if inserted {
            Reservation::New(handle)
        } else {
            Reservation::Existing(handle)
        }
    }

    /// Claims a queued asset for loading.
    ///
    /// Returns `true` for exactly one caller, which must then load the asset and call
    /// [`AssetStore::complete`].
    pub fn start(&self, handle: Handle<T>) -> bool {
        let mut slots = self.slots.write().unwrap();
        match slots.get_mut(handle) {
            Some(slot @ Slot::Queued) => {
                *slot = Slot::Running;
                true
            }
            _ => false,
        }
    }

    /// Records the result of loading an asset.
    ///
    /// Only an asset that is still loading is changed; later results are ignored.
    pub fn complete(&self, handle: Handle<T>, result: Result<T, AssetError>) {
        let mut slots = self.slots.write().unwrap();
        if let Some(slot @ (Slot::Queued | Slot::Running)) = slots.get_mut(handle) {
            *slot = match result {
                Ok(value) => Slot::Ready(Arc::new(value)),
                Err(error) => Slot::Failed(Arc::new(error)),
            };
        }
    }

    /// Stores an asset that was created in memory instead of loaded.
    ///
    /// If the key already has a ready asset, that asset is kept and `value` is dropped.
    pub fn insert(&self, key: K, value: T) -> Handle<T> {
        let mut slots = self.slots.write().unwrap();
        match slots.get_handle_by_key(&key) {
            Some(handle) if matches!(slots.get(handle), Some(Slot::Ready(_))) => handle,
            _ => slots.insert(key, Slot::Ready(Arc::new(value))),
        }
    }

    /// Returns the handle for `key` without reserving it.
    pub fn find<Q>(&self, key: &Q) -> Option<Handle<T>>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.slots.read().unwrap().get_handle_by_key(key)
    }

    /// Returns the asset if it is ready.
    pub fn get(&self, handle: Handle<T>) -> Option<Arc<T>> {
        match self.slots.read().unwrap().get(handle)? {
            Slot::Ready(value) => Some(Arc::clone(value)),
            Slot::Queued | Slot::Running | Slot::Failed(_) => None,
        }
    }

    /// Returns the asset's load state, or `None` if the handle is not from this store.
    pub fn state(&self, handle: Handle<T>) -> Option<LoadState> {
        Some(match self.slots.read().unwrap().get(handle)? {
            Slot::Queued | Slot::Running => LoadState::Loading,
            Slot::Ready(_) => LoadState::Ready,
            Slot::Failed(_) => LoadState::Failed,
        })
    }

    /// Returns the reason an asset failed to load.
    pub fn error(&self, handle: Handle<T>) -> Option<Arc<AssetError>> {
        match self.slots.read().unwrap().get(handle)? {
            Slot::Failed(error) => Some(Arc::clone(error)),
            Slot::Queued | Slot::Running | Slot::Ready(_) => None,
        }
    }
}

/// Holds one [`AssetStore`] for each type of asset, created when it is first used.
#[derive(Default)]
pub(in crate::engine) struct AssetStores {
    /// Each value is the `AssetStore<T::Key, T>` for the asset type `T` in its key.
    stores: RwLock<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
}

impl AssetStores {
    /// Returns the store for assets of type `T`.
    pub(in crate::engine) fn store<T: Asset>(&self) -> Arc<AssetStore<T::Key, T>> {
        let type_id = TypeId::of::<T>();
        let existing = self.stores.read().unwrap().get(&type_id).cloned();
        let store = existing.unwrap_or_else(|| {
            let mut stores = self.stores.write().unwrap();
            let store = stores
                .entry(type_id)
                .or_insert_with(|| Arc::new(AssetStore::<T::Key, T>::default()));
            Arc::clone(store)
        });
        store
            .downcast()
            .expect("store type should match its asset type")
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::engine::asset_loader::LoadContext;

    type Store = AssetStore<String, i32>;

    struct First;
    struct Second;

    impl Asset for First {
        type Key = u32;

        fn load(_: &u32, _: &LoadContext) -> Result<Self, AssetError> {
            unreachable!("these tests do not load assets")
        }
    }

    impl Asset for Second {
        type Key = u32;

        fn load(_: &u32, _: &LoadContext) -> Result<Self, AssetError> {
            unreachable!("these tests do not load assets")
        }
    }

    /// Creates an error to complete a load with.
    fn not_found() -> AssetError {
        AssetError::FileNotFound(PathBuf::from("missing"))
    }

    /// A handle is usable before its data arrives and stays the same afterwards.
    #[test]
    fn reserved_asset_becomes_ready() {
        let store = Store::default();
        let Reservation::New(handle) = store.reserve("a".into()) else {
            panic!("first reservation should be new");
        };
        assert_eq!(store.state(handle), Some(LoadState::Loading));
        assert!(store.get(handle).is_none());

        store.complete(handle, Ok(7));
        assert_eq!(store.state(handle), Some(LoadState::Ready));
        assert_eq!(store.get(handle).as_deref(), Some(&7));
        assert!(store.error(handle).is_none());
        assert_eq!(store.find("a"), Some(handle));
    }

    /// Only the first request for a key is responsible for loading it.
    #[test]
    fn reserving_a_known_key_returns_the_existing_handle() {
        let store = Store::default();
        let handle = store.reserve("a".into()).handle();

        // The same holds while loading and after completion.
        assert!(matches!(store.reserve("a".into()), Reservation::Existing(h) if h == handle));
        store.complete(handle, Ok(1));
        assert!(matches!(store.reserve("a".into()), Reservation::Existing(h) if h == handle));

        assert_ne!(store.reserve("b".into()).handle(), handle);
    }

    /// A queued asset can be claimed once, and finished assets cannot be claimed.
    #[test]
    fn only_queued_assets_can_be_started() {
        let store = Store::default();
        let handle = store.reserve("a".into()).handle();
        assert!(store.start(handle));
        assert!(!store.start(handle));
        assert_eq!(store.state(handle), Some(LoadState::Loading));

        store.complete(handle, Ok(1));
        assert!(!store.start(handle));

        let inserted = store.insert("b".into(), 2);
        assert!(!store.start(inserted));
    }

    /// A failure is remembered, so the key is not loaded again.
    #[test]
    fn failed_asset_keeps_its_error() {
        let store = Store::default();
        let handle = store.reserve("a".into()).handle();
        store.complete(handle, Err(not_found()));

        assert_eq!(store.state(handle), Some(LoadState::Failed));
        assert!(store.get(handle).is_none());
        assert!(matches!(
            store.error(handle).as_deref(),
            Some(AssetError::FileNotFound(_))
        ));
        assert!(matches!(
            store.reserve("a".into()),
            Reservation::Existing(_)
        ));
    }

    /// Only the first result of a load counts.
    #[test]
    fn later_results_are_ignored() {
        let store = Store::default();
        let handle = store.reserve("a".into()).handle();
        store.complete(handle, Ok(1));
        store.complete(handle, Ok(2));
        store.complete(handle, Err(not_found()));
        assert_eq!(store.get(handle).as_deref(), Some(&1));
    }

    /// Inserting fills a loading entry, but never replaces a ready asset.
    #[test]
    fn insert_keeps_ready_assets() {
        let store = Store::default();
        let handle = store.reserve("a".into()).handle();
        assert_eq!(store.insert("a".into(), 1), handle);
        assert_eq!(store.insert("a".into(), 2), handle);
        store.complete(handle, Ok(3));
        assert_eq!(store.get(handle).as_deref(), Some(&1));
    }

    /// Looking up an unknown key does not reserve it.
    #[test]
    fn find_does_not_reserve() {
        let store = Store::default();
        assert!(store.find("a").is_none());
        assert!(matches!(store.reserve("a".into()), Reservation::New(_)));
    }

    /// Exactly one of several competing threads is told to load a key.
    #[test]
    fn concurrent_reservations_have_one_winner() {
        let store = Store::default();
        let barrier = std::sync::Barrier::new(8);
        let winners = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        matches!(store.reserve("a".into()), Reservation::New(_))
                    })
                })
                .collect();
            threads
                .into_iter()
                .map(|thread| thread.join().unwrap())
                .filter(|won| *won)
                .count()
        });
        assert_eq!(winners, 1);
    }

    /// Every request for a type's store returns the same one, even from competing threads.
    #[test]
    fn each_type_has_one_shared_store() {
        let stores = AssetStores::default();
        let barrier = std::sync::Barrier::new(8);
        let found: Vec<_> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        stores.store::<First>()
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert!(found.iter().all(|store| Arc::ptr_eq(store, &found[0])));

        // Types with the same key type do not share entries.
        found[0].insert(1, First);
        assert!(stores.store::<First>().find(&1).is_some());
        assert!(stores.store::<Second>().find(&1).is_none());
    }

    /// Stores and errors can be shared between the main thread and a loader thread.
    #[test]
    fn stores_can_cross_threads() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Store>();
        assert_send_sync::<AssetError>();
    }
}
