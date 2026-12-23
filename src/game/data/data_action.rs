use crate::{engine::storage::Handle, game::data::CharacterProfile};

#[derive(Clone)]
pub enum DataAction {
    AdjustCampaignStartTime(i32),

    HireCharacter(Handle<CharacterProfile>),
    DismissCharacter(Handle<CharacterProfile>),
}
