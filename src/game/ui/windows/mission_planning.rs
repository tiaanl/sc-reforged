use std::{path::PathBuf, sync::Arc};

use glam::IVec2;

use crate::{
    engine::assets::AssetError,
    game::{
        config::{PlanningObjectives, load_config},
        globals,
        ui::{
            Rect,
            render::window_renderer::Font,
            widgets::{
                list_box::{ListBoxItem, ListBoxWidget},
                widget::Widget,
            },
            windows::{
                window::{Window, WindowBehavior, WindowBuilder},
                window_manager::WindowLayoutContext,
            },
        },
    },
};

pub struct MissionPlanningBehavior {
    planning_objectives: PlanningObjectives,
}

impl WindowBehavior for MissionPlanningBehavior {}

/// Loads the campaign objectives and builds the mission-planning window.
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
        .build(|common| {
            if let Some(objective_list_rect) = common.window_base.as_ref().and_then(|wb| {
                let advice = wb.button_advices.get("r_obj_display")?;

                let x = wb.resolve(&advice.x, context)?;
                let y = wb.resolve(&advice.y, context)?;

                let dx = wb.resolve(&advice.dx, context)?;
                let dy = wb.resolve(&advice.dy, context)?;

                Some(Rect::new(IVec2::new(x, y), IVec2::new(dx, dy)))
            }) {
                let mut behavior = ListBoxWidget::vertical();
                behavior.set_items(
                    planning_objectives
                        .objectives
                        .iter()
                        .map(|objective| {
                            ListBoxItem::text_lines(
                                objective.description.clone(),
                                Font::TwelvePoint,
                                None,
                                objective.widget_dy,
                            )
                        })
                        .collect(),
                );
                behavior.set_selected_index(Some(0));
                let objective_list = Widget::new(objective_list_rect, Box::new(behavior));
                common.widgets.push(objective_list);
            } else {
                tracing::warn!("Button advice r_obj_display not found");
            }
            Ok(MissionPlanningBehavior {
                planning_objectives,
            })
        })?;

    Ok(window)
}
