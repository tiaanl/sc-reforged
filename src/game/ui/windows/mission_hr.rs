use std::sync::Arc;

use crate::{
    engine::assets::AssetError,
    game::{
        campaign::CampaignRef,
        globals,
        ui::{
            widgets::button_widget::create_button_widget,
            windows::{
                actions::WindowManagerAction,
                window::{Window, WindowBehavior, WindowCommon},
                window_manager::WindowLayoutContext,
            },
        },
    },
};

pub struct MissionHrWindow {
    campaign: CampaignRef,
}

impl WindowBehavior for MissionHrWindow {}

pub fn new_mission_hr_window(
    campaign: CampaignRef,
    context: &WindowLayoutContext,
) -> Result<Window, AssetError> {
    let window_base = globals::window_bases().get("mission_hr")?;

    let rect = window_base.resolve_layout_rect(context);

    let mut common = WindowCommon::new(rect);
    common.set_window_base(Arc::clone(&window_base), context)?;

    common.push_widget(create_button_widget(
        &window_base,
        "b_goto_equip",
        Some(WindowManagerAction::ShowMissionEquip),
        context,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_goto_planning",
        Some(WindowManagerAction::ShowMissionPlanning),
        context,
    ));

    common.push_widget(create_button_widget(
        &window_base,
        "b_goto_campaign",
        None,
        context,
    ));

    Ok(Window::new(common, MissionHrWindow { campaign }))
}
