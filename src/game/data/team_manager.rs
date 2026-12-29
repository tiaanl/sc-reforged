use rand::{
    RngExt,
    rngs::StdRng,
    seq::{IndexedRandom, IteratorRandom},
};

use crate::{
    engine::storage::Handle,
    game::{
        assets::{config::campaign_def::Action, model::Model},
        data::{
            BodyType, CharacterProfile, CharacterProfiles, Database, EquipmentChoice,
            InventoryObjectProfiles, Skills,
            campaign::{Difficulty, GameTime},
            inventory::{BACKPACK_SLOT, Inventory, InventoryItem},
        },
    },
};

/// The most consecutive failed picks allowed when stocking random items.
const MAX_RANDOM_STOCK_FAILURES: i32 = 200;

#[derive(Debug, Default)]
pub struct TargetCount {
    pub enemy: i32,
    pub team: i32,
    pub allied: i32,
    pub structure: i32,
}

#[derive(Debug, Default)]
pub struct WeaponStatistics {
    pub shots_fired: i32,
    pub kills: TargetCount,
    pub hits: TargetCount,
}

#[derive(Debug, Default)]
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

/// A character known to the team: on the roster, hired, or returning from a
/// mission.
pub struct CharacterContext {
    pub profile: Handle<CharacterProfile>,

    /// The current appearance, or `None` to use the profile's default.
    pub body: Option<BodyType>,

    pub strength: i32,
    pub intelligence: i32,
    pub dexterity: i32,
    pub endurance: i32,

    pub health: i32,
    pub morale: i32,

    pub hire_cost: i32,

    pub skills: Skills,

    /// Models for each appearance. Empty until the character is first shown.
    pub models: Vec<Handle<Model>>,

    pub inventory: Inventory,

    pub statistics: MercStatistics,

    pub owner: u32,
}

impl CharacterContext {
    /// Creates a fresh character from its profile, at full health and default
    /// morale with an empty inventory.
    pub fn from_profile(profile: Handle<CharacterProfile>, definition: &CharacterProfile) -> Self {
        Self {
            profile,
            body: definition.initial_body,
            // TODO: The original game leaves these attributes at zero rather
            // than copying them from the profile. Confirm whether they hold
            // gains on top of the profile's attributes.
            strength: 0,
            intelligence: 0,
            dexterity: 0,
            endurance: 0,
            health: definition.attributes.health_max,
            morale: definition.attributes.morale_default,
            hire_cost: definition.base_usage_cost,
            skills: definition.skills,
            models: Vec::new(),
            inventory: Inventory::limited(),
            statistics: MercStatistics::default(),
            owner: 0,
        }
    }
}

/// Game data and settings used by campaign actions and team management.
pub struct CampaignActionContext<'a> {
    pub character_profiles: &'a CharacterProfiles,
    pub inventory_object_profiles: &'a InventoryObjectProfiles,
    /// Determines pile sizes of stocked items.
    pub difficulty: Difficulty,
    /// Multiplayer games skip roster changes and use multiplayer dealer stock.
    pub multiplayer: bool,
    /// Drives random dealer stock and random starting equipment.
    pub rng: &'a mut StdRng,
}

impl<'a> CampaignActionContext<'a> {
    /// Uses the current difficulty and game RNG for single-player team changes.
    pub fn single_player(
        database: &'a Database,
        difficulty: Difficulty,
        rng: &'a mut StdRng,
    ) -> Self {
        Self {
            character_profiles: &database.character_profiles,
            inventory_object_profiles: &database.inventory_object_profiles,
            difficulty,
            multiplayer: false,
            rng,
        }
    }
}

/// The player's characters, equipment, dealer stock and funds.
#[derive(Default)]
pub struct TeamManager {
    /// Characters hired by the local player.
    pub team: Vec<CharacterContext>,

    /// Characters hired by other players.
    pub other_team: Vec<CharacterContext>,

    /// Characters that can be hired, sorted by display name.
    pub available_characters: Vec<CharacterContext>,

    /// Team members who survived the last mission and are waiting to rejoin
    /// the team. They go back onto the team, healed and with a higher hire
    /// cost, when the team recovers after the mission. Not saved with the
    /// game.
    pub returning_characters: Vec<CharacterContext>,

