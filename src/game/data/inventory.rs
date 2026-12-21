use crate::engine::storage::Handle;

pub use super::InventoryObject;

pub struct InventoryItem {
    pub hash: u32,
    pub definition: Handle<InventoryObject>,
    pub quantity: i32,
    pub unit_code: i32,
    pub slot: i32,
    pub slot_index: i32,
}

#[derive(Default)]
pub struct Inventory {
    pub items: Vec<InventoryItem>,
    pub total_value: i32,
    pub price_modifier: i32,
    pub limited_capacity: bool,
}
