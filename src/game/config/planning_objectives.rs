use glam::IVec2;

use crate::game::{
    config::parser::{ConfigLine, ConfigLines},
    ui::Rect,
};

#[derive(Clone, Debug, Default)]
pub struct JpgShow {
    pub name: String,
    pub jpg_size: IVec2,
    pub tile_size: IVec2,
}

impl From<ConfigLine> for JpgShow {
    fn from(value: ConfigLine) -> Self {
        let name = value.param(0);

        let jpg_size = IVec2::new(value.param(1), value.param(2));
        let tile_size = IVec2::new(value.param(3), value.param(4));

        Self {
            name,
            jpg_size,
            tile_size,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub enum Location {
    #[default]
    Default,
    Right,
    Top,
}

#[derive(Clone, Debug, Default)]
pub struct ObjImage {
    pub location: Location,
    pub name: String,
}

impl From<ConfigLine> for ObjImage {
    fn from(value: ConfigLine) -> Self {
        let location = match value.string(0) {
            s if s.eq_ignore_ascii_case("ODL_RIGHT") => Location::Right,
            s if s.eq_ignore_ascii_case("ODL_TOP") => Location::Top,
            s => {
                tracing::warn!("Invalid ObjImage alignment: {s}");
                Location::default()
            }
        };

        let name = value.param(1);

        Self { location, name }
    }
}

#[derive(Debug, Default)]
pub struct Objective {
    pub description: Vec<String>,
    pub widget_dy: i32,
    pub jpg_show: JpgShow,
    pub obj_image: ObjImage,
}

#[derive(Debug, Default)]
pub struct PlanningObjectives {
    pub default_insertion_time: [i32; 3],

    pub objectives: Vec<Objective>,
}

impl From<ConfigLines> for PlanningObjectives {
    fn from(value: ConfigLines) -> Self {
        let mut result = Self::default();

        let mut objective: Option<Objective> = None;

        for line in value.into_iter() {
            match line.key.as_str() {
                "SET_DEFAULT_INSERTION_TIME" => {
                    let h = line.param(0);
                    let m = line.param(1);
                    let s = line.param(2);

                    result.default_insertion_time = [h, m, s];
                }

                "DEFINE_OBJECTIVE" => {
                    if let Some(objective) = objective.replace(Objective::default()) {
                        result.objectives.push(objective);
                    }
                }

                "DESCRIPTION" => {
                    if let Some(ref mut objective) = objective {
                        objective.description.push(line.param(0));
                    }
                }

                "JPG_SHOW" => {
                    if let Some(ref mut objective) = objective {
                        objective.jpg_show = line.into();
                    }
                }

                "WIDGET_DY" => {
                    if let Some(ref mut objective) = objective {
                        objective.widget_dy = line.param(0);
                    }
                }

                "OBJ_IMAGE" => {
                    if let Some(ref mut objective) = objective {
                        objective.obj_image = line.into();
                    }
                }

                k => tracing::warn!("Invalid mission planning key: {k}"),
            }
        }

        if let Some(objective) = objective.take() {
            result.objectives.push(objective);
        }

        result
    }
}
