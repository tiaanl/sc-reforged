use crate::{
    engine::assets::AssetError,
    game::{
        data::{
            Abilities, BodyType, CharacterAttributes, CharacterModelDef, CharacterProfile,
            CharacterProfiles, EquipmentChoice, EquipmentEntry, ModelPart, Skill, SpriteFrameRef,
        },
        file_system::FileSystem,
        hash,
    },
};

use super::parser::{ConfigLine, ConfigLines, ConfigToken};

impl CharacterProfiles {
    /// Loads character profiles from loose files and archives in sorted path order.
    pub fn load_directory(&mut self, files: &FileSystem) -> Result<(), AssetError> {
        let mut paths: Vec<_> = files
            .dir("config/character_profiles")?
            .filter(|path| {
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
            })
            .collect();
        paths.sort();

        for path in paths {
            let _span = tracing::warn_span!("character_profiles", file = %path.display()).entered();
            let bytes = files.load(&path)?;
            let lines = ConfigLines::parse(&String::from_utf8_lossy(&bytes));
            self.load(lines)
                .map_err(|message| AssetError::custom(&path, message))?;
        }
        Ok(())
    }

    /// Keeps the first completed profile for each character name.
    pub fn load(&mut self, lines: ConfigLines) -> Result<(), String> {
        let mut section = Section::Outside;
        let mut profile = CharacterProfile::default();
        for line in lines.into_iter() {
            apply(&line, &mut section, &mut profile, self)
                .map_err(|err| format!("line {} ({}): {err}", line.line_number, line.key))?;
        }
        if !matches!(section, Section::Outside) {
            return Err("Incomplete character profile at end of file".into());
        }
        Ok(())
    }
}

#[derive(Default)]
struct ModelBlock {
    body_type: Option<BodyType>,
    head: ModelPart,
    body: ModelPart,
    pack: Option<ModelPart>,
    face: Option<ModelPart>,
}

#[derive(Default)]
enum Section {
    #[default]
    Outside,
    Character,
    Attributes,
    Model(ModelBlock),
}

/// Reads a line in the current section and stores completed definitions.
fn apply(
    line: &ConfigLine,
    section: &mut Section,
    profile: &mut CharacterProfile,
    profiles: &mut CharacterProfiles,
) -> Result<(), String> {
    let key = line.key.as_str();
    match section {
        Section::Outside if key == "CHARACTER_BEGIN" => *section = Section::Character,
        Section::Outside => return Err("expected CHARACTER_BEGIN".into()),
        Section::Model(model) if key == "BODY_DEFINITION_END" => {
            let model = std::mem::take(model);
            profile.models.insert(CharacterModelDef {
                body_type: model.body_type.ok_or("missing BODY_TYPE")?,
                head: model.head,
                body: model.body,
                pack: model.pack,
                face: model.face,
            });
            *section = Section::Character;
        }
        Section::Model(model) => apply_model(line, model)?,
        Section::Attributes if key == "ATTRIBUTES_END" => *section = Section::Character,
        Section::Attributes => apply_attribute(line, &mut profile.attributes)?,
        Section::Character => match key {
            "BODY_DEFINITION" => *section = Section::Model(ModelBlock::default()),
            "ATTRIBUTES" => *section = Section::Attributes,
            "CHARACTER_END" => {
                if profile.name.is_empty() {
                    return Err("missing CHARACTER".into());
                }
                let completed = std::mem::take(profile);
                if profiles.get_handle_by_key(&completed.name).is_some() {
                    tracing::warn!(
                        line = line.line_number,
                        "Skipping duplicate character profile '{}'. Keeping the first definition.",
                        completed.name
                    );
                } else {
                    profiles.insert(completed.name.clone(), completed);
                }
                *section = Section::Outside;
            }
            _ => apply_character(line, profile)?,
        },
    }
    Ok(())
}

/// Reads a required text argument without silently replacing missing values.
fn text(line: &ConfigLine, index: usize) -> Result<&str, String> {
    match line.params().get(index) {
        Some(ConfigToken::String(s)) => Ok(s),
        _ => Err(format!("expected text at argument {}", index + 1)),
    }
}

