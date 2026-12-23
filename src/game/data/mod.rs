use std::path::PathBuf;

use crate::{
    engine::assets::AssetError,
    game::{assets::config::campaign_def::CampaignDefs, config::load_config, globals},
};

pub mod campaign;
pub mod character;
pub mod character_model;
pub mod character_profile;
pub mod data_action;
pub mod equipment;
pub mod inventory;
pub mod inventory_object;
pub mod skills;
pub mod team_manager;

pub use character::{Abilities, CharacterAttributes, Gender, SpriteFrameRef};
pub use character_model::{BodyType, CharacterModelDef, ModelDefinitions, ModelPart};
pub use character_profile::{CharacterProfile, CharacterProfiles};
pub use equipment::{EquipmentChoice, EquipmentEntry, StartingEquipment};
pub use inventory_object::{InventoryObject, InventoryObjectProfiles};
pub use skills::{Skill, Skills};

/// Shared game definitions loaded at startup.
pub struct Data {
    /// A list of all campaigns.
    pub campaign_defs: CampaignDefs,

    /// All available characters in the game's profiles.
    pub character_profiles: CharacterProfiles,

    /// Definitions shared by equipment grants, campaign stock and runtime items.
    pub inventory_object_profiles: InventoryObjectProfiles,
}

impl Data {
    /// Loads shared campaign, inventory and character definitions once at startup.
    pub fn new() -> Result<Self, AssetError> {
        let campaign_defs = load_config(PathBuf::from("config").join("campaign_defs.txt"))?;

        let mut inventory_object_profiles = InventoryObjectProfiles::default();
        inventory_object_profiles.load_directory(globals::file_system())?;

        let mut character_profiles = CharacterProfiles::default();
        character_profiles.load_directory(globals::file_system())?;

        Ok(Self {
            campaign_defs,
            character_profiles,
            inventory_object_profiles,
        })
    }
}
