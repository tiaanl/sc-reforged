//! Shared inventory definitions. Quantities held by a team or character live on InventoryItem.

use glam::{UVec2, Vec3};
use strum::EnumString;

use super::{BodyType, campaign::Difficulty};
use crate::engine::storage::StorageMap;

/// Profiles keyed by the original object name converted with `to_ascii_lowercase()`.
pub type InventoryObjectProfiles = StorageMap<String, InventoryObject>;

#[derive(Debug)]
pub struct InventoryObject {
    pub name: String,
    pub name_hash: u32,
    pub localized_name: Option<String>,
    pub description: Vec<String>,
    pub kind: InventoryObjectKind,
    pub not_in_demo: bool,
    pub model_name: String,
    pub render_data: ObjectRenderData,
    pub use_sample: Option<String>,
    pub slot_use: Option<UVec2>,
    pub weight: Option<f32>,
    pub size: Option<f32>,
    pub unit_cost: i32,
    pub stocked_chance: Option<i32>,
    pub stackable: bool,
    pub pile_limits: Option<PileLimits>,
    pub equip_location: EquipLocation,
    pub carry_style: CarryStyle,
    pub auto_equip: bool,
}

impl InventoryObject {
    /// Uses the translated name when supplied, without changing the lookup key.
    pub fn display_name(&self) -> &str {
        self.localized_name.as_deref().unwrap_or(&self.name)
    }

    /// The size of one full pile at `difficulty`. Objects without pile limits
    /// come one at a time. Sinister uses the normal limit.
    pub fn max_quantity(&self, difficulty: Difficulty) -> i32 {
        let Some(limits) = &self.pile_limits else {
            return 1;
        };
        match difficulty {
            Difficulty::Easy => limits.easy,
            Difficulty::Normal | Difficulty::Sinister => limits.normal,
            Difficulty::Hard => limits.hard,
        }
    }

    /// The percentage chance that a dealer stocks this object when it is
    /// picked at random. Defaults to 100.
    pub fn stocked_chance(&self) -> i32 {
        self.stocked_chance.unwrap_or(100)
    }

    /// The character slot this object goes into when a profile equips it, or
    /// `None` if it is carried in the backpack.
    pub fn equip_slot(&self) -> Option<i32> {
        // TODO: Throwing knives use slot 2 and wetsuits slot 4 in the original
        // game, once those object types are supported.
        use InventoryObjectKind::*;

        match self.kind {
            AssaultRifle { .. }
            | SubmachineGun { .. }
            | SniperRifle { .. }
            | Pistol { .. }
            | ShoulderMissileWeapon { .. }
            | Knife => Some(1),
            Grenade { .. } => Some(2),
            NightVision | Binoculars | Camera => Some(3),
            Outfit { .. } => Some(4),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumString)]
#[strum(serialize_all = "SCREAMING_SNAKE_CASE")]
pub enum EquipLocation {
    None,
    RightHand,
    Head,
    Body,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumString)]
#[strum(serialize_all = "SCREAMING_SNAKE_CASE")]
pub enum CarryStyle {
    OneHand,
    TwoHand,
    Rifle,
    Rocket,
}

/// Preview values in file order, before applying renderer conventions.
#[derive(Debug)]
pub struct ObjectRenderData {
    pub position: Vec3,
    pub scale: f32,
    pub rotation: Vec3,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PileLimits {
    pub easy: i32,
    pub normal: i32,
    pub hard: i32,
}

#[derive(Debug)]
pub enum InventoryObjectKind {
    AssaultRifle {
        weapon: WeaponDef,
    },
    SubmachineGun {
        weapon: WeaponDef,
    },
    SniperRifle {
        weapon: WeaponDef,
    },
    Pistol {
        weapon: WeaponDef,
    },
    ShoulderMissileWeapon {
        weapon: WeaponDef,
    },
    Ammunition {
        ammo_type: String,
    },
    LandMine {
        trap: TrapDef,
    },
    TimedExplosive {
        trap: TrapDef,
    },
    Grenade {
        grenade_type: String,
        fuse_duration: i32,
        max_range: f32,
    },
    Outfit {
        outfit: OutfitDef,
    },
    FenceCutters {
        uses: ToolUses,
    },
    MedKit {
        uses: ToolUses,
    },
    Adrenaline {
        uses: ToolUses,
    },
    CommBug {
        uses: ToolUses,
    },
    HowitzerShell {
        uses: ToolUses,
    },
    Knife,
    NightVision,
    Binoculars,
    Camera,
    Crate,
    Special,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ToolUses {
    Unlimited,
    Limited(u32),
}

#[derive(Debug)]
pub struct WeaponDef {
    /// Ammunition identifiers may differ from the inventory object's name.
    pub ammo_type: String,
    pub ammo_damage_mod: Option<i32>,
    /// WEAPON_ARD has three values and an optional fourth parameter.
    pub ard: Option<([i32; 3], Option<i32>)>,
    pub magazine_size: i32,
    pub reload_delay: i32,
    pub reload_sample: String,
    pub fire_delay: i32,
    pub fire_delay_rand: i32,
    pub fire_sample: String,
    pub fire_noise_level: i32,
    pub fire_noise_radius: f32,
    pub max_range: f32,
    pub fire_offset_factor: i32,
    pub burst_count_max: Option<i32>,
    pub burst_cumm_offset: Option<i32>,
    pub burst_round_delay: Option<i32>,
    pub burst_for_one_use: Option<i32>,
    pub projectile_speed: Option<f32>,
}

#[derive(Debug)]
pub struct TrapDef {
    pub trigger_type: String,
    pub explosion_effect: String,
    pub blast_force: f32,
    pub blast_radius: f32,
    pub terrain_scar: String,
    pub force_to_trigger: Option<f32>,
    pub proximity_radius: Option<f32>,
    pub timer_duration: Option<i32>,
}

#[derive(Debug)]
pub struct OutfitDef {
    pub body_type: BodyType,
    pub blast_mult: f32,
    pub light_arms_dr: i32,
    pub light_arms_dd: i32,
    pub heavy_arms_dr: i32,
    pub heavy_arms_dd: i32,
    pub melee_arms_dr: i32,
    pub melee_arms_dd: i32,
    pub clothing_breaks_ra: bool,
}
