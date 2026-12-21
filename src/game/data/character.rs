//! Character attributes, abilities and portrait references.

use bitflags::bitflags;
use strum::EnumString;

/// Only some profiles specify a gender.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, EnumString)]
#[strum(ascii_case_insensitive)]
pub enum Gender {
    #[default]
    Unspecified,
    Male,
    Female,
}

/// Starting values before mission effects and experience are applied.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CharacterAttributes {
    pub strength: i32,
    pub intelligence: i32,
    pub dexterity: i32,
    pub endurance: i32,
    pub health_max: i32,
    pub morale_default: i32,
}

/// A portrait's AS3D page and frame within that page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteFrameRef {
    pub page: i32,
    pub frame: i32,
}

bitflags! {
    /// Capabilities granted by ABILITY directives. Bits are internal to the game.
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub struct Abilities: u32 {
        const SCUBA_DIVING = 1 << 0;
        const MOBILE_ARMOR = 1 << 1;
        const HELICOPTER_PILOT = 1 << 2;
    }
}
