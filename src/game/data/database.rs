use std::path::PathBuf;

use crate::{
    engine::assets::AssetError,
    game::{
        assets::config::campaign_def::CampaignDefs,
        config::load_config,
        data::{CharacterProfiles, InventoryObjectProfiles},
        file_system::FileSystem,
    },
};

/// Shared game definitions loaded at startup.
pub struct Database {
    /// A list of all campaigns.
    pub campaign_defs: CampaignDefs,

    /// All available characters in the game's profiles.
    pub character_profiles: CharacterProfiles,

    /// Definitions shared by equipment grants, campaign stock and runtime items.
    pub inventory_object_profiles: InventoryObjectProfiles,
}

impl Database {
    /// Loads shared campaign, inventory and character definitions once at startup.
    pub fn new(file_system: &FileSystem) -> Result<Self, AssetError> {
        let campaign_defs = load_config(PathBuf::from("config").join("campaign_defs.txt"))?;

        let mut inventory_object_profiles = InventoryObjectProfiles::default();
        inventory_object_profiles.load_directory(file_system)?;

        let mut character_profiles = CharacterProfiles::default();
        character_profiles.load_directory(file_system)?;

        Ok(Self {
            campaign_defs,
            character_profiles,
            inventory_object_profiles,
        })
    }
}
