//! Skill proficiencies shared by profiles and active team members.

use std::ops::{Index, IndexMut};

use strum::{EnumCount, EnumString};

/// A skill named in a character profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumCount, EnumString)]
#[strum(ascii_case_insensitive)]
pub enum Skill {
    Handguns,
    Smg,
    #[strum(serialize = "Assault Weapons")]
    AssaultWeapons,
    Sniper,
    #[strum(serialize = "Melee Weapons")]
    MeleeWeapons,
    #[strum(serialize = "Heavy Weapons")]
    HeavyWeapons,
    Grenades,
    Perception,
    Stealth,
    Infiltration,
    Demolitions,
    Medic,
}

/// A proficiency value for each skill, indexed by its name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Skills([i32; Skill::COUNT]);

impl Index<Skill> for Skills {
    type Output = i32;

    /// Reads the current proficiency.
    fn index(&self, skill: Skill) -> &i32 {
        &self.0[skill as usize]
    }
}

impl IndexMut<Skill> for Skills {
    /// Updates the proficiency for one skill.
    fn index_mut(&mut self, skill: Skill) -> &mut i32 {
        &mut self.0[skill as usize]
    }
}
