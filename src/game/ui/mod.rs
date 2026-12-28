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
pub enum WidgetResult {
    Ignored,
    Handled,
    /// Route the matching release back to the widget that handled the press.
    Capture,
    /// Capture the press and start dragging the payload after sufficient movement.
    CaptureWithPayload {
        payload: Box<dyn Dragable>,
        /// Preview bounds relative to the pointer in logical UI coordinates.
        preview_rect: rect::Rect,
    },
}

impl WidgetResult {
    /// Returns whether the widget ignored the input.
    #[inline]
    pub fn ignored(&self) -> bool {
        matches!(self, Self::Ignored)
    }
}

/// Format the displayed hire cost before measuring its right-aligned width.
fn format_currency(cost: i32) -> String {
    let mut digits = cost.unsigned_abs().to_string();
    let len = digits.len();
    for offset in (3..len).step_by(3) {
        digits.insert(len - offset, ',');
    }
    let sign = if cost < 0 { "-" } else { "" };
    format!("{sign}${digits}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn currency_groups_thousands_without_zero_padding() {
        assert_eq!(format_currency(0), "$0");
        assert_eq!(format_currency(999), "$999");
        assert_eq!(format_currency(1250), "$1,250");
        assert_eq!(format_currency(-1234567), "-$1,234,567");
    }
}
