pub mod geometries;
pub mod interface_textures;
pub mod render;
pub mod widgets;
pub mod window_bases;
pub mod windows;

mod rect;

use glam::Vec4;

pub use rect::Rect;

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
