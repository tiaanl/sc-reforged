use glam::IVec2;

pub struct CharacterModelDef {
    pub id: i32,
    pub head_model: String,
    pub head_texture: String,
    pub body_model: String,
    pub body_texture: String,
    pub accessory_model: String,
    pub accessory_texture: String,
    pub accessory_2_model: String,
    pub accessory_2_texture: String,
}

pub struct CharacterProfile {
    pub name: String,
    pub hash: u32,
    pub first_name: String,
    pub last_name: String,
    pub full_name: String,
    pub display_name: String,
    pub scripts: String,
    pub sound_directory: String,
    pub age: i32,
    pub sex: i32,
    pub nationality: String,
    pub height: String,
    pub weight: String,

    pub bottom_bar_face_pos: IVec2,
    pub equip_screen_face_pos: IVec2,

    pub models: [CharacterModelDef; 27],

    pub initial_body: i32,

    pub strength: i32,
    pub intelligence: i32,
    pub dexterity: i32,
    pub endurance: i32,
    pub health_max: i32,
    pub morale_default: i32,

    pub skills: [i32; 12],

    pub abilities: u32,
    pub equipment: [[u32; 4]; 16],
    pub equipment_optional: [bool; 16],
    pub equipment_choices: [i32; 16],
    pub equipment_count: i32,
    pub dossier: Vec<String>,

    pub base_usage_cost: i32,

    pub player_character: bool,
    pub on_initial_roster: bool,
    pub difficulty_scaled: bool,
    pub persistent: bool,

    pub m_object_default_id: i32,
}
