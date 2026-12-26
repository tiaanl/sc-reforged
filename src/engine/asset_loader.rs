use std::{
    any::Any,
    fmt::Debug,
    hash::Hash,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{Arc, mpsc},
};

use crate::{
    engine::{
        asset_store::{AssetStore, LoadState, Reservation},
        assets::AssetError,
        load_group::{LoadGroup, LoadProgress},
        storage::Handle,
    },
    game::file_system::FileSystem,
};

/// A type that can be loaded on the asset worker thread.
pub trait Asset: Sized + Send + Sync + 'static {
    /// Identifies an asset of this type.
    type Key: Clone + Debug + Eq + Hash + Send + Sync + 'static;

    /// The collection of stores that this type belongs to.
    type Stores: Send + Sync + 'static;

    /// Returns the store that holds assets of this type.
    fn store(stores: &Self::Stores) -> &AssetStore<Self::Key, Self>;

    /// Loads an asset. Always called on the worker thread.
    fn load(key: &Self::Key, context: &LoadContext<Self::Stores>) -> Result<Self, AssetError>;
}

/// A queued load, with the asset type erased so that all types share one queue.
type Job<S> = Box<dyn FnOnce(&LoadContext<S>) + Send>;

/// Gives access to assets that are loaded in the background.
///
/// None of the methods read files or wait for a load to finish. Dropping this lets the
/// worker thread exit once it has worked through its queue.
pub struct Assets<S> {
    stores: Arc<S>,
    jobs: mpsc::Sender<Job<S>>,
}

impl<S: Send + Sync + 'static> Assets<S> {
    /// Starts the worker thread, which reads game files from `root_dir`.
    ///
    /// An invalid `root_dir` is reported by each asset that tries to read a file.
    pub fn new(root_dir: impl Into<PathBuf>, stores: S) -> std::io::Result<Self> {
        let root_dir = root_dir.into();
        let stores = Arc::new(stores);
        let (jobs, queue) = mpsc::channel::<Job<S>>();

        let worker_stores = Arc::clone(&stores);
        std::thread::Builder::new()
            .name("assets".into())
            .spawn(move || {
                let context = LoadContext {
                    stores: worker_stores,
                    files: FileSystem::new(&root_dir).map_err(|error| error.to_string()),
                    root_dir,
                };
                for job in queue {
                    job(&context);
                }
            })?;

        Ok(Self { stores, jobs })
    }

    /// Requests an asset and returns its handle immediately.
    ///
    /// Each key is loaded once, no matter how often it is requested.
    pub fn load<T: Asset<Stores = S>>(&self, key: impl Into<T::Key>) -> Handle<T> {
        let key = key.into();
        match T::store(&self.stores).reserve(key.clone()) {
            Reservation::Existing(handle) => handle,
            Reservation::New(handle) => {
                self.jobs
                    .send(Box::new(move |context| context.run(&key, handle)))
                    .expect("asset worker should outlive its queue");
                handle
            }
        }
    }

    /// Stores an asset that was created in memory. A ready asset with the same key is kept.
    pub fn insert<T: Asset<Stores = S>>(&self, key: impl Into<T::Key>, value: T) -> Handle<T> {
        T::store(&self.stores).insert(key.into(), value)
    }

    /// Returns the asset if it is ready.
    pub fn get<T: Asset<Stores = S>>(&self, handle: Handle<T>) -> Option<Arc<T>> {
        T::store(&self.stores).get(handle)
    }

    /// Returns the asset's load state, or `None` if the handle is unknown.
    pub fn state<T: Asset<Stores = S>>(&self, handle: Handle<T>) -> Option<LoadState> {
        T::store(&self.stores).state(handle)
    }

    /// Returns the reason an asset failed to load.
    pub fn error<T: Asset<Stores = S>>(&self, handle: Handle<T>) -> Option<Arc<AssetError>> {
        T::store(&self.stores).error(handle)
    }

    /// Counts how many assets in the group are ready or failed.
    pub fn progress(&self, group: &LoadGroup<S>) -> LoadProgress {
        group.progress(&self.stores)
    }
}

/// What a loader can use while it runs on the worker thread.
pub struct LoadContext<S> {
    stores: Arc<S>,
    root_dir: PathBuf,
    /// The game files, or the reason they could not be opened.
    files: Result<FileSystem, String>,
}