    /// Items owned by the team but not carried by a character.
    pub equipment: Inventory,

    /// Items the dealer has for sale.
    pub inventory: Inventory,

    /// Money left to spend, after the team's hire cost has been taken off.
    /// Rewards add to it. It can go negative when the team costs more than
    /// the player has, and a mission cannot be launched until it is back at
    /// zero or above.
    pub available_funds: i32,

    /// Combined hire cost of the team, already taken from the available funds.
    pub team_cost: i32,
}

impl TeamManager {
    /// Applies one campaign PRE_ACTION or POST_ACTION to the team.
    pub fn apply_campaign_action(&mut self, action: &Action, context: &mut CampaignActionContext) {
        let profiles = context.inventory_object_profiles;

        match action {
            Action::Reward { amount } => self.available_funds += amount,

            Action::MultiplayerDealerStockExplicit { object_name, count } => {
                if context.multiplayer {
                    self.dealer_stock_explicit(object_name, *count, context);
                }
            }

            Action::DealerStockExplicit { object_name, count } => {
                self.dealer_stock_explicit(object_name, *count, context);
            }

            Action::PlayerStockExplicit { object_name, count } => {
                self.player_stock_explicit(object_name, *count, context);
            }

            Action::DealerStockRandom { count, mod_ } => {
                if !self.add_random_dealer_stock(*count, *mod_, context) {
                    tracing::warn!("Could not stock {count} random dealer items");
                }
            }

            Action::DealerSetMarkup { percentage_markup } => {
                self.inventory
                    .set_price_modifier(*percentage_markup, profiles);
            }

            Action::RosterMerc { merc_name } => {
                if !context.multiplayer {
                    self.make_character_available(merc_name, false, context.character_profiles);
                }
            }

            Action::HireMerc { merc_name } => {
                if !context.multiplayer {
                    let handle = context.character_profiles.get_handle_by_key(merc_name);

                    if !handle.is_some_and(|handle| self.hire_character(handle, context)) {
                        tracing::warn!("Could not hire {merc_name}!");
                    }
                }
            }

            Action::RosterAllMercs => {
                self.make_all_characters_available(context.character_profiles)
            }

            Action::DealerRemoveAll => self.inventory.clear(),

            Action::PlayerRemoveExplicit { object_name } => {
                if !self.remove_equipment(object_name, profiles) {
                    tracing::debug!("No {object_name} to remove from the team");
                }
            }
        }
    }

    /// Adds `count` full piles of the object named `object_name` to the
    /// dealer's stock.
    pub fn dealer_stock_explicit(
        &mut self,
        object_name: &str,
        count: i32,
        context: &CampaignActionContext,
    ) {
        stock_explicit(&mut self.inventory, object_name, count, context);
    }

    /// Adds `count` full piles of the object named `object_name` to the
    /// team's equipment.
    pub fn player_stock_explicit(
        &mut self,
        object_name: &str,
        count: i32,
        context: &CampaignActionContext,
    ) {
        stock_explicit(&mut self.equipment, object_name, count, context);
    }

    /// Adds `count` randomly chosen objects to the dealer's stock.
    ///
    /// Each pick chooses any object, then keeps it if a roll of `0..100` is
    /// below its stocked chance plus `chance_modifier`. Gives up and returns
    /// false after too many consecutive rejected picks.
    pub fn add_random_dealer_stock(
        &mut self,
        count: i32,
        chance_modifier: i32,
        context: &mut CampaignActionContext,
    ) -> bool {
        let profiles = context.inventory_object_profiles;

        let mut added = 0;
        let mut failures = 0;
        while added < count {
            let Some((handle, object)) = profiles.iter().choose(context.rng) else {
                return false;
            };

            let chance = object.stocked_chance();
            if chance != 0 && context.rng.random_range(0..100) < chance + chance_modifier {
                self.inventory.add(
                    InventoryItem::new(handle, object, context.difficulty),
                    profiles,
                    context.difficulty,
                );
                added += 1;
                failures = 0;
            } else {
                failures += 1;
                if failures >= MAX_RANDOM_STOCK_FAILURES {
                    return false;
                }
            }
        }
        true
    }

