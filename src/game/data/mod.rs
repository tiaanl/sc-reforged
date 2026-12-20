use crate::game::data::data_action::DataAction;

pub mod campaign;
pub mod character_profile;
pub mod data_action;
pub mod inventory;
pub mod team_manager;

#[derive(Default)]
pub struct Data {
    /// The index of the current campaign as they are populated from
    /// `campaign_defs.txt`.
    pub campaign_index: Option<usize>,

    /// The current active [Campaign].
    pub campaign: Option<campaign::Campaign>,

    /// The team manager.
    pub team_manager: team_manager::TeamManager,
}

impl Data {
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
}
