//! Character profiles shared by the campaign, interface and simulation.

use crate::engine::storage::StorageMap;

use super::{
    Abilities, BodyType, CharacterAttributes, Gender, ModelDefinitions, Skills, SpriteFrameRef,
    StartingEquipment,
};

/// Profiles keyed by CHARACTER, also accessible by team members' handles.
pub type CharacterProfiles = StorageMap<String, CharacterProfile>;

/// Shared starting data for a named character. Mission state lives on the team member.
#[derive(Debug, Default)]
pub struct CharacterProfile {
    pub name: String,
    pub hash: u32,
    pub first_name: String,
    pub last_name: String,
    pub nickname: String,
    pub abbreviated_name: String,
    pub script: String,
    pub sound_directory: String,
    pub age: Option<i32>,
    pub gender: Gender,
    pub nationality: String,
    pub height: String,
    pub weight: String,

    pub bottom_bar_face: Option<SpriteFrameRef>,
    pub equip_screen_face: Option<SpriteFrameRef>,
    pub models: ModelDefinitions,
    pub initial_body: Option<BodyType>,
    pub attributes: CharacterAttributes,
    pub skills: Skills,
    pub abilities: Abilities,
    pub equipment: StartingEquipment,
    pub dossier: Vec<String>,
    pub base_usage_cost: i32,

    pub player_character: bool,
    pub on_initial_roster: bool,
    pub difficulty_scaled: bool,
    pub persistent: bool,
    pub default_object_id: Option<i32>,
}

impl CharacterProfile {
    /// Returns the character's given name and surname.
    pub fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
            .trim()
            .to_owned()
    }

    /// Uses the abbreviated roster name when provided.
    pub fn display_name(&self) -> &str {
        if !self.abbreviated_name.is_empty() {
            &self.abbreviated_name
        } else if !self.nickname.is_empty() {
            &self.nickname
        } else {
            &self.name
        }
    }
}
