use std::{
    path::PathBuf,
    sync::{Arc, RwLock},
};

use ahash::HashMap;

use crate::{
    engine::assets::AssetError,
    game::config::{load_config, window_base::WindowBase},
};

pub struct WindowBases {
    window_bases: RwLock<HashMap<String, Arc<WindowBase>>>,
}

impl WindowBases {
    pub fn new() -> Result<Self, AssetError> {
        Ok(Self {
            window_bases: RwLock::default(),
        })
    }

    /// Get or load the specified window base.
    pub fn get(&self, name: &str) -> Result<Arc<WindowBase>, AssetError> {
        if let Some(def) = self.window_bases.read().unwrap().get(name) {
            return Ok(Arc::clone(def));
        }

        let path = PathBuf::from("config")
            .join("window_bases")
            .join(name)
            .with_extension("txt");

        let loaded: Arc<WindowBase> = Arc::new(load_config(&path)?);

        let def = self
            .window_bases
            .write()
            .unwrap()
            .entry(name.to_string())
            .or_insert_with(|| Arc::clone(&loaded))
            .clone();

        Ok(def)
    }
}
