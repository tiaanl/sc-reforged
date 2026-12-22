//! Inventory profiles start at OBJECT_DEF and end at the next definition or EOF.

use std::collections::BTreeMap;

use glam::{UVec2, Vec3};

use crate::{
    engine::assets::AssetError,
    game::{data::inventory_object::*, file_system::FileSystem, hash},
};

use super::parser::{ConfigLine, ConfigLines, ConfigToken};
use ConfigToken::{Float, Number, String as Text};

impl InventoryObjectProfiles {
    /// Reads all inventory profiles in sorted path order, including archive entries.
    pub fn load_directory(&mut self, files: &FileSystem) -> Result<(), AssetError> {
        super::load_profile_directory(files, "config/inventory_object_profiles", |lines| {
            self.load(lines)
        })
    }

    /// Parses one file, keeping description lines in their original order.
    pub fn load(&mut self, lines: ConfigLines) -> Result<(), String> {
        let mut lines = lines.iter().peekable();
        while let Some(header) = lines.next() {
            if header.key != "OBJECT_DEF" {
                return Err(format!(
                    "line {}: expected OBJECT_DEF, got {}",
                    header.line_number, header.key
                ));
            }
            let mut fields = Fields::default();
            let mut description = Vec::new();
            while let Some(line) = lines.next_if(|line| line.key != "OBJECT_DEF") {
                if line.key == "OBJECT_DESC_LINE" {
                    description.push(parse(line, text)?);
                } else if fields.0.insert(&line.key, line).is_some() {
                    return Err(format!("line {}: duplicate {}", line.line_number, line.key));
                }
            }
            let object = fields
                .object(header, description)
                .map_err(|err| format!("OBJECT_DEF at line {}: {err}", header.line_number))?;
            let key = object.name.to_ascii_lowercase();
            if self.get_handle_by_key(&key).is_some() {
                tracing::warn!(
                    line = header.line_number,
                    "Skipping duplicate inventory profile '{}'",
                    object.name
                );
            } else {
                self.insert(key, object);
            }
        }
        Ok(())
    }
}

/// Each non-repeating directive is consumed by either the common or the kind-specific parser.
#[derive(Default)]
struct Fields<'a>(BTreeMap<&'a str, &'a ConfigLine>);