    /// Puts a character on the roster so they can be hired.
    ///
    /// A character who is already hired stays hired unless `release_if_hired`
    /// is set, in which case they return to the roster. Returns true only if a
    /// new character was created.
    pub fn make_character_available(
        &mut self,
        name: &str,
        release_if_hired: bool,
        profiles: &CharacterProfiles,
    ) -> bool {
        let Some(handle) = profiles.get_handle_by_key(name) else {
            tracing::warn!("Unknown character profile: {name}");
            return false;
        };

        if release_if_hired {
            if self.return_to_roster(handle, profiles) {
                return false;
            }
        } else if position_of(&self.team, handle).is_some() {
            return false;
        }

        if let Some(index) = position_of(&self.other_team, handle) {
            if release_if_hired {
                let character = self.other_team.remove(index);
                insert_sorted(&mut self.available_characters, character, profiles);
            }
            return false;
        }

        if position_of(&self.available_characters, handle).is_some() {
            return false;
        }

        let profile = profiles.get(handle).expect("handle from the same profiles");
        let character = CharacterContext::from_profile(handle, profile);
        insert_sorted(&mut self.available_characters, character, profiles);
        true
    }

    /// Puts every player character from the initial roster on the roster,
    /// releasing any that are hired.
    pub fn make_all_characters_available(&mut self, profiles: &CharacterProfiles) {
        let names: Vec<String> = profiles
            .iter()
            .filter(|(_, p)| p.player_character && p.on_initial_roster)
            .map(|(_, p)| p.name.clone())
            .collect();
        for name in names {
            self.make_character_available(&name, true, profiles);
        }
    }

    /// Moves a character from the roster onto the team, pays their hire cost
    /// and equips them from the team's equipment.
    ///
    /// Returns false if the character is not on the roster or already hired.
    pub fn hire_character(
        &mut self,
        handle: Handle<CharacterProfile>,
        context: &mut CampaignActionContext,
    ) -> bool {
        let profiles = context.character_profiles;

        let Some(profile) = profiles.get(handle) else {
            return false;
        };

        if position_of(&self.team, handle).is_some()
            || position_of(&self.other_team, handle).is_some()
        {
            return false;
        }

        let Some(index) = position_of(&self.available_characters, handle) else {
            return false;
        };

        let mut character = self.available_characters.remove(index);

        self.equip_from_profile(&mut character, profile, context);

        insert_sorted(&mut self.team, character, profiles);
        self.recalculate_team_cost();

        true
    }

    /// Returns a local team member to the sorted roster with their inventory
    /// intact and refunds their hire cost. Returns false if they aren't on the team.
    pub fn dismiss_character(
        &mut self,
        handle: Handle<CharacterProfile>,
        context: &mut CampaignActionContext,
    ) -> bool {
        self.return_to_roster(handle, context.character_profiles)
    }

    /// Moves a local team member back to the roster during dismissal or roster setup.
    fn return_to_roster(
        &mut self,
        handle: Handle<CharacterProfile>,
        profiles: &CharacterProfiles,
    ) -> bool {
        let Some(index) = position_of(&self.team, handle) else {
            return false;
        };

        let character = self.team.remove(index);
        self.recalculate_team_cost();
        insert_sorted(&mut self.available_characters, character, profiles);
        true
    }

    /// Moves the profile's starting equipment from the team's equipment into
    /// the character's inventory. Items the team does not have are skipped.
    fn equip_from_profile(
        &mut self,
        character: &mut CharacterContext,
        profile: &CharacterProfile,
        context: &mut CampaignActionContext,
    ) {
        let objects = context.inventory_object_profiles;
        let mut backpack_index = 0;

        for entry in profile.equipment.entries.iter() {
            let Some(EquipmentChoice::Object(name)) = entry.choices.choose(context.rng) else {
                continue;
            };
            let Some(object) = objects.get_by_key(&name.to_ascii_lowercase()) else {
                continue;
            };
            let Some(mut item) = self.equipment.remove_by_hash(object.name_hash) else {
                continue;
            };

            match entry.equip.then(|| object.equip_slot()).flatten() {
                Some(slot) => {
                    item.slot = slot;
                    item.slot_index = 0;
                }
                None => {
                    item.slot = BACKPACK_SLOT;
                    item.slot_index = backpack_index;
                    backpack_index += 1;
                }
            }

            if let Some(remainder) = character.inventory.add(item, objects, context.difficulty) {
                self.equipment.add(remainder, objects, context.difficulty);
            }
        }
    }

