use std::{path::PathBuf, sync::Arc};

use glam::IVec2;

use crate::{
    engine::{assets::AssetError, storage::Handle},
    game::{
        config::{JpgShow, ObjImage},
        data::{
            campaign::{Campaign, GameTime},
            data_action::DataAction,
        },
        globals,
        ui::{
            dragable::Dragable,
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
                window_manager::{WindowLayoutContext, WindowUpdateContext},
            },
        },
    },
};

use super::window_manager_context::WindowManagerContext;

pub struct MissionPlanningBehavior {
    /// List of objectives, one row per entry in `planning_objectives`.
    objective_list: Option<Handle<Widget>>,

    /// The path where objective images are stored for the active campaign.
    objective_image_path: PathBuf,

    /// Main display that shows the selected objective's image.
    image: Option<Handle<Widget>>,

    /// Time display widget with the campaign start time.
    start_time_widget: Option<Handle<Widget>>,
    /// Handle to the time forward button.
    time_forward: Handle<Widget>,
    /// Handle to the time back button.
    time_back: Handle<Widget>,
}

impl MissionPlanningBehavior {
    /// Shows the image of the objective at `index` in the main display, or
    /// clears the display if the objective has no image or it fails to load.
    fn show_objective_image(&self, window: &mut WindowCommon, index: usize) {
        let Some(image_widget) = self.image else {
            return;
        };

        let Some(item) = self
            .objective_list
            .and_then(|handle| window.widgets.get(handle))
            .and_then(|widget| widget.behavior::<ListBoxWidget>())
            .and_then(|list| list.item::<ObjectiveListBoxItem>(index))
        else {
            return;
        };

        let jpg_name = item.jpg_show.name.as_str();

        let image = if jpg_name.is_empty() {
            None
        } else {
            let path = self
                .objective_image_path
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
    fn update(&mut self, window: &mut WindowCommon, delta: f32, context: &WindowUpdateContext<'_>) {
        window.update_widgets(delta);

        if let Some(start_time_widget) = self.start_time_widget
            && let Some(start_time) = window.widgets.get_mut(start_time_widget)
            && let Some(campaign) = context.campaign
            && let Some(time_display) = start_time.behavior_mut::<TimeDisplayWidget>()
        {
            time_display.time = campaign.starting_time;
        }
    }

    fn on_widget_event(
        &mut self,
        window: &mut WindowCommon,
        source: Handle<Widget>,
        event: &WidgetEvent,
        context: &mut WindowManagerContext,
    ) {
        match event {
            WidgetEvent::ListBoxSelectionChanged(Some(index))
                if Some(source) == self.objective_list =>
            {
                self.show_objective_image(window, *index);
            }
            WidgetEvent::Clicked => {
                if source == self.time_forward {
                    context.post_data_action(DataAction::AdjustCampaignStartTime(60));
                } else if source == self.time_back {
                    context.post_data_action(DataAction::AdjustCampaignStartTime(-60));
                }
            }
            _ => (),
        }
    }
}

/// Loads the campaign objectives and builds the mission-planning window.
pub fn new_mission_planning_window(
    campaign: Option<&Campaign>,
    context: &WindowLayoutContext,
) -> Result<Window, AssetError> {
    let window_base = globals::window_bases().get("mission_planning")?;

    let rect = window_base.resolve_layout_rect(context);

    let mut common = WindowCommon::new(rect);
    common.set_window_base(Arc::clone(&window_base), context)?;

    common.push_widget(Widget::new(
        window_base.resolve_button_advice_rect("t_obj_title", context),
        TextDisplayWidget::new(
            "Title",
            Font::TwelvePoint,
            FontColor::Custom(u32_to_color(0xff4c99ff)),
        ),
    ));

    let objective_list = {
        let mut behavior = ListBoxWidget::vertical();

        if let Some(campaign) = campaign {
            behavior.set_items(
                campaign
                    .objectives
                    .iter()
                    .map(|objective| {
                        Box::new(ObjectiveListBoxItem::new(
                            objective.description.clone(),
                            objective.widget_dy,
                            objective.jpg_show.clone(),
                            objective.obj_image.clone(),
                        )) as Box<dyn ListBoxItem>
                    })
                    .collect(),
            );
        }

        let handle = common.push_widget(Widget::new(
            window_base.resolve_button_advice_rect("r_obj_display", context),
            behavior,
        ));
        // Select the first objective once the window starts processing
        // events, so its image is shown through the normal selection path.
        common.send_event(handle, WidgetEvent::SetListBoxSelection(Some(0)));
        Some(handle)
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

    // TODO: Draw with the advice's sprite, like the original
    // Sprite_Scroll_Bar_Widget.
    let scroll_bar = common.push_widget(Widget::new(
        window_base.resolve_button_advice_rect("b_obj_scrl_bar", context),
        ScrollBarWidgetBehavior::new(objective_list),
    ));

    // Link the list back so it can keep the scroll bar in sync.
    if let Some(list) = objective_list
        .and_then(|handle| common.widgets.get_mut(handle))
        .and_then(|widget| widget.behavior_mut::<ListBoxWidget>())
    {
        list.scroll_bar_widget = Some(scroll_bar);
    }

    let start_time_widget = {
        let time_display = Widget::new(
            window_base.resolve_button_advice_rect("r_time_display", context),
            TimeDisplayWidget {
                time: GameTime::default(),
                font: Font::FifteenPoint,
                alignment: TimeDisplayAlignment::Center,
                show_seconds: false,
            },
        );
        Some(common.push_widget(time_display))
    };

    let time_forward = common.push_widget(create_button_widget(
        &window_base,
        "b_time_forward",
        None,
        context,
    ));

    let time_back = common.push_widget(create_button_widget(
        &window_base,
        "b_time_back",
        None,
        context,
    ));

    let widget = Widget::new(
        window_base.resolve_button_advice_rect("r_main_display", context),
        ImageDisplayWidget::default(),
    );
    let image = Some(common.push_widget(widget));

    Ok(Window::new(
        common,
        MissionPlanningBehavior {
            objective_list,
            objective_image_path: PathBuf::from("textures")
                .join("campaign_specific")
                .join(campaign.map_or("", |campaign| campaign.base_name.as_str())),
            image,
            start_time_widget,
            time_forward,
            time_back,
        },
    ))
}

pub struct ObjectiveListBoxItem {
    height: i32,
    lines: Vec<String>,
    jpg_show: JpgShow,
    obj_image: ObjImage,
}

impl ObjectiveListBoxItem {
    const FONT: Font = Font::TwelvePoint;
    const OBJECTIVE_TEXT_OFFSET: IVec2 = IVec2::new(4, 2);
    const TEXT_LINE_HEIGHT: i32 = 15;

    pub fn new(lines: Vec<String>, height: i32, jpg_show: JpgShow, obj_image: ObjImage) -> Self {
        Self {
            height,
            lines,
            jpg_show,
            obj_image,
        }
    }
}

impl ListBoxItem for ObjectiveListBoxItem {
    fn desired_size(&self) -> IVec2 {
        let width = self
            .lines
            .iter()
            .map(|line| Self::FONT.measure_text_width(line.as_bytes()))
            .max()
            .unwrap_or_default();

        let height = self
            .height
            .max(self.lines.len().max(1) as i32 * Self::TEXT_LINE_HEIGHT);

        IVec2::new(width, height)
    }

    fn render(
        &self,
        rect: crate::game::ui::rect::Rect,
        selected: bool,
        render_items: &mut crate::game::ui::render::window_renderer::WindowRenderItems,
    ) {
        if selected {
            render_items.render_solid_rect(rect, u32_to_color(0x80000000));
        }

        for (line_index, line) in self.lines.iter().enumerate() {
            let position = rect.position
                + Self::OBJECTIVE_TEXT_OFFSET
                + IVec2::Y * (line_index as i32 * Self::TEXT_LINE_HEIGHT);
            render_items.render_text(
                position,
                line.as_bytes(),
                Font::TwelvePoint,
                if selected {
                    FontColor::Secondary
                } else {
                    FontColor::Primary
                },
            );
        }

        let mut line_rect = rect;
        line_rect.position.y += rect.size.y - 1;
        line_rect.size.y = 1;
        render_items.render_solid_rect(line_rect, u32_to_color(0xff3a70a5));
    }

    fn payload_factory(&self) -> Option<Box<dyn Dragable>> {
        None
    }
}