impl Fields<'_> {
    /// Reads a supplied field, distinguishing absence from invalid arguments.
    fn optional<T>(
        &mut self,
        key: &str,
        read: fn(&[ConfigToken]) -> Option<T>,
    ) -> Result<Option<T>, String> {
        self.0.remove(key).map(|line| parse(line, read)).transpose()
    }

    /// Reports missing fields against the enclosing definition.
    fn required<T>(
        &mut self,
        key: &str,
        read: fn(&[ConfigToken]) -> Option<T>,
    ) -> Result<T, String> {
        self.optional(key, read)?
            .ok_or_else(|| format!("missing {key}"))
    }

    /// Builds one complete profile without resolving renderer or audio resources.
    fn object(
        mut self,
        header: &ConfigLine,
        description: Vec<String>,
    ) -> Result<InventoryObject, String> {
        let (kind, not_in_demo) = match header.params() {
            [Text(kind)] => (kind, false),
            [Text(kind), Text(flag)] if flag == "NOT_IN_DEMO" => (kind, true),
            _ => return Err("expected object type and optional NOT_IN_DEMO".into()),
        };
        let name = self.required("OBJECT_NAME", text)?;
        if name.trim().is_empty() {
            return Err("empty OBJECT_NAME".into());
        }
        let object = InventoryObject {
            name_hash: hash(name.as_bytes()),
            name,
            description,
            kind: self.kind(kind)?,
            not_in_demo,
            localized_name: self.optional("OBJECT_NAME_LOCALIZED", text)?,
            model_name: self.required("OBJECT_MODEL", text)?,
            render_data: self.required("OBJECT_RENDER_DATA", render_data)?,
            use_sample: self.optional("OBJECT_USE_SAMPLE", text)?,
            slot_use: self.optional("OBJECT_SLOT_USE", |args| {
                let [Number(x), Number(y)] = args else {
                    return None;
                };
                Some(UVec2::new((*x).try_into().ok()?, (*y).try_into().ok()?))
            })?,
            weight: self.optional("OBJECT_WEIGHT", float)?,
            size: self.optional("OBJECT_SIZE", float)?,
            unit_cost: self.required("OBJECT_COST", integer)?,
            stocked_chance: self.optional("OBJECT_STOCKED_CHANCE", integer)?,
            stackable: self.optional("OBJECT_PILED", boolean)?.unwrap_or(true),
            pile_limits: self.optional("OBJECT_MAX_INV_PILE", |args| {
                let [Number(easy), Number(normal), Number(hard)] = args else {
                    return None;
                };
                Some(PileLimits {
                    easy: *easy,
                    normal: *normal,
                    hard: *hard,
                })
            })?,
            equip_location: self.required("OBJECT_EQUIP_LOC", |args| {
                word(args)?.strip_prefix("EQL_")?.parse().ok()
            })?,
            carry_style: self.required("OBJECT_CARRY_STYLE", |args| {
                word(args)?.strip_prefix("CSTYLE_")?.parse().ok()
            })?,
            auto_equip: self.required("OBJECT_AUTO_EQUIP", boolean)?,
        };
        if let Some((key, line)) = self.0.first_key_value() {
            return Err(format!(
                "line {}: unexpected {key} for {kind}",
                line.line_number
            ));
        }
        Ok(object)
    }

    /// Reads the fields specific to the type on the OBJECT_DEF line.
    fn kind(&mut self, kind: &str) -> Result<InventoryObjectKind, String> {
        use InventoryObjectKind::*;
        Ok(match kind {
            "assault_rifle" => AssaultRifle {
                weapon: self.weapon()?,
            },
            "submachine_gun" => SubmachineGun {
                weapon: self.weapon()?,
            },
            "sniper_rifle" => SniperRifle {
                weapon: self.weapon()?,
            },
            "pistol" => Pistol {
                weapon: self.weapon()?,
            },
            "shoulder_missile_weapon" => ShoulderMissileWeapon {
                weapon: self.weapon()?,
            },
            "ammunition" => Ammunition {
                ammo_type: self.required("AMMO_TYPE", text)?,
            },
            "land_mine" => LandMine { trap: self.trap()? },
            "timed_explosive" => TimedExplosive { trap: self.trap()? },
            "grenade" => Grenade {
                grenade_type: self.required("GRENADE_TYPE", text)?,
                fuse_duration: self.required("FUSE_DURATION", integer)?,
                max_range: self.required("MAX_RANGE", float)?,
            },
            "outfit" => Outfit {
                outfit: self.outfit()?,
            },
            "fence_cutters" => FenceCutters {
                uses: self.required("TOOL_USES", tool_uses)?,
            },
            "med_kit" => MedKit {
                uses: self.required("TOOL_USES", tool_uses)?,
            },
            "adrenaline" => Adrenaline {
                uses: self.required("TOOL_USES", tool_uses)?,
            },
            "comm_bug" => CommBug {
                uses: self.required("TOOL_USES", tool_uses)?,
            },
            "howitzer_shell" => HowitzerShell {
                uses: self.required("TOOL_USES", tool_uses)?,
            },
            // TODO: The original game also has "throwing_knife", "wetsuit" and
            // "patch_kit" types, which sort and equip differently from
            // "knife", "outfit" and the other tools.
            "knife" => Knife,
            "night_vision" => NightVision,
            "binoculars" => Binoculars,
            "camera" => Camera,
            "crate" => Crate,
            "special" => Special,
            _ => return Err(format!("unknown inventory object type '{kind}'")),
        })
    }

    /// Parses firing parameters shared by guns and missile weapons.
    fn weapon(&mut self) -> Result<WeaponDef, String> {
        Ok(WeaponDef {
            ammo_type: self.required("AMMO_TYPE", text)?,
            ammo_damage_mod: self.optional("AMMO_DAMAGE_MOD", integer)?,
            ard: self.optional("WEAPON_ARD", |args| match args {
                [Number(a), Number(b), Number(c)] => Some(([*a, *b, *c], None)),
                [Number(a), Number(b), Number(c), Number(d)] => Some(([*a, *b, *c], Some(*d))),
                _ => None,
            })?,
            magazine_size: self.required("MAGAZINE_SIZE", integer)?,
            reload_delay: self.required("RELOAD_DELAY", integer)?,
            reload_sample: self.required("RELOAD_SAMPLE", text)?,
            fire_delay: self.required("FIRE_DELAY", integer)?,
            fire_delay_rand: self.required("FIRE_DELAY_RAND", integer)?,
            fire_sample: self.required("FIRE_SAMPLE", text)?,
            fire_noise_level: self.required("FIRE_NOISE_LEVEL", integer)?,
            fire_noise_radius: self.required("FIRE_NOISE_RADIUS", float)?,
            max_range: self.required("MAX_RANGE", float)?,
            fire_offset_factor: self.required("FIRE_OFFSET_FACTOR", integer)?,
            burst_count_max: self.optional("BURST_COUNT_MAX", integer)?,
            burst_cumm_offset: self.optional("BURST_CUMM_OFFSET", integer)?,
            burst_round_delay: self.optional("BURST_ROUND_DELAY", integer)?,
            burst_for_one_use: self.optional("BURST_FOR_ONE_USE", integer)?,
            projectile_speed: self.optional("PROJECTILE_SPEED", float)?,
        })
    }

    /// Keeps trigger-specific parameters optional for contact, proximity and timed traps.
    fn trap(&mut self) -> Result<TrapDef, String> {
        Ok(TrapDef {
            trigger_type: self.required("TRAP_TRIGGER_TYPE", text)?,
            explosion_effect: self.required("TRAP_EXPLOSION_EFFECT", text)?,
            blast_force: self.required("TRAP_BLAST_FORCE", float)?,
            blast_radius: self.required("TRAP_BLAST_RADIUS", float)?,
            terrain_scar: self.required("TRAP_TERRAIN_SCAR", text)?,
            force_to_trigger: self.optional("TRAP_FORCE_TO_TRIGGER", float)?,
            proximity_radius: self.optional("TRAP_PROXIMITY_RADIUS", float)?,
            timer_duration: self.optional("TRAP_TIMER_DURATION", integer)?,
        })
    }

    /// Resolves the same body names used by character appearance profiles.
    fn outfit(&mut self) -> Result<OutfitDef, String> {
        Ok(OutfitDef {
            body_type: self.required("BODY_TYPE", |args| {
                word(args)?.strip_prefix("BT_")?.parse().ok()
            })?,
            blast_mult: self.required("ARMOR_BLAST_MULT", float)?,
            light_arms_dr: self.required("ARMOR_LIGHT_ARMS_DR", integer)?,
            light_arms_dd: self.required("ARMOR_LIGHT_ARMS_DD", integer)?,
            heavy_arms_dr: self.required("ARMOR_HEAVY_ARMS_DR", integer)?,
            heavy_arms_dd: self.required("ARMOR_HEAVY_ARMS_DD", integer)?,
            melee_arms_dr: self.required("ARMOR_MELEE_ARMS_DR", integer)?,
            melee_arms_dd: self.required("ARMOR_MELEE_ARMS_DD", integer)?,
            clothing_breaks_ra: self.required("CLOTHING_BREAKS_RA", boolean)?,
        })
    }
}

