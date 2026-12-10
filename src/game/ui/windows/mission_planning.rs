use std::{path::PathBuf, sync::Arc};

use crate::{
    engine::assets::AssetError,
    game::{
        config::{PlanningObjectives, load_config},
        globals,
        ui::{
            render::window_renderer::Font,
            widgets::{
                button_widget::create_button_widget,
                list_box::{ListBoxItem, ListBoxWidget},
                scroll_bar_widget::ScrollBarWidgetBehavior,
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

    let window_base = globals::window_bases().get("mission_planning")?;

    let rect = window_base.resolve_layout_rect(context);

    let window = WindowBuilder::new(rect)
        .with_window_base(Arc::clone(&window_base), context)
        .build(|common| {
            if let Some(objective_list_rect) = common
                .window_base
                .as_ref()
                .and_then(|wb| wb.resolve_button_advice("r_obj_display", context))
            {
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
                common.push_widget(objective_list);
            } else {
                tracing::warn!("Button advice r_obj_display not found");
            }

            {
                // Launch button.
                if let Some(wb) = common.window_base.clone() {
                    common.push_widget(create_button_widget(
                        wb.as_ref(),
                        "b_goto_campaign",
                        None,
                        context,
                    ));

                    common.push_widget(create_button_widget(
                        wb.as_ref(),
                        "b_goto_hr",
                        None,
                        context,
                    ));

                    common.push_widget(create_button_widget(
                        wb.as_ref(),
                        "b_goto_equip",
                        None,
                        context,
                    ));

                    common.push_widget(create_button_widget(
                        wb.as_ref(),
                        "b_obj_scrl_up",
                        None,
                        context,
                    ));

                    common.push_widget(create_button_widget(
                        wb.as_ref(),
                        "b_obj_scrl_down",
                        None,
                        context,
                    ));

                    if let Some(button_advice) = wb.button_advice("b_obj_scrl_bar")
                        && let Some(rect) = button_advice.resolve_rect(&wb, context)
                    {
                        let scroll_bar = Widget::new(rect, Box::new(ScrollBarWidgetBehavior));

                        common.push_widget(scroll_bar);
                    }

                    /*
                        Button_Advice* advice = m_window_base->Get_Button_Advice(Hash_String("b_obj_scrl_bar"));
                        Sprite_Scroll_Bar_Widget* scroll = new Sprite_Scroll_Bar_Widget(
                            advice->m_left,
                            advice->m_top,
                            advice->m_width,
                            advice->m_height,
                            g_interface_textures->Get_Sprite(advice->m_sequence_index),
                            advice->m_pressed_frame
                        );
                        Add_Child_Widget(scroll);
                        scroll->Set_Action_Target(m_objectives);
                        m_objectives->m_scroll_bar_widget = scroll;
                    */
                }
            }

            Ok(MissionPlanningBehavior {
                planning_objectives,
            })
        })?;

    Ok(window)
}