impl<S: Send + Sync + 'static> LoadContext<S> {
    /// Returns the game's file system.
    pub fn files(&self) -> Result<&FileSystem, AssetError> {
        self.files
            .as_ref()
            .map_err(|message| AssetError::custom(&self.root_dir, message))
    }

    /// Loads another asset and waits for it, reusing it if it was loaded before.
    ///
    /// Fails if the other asset failed, or if it is itself waiting for the current one.
    pub fn load<T: Asset<Stores = S>>(
        &self,
        key: impl Into<T::Key>,
    ) -> Result<(Handle<T>, Arc<T>), AssetError> {
        let key = key.into();
        let store = T::store(&self.stores);
        let handle = store.reserve(key.clone()).handle();
        self.run(&key, handle);

        if let Some(value) = store.get(handle) {
            return Ok((handle, value));
        }
        // This is the only thread that loads, so an asset that is still loading here must
        // be further up the current chain of nested loads.
        Err(match store.error(handle) {
            Some(error) => AssetError::Dependency(error),
            None => AssetError::CyclicDependency,
        })
    }

    /// Loads a queued asset. Does nothing if it was already started or finished.
    fn run<T: Asset<Stores = S>>(&self, key: &T::Key, handle: Handle<T>) {
        let store = T::store(&self.stores);
        if !store.start(handle) {
            return;
        }

        // A panic must still complete the asset, or whoever polls it would wait forever.
        let result = catch_unwind(AssertUnwindSafe(|| T::load(key, self)))
            .unwrap_or_else(|panic| Err(AssetError::LoaderPanicked(panic_message(&*panic))));

        if let Err(error) = &result {
            tracing::warn!(
                "Could not load {} {key:?}: {error}",
                std::any::type_name::<T>()
            );
        }
        store.complete(handle, result);
    }
}

