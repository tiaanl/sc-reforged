use crate::game::data::{campaign::Difficulty, data_action::DataAction};

#[derive(Clone)]
pub enum WindowManagerAction {
    DataAction(DataAction),

    Quit,

    StartWithDifficulty(Difficulty),

    StartCampaign(String),
    ShowDifficultySelectionWindow,

    ShowMissionPlanning,
    ShowMissionHr,
    ShowMissionEquip,
}
