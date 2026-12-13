use std::sync::Arc;

use crate::{
    engine::assets::AssetError,
    game::{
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

pub struct MissionEquipWindow;

impl WindowBehavior for MissionEquipWindow {}

pub fn new_mission_equip_window(context: &WindowLayoutContext) -> Result<Window, AssetError> {
    let window_base = globals::window_bases().get("mission_equip")?;

    let rect = window_base.resolve_layout_rect(context);

    let mut common = WindowCommon::new(rect);
    common.set_window_base(Arc::clone(&window_base), context)?;

    common.push_widget(create_button_widget(
        &window_base,
        "b_goto_hr",
        Some(WindowManagerAction::ShowMissionHr),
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

    Ok(Window::new(common, MissionEquipWindow))
}