    /// Removes one whole pile of an object, first from the team's equipment
    /// and then from the hired characters. Returns false if nobody had it.
    pub fn remove_equipment(
        &mut self,
        object_name: &str,
        profiles: &InventoryObjectProfiles,
    ) -> bool {
        let Some(object) = profiles.get_by_key(&object_name.to_ascii_lowercase()) else {
            tracing::warn!("Unknown inventory object: {object_name}");
            return false;
        };
        let hash = object.name_hash;

        if self.equipment.remove_by_hash(hash).is_some() {
            return true;
        }
        self.team
            .iter_mut()
            .any(|character| character.inventory.remove_by_hash(hash).is_some())
    }

    /// Recomputes the team's hire cost and adjusts the available funds by the
    /// difference.
    pub fn recalculate_team_cost(&mut self) {
        self.available_funds += self.team_cost;
        self.team_cost = self.team.iter().map(|c| c.hire_cost).sum();
        self.available_funds -= self.team_cost;
    }
}

/// Adds `count` full piles of the object named `object_name` to `inventory`.
fn stock_explicit(
    inventory: &mut Inventory,
    object_name: &str,
    count: i32,
    context: &CampaignActionContext,
) {
    for _ in 0..count {
        if !inventory.add_by_name(
            object_name,
            context.inventory_object_profiles,
            context.difficulty,
        ) {
            tracing::warn!("Unknown inventory object: {object_name}");
            return;
        }
    }
}

/// Finds the character created from `profile` in `characters`.
fn position_of(
    characters: &[CharacterContext],
    profile: Handle<CharacterProfile>,
) -> Option<usize> {
    characters.iter().position(|c| c.profile == profile)
}