/// Includes the source location for malformed directive arguments.
fn parse<T>(line: &ConfigLine, read: fn(&[ConfigToken]) -> Option<T>) -> Result<T, String> {
    read(line.params()).ok_or_else(|| {
        format!(
            "line {}: invalid arguments for {}",
            line.line_number, line.key
        )
    })
}

/// Reads exactly one string, including empty description lines.
fn word(args: &[ConfigToken]) -> Option<&str> {
    match args {
        [Text(value)] => Some(value),
        _ => None,
    }
}

fn text(args: &[ConfigToken]) -> Option<String> {
    word(args).map(str::to_owned)
}

/// Requires an integer without rounding decimal values.
fn integer(args: &[ConfigToken]) -> Option<i32> {
    match args {
        [Number(value)] => Some(*value),
        _ => None,
    }
}

fn boolean(args: &[ConfigToken]) -> Option<bool> {
    word(args)?.to_ascii_lowercase().parse().ok()
}

/// Some projectile speeds use a C-style float suffix.
fn scalar(token: &ConfigToken) -> Option<f32> {
    let value = match token {
        Number(n) => *n as f32,
        Float(x) => *x,
        Text(s) => s.strip_suffix('f')?.parse().ok()?,
    };
    value.is_finite().then_some(value)
}

