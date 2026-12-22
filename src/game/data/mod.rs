use std::path::PathBuf;

use rand::rngs::StdRng;

use crate::{
    engine::assets::AssetError,
    game::{
        assets::config::campaign_def::CampaignDefs,
        config::load_config,
        data::{
            campaign::{Campaign, Difficulty},
            data_action::DataAction,
            team_manager::{CampaignActionContext, TeamManager},
        },
        globals,
    },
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

pub struct Data {
    /// A list of all campaigns.
    campaign_defs: CampaignDefs,

    /// All available characters in the game's profiles.
    pub character_profiles: CharacterProfiles,

    /// Definitions shared by equipment grants, campaign stock and runtime items.
    pub inventory_object_profiles: InventoryObjectProfiles,

    /// The index of the current campaign as they are populated from
    /// `campaign_defs.txt`.
    pub campaign_index: Option<usize>,

    /// The current active [Campaign].
    pub campaign: Option<campaign::Campaign>,

    /// The team manager.
    pub team_manager: team_manager::TeamManager,

    /// The difficulty chosen for the whole game.
    pub difficulty: Difficulty,

    /// Random numbers for campaign actions and other game rules.
    pub rng: StdRng,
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
            campaign_index: None,
            campaign: None,
            team_manager: TeamManager::default(),
            difficulty: Difficulty::default(),
            rng: rand::make_rng(),
        })
    }

    /// Applies a requested change to the current campaign.
    pub fn action(&mut self, action: DataAction) {
        match action {
            DataAction::AdjustCampaignStartTime(delta) => {
                let Some(ref mut campaign) = self.campaign else {
                    tracing::warn!("AdjustCampaignStartTime without a campaign");
                    return;
                };

                campaign.starting_time.adjust(delta);
            }
        }
    }

    /// Advances to the next playable campaign, keeping the current one if none remains.
    pub fn next_campaign(&mut self) -> Result<(), AssetError> {
        let mut context = CampaignActionContext {
            character_profiles: &self.character_profiles,
            inventory_object_profiles: &self.inventory_object_profiles,
            difficulty: self.difficulty,
            multiplayer: false,
            rng: &mut self.rng,
        };

        if let Some(index) = self.campaign_index {
            let campaign_def = &self.campaign_defs.campaign_defs[index];

            for action in campaign_def.post_actions.iter() {
                self.team_manager
                    .apply_campaign_action(action, &mut context);
            }
        }

        let Some(index) = self.campaign_defs.next_campaign_index(self.campaign_index) else {
            return Ok(());
        };

        let campaign_def = &self.campaign_defs.campaign_defs[index];

        for action in campaign_def.pre_actions.iter() {
            self.team_manager
                .apply_campaign_action(action, &mut context);
        }

        self.campaign = Some(Campaign::new(campaign_def)?);
        self.campaign_index = Some(index);

        Ok(())
    }
}
