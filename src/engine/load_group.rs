use std::any::TypeId;

use ahash::HashMap;
use generational_arena::Index;

use crate::engine::{asset_loader::Asset, asset_store::LoadState, storage::Handle};

/// Looks up the load state of an asset whose type is no longer known.
type StateFn<S> = fn(&S, Index) -> Option<LoadState>;

/// A set of assets, of any type, that are waited for together.
///
/// Pass it to [`Assets::progress`](crate::engine::asset_loader::Assets::progress) to find
/// out whether they have finished loading.
pub struct LoadGroup<S> {
    assets: HashMap<(TypeId, Index), StateFn<S>>,
}

impl<S> Default for LoadGroup<S> {
    fn default() -> Self {
        Self {
            assets: HashMap::default(),
        }
    }
}

impl<S> LoadGroup<S> {
    /// Adds an asset and returns its handle. An asset added more than once counts once.
    pub fn add<T: Asset<Stores = S>>(&mut self, handle: Handle<T>) -> Handle<T> {
        self.assets
            .insert((TypeId::of::<T>(), handle.to_index()), |stores, index| {
                T::store(stores).state(Handle::from_index(index))
            });
        handle
    }

    /// Counts the current load states of the group's assets.
    pub(in crate::engine) fn progress(&self, stores: &S) -> LoadProgress {
        let mut progress = LoadProgress {
            ready: 0,
            failed: 0,
            total: self.assets.len(),
        };
        for ((_, index), state) in &self.assets {
            match state(stores, *index) {
                Some(LoadState::Loading) => {}
                Some(LoadState::Ready) => progress.ready += 1,
                // An unknown asset will never become ready, so waiting for it is pointless.
                Some(LoadState::Failed) | None => progress.failed += 1,
            }
        }
        progress
    }
}

/// How far the assets in a [`LoadGroup`] have loaded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LoadProgress {
    /// The number of assets that can be used.
    pub ready: usize,
    /// The number of assets that could not be loaded.
    pub failed: usize,
    /// The number of assets in the group.
    pub total: usize,
}

impl LoadProgress {
    /// Returns the number of assets that are still loading.
    pub fn loading(&self) -> usize {
        self.total - self.ready - self.failed
    }

    /// Returns `true` once nothing is loading anymore, even if some assets failed.
    pub fn is_finished(&self) -> bool {
        self.loading() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{asset_loader::LoadContext, asset_store::AssetStore, assets::AssetError};

    struct Number;
    struct Name;

    #[derive(Default)]
    struct TestStores {
        numbers: AssetStore<u32, Number>,
        names: AssetStore<u32, Name>,
    }

    impl Asset for Number {
        type Key = u32;
        type Stores = TestStores;

        fn store(stores: &TestStores) -> &AssetStore<u32, Self> {
            &stores.numbers
        }

        fn load(_: &u32, _: &LoadContext<TestStores>) -> Result<Self, AssetError> {
            unreachable!("these tests complete assets directly")
        }
    }

    impl Asset for Name {
        type Key = u32;
        type Stores = TestStores;

        fn store(stores: &TestStores) -> &AssetStore<u32, Self> {
            &stores.names
        }

        fn load(_: &u32, _: &LoadContext<TestStores>) -> Result<Self, AssetError> {
            unreachable!("these tests complete assets directly")
        }
    }

    /// There is nothing to wait for in an empty group.
    #[test]
    fn empty_group_is_finished() {
        let progress = LoadGroup::default().progress(&TestStores::default());
        assert_eq!(progress.total, 0);
        assert!(progress.is_finished());
    }

    /// Assets of different types are counted separately, even with equal indices.
    #[test]
    fn counts_assets_of_different_types() {
        let stores = TestStores::default();
        let number = stores.numbers.reserve(1).handle();
        let name = stores.names.reserve(1).handle();
        assert_eq!(number.to_index(), name.to_index());

        let mut group = LoadGroup::default();
        assert_eq!(group.add(number), number);
        group.add(name);
        assert_eq!(group.progress(&stores).loading(), 2);

        stores.numbers.complete(number, Ok(Number));
        let progress = group.progress(&stores);
        assert_eq!((progress.ready, progress.loading()), (1, 1));
        assert!(!progress.is_finished());

        stores
            .names
            .complete(name, Err(AssetError::CyclicDependency));
        let progress = group.progress(&stores);
        assert_eq!((progress.ready, progress.failed), (1, 1));
        assert!(progress.is_finished());
    }

    /// Adding the same asset again does not change the totals.
    #[test]
    fn repeated_assets_count_once() {
        let stores = TestStores::default();
        let handle = stores.numbers.insert(1, Number);
        let mut group = LoadGroup::default();
        group.add(handle);
        group.add(handle);
        let progress = group.progress(&stores);
        assert_eq!((progress.ready, progress.total), (1, 1));
    }
}