/// Extracts the text from a panic payload.
fn panic_message(panic: &(dyn Any + Send)) -> String {
    if let Some(message) = panic.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = panic.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::Mutex,
        thread::ThreadId,
        time::{Duration, Instant},
    };

    use super::*;

    #[derive(Default)]
    struct TestStores {
        leaves: AssetStore<String, Leaf>,
        nodes: AssetStore<String, Node>,
        /// Every leaf load, in order, with the thread it ran on.
        leaf_loads: Mutex<Vec<(String, ThreadId)>>,
        /// Holds up the "gate" leaf until a message arrives.
        gate: Mutex<Option<mpsc::Receiver<()>>>,
    }

    /// An asset without dependencies. Its key selects how loading behaves.
    #[derive(Debug)]
    struct Leaf(String);

    impl Asset for Leaf {
        type Key = String;
        type Stores = TestStores;

        fn store(stores: &TestStores) -> &AssetStore<String, Self> {
            &stores.leaves
        }

        fn load(key: &String, context: &LoadContext<TestStores>) -> Result<Self, AssetError> {
            let load = (key.clone(), std::thread::current().id());
            context.stores.leaf_loads.lock().unwrap().push(load);
            match key.as_str() {
                "missing" => Err(AssetError::FileNotFound(PathBuf::from("missing"))),
                "panic" => panic!("broken loader"),
                "file" => context.files().map(|_| Leaf(key.clone())),
                "gate" => {
                    let gate = context.stores.gate.lock().unwrap().take().unwrap();
                    gate.recv_timeout(Duration::from_secs(5)).unwrap();
                    Ok(Leaf(key.clone()))
                }
                _ => Ok(Leaf(key.clone())),
            }
        }
    }

    /// An asset that loads the leaf with the same key, or another node for "loop" keys.
    #[derive(Debug)]
    struct Node(Handle<Leaf>);

    impl Asset for Node {
        type Key = String;
        type Stores = TestStores;

        fn store(stores: &TestStores) -> &AssetStore<String, Self> {
            &stores.nodes
        }

        fn load(key: &String, context: &LoadContext<TestStores>) -> Result<Self, AssetError> {
            match key.as_str() {
                "loop a" => context.load::<Node>("loop b").map(|(_, node)| Node(node.0)),
                "loop b" => context.load::<Node>("loop a").map(|(_, node)| Node(node.0)),
                _ => context
                    .load::<Leaf>(key.as_str())
                    .map(|(leaf, _)| Node(leaf)),
            }
        }
    }

    /// Starts a worker whose data directory does not exist.
    fn test_assets(stores: TestStores) -> Assets<TestStores> {
        Assets::new("/nonexistent/game/data", stores).unwrap()
    }

    /// Polls until the asset is no longer loading.
    fn wait<T: Asset<Stores = TestStores>>(
        assets: &Assets<TestStores>,
        handle: Handle<T>,
    ) -> LoadState {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match assets.state(handle).unwrap() {
                LoadState::Loading => assert!(Instant::now() < deadline, "load timed out"),
                state => return state,
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Returns how often a leaf was loaded.
    fn leaf_loads(assets: &Assets<TestStores>, key: &str) -> usize {
        let loads = assets.stores.leaf_loads.lock().unwrap();
        loads.iter().filter(|(name, _)| name == key).count()
    }

    /// Loading happens once per key and never on the requesting thread.
    #[test]
    fn loads_once_on_the_worker_thread() {
        let assets = test_assets(TestStores::default());
        let handle = assets.load::<Leaf>("a");
        assert_eq!(assets.load::<Leaf>("a"), handle);
        assert_eq!(wait(&assets, handle), LoadState::Ready);
        assert_eq!(assets.load::<Leaf>("a"), handle);
        assert_eq!(assets.get(handle).unwrap().0, "a");

        // Flush the queue so that a wrongly repeated load would have been recorded.
        wait(&assets, assets.load::<Leaf>("b"));
        assert_eq!(leaf_loads(&assets, "a"), 1);
        let loads = assets.stores.leaf_loads.lock().unwrap();
        assert!(
            loads
                .iter()
                .all(|(_, id)| *id != std::thread::current().id())
        );
    }

    /// Requests return while the worker is busy, and a nested load takes over a queued one.
    #[test]
    fn nested_load_claims_a_queued_asset() {
        let (open_gate, gate) = mpsc::channel();
        let assets = test_assets(TestStores {
            gate: Mutex::new(Some(gate)),
            ..Default::default()
        });

        let blocker = assets.load::<Leaf>("gate");
        let node = assets.load::<Node>("shared");
        let leaf = assets.load::<Leaf>("shared");
        assert_eq!(assets.state(blocker), Some(LoadState::Loading));
        assert_eq!(assets.state(node), Some(LoadState::Loading));
        assert_eq!(assets.state(leaf), Some(LoadState::Loading));

        open_gate.send(()).unwrap();
        assert_eq!(wait(&assets, node), LoadState::Ready);
        // A ready asset never has a dependency that is still loading.
        assert_eq!(assets.state(leaf), Some(LoadState::Ready));
        assert_eq!(assets.get(node).unwrap().0, leaf);

        wait(&assets, assets.load::<Leaf>("flush"));
        assert_eq!(leaf_loads(&assets, "shared"), 1);
    }

    /// A failed dependency fails its parent, and both report the cause.
    #[test]
    fn dependency_failure_reaches_the_parent() {
        let assets = test_assets(TestStores::default());
        let node = assets.load::<Node>("missing");
        assert_eq!(wait(&assets, node), LoadState::Failed);
        let error = assets.error(node).unwrap();
        let AssetError::Dependency(cause) = &*error else {
            panic!("unexpected error: {error}");
        };
        assert!(matches!(**cause, AssetError::FileNotFound(_)));
    }

    /// Assets that need each other fail instead of blocking the worker.
    #[test]
    fn cyclic_dependencies_fail() {
        let assets = test_assets(TestStores::default());
        let node = assets.load::<Node>("loop a");
        assert_eq!(wait(&assets, node), LoadState::Failed);
        let inner = assets.load::<Node>("loop b");
        assert!(matches!(
            assets.error(inner).as_deref(),
            Some(AssetError::CyclicDependency)
        ));
    }

    /// A panicking loader fails its own asset and leaves the worker running.
    #[test]
    fn worker_survives_a_loader_panic() {
        let assets = test_assets(TestStores::default());
        let broken = assets.load::<Leaf>("panic");
        assert_eq!(wait(&assets, broken), LoadState::Failed);
        assert!(matches!(
            assets.error(broken).as_deref(),
            Some(AssetError::LoaderPanicked(message)) if message == "broken loader"
        ));
        assert_eq!(wait(&assets, assets.load::<Leaf>("a")), LoadState::Ready);
    }

    /// A bad data directory is reported by assets that read files.
    #[test]
    fn invalid_root_dir_fails_file_loads() {
        let assets = test_assets(TestStores::default());
        assert_eq!(
            wait(&assets, assets.load::<Leaf>("file")),
            LoadState::Failed
        );
        assert_eq!(wait(&assets, assets.load::<Leaf>("a")), LoadState::Ready);
    }

    /// A group finishes once all of its loads are done, including failed ones.
    #[test]
    fn group_progress_follows_the_worker() {
        let (open_gate, gate) = mpsc::channel();
        let assets = test_assets(TestStores {
            gate: Mutex::new(Some(gate)),
            ..Default::default()
        });

        let mut group = LoadGroup::default();
        group.add(assets.load::<Leaf>("gate"));
        group.add(assets.load::<Node>("a"));
        let last = group.add(assets.load::<Leaf>("missing"));
        let progress = assets.progress(&group);
        assert_eq!((progress.loading(), progress.total), (3, 3));
        assert!(!progress.is_finished());

        open_gate.send(()).unwrap();
        wait(&assets, last);
        let progress = assets.progress(&group);
        assert!(progress.is_finished());
        assert_eq!((progress.ready, progress.failed), (2, 1));
    }

    /// Inserted assets are ready at once and are not loaded again.
    #[test]
    fn inserted_assets_are_not_loaded() {
        let assets = test_assets(TestStores::default());
        let handle = assets.insert("white", Leaf("generated".into()));
        assert_eq!(assets.load::<Leaf>("white"), handle);
        assert_eq!(assets.get(handle).unwrap().0, "generated");
        wait(&assets, assets.load::<Leaf>("flush"));
        assert_eq!(leaf_loads(&assets, "white"), 0);
    }
}
