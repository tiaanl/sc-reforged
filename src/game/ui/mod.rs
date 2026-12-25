pub mod dragable;
pub mod geometries;
pub mod interface_textures;
pub mod render;
pub mod ui_viewport;
pub mod widgets;
pub mod window_bases;
pub mod windows;

pub mod rect;

use glam::Vec4;

use crate::game::ui::dragable::Dragable;

/// Converts a Direct3D-style `0xAARRGGBB` color to normalized RGBA.
#[inline]
pub const fn u32_to_color(value: u32) -> Vec4 {
    const MAX: f32 = u8::MAX as f32;

    Vec4::new(
        (value >> 16 & 0xFF) as f32 / MAX, // red
        (value >> 8 & 0xFF) as f32 / MAX,  // green
        (value & 0xFF) as f32 / MAX,       // blue
        (value >> 24 & 0xFF) as f32 / MAX, // alpha
    )
}

/// A widget's response to input. Only a mouse press can start a capture or drag.
#[derive(Debug)]
pub enum WidgetResult {
    Ignored,
    Handled,
    /// Route the matching release back to the widget that handled the press.
    Capture,
    /// Capture the press and start dragging the payload after sufficient movement.
    CaptureWithPayload(Box<dyn Dragable>),
}

impl WidgetResult {
    /// Returns whether the widget ignored the input.
    #[inline]
    pub fn ignored(&self) -> bool {
        matches!(self, Self::Ignored)
    }
}
