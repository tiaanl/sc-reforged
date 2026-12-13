use std::{path::PathBuf, sync::Arc};

use crate::{
    engine::{assets::AssetError, storage::Handle},
    game::{
        config::{PlanningObjectives, load_config},
        globals,
        ui::{
            render::window_renderer::{Font, FontColor},
            u32_to_color,
            widgets::{
                button_widget::create_button_widget,
                image_display_widget::ImageDisplayWidget,
                list_box::{ListBoxItem, ListBoxWidget},
                scroll_bar_widget::ScrollBarWidgetBehavior,
                text_display_widget::TextDisplayWidget,
                time_display_widget::{TimeDisplayAlignment, TimeDisplayWidget},
                widget::Widget,
                widget_event::WidgetEvent,
            },
            windows::{
                actions::WindowManagerAction,
                window::{Window, WindowBehavior, WindowCommon},
                window_manager::WindowLayoutContext,
            },
        },
    },
};

use super::window_manager_context::WindowManagerContext;

pub struct MissionPlanningBehavior {
    /// Name of the campaign being planned; selects the folder that objective
    /// images are loaded from.
    campaign: String,
    planning_objectives: PlanningObjectives,
    /// List of objectives, one row per entry in `planning_objectives`.
    objective_list: Option<Handle<Widget>>,
    /// Main display that shows the selected objective's image.
    image: Option<Handle<Widget>>,
}

impl MissionPlanningBehavior {
    /// Shows the image of the objective at `index` in the main display, or
    /// clears the display if the objective has no image or it fails to load.
    fn show_objective_image(&self, window: &mut WindowCommon, index: usize) {
        let Some(image_widget) = self.image else {
            return;
        };

        let Some(objective) = self.planning_objectives.objectives.get(index) else {
            return;
        };

        let jpg_name = &objective.jpg_show.name;
        let image = if jpg_name.is_empty() {
            None
        } else {
            let path = PathBuf::from("textures")
                .join("campaign_specific")
                .join(&self.campaign)
                .join(jpg_name)
                .with_extension("jpg");
            match globals::images().load(&path) {
                Ok(image) => Some(image),
                Err(err) => {
                    tracing::warn!("Could not load objective image {}: {err}", path.display());
                    None
                }
            }
        };

        window.send_event(image_widget, WidgetEvent::ChangeImage(image));
    }
}

impl WindowBehavior for MissionPlanningBehavior {
    fn on_widget_event(
        &mut self,
        window: &mut WindowCommon,
        source: Handle<Widget>,
        event: &WidgetEvent,
        _context: &mut WindowManagerContext,
    ) {
        if let WidgetEvent::ListBoxSelectionChanged(Some(index)) = event
            && Some(source) == self.objective_list
        {
            self.show_objective_image(window, *index);
        }
    }
}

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

    let mut common = WindowCommon::new(rect);
    common.set_window_base(Arc::clone(&window_base), context)?;

    if let Some(rect) = window_base.resolve_button_advice("r_obj_title", context) {
        common.push_widget(Widget::new(
            rect,
            TextDisplayWidget::new(
                "Title",
                Font::TwelvePoint,
                FontColor::Custom(u32_to_color(0xff4c99ff)),
            ),
        ));
    }

    let objective_list = if let Some(objective_list_rect) =
        window_base.resolve_button_advice("r_obj_display", context)
    {
        let mut behavior = ListBoxWidget::vertical();
        behavior.set_items(
            planning_objectives
                .objectives
                .iter()
                .map(ListBoxItem::objective)
                .collect(),
        );
        let handle = common.push_widget(Widget::new(objective_list_rect, behavior));
        // Select the first objective once the window starts processing
        // events, so its image is shown through the normal selection path.
        common.send_event(handle, WidgetEvent::SetListBoxSelection(Some(0)));
        Some(handle)
    } else {
        tracing::warn!("Button advice r_obj_display not found");
        None
    };

    common.push_widget(create_button_widget(
        &window_base,
        "b_goto_campaign",
        None,
        context,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_goto_hr",
        Some(WindowManagerAction::ShowMissionHr),
        context,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_goto_equip",
        Some(WindowManagerAction::ShowMissionEquip),
        context,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_obj_scrl_up",
        None,
        context,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_obj_scrl_down",
        None,
        context,
    ));

    if let Some(button_advice) = window_base.button_advice("b_obj_scrl_bar")
        && let Some(rect) = button_advice.resolve_rect(&window_base, context)
    {
        // TODO: Draw with the advice's sprite, like the original
        // Sprite_Scroll_Bar_Widget.
        let scroll_bar = common.push_widget(Widget::new(
            rect,
            ScrollBarWidgetBehavior::new(objective_list),
        ));

        // Link the list back so it can keep the scroll bar in sync.
        if let Some(list) = objective_list
            .and_then(|handle| common.widgets.get_mut(handle))
            .and_then(|widget| widget.behavior_mut::<ListBoxWidget>())
        {
            list.scroll_bar_widget = Some(scroll_bar);
        }
    }

    if let Some(advice) = window_base.button_advice("r_time_display")
        && let Some(rect) = advice.resolve_rect(&window_base, context)
    {
        let time_display = Widget::new(
            rect,
            TimeDisplayWidget {
                font: Font::FifteenPoint,
                alignment: TimeDisplayAlignment::Center,
                show_seconds: false,
            },
        );
        common.push_widget(time_display);
    }

    common.push_widget(create_button_widget(
        &window_base,
        "b_time_forward",
        None,
        context,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_time_back",
        None,
        context,
    ));

    let mut image = None;
    if let Some(advice) = window_base.button_advice("r_main_display")
        && let Some(rect) = advice.resolve_rect(&window_base, context)
    {
        let widget = Widget::new(rect, ImageDisplayWidget::default());
        image = Some(common.push_widget(widget));
    }

    Ok(Window::new(
        common,
        MissionPlanningBehavior {
            campaign: campaign.to_string(),
            planning_objectives,
            objective_list,
            image,
        },
    ))
}
