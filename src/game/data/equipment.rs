//! Equipment grants specified by character profiles.

/// One possible outcome of an equipment grant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EquipmentChoice {
    None,
    /// The inventory object's name, resolved when equipment is issued.
    Object(String),
}

/// One GIVE directive. Repeated choices and explicit empty choices matter.
#[derive(Debug, PartialEq, Eq)]
pub struct EquipmentEntry {
    pub choices: Vec<EquipmentChoice>,
    pub equip: bool,
}

/// Grants in the order they appear in the profile.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct StartingEquipment {
    pub entries: Vec<EquipmentEntry>,
}
