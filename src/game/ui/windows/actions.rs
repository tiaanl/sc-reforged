#[derive(Clone)]
pub enum WindowManagerAction {
    Quit,
    StartCampaign(String),
    ShowDifficultySelectionWindow,

    ShowMissionPlanning,
    ShowMissionHr,
    ShowMissionEquip,
}