/// Reads a required integer, including signed object IDs.
fn number(line: &ConfigLine, index: usize) -> Result<i32, String> {
    match line.params().get(index) {
        Some(ConfigToken::Number(n)) => Ok(*n),
        _ => Err(format!("expected integer at argument {}", index + 1)),
    }
}

/// Parses the same BT_ names for initial bodies and model blocks.
fn body_type(line: &ConfigLine) -> Result<BodyType, String> {
    let value = text(line, 0)?;
    value
        .strip_prefix("BT_")
        .and_then(|name| name.parse().ok())
        .ok_or_else(|| format!("unknown body type '{value}'"))
}

/// Reads the sprite page and frame index used by the two portrait sizes.
fn portrait(line: &ConfigLine) -> Result<SpriteFrameRef, String> {
    Ok(SpriteFrameRef {
        page: number(line, 0)?,
        frame: number(line, 1)?,
    })
}

/// Reads a character field, preserving the order of equipment grants and dossier lines.
fn apply_character(line: &ConfigLine, profile: &mut CharacterProfile) -> Result<(), String> {
    let value = || text(line, 0);
    match line.key.as_str() {
        "CHARACTER" => {
            profile.name = value()?.to_owned();
            profile.hash = hash(profile.name.as_bytes());
        }
        "FIRSTNAME" => profile.first_name = value()?.into(),
        "LASTNAME" => profile.last_name = value()?.into(),
        "NICKNAME" => profile.nickname = value()?.into(),
        "ABREV_NAME" => profile.abbreviated_name = value()?.into(),
        "DEFAULT_OBJECT_ID" => profile.default_object_id = Some(number(line, 0)?),
        "SOUND_DIR" => profile.sound_directory = value()?.into(),
        "SCRIPT" => profile.script = value()?.into(),
        "AGE" => profile.age = Some(number(line, 0)?),
        "SEX" => profile.gender = value()?.parse().map_err(|_| "unknown gender")?,
        "NATIONALITY" => profile.nationality = value()?.into(),
        "HEIGHT" => profile.height = value()?.into(),
        "WEIGHT" => profile.weight = value()?.into(),
        "PLAYER_CHARACTER" => profile.player_character = true,
        "ON_INITIAL_ROSTER" => profile.on_initial_roster = true,
        "DIFFICULTY_SCALED" => profile.difficulty_scaled = line.param(0),
        "PERSISTANT" => profile.persistent = true,
        "BOTTOM_BAR_FACE" => profile.bottom_bar_face = Some(portrait(line)?),
        "EQUIP_SCREEN_FACE" => profile.equip_screen_face = Some(portrait(line)?),
        "BODY_INITIAL" => profile.initial_body = Some(body_type(line)?),
        "BASE_USAGE_COST" => profile.base_usage_cost = number(line, 0)?,
        "SKILL" => {
            let name = value()?;
            let skill = name
                .parse::<Skill>()
                .map_err(|_| format!("unknown skill '{name}'"))?;
            profile.skills[skill] = number(line, 1)?;
        }
        "ABILITY" => profile
            .abilities
            .insert(match value()?.to_ascii_lowercase().as_str() {
                "scuba diving" => Abilities::SCUBA_DIVING,
                "mobile armor" => Abilities::MOBILE_ARMOR,
                "helicopter pilot" => Abilities::HELICOPTER_PILOT,
                name => return Err(format!("unknown ability '{name}'")),
            }),
        "GIVE_OBJECT" => profile.equipment.entries.push(equipment(line, 1)?),
        "GIVE_1_OBJECT_OF_2" => profile.equipment.entries.push(equipment(line, 2)?),
        "GIVE_1_OBJECT_OF_3" => profile.equipment.entries.push(equipment(line, 3)?),
        "GIVE_1_OBJECT_OF_4" => profile.equipment.entries.push(equipment(line, 4)?),
        "DOSSIER_LINE" => profile.dossier.push(value()?.into()),
        _ => return Err("unexpected character directive".into()),
    }
    Ok(())
}

