use std::path::PathBuf;

use crate::{
    engine::assets::AssetError,
    game::{
        assets::config::campaign_def::CampaignDefs,
        config::load_config,
        data::{campaign::Campaign, data_action::DataAction, team_manager::TeamManager},
    },
};

pub mod campaign;
pub mod character_profile;
pub mod data_action;
pub mod inventory;
pub mod team_manager;

pub struct Data {
    /// A list of all campaigns.
    campaign_defs: CampaignDefs,

    /// The index of the current campaign as they are populated from
    /// `campaign_defs.txt`.
    pub campaign_index: Option<usize>,

    /// The current active [Campaign].
    pub campaign: Option<campaign::Campaign>,

    /// The team manager.
    pub team_manager: team_manager::TeamManager,
}

impl Data {
    pub fn new() -> Result<Self, AssetError> {
        let campaign_defs = load_config(PathBuf::from("config").join("campaign_defs.txt"))?;

        Ok(Self {
            campaign_defs,
            campaign_index: None,
            campaign: None,
            team_manager: TeamManager::default(),
        })
    }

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

    pub fn next_campaign(&mut self) -> Result<(), AssetError> {
        let start = self.campaign_index.map(|index| index + 1).unwrap_or(0);

        self.campaign_index = self
            .campaign_defs
            .campaign_defs
            .iter()
            .skip(start)
            .position(|campaign_def| !campaign_def.exclude_from_campaign_tree);

        let Some(campaign_def) = self
            .campaign_index
            .and_then(|index| self.campaign_defs.campaign_defs.get(index))
        else {
            return Ok(());
        };

        self.campaign = Some(Campaign::new(campaign_def)?);

        Ok(())
    }
}
