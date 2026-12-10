pub mod geometries;
pub mod interface_textures;
pub mod render;
pub mod widgets;
pub mod window_bases;
pub mod windows;

mod rect;

use crate::{
    engine::storage::Handle,
    game::ui::{widgets::widget::Widget, windows::window::Window},
};
use glam::Vec4;

pub use rect::Rect;

#[derive(Clone, Copy)]
pub struct WidgetRef(Handle<Window>, Handle<Widget>);

impl WidgetRef {
    pub fn new(window: Handle<Window>, widget: Handle<Widget>) -> Self {
        Self(window, widget)
    }
}

#[inline]
pub const fn u32_to_color(value: u32) -> Vec4 {
    const MAX: f32 = u8::MAX as f32;

    Vec4::new(
        (value & 0xFF) as f32 / MAX,
        (value >> 8 & 0xFF) as f32 / MAX,
        (value >> 16 & 0xFF) as f32 / MAX,
        (value >> 24 & 0xFF) as f32 / MAX,
    )
}

#[derive(Debug)]
pub enum WidgetResult {
    Ignored,
    Handled,
    Capture,
    CaptureWithPayload,
}

impl WidgetResult {
    #[inline]
    pub fn ignored(&self) -> bool {
        matches!(self, Self::Ignored)
    }
}
