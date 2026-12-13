use crate::game::campaign::Difficulty;

#[derive(Clone)]
pub enum WindowManagerAction {
    Quit,

    StartWithDifficulty(Difficulty),

    StartCampaign(String),
    ShowDifficultySelectionWindow,

    ShowMissionPlanning,
    ShowMissionHr,
    ShowMissionEquip,
}