/// Inserts a character, keeping the list sorted by display name.
fn insert_sorted(
    characters: &mut Vec<CharacterContext>,
    character: CharacterContext,
    profiles: &CharacterProfiles,
) {
    let display_name = |c: &CharacterContext| {
        profiles
            .get(c.profile)
            .map(|p| p.display_name().to_owned())
            .unwrap_or_default()
    };
    let name = display_name(&character);
    let index = characters.partition_point(|c| display_name(c) <= name);
    characters.insert(index, character);
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use rand::SeedableRng;

    use super::*;
    use crate::game::{
        data::{
            EquipmentEntry,
            inventory_object::{
                CarryStyle, EquipLocation, InventoryObject, InventoryObjectKind, ObjectRenderData,
                PileLimits,
            },
        },
        hash,
    };

    /// Builds an inventory object with only the fields campaign actions use.
    fn object(
        name: &str,
        kind: InventoryObjectKind,
        cost: i32,
        piles: Option<[i32; 3]>,
    ) -> InventoryObject {
        InventoryObject {
            name: name.to_owned(),
            name_hash: hash(name),
            localized_name: None,
            description: Vec::new(),
            kind,
            not_in_demo: false,
            model_name: String::new(),
            render_data: ObjectRenderData {
                position: Vec3::ZERO,
                scale: 1.0,
                rotation: Vec3::ZERO,
            },
            use_sample: None,
            slot_use: None,
            weight: None,
            size: None,
            unit_cost: cost,
            stocked_chance: None,
            stackable: piles.is_some(),
            pile_limits: piles.map(|[easy, normal, hard]| PileLimits { easy, normal, hard }),
            equip_location: EquipLocation::None,
            carry_style: CarryStyle::OneHand,
            auto_equip: false,
        }
    }

    fn objects() -> InventoryObjectProfiles {
        let mut objects = InventoryObjectProfiles::default();
        for object in [
            object("Rifle", InventoryObjectKind::Knife, 500, None),
            object(
                "Bullets",
                InventoryObjectKind::Ammunition {
                    ammo_type: "b".into(),
                },
                10,
                Some([30, 20, 10]),
            ),
            object("Civilian", InventoryObjectKind::Special, 100, None),
        ] {
            objects.insert(object.name.to_ascii_lowercase(), object);
        }
        objects
    }

    fn character(
        name: &str,
        display: &str,
        cost: i32,
        on_initial_roster: bool,
    ) -> CharacterProfile {
        CharacterProfile {
            name: name.to_owned(),
            abbreviated_name: display.to_owned(),
            base_usage_cost: cost,
            player_character: true,
            on_initial_roster,
            ..Default::default()
        }
    }

    fn characters() -> CharacterProfiles {
        let mut profiles = CharacterProfiles::default();
        let mut john = character("John", "Zed", 1000, true);
        john.equipment.entries.push(EquipmentEntry {
            choices: vec![EquipmentChoice::Object("Rifle".into())],
            equip: true,
        });
        john.equipment.entries.push(EquipmentEntry {
            choices: vec![EquipmentChoice::Object("Bullets".into())],
            equip: false,
        });
        for profile in [
            john,
            character("Lewis", "Abe", 750, true),
            character("Jack", "Moe", 500, false),
        ] {
            profiles.insert(profile.name.clone(), profile);
        }
        profiles
    }

    /// Builds a single-player context for tests at normal difficulty.
    fn test_context<'a>(
        chars: &'a CharacterProfiles,
        objs: &'a InventoryObjectProfiles,
        rng: &'a mut StdRng,
    ) -> CampaignActionContext<'a> {
        CampaignActionContext {
            character_profiles: chars,
            inventory_object_profiles: objs,
            difficulty: Difficulty::Normal,
            multiplayer: false,
            rng,
        }
    }

    /// Applies actions with the given data at normal difficulty.
    fn apply(
        team: &mut TeamManager,
        actions: &[Action],
        chars: &CharacterProfiles,
        objs: &InventoryObjectProfiles,
    ) {
        let mut rng = StdRng::seed_from_u64(0);
        let mut context = test_context(chars, objs, &mut rng);
        for action in actions {
            team.apply_campaign_action(action, &mut context);
        }
    }

    #[test]
    fn dealer_stock_merges_piles_and_respects_markup() {
        let (chars, objs) = (characters(), objects());
        let mut team = TeamManager::default();
        apply(
            &mut team,
            &[
                Action::DealerSetMarkup {
                    percentage_markup: 50,
                },
                Action::DealerStockExplicit {
                    object_name: "Bullets".into(),
                    count: 2,
                },
                Action::DealerStockExplicit {
                    object_name: "rifle".into(),
                    count: 2,
                },
                Action::MultiplayerDealerStockExplicit {
                    object_name: "Civilian".into(),
                    count: 1,
                },
            ],
            &chars,
            &objs,
        );

        let items = &team.inventory.items;
        assert_eq!(
            items.len(),
            3,
            "bullets merge, rifles do not, multiplayer stock is skipped"
        );
        assert_eq!(items[0].quantity, 40);
        assert_eq!(items[0].unit_cost, 15);
        assert_eq!(team.inventory.total_value, 40 * 15 + 2 * 750);

        apply(&mut team, &[Action::DealerRemoveAll], &chars, &objs);
        assert!(team.inventory.items.is_empty());
        assert_eq!(team.inventory.price_modifier, 50);
    }

    #[test]
    fn random_dealer_stock_adds_requested_count() {
        let (chars, objs) = (characters(), objects());
        let mut team = TeamManager::default();
        apply(
            &mut team,
            &[Action::DealerStockRandom { count: 5, mod_: 0 }],
            &chars,
            &objs,
        );
        let piles: i32 = team
            .inventory
            .items
            .iter()
            .map(|item| {
                item.quantity
                    / objs
                        .get(item.definition)
                        .unwrap()
                        .max_quantity(Difficulty::Normal)
            })
            .sum();
        assert_eq!(piles, 5);
    }

    #[test]
    fn roster_hire_and_cost() {
        let (chars, objs) = (characters(), objects());
        let mut team = TeamManager::default();
        apply(
            &mut team,
            &[
                Action::Reward { amount: 5000 },
                Action::PlayerStockExplicit {
                    object_name: "Rifle".into(),
                    count: 1,
                },
                Action::PlayerStockExplicit {
                    object_name: "Bullets".into(),
                    count: 2,
                },
                Action::RosterMerc {
                    merc_name: "John".into(),
                },
                Action::RosterMerc {
                    merc_name: "Lewis".into(),
                },
                Action::RosterMerc {
                    merc_name: "John".into(),
                },
                Action::HireMerc {
                    merc_name: "John".into(),
                },
                Action::HireMerc {
                    merc_name: "Jack".into(),
                },
            ],
            &chars,
            &objs,
        );

        assert_eq!(
            team.available_characters.len(),
            1,
            "Jack was never rostered"
        );
        assert_eq!(team.team.len(), 1);
        assert_eq!(team.team_cost, 1000);
        assert_eq!(team.available_funds, 4000);

        let john = &team.team[0].inventory.items;
        assert_eq!(john.len(), 2);
        assert_eq!((john[0].slot, john[0].quantity), (1, 1), "rifle equipped");
        assert_eq!(
            (john[1].slot, john[1].quantity),
            (BACKPACK_SLOT, 20),
            "one pile of bullets"
        );
        assert_eq!(
            team.equipment.items.len(),
            1,
            "excess bullets return to the team"
        );
        assert_eq!(team.equipment.items[0].quantity, 20);
    }

    #[test]
    fn dismissal_refunds_only_the_dismissed_member_and_preserves_equipment() {
        let (chars, objs) = (characters(), objects());
        let mut team = TeamManager::default();
        let mut rng = StdRng::seed_from_u64(0);
        let mut context = test_context(&chars, &objs, &mut rng);
        team.available_funds = 5000;
        team.player_stock_explicit("Rifle", 1, &context);
        team.make_all_characters_available(&chars);

        let john = chars.get_handle_by_key("John").unwrap();
        let lewis = chars.get_handle_by_key("Lewis").unwrap();
        assert!(team.hire_character(john, &mut context));
        assert!(team.hire_character(lewis, &mut context));
        assert_eq!(team.available_funds, 3250);
        assert!(team.dismiss_character(john, &mut context));
        assert!(!team.dismiss_character(john, &mut context));
        assert_eq!(team.team.len(), 1);
        assert_eq!(team.team_cost, 750);
        assert_eq!(team.available_funds, 4250);
        assert_eq!(team.available_characters.len(), 1);
        let dismissed = &team.available_characters[0];
        assert_eq!(dismissed.profile, john);
        assert_eq!(dismissed.inventory.items.len(), 1);
        assert_eq!(dismissed.inventory.items[0].hash, hash("Rifle"));
        assert!(team.equipment.items.is_empty());
    }

    #[test]
    fn roster_all_releases_hired_characters_sorted_by_display_name() {
        let (chars, objs) = (characters(), objects());
        let mut team = TeamManager::default();
        apply(
            &mut team,
            &[
                Action::RosterMerc {
                    merc_name: "John".into(),
                },
                Action::HireMerc {
                    merc_name: "John".into(),
                },
                Action::RosterAllMercs,
            ],
            &chars,
            &objs,
        );
        assert!(team.team.is_empty());
        assert_eq!(team.available_funds, 0, "hire cost refunded");
        let names: Vec<_> = team
            .available_characters
            .iter()
            .map(|c| chars.get(c.profile).unwrap().display_name())
            .collect();
        assert_eq!(names, ["Abe", "Zed"]);
    }

    #[test]
    fn player_remove_searches_team_equipment_then_characters() {
        let (chars, objs) = (characters(), objects());
        let mut team = TeamManager::default();
        apply(
            &mut team,
            &[
                Action::PlayerStockExplicit {
                    object_name: "Rifle".into(),
                    count: 1,
                },
                Action::PlayerStockExplicit {
                    object_name: "Civilian".into(),
                    count: 1,
                },
                Action::RosterMerc {
                    merc_name: "John".into(),
                },
                Action::HireMerc {
                    merc_name: "John".into(),
                },
                Action::PlayerRemoveExplicit {
                    object_name: "Civilian".into(),
                },
                Action::PlayerRemoveExplicit {
                    object_name: "Rifle".into(),
                },
            ],
            &chars,
            &objs,
        );
        assert!(team.equipment.items.is_empty());
        assert!(team.team[0].inventory.items.is_empty());
    }
}
