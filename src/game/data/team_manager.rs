use crate::{
    engine::storage::Handle,
    game::{
        assets::{config::campaign_def::Action, model::Model},
        data::{BodyType, CharacterProfile, Skills, campaign::GameTime, inventory::Inventory},
    },
};

pub struct TargetCount {
    pub enemy: i32,
    pub team: i32,
    pub allied: i32,
    pub structure: i32,
}

pub struct WeaponStatistics {
    pub shots_fired: i32,
    pub kills: TargetCount,
    pub hits: TargetCount,
}

pub struct MercStatistics {
    pub mission_weapons: [WeaponStatistics; 26],
    pub mission_heals: i32,
    pub mission_start_time: GameTime,
    pub mission_end_time: GameTime,
    pub career_weapons: [WeaponStatistics; 26],
    pub career_heals: i32,
    pub campaign_kills: [i32; 16],
    pub mission_comitted: bool,
}

pub struct CharacterContext {
    pub profile: Handle<CharacterProfile>,

    pub body: BodyType,

    pub strength: i32,
    pub intelligence: i32,
    pub dexterity: i32,
    pub endurance: i32,

    pub health: i32,
    pub morale: i32,

    pub hire_cost: i32,

    pub skills: Skills,

    pub models: [Handle<Model>; 12],

    pub inventory: Inventory,

    pub statistics: MercStatistics,

    pub owner: u32,
}

#[derive(Default)]
pub struct TeamManager {
    pub team: Vec<CharacterContext>,
    pub other_team: Vec<CharacterContext>,
    pub available_characters: Vec<CharacterContext>,
    pub returning_characters: Vec<CharacterContext>,

    pub equipment: Inventory,
    pub inventory: Inventory,

    pub available_funds: i32,
    pub team_cost: i32,
}

impl TeamManager {
    pub fn apply_campaign_action(&mut self, action: &Action) {
        #[allow(clippy::single_match)]
        match action {
            Action::Reward { amount } => self.available_funds += amount,
            _ => {}
        }
    }

    fn add_inventory(&mut self, object_name: &str, count: i32) {
        //
    }
}
