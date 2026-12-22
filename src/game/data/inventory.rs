//! Item piles held by the team, the dealer and individual characters.

use crate::{
    engine::storage::Handle,
    game::data::{InventoryObjectProfiles, campaign::Difficulty},
};

pub use super::InventoryObject;

/// The character slot used for items that are carried but not equipped.
pub const BACKPACK_SLOT: i32 = 5;

/// A pile of one kind of object.
#[derive(Debug)]
pub struct InventoryItem {
    /// The object's name hash, used to match items against campaign actions.
    pub hash: u32,
    pub definition: Handle<InventoryObject>,
    pub quantity: i32,
    /// Cost per unit after the owning inventory's price modifier.
    pub unit_cost: i32,
    pub slot: i32,
    pub slot_index: i32,
}

impl InventoryItem {
    /// Creates a full pile of `object`, sized for `difficulty`.
    pub fn new(
        definition: Handle<InventoryObject>,
        object: &InventoryObject,
        difficulty: Difficulty,
    ) -> Self {
        Self {
            hash: object.name_hash,
            definition,
            quantity: object.max_quantity(difficulty),
            unit_cost: object.unit_cost,
            slot: 0,
            slot_index: 0,
        }
    }

    /// Splits `count` units off into a new pile with the same definition.
    fn split(&mut self, count: i32) -> Self {
        self.quantity -= count;
        Self {
            hash: self.hash,
            definition: self.definition,
            quantity: count,
            unit_cost: self.unit_cost,
            slot: 0,
            slot_index: 0,
        }
    }

    /// Applies a percentage markup to the object's listed cost.
    fn apply_price_modifier(&mut self, object: &InventoryObject, modifier: i32) {
        self.unit_cost = object.unit_cost + object.unit_cost * modifier / 100;
    }
}

/// A collection of item piles with a running total value.
#[derive(Debug, Default)]
pub struct Inventory {
    pub items: Vec<InventoryItem>,
    pub total_value: i32,
    /// Percentage markup applied to every item's listed cost.
    pub price_modifier: i32,
    /// When set, piles never merge and are capped at the object's pile limit,
    /// as for a character's own inventory.
    pub limited_capacity: bool,
}

impl Inventory {
    /// Creates an inventory that keeps piles separate and capped, as used by
    /// characters.
    pub fn limited() -> Self {
        Self {
            limited_capacity: true,
            ..Default::default()
        }
    }

    /// Adds a full pile of the object named `name`. Returns false if no such
    /// object exists.
    pub fn add_by_name(
        &mut self,
        name: &str,
        profiles: &InventoryObjectProfiles,
        difficulty: Difficulty,
    ) -> bool {
        let Some(handle) = profiles.get_handle_by_key(&name.to_ascii_lowercase()) else {
            return false;
        };
        let object = profiles.get(handle).expect("handle from the same profiles");
        self.add(
            InventoryItem::new(handle, object, difficulty),
            profiles,
            difficulty,
        );
        true
    }

    /// Adds a pile, merging it into an existing pile of the same stackable
    /// object when capacity is unlimited.
    ///
    /// Returns whatever did not fit: the excess when a limited inventory gets
    /// a pile larger than the object's pile limit, or the whole item when its
    /// definition is unknown.
    pub fn add(
        &mut self,
        mut item: InventoryItem,
        profiles: &InventoryObjectProfiles,
        difficulty: Difficulty,
    ) -> Option<InventoryItem> {
        // An item without a known definition cannot be priced or stacked.
        let Some(object) = profiles.get(item.definition) else {
            return Some(item);
        };
        item.apply_price_modifier(object, self.price_modifier);
        self.total_value += item.unit_cost * item.quantity;

        if !self.limited_capacity
            && object.stackable
            && let Some(existing) = self.items.iter_mut().find(|i| i.hash == item.hash)
        {
            existing.quantity += item.quantity;
            return None;
        }

        let limit = object.max_quantity(difficulty);
        let remainder = (self.limited_capacity && item.quantity > limit).then(|| {
            self.total_value -= item.unit_cost * (item.quantity - limit);
            item.split(item.quantity - limit)
        });

        // TODO: The original game keeps piles sorted by object type and then
        // name, rather than in the order they were added.
        self.items.push(item);
        remainder
    }

    /// Returns the first pile of the object with `hash`.
    pub fn find_by_hash(&self, hash: u32) -> Option<&InventoryItem> {
        self.items.iter().find(|item| item.hash == hash)
    }

    /// Removes and returns the first whole pile of the object with `hash`.
    pub fn remove_by_hash(&mut self, hash: u32) -> Option<InventoryItem> {
        let index = self.items.iter().position(|item| item.hash == hash)?;
        let item = self.items.remove(index);
        self.total_value -= item.unit_cost * item.quantity;
        Some(item)
    }

    /// Removes every pile. The price modifier is kept.
    pub fn clear(&mut self) {
        // TODO: The original game leaves the total value unchanged here.
        // Confirm whether anything relies on that before matching it.
        self.items.clear();
        self.total_value = 0;
    }

    /// Sets the markup for all current and future items.
    pub fn set_price_modifier(&mut self, modifier: i32, profiles: &InventoryObjectProfiles) {
        // TODO: The original game does not recalculate the total value here.
        // Confirm whether anything relies on that before matching it.
        self.price_modifier = modifier;
        for item in self.items.iter_mut() {
            if let Some(object) = profiles.get(item.definition) {
                item.apply_price_modifier(object, modifier);
            }
        }
        self.total_value = self.items.iter().map(|i| i.unit_cost * i.quantity).sum();
    }
}