/// Keeps explicit empty choices distinct from the optional trailing EQUIP flag.
fn equipment(line: &ConfigLine, count: usize) -> Result<EquipmentEntry, String> {
    let mut choices = Vec::with_capacity(count);
    for index in 0..count {
        let choice = match text(line, index)? {
            "[None]" => EquipmentChoice::None,
            "EQUIP" => return Err("missing equipment choice".into()),
            name => EquipmentChoice::Object(name.into()),
        };
        choices.push(choice);
    }
    let equip = matches!(line.params().get(count), Some(ConfigToken::String(s)) if s == "EQUIP");
    Ok(EquipmentEntry { choices, equip })
}

/// Collects model and texture names independently so either can appear first.
fn apply_model(line: &ConfigLine, model: &mut ModelBlock) -> Result<(), String> {
    let value = text(line, 0)?;
    match line.key.as_str() {
        "BODY_TYPE" => model.body_type = Some(body_type(line)?),
        "HEAD_MODEL" => model.head.model = value.into(),
        "HEAD_MAP" => model.head.texture = value.into(),
        "BODY_MODEL" => model.body.model = value.into(),
        "BODY_MAP" => model.body.texture = value.into(),
        "PACK_MODEL" => model.pack.get_or_insert_default().model = value.into(),
        "PACK_MAP" => model.pack.get_or_insert_default().texture = value.into(),
        "FACE_MODEL" => model.face.get_or_insert_default().model = value.into(),
        "FACE_MAP" => model.face.get_or_insert_default().texture = value.into(),
        _ => return Err("unexpected body directive".into()),
    }
    Ok(())
}

