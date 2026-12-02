use std::{path::PathBuf, sync::Arc};

use crate::{
    engine::assets::AssetError,
    game::{
        config::{PlanningObjectives, load_config},
        globals,
        ui::windows::{
            window::{Window, WindowBehavior, WindowBuilder},
            window_manager::WindowLayoutContext,
        },
    },
};

pub struct MissionPlanningBehavior {
    planning_objectives: PlanningObjectives,
}

impl WindowBehavior for MissionPlanningBehavior {}

pub fn new_mission_planning_window(
    context: &WindowLayoutContext,
    campaign: &str,
) -> Result<Window, AssetError> {
    // Attempt to load the planning_objectives.txt.
    let planning_objectives: PlanningObjectives = load_config(
        PathBuf::from("campaign")
            .join(campaign)
            .join("planning_objectives.txt"),
    )?;

    let window_base = globals::window_manager().get_window_base("mission_planning")?;

    let rect = window_base.resolve_layout_rect(context);

    let window = WindowBuilder::new(rect)
        .with_window_base(Arc::clone(&window_base), context)
        .build(|_common| {
            Ok(MissionPlanningBehavior {
                planning_objectives,
            })
        })?;

    Ok(window)
}
