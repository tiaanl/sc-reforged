use glam::IVec2;

use crate::{
    engine::assets::AssetError,
    game::{
        globals,
        ui::windows::{
            window::{DefaultWindowBehavior, Window, WindowCommon},
            window_manager::WindowLayoutContext,
        },
    },
};

/// Creates the bottom bar window for the current logical UI size.
pub fn new_bottombar_window(surface_size: IVec2) -> Result<Window, AssetError> {
    let window_base_name = if surface_size == IVec2::new(640, 480) {
        "bottombar_640x480"
    } else {
        "bottombar_800x600"
    };
    let window_base = globals::window_bases().get(window_base_name)?;

    let context = WindowLayoutContext::new(surface_size);
    let rect = window_base.resolve_layout_rect(&context);

    let mut common = WindowCommon::new(rect);
    common.set_window_base(window_base, &context)?;

    Ok(Window::new(common, DefaultWindowBehavior))
}
