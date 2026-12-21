//! Character appearances and their component parts.

use strum::EnumString;

/// Named appearances used by BODY_TYPE and BODY_INITIAL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumString)]
#[strum(serialize_all = "SCREAMING_SNAKE_CASE", ascii_case_insensitive)]
pub enum BodyType {
    Uniform,
    Flak,
    Combat,
    Composite,
    #[strum(serialize = "NIGHTOPS")]
    NightOps,
    Wetsuit,
    Arctic,
    Civilian,
    Formal,
    Casual,
    #[strum(serialize = "SOLDIER_ANGOLA_REBEL_01")]
    SoldierAngolaRebel01,
    #[strum(serialize = "SOLDIER_ANGOLA_REBEL_02")]
    SoldierAngolaRebel02,
    SoldierRomaniaRebel,
    SoldierRomaniaRebelOfficer,
    SoldierCaribbean,
    SoldierCaribbeanGuardSuit,
    #[strum(serialize = "SOLDIER_CARIBBEAN_GUARD_SUIT_2")]
    SoldierCaribbeanGuardSuit2,
    SoldierEcuador,
    SoldierEcuadorRebel,
    SoldierKola,
    SoldierKolaOfficer,
    SoldierKolaElite,
    SoldierTetsuYama,
    SoldierTetsuYamaOfficer,
    SoldierTetsuYamaSniper,
}

/// One mesh and its texture in a character appearance.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ModelPart {
    pub model: String,
    pub texture: String,
}

/// The parts used to assemble one appearance.
#[derive(Debug)]
pub struct CharacterModelDef {
    pub body_type: BodyType,
    pub head: ModelPart,
    pub body: ModelPart,
    pub pack: Option<ModelPart>,
    pub face: Option<ModelPart>,
}

/// Profiles define a small number of appearances in fallback order.
#[derive(Debug, Default)]
pub struct ModelDefinitions(Vec<CharacterModelDef>);

impl ModelDefinitions {
    /// Replaces a repeated body type without changing the first definition's priority.
    pub fn insert(&mut self, definition: CharacterModelDef) {
        if let Some(slot) = self
            .0
            .iter_mut()
            .find(|d| d.body_type == definition.body_type)
        {
            *slot = definition;
        } else {
            self.0.push(definition);
        }
    }

    /// Returns an exact match for a named appearance.
    pub fn get(&self, body_type: BodyType) -> Option<&CharacterModelDef> {
        self.0.iter().find(|d| d.body_type == body_type)
    }

    /// Uses the first definition when the requested appearance is unavailable.
    pub fn resolve(&self, requested: Option<BodyType>) -> Option<&CharacterModelDef> {
        requested
            .and_then(|body| self.get(body))
            .or_else(|| self.0.first())
    }
}