/// Reads one finite numeric value.
fn float(args: &[ConfigToken]) -> Option<f32> {
    let [token] = args else { return None };
    scalar(token)
}

/// Parses the seven preview parameters without applying a coordinate transform.
fn render_data(args: &[ConfigToken]) -> Option<ObjectRenderData> {
    let [x, y, z, scale, pitch, roll, yaw] = args else {
        return None;
    };
    Some(ObjectRenderData {
        position: Vec3::new(scalar(x)?, scalar(y)?, scalar(z)?),
        scale: scalar(scale)?,
        rotation: Vec3::new(scalar(pitch)?, scalar(roll)?, scalar(yaw)?),
    })
}

/// Distinguishes unlimited tools from tools with a finite charge count.
fn tool_uses(args: &[ConfigToken]) -> Option<ToolUses> {
    match args {
        [Text(s)] if s.eq_ignore_ascii_case("unlimited") => Some(ToolUses::Unlimited),
        [Number(n)] => Some(ToolUses::Limited((*n).try_into().ok()?)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{
        assets::config::campaign_def::{Action, CampaignDefs, Precondition},
        data::{CharacterProfiles, EquipmentChoice},
    };

    const COMMON: &str = r#"OBJECT_MODEL test_model
OBJECT_COST 50
OBJECT_EQUIP_LOC EQL_RIGHT_HAND
OBJECT_CARRY_STYLE CSTYLE_ONE_HAND
OBJECT_AUTO_EQUIP TRUE
OBJECT_RENDER_DATA 1 2 -1 4.5 0 90 -45"#;

    #[test]
    fn resolves_original_names_and_keeps_first_definition_across_files() {
        let mut profiles = InventoryObjectProfiles::default();
        profiles
            .load(ConfigLines::parse(&format!(
                r#"
OBJECT_DEF med_kit NOT_IN_DEMO
OBJECT_NAME "Field Kit"
OBJECT_NAME_LOCALIZED "Translated Kit"
{COMMON}
OBJECT_DESC_LINE "First"
OBJECT_DESC_LINE " "
OBJECT_DESC_LINE "Last
TOOL_USES unlimited
OBJECT_DEF ammunition
OBJECT_NAME "Test Dart"
{COMMON}
AMMO_TYPE dart
OBJECT_PILED true
OBJECT_MAX_INV_PILE 10 5 3"#
            )))
            .unwrap();

        let handle = profiles.get_handle_by_key("field kit").unwrap();
        profiles
            .load(ConfigLines::parse(&format!(
                "OBJECT_DEF knife\nOBJECT_NAME \"field kit\"\n{COMMON}"
            )))
            .unwrap();
        assert_eq!(profiles.iter().count(), 2);
        let kit = profiles.get(handle).unwrap();
        assert_eq!(kit.name, "Field Kit");
        assert_eq!(kit.display_name(), "Translated Kit");
        assert!(profiles.get_by_key("translated kit").is_none());
        assert_eq!(kit.description, ["First", " ", "Last"]);
        assert!(kit.not_in_demo && kit.auto_equip);
        assert_eq!(kit.render_data.scale, 4.5);
        assert_eq!(kit.equip_location, EquipLocation::RightHand);
        assert!(matches!(
            kit.kind,
            InventoryObjectKind::MedKit {
                uses: ToolUses::Unlimited
            }
        ));

        let dart = profiles.get_by_key("test dart").unwrap();
        assert!(dart.stackable && !dart.not_in_demo);
        assert_eq!(dart.display_name(), "Test Dart");
        assert_eq!(dart.pile_limits.as_ref().unwrap().hard, 3);
        assert!(
            matches!(&dart.kind, InventoryObjectKind::Ammunition { ammo_type } if ammo_type == "dart")
        );
    }

    #[test]
    fn preserves_weapon_parameters_and_ammo_identifiers() {
        for (ard, extra) in [("10 20 30", None), ("10 20 30 1", Some(1))] {
            let input = format!(
                "OBJECT_DEF assault_rifle
OBJECT_NAME test_rifle
{COMMON}
AMMO_TYPE test_round
WEAPON_ARD {ard}
MAGAZINE_SIZE 20
RELOAD_DELAY 800
RELOAD_SAMPLE reload
FIRE_DELAY 100
FIRE_DELAY_RAND 10
FIRE_SAMPLE fire
FIRE_NOISE_LEVEL 2
FIRE_NOISE_RADIUS 1000
FIRE_OFFSET_FACTOR 75
MAX_RANGE 1500.0
PROJECTILE_SPEED 4.0f"
            );
            let mut profiles = InventoryObjectProfiles::default();
            profiles.load(ConfigLines::parse(&input)).unwrap();
            let object = profiles.get_by_key("test_rifle").unwrap();
            let InventoryObjectKind::AssaultRifle { weapon } = &object.kind else {
                panic!("expected assault rifle");
            };
            assert_eq!(weapon.ammo_type, "test_round");
            assert_eq!(weapon.ard, Some(([10, 20, 30], extra)));
            assert_eq!(weapon.projectile_speed, Some(4.0));
            assert_eq!(weapon.burst_count_max, None);
        }
    }

    #[test]
    fn rejects_malformed_fields_with_line_numbers() {
        for (line, key) in [
            ("OBJECT_WEIGHT heavy", "OBJECT_WEIGHT"),
            ("OBJECT_MAX_INV_PILE 1 2", "OBJECT_MAX_INV_PILE"),
            ("OBJECT_SLOT_USE 1 -1", "OBJECT_SLOT_USE"),
            ("TOOL_USES unlimited", "TOOL_USES"),
        ] {
            let mut profiles = InventoryObjectProfiles::default();
            let input = format!("OBJECT_DEF knife\nOBJECT_NAME blade\n{line}\n{COMMON}");
            let err = profiles.load(ConfigLines::parse(&input)).unwrap_err();
            assert!(err.contains("line 3") && err.contains(key), "{err}");
            assert!(profiles.iter().next().is_none());
        }
    }

    #[test]
    #[ignore = "requires the original game installed under shadow/"]
    fn original_profiles_resolve_equipment_and_campaign_references() {
        let files = FileSystem::new("shadow").unwrap();
        let mut profiles = InventoryObjectProfiles::default();
        profiles.load_directory(&files).unwrap();
        assert_eq!(profiles.iter().count(), 63);
        assert_eq!(
            profiles.iter().filter(|(_, obj)| obj.not_in_demo).count(),
            10
        );
        let kinds: std::collections::HashSet<_> = profiles
            .iter()
            .map(|(_, object)| std::mem::discriminant(&object.kind))
            .collect();
        assert_eq!(kinds.len(), 21);

        let check = |name: &str| {
            assert!(
                profiles
                    .get_handle_by_key(&name.to_ascii_lowercase())
                    .is_some(),
                "unresolved object: {name}"
            )
        };
        let mut characters = CharacterProfiles::default();
        characters.load_directory(&files).unwrap();
        assert!(characters.iter().next().is_some());
        for (_, character) in characters.iter() {
            for entry in &character.equipment.entries {
                for choice in &entry.choices {
                    if let EquipmentChoice::Object(name) = choice {
                        check(name);
                    }
                }
            }
        }

        let bytes = files.load("config/campaign_defs.txt").unwrap();
        let defs = CampaignDefs::from(ConfigLines::parse(&String::from_utf8_lossy(&bytes)));
        assert!(!defs.campaign_defs.is_empty());
        for campaign in defs.campaign_defs {
            for action in campaign.pre_actions.iter().chain(&campaign.post_actions) {
                match action {
                    Action::DealerStockExplicit { object_name, .. }
                    | Action::PlayerStockExplicit { object_name, .. }
                    | Action::MultiplayerDealerStockExplicit { object_name, .. }
                    | Action::PlayerRemoveExplicit { object_name } => check(object_name),
                    _ => {}
                }
            }
            for Precondition::MustTake { param_id, .. } in &campaign.preconditions {
                check(param_id);
            }
        }
    }
}
