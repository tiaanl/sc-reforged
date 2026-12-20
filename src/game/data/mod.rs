pub mod campaign;
pub mod character_profile;
pub mod inventory;
pub mod team_manager;

#[derive(Default)]
pub struct Data {
    pub campaign: Option<campaign::Campaign>,
    pub team_manager: team_manager::TeamManager,
}