/// Updates the requested base attribute.
fn apply_attribute(line: &ConfigLine, attributes: &mut CharacterAttributes) -> Result<(), String> {
    let value = number(line, 0)?;
    match line.key.as_str() {
        "STRENGTH" => attributes.strength = value,
        "INTELLIGENCE" => attributes.intelligence = value,
        "DEXTERITY" => attributes.dexterity = value,
        "ENDURANCE" => attributes.endurance = value,
        "HEALTH_MAX" => attributes.health_max = value,
        "MORALE_DEFAULT" => attributes.morale_default = value,
        _ => return Err("unexpected attribute directive".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::data::Gender;

    /// Later files can add characters while keeping the first definition and its handle.
    #[test]
    fn loads_multiple_files_into_one_collection() {
        let mut profiles = CharacterProfiles::default();
        let first = "CHARACTER_BEGIN\nCHARACTER Scout\nAGE 28\nCHARACTER_END";
        profiles.load(ConfigLines::parse(first)).unwrap();
        let handle = profiles.get_handle_by_key("Scout").unwrap();

        profiles
            .load(ConfigLines::parse(
                "CHARACTER_BEGIN\nCHARACTER Guard\nCHARACTER_END",
            ))
            .unwrap();
        assert!(profiles.get_by_key("Guard").is_some());
        assert_eq!(profiles.get(handle).unwrap().name, "Scout");

        profiles
            .load(ConfigLines::parse(
                "CHARACTER_BEGIN\nCHARACTER Scout\nNICKNAME Swift\nCHARACTER_END",
            ))
            .unwrap();
        assert_eq!(profiles.iter().count(), 2);
        assert_eq!(profiles.get_handle_by_key("Scout"), Some(handle));
        let original = profiles.get(handle).unwrap();
        assert!(original.nickname.is_empty());
        assert_eq!(original.age, Some(28));
    }

    /// Discarding a duplicate resets all fields before the next character in the file.
    #[test]
    fn skips_duplicates_and_continues_loading() {
        let mut profiles = CharacterProfiles::default();
        profiles
            .load(ConfigLines::parse(
                "CHARACTER_BEGIN
             CHARACTER Scout
             NICKNAME Swift
             CHARACTER_END
             CHARACTER_BEGIN
             CHARACTER Scout
             NICKNAME Duplicate
             GIVE_OBJECT Rifle
             CHARACTER_END
             CHARACTER_BEGIN
             CHARACTER Guard
             CHARACTER_END",
            ))
            .unwrap();

        assert_eq!(profiles.iter().count(), 2);
        assert_eq!(profiles.get_by_key("Scout").unwrap().nickname, "Swift");
        let guard = profiles.get_by_key("Guard").unwrap();
        assert!(guard.nickname.is_empty());
        assert!(guard.equipment.entries.is_empty());
    }

    /// Profiles without a name cannot be looked up by the spawner.
    #[test]
    fn rejects_missing_character_name() {
        let mut profiles = CharacterProfiles::default();
        let lines = ConfigLines::parse("; Comment\n\nCHARACTER_BEGIN\nAGE 28\nCHARACTER_END");
        let error = profiles.load(lines).unwrap_err();
        assert_eq!(error, "line 5 (CHARACTER_END): missing CHARACTER");
        assert!(profiles.iter().next().is_none());
    }

    /// Checks that each profile starts fresh and can be retrieved through its team handle.
    #[test]
    fn profiles_are_published_at_character_end() {
        let mut profiles = CharacterProfiles::default();
        profiles
            .load(ConfigLines::parse(
                r#"
            ; Multiple characters may share a file.
            CHARACTER_BEGIN
            CHARACTER Scout
            FIRSTNAME Sam
            LASTNAME Reed
            NICKNAME Swift
            ABREV_NAME "Reed, Sam"
            SEX Female
            PLAYER_CHARACTER
            ON_INITIAL_ROSTER
            DIFFICULTY_SCALED true
            DEFAULT_OBJECT_ID -999
            BOTTOM_BAR_FACE 1 0
            EQUIP_SCREEN_FACE 2 4
            ATTRIBUTES
              STRENGTH 75
              HEALTH_MAX 300
            ATTRIBUTES_END
            SKILL "Assault Weapons" 80
            SKILL SMG 09
            ABILITY "SCUBA Diving"
            ABILITY "Mobile Armor"
            DOSSIER_LINE "First line"
            DOSSIER_LINE " "
            CHARACTER_END
            CHARACTER_BEGIN
            CHARACTER Guard
            PERSISTANT
            CHARACTER_END
        "#,
            ))
            .unwrap();
        let handle = profiles.get_handle_by_key("Scout").unwrap();
        let scout = profiles.get(handle).unwrap();
        assert_eq!(scout.hash, hash("Scout"));
        assert_eq!(scout.full_name(), "Sam Reed");
        assert_eq!(scout.display_name(), "Reed, Sam");
        assert_eq!(scout.nickname, "Swift");
        assert_eq!(scout.gender, Gender::Female);
        assert!(scout.player_character && scout.on_initial_roster && scout.difficulty_scaled);
        assert_eq!(scout.default_object_id, Some(-999));
        assert_eq!(
            scout.bottom_bar_face,
            Some(SpriteFrameRef { page: 1, frame: 0 })
        );
        assert_eq!(
            scout.equip_screen_face,
            Some(SpriteFrameRef { page: 2, frame: 4 })
        );
        assert_eq!(scout.attributes.strength, 75);
        assert_eq!(scout.attributes.health_max, 300);
        assert_eq!(scout.skills[Skill::AssaultWeapons], 80);
        assert_eq!(scout.skills[Skill::Smg], 9);
        assert_eq!(
            scout.abilities,
            Abilities::SCUBA_DIVING | Abilities::MOBILE_ARMOR
        );
        assert_eq!(scout.dossier, ["First line", " "]);

        let guard = profiles.get_by_key("Guard").unwrap();
        assert_eq!(guard.gender, Gender::Unspecified);
        assert!(guard.persistent && !guard.player_character);
        assert!(guard.abilities.is_empty() && guard.dossier.is_empty());
        assert_eq!(guard.skills[Skill::Smg], 0);
        assert_eq!(guard.bottom_bar_face, None);
        assert_eq!(guard.default_object_id, None);
    }

    /// Checks appearance selection, including fallback to the first block in file order.
    #[test]
    fn body_selection_uses_definition_order() {
        let mut profiles = CharacterProfiles::default();
        profiles
            .load(ConfigLines::parse(
                "
            CHARACTER_BEGIN
            CHARACTER Scout
            BODY_INITIAL BT_NIGHTOPS
            BODY_DEFINITION
              BODY_TYPE BT_WETSUIT
              HEAD_MODEL Head
              HEAD_MAP Head.bmp
              BODY_MODEL Diver
              BODY_MAP Diver.bmp
              PACK_MAP Tank.bmp
              PACK_MODEL Tank
              FACE_MODEL Mask
              FACE_MAP Mask.bmp
            BODY_DEFINITION_END
            BODY_DEFINITION
              BODY_TYPE BT_NIGHTOPS
              HEAD_MODEL Head
              HEAD_MAP Head.bmp
              BODY_MODEL Night
              BODY_MAP Night.bmp
            BODY_DEFINITION_END
            CHARACTER_END
        ",
            ))
            .unwrap();
        let scout = profiles.get_by_key("Scout").unwrap();
        let initial = scout.models.resolve(scout.initial_body).unwrap();
        assert_eq!(initial.body_type, BodyType::NightOps);
        assert_eq!(initial.body.texture, "Night.bmp");
        assert!(initial.pack.is_none() && initial.face.is_none());
        let fallback = scout.models.resolve(Some(BodyType::Uniform)).unwrap();
        assert_eq!(fallback.body_type, BodyType::Wetsuit);
        assert_eq!(fallback.pack.as_ref().unwrap().model, "Tank");
        assert_eq!(fallback.face.as_ref().unwrap().texture, "Mask.bmp");
    }

    /// Verifies grant order, repeated choices and independent equip flags.
    #[test]
    fn equipment_keeps_all_outcomes() {
        let mut profiles = CharacterProfiles::default();
        profiles
            .load(ConfigLines::parse(
                r#"
            CHARACTER_BEGIN
            CHARACTER Guard
            GIVE_1_OBJECT_OF_3 Uzi Uzi Beretta EQUIP
            GIVE_OBJECT "Frag Grenade"
            GIVE_1_OBJECT_OF_2 Knife [None] EQUIP
            GIVE_1_OBJECT_OF_4 [None] [None] Knife [None]
            GIVE_OBJECT Rifle EQUIP
            CHARACTER_END
        "#,
            ))
            .unwrap();
        use EquipmentChoice::{None, Object};
        let entries = &profiles.get_by_key("Guard").unwrap().equipment.entries;
        assert_eq!(entries.len(), 5);
        assert_eq!(
            entries[0].choices,
            [
                Object("Uzi".into()),
                Object("Uzi".into()),
                Object("Beretta".into())
            ]
        );
        assert_eq!(entries[1].choices, [Object("Frag Grenade".into())]);
        assert_eq!(entries[2].choices, [Object("Knife".into()), None]);
        assert_eq!(
            entries[3].choices,
            [None, None, Object("Knife".into()), None]
        );
        assert!(entries[0].equip && entries[2].equip && entries[4].equip);
        assert!(!entries[1].equip && !entries[3].equip);
    }

    /// A failed block must never expose an incomplete profile to the team or spawner.
    #[test]
    fn rejects_malformed_profiles() {
        for invalid_data in [
            "ATTRIBUTES\nCHARACTER_END",
            "BODY_DEFINITION\nBODY_DEFINITION_END",
            "BODY_INITIAL BT_UNKNOWN",
            "SKILL Unknown 3",
            "GIVE_1_OBJECT_OF_2 Knife EQUIP",
            "EQUIP_SCREEN_FACE 1",
            "AGE unknown",
        ] {
            let mut profiles = CharacterProfiles::default();
            let source = format!("CHARACTER_BEGIN\nCHARACTER Guard\n{invalid_data}\nCHARACTER_END");
            let error = profiles.load(ConfigLines::parse(&source)).unwrap_err();
            assert!(error.contains("line "), "{error}");
            assert!(profiles.get_by_key("Guard").is_none());
        }
        let mut profiles = CharacterProfiles::default();
        assert!(
            profiles
                .load(ConfigLines::parse("CHARACTER_BEGIN\nCHARACTER Guard"))
                .is_err()
        );
        assert!(profiles.get_by_key("Guard").is_none());
    }
}
