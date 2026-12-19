use std::sync::{LazyLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

pub mod campaign;
pub mod character_profile;
pub mod inventory;
pub mod team_manager;

#[derive(Default)]
pub struct Data {
    pub campaign: campaign::Campaign,
    pub team_manager: team_manager::TeamManager,
}

static DATA: LazyLock<RwLock<Data>> = LazyLock::new(|| RwLock::new(Data::default()));

/// Borrows the global game data for reading until the returned guard is dropped.
pub fn data() -> RwLockReadGuard<'static, Data> {
    DATA.read().expect("game data lock is poisoned")
}

/// Borrows the global game data for writing until the returned guard is dropped.
///
/// Drop any existing data guard on this thread before calling this function.
pub fn data_mut() -> RwLockWriteGuard<'static, Data> {
    DATA.write().expect("game data lock is poisoned")
}
