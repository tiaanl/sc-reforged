use glam::Mat4;

use crate::{engine::storage::Handle, game::assets::model::Model};

pub struct InventoryObject {
    pub name: String,
    pub localized_name: String,
    pub model_name: String,
    pub name_hash: u32,
    pub preview_model: Handle<Model>,
    pub use_sample: i32,
    pub slot_use: i32,
    pub slot_use_secondary: i32,
    pub weight: f32,
    pub size: f32,
    pub unit_cost: i32,
    pub drop_chance: i32,
    pub stackable: bool,
    pub quantity_easy: i32,
    pub quantity_normal: i32,
    pub quantity_hard: i32,
    pub equip_location: i32,
    pub carry_style: i32,
    pub auto_equip: bool,
    pub transform: Mat4,
    pub render_x: f32,
    pub render_y: f32,
    pub render_z: f32,
    pub render_scale: f32,
    pub render_pitch: f32,
    pub render_roll: f32,
    pub render_yaw: f32,
    pub description: Vec<String>,
    pub id: i32,
}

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
