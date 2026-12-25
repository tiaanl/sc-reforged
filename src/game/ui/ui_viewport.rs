use glam::{IVec2, Vec2};

use super::rect::Rect;

/// Determines how much logical space is available to windows.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum WindowLayoutMode {
    /// Center the original menu canvas on the surface.
    #[default]
    Fixed,
    /// Lay out windows across the entire surface.
    Dynamic,
}

/// Maps logical UI coordinates to framebuffer pixels and back.
#[derive(Debug, Clone, Copy)]
pub struct UiViewport {
    pub surface_size: IVec2,
    pub logical_size: IVec2,
    pub origin: Vec2,
    pub scale: f32,
}

impl UiViewport {
    pub const FIXED_SIZE: IVec2 = IVec2::new(640, 480);

    /// Computes the canvas and its pixel-aligned origin for a positive, finite scale.
    pub fn new(surface_size: IVec2, mode: WindowLayoutMode, scale: f32) -> Self {
        assert!(scale.is_finite() && scale > 0.0);
        let surface = surface_size.as_vec2();
        let (logical_size, origin) = match mode {
            WindowLayoutMode::Fixed => {
                let origin = ((surface - Self::FIXED_SIZE.as_vec2() * scale) * 0.5).floor();
                (Self::FIXED_SIZE, origin)
            }
            WindowLayoutMode::Dynamic => ((surface / scale).floor().as_ivec2(), Vec2::ZERO),
        };
        Self {
            surface_size,
            logical_size,
            origin,
            scale,
        }
    }

    /// Converts a logical position to framebuffer pixels.
    pub fn ui_to_surface(&self, position: Vec2) -> Vec2 {
        self.origin + position * self.scale
    }

    /// Returns the logical pixel containing a framebuffer position.
    pub fn surface_to_ui(&self, position: Vec2) -> IVec2 {
        // Floor so points just outside the left or top edge stay outside.
        ((position - self.origin) / self.scale).floor().as_ivec2()
    }

    /// Maps both edges of a logical clip rectangle to the framebuffer.
    pub fn surface_rect(&self, rect: Rect) -> Rect {
        let min = self
            .ui_to_surface(rect.position.as_vec2())
            .round()
            .as_ivec2();
        let max = self
            .ui_to_surface(rect.bottom_right().as_vec2())
            .round()
            .as_ivec2();
        Rect::new(min, max - min)
    }
}

impl Default for UiViewport {
    fn default() -> Self {
        Self::new(Self::FIXED_SIZE, WindowLayoutMode::Fixed, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rendered canvas and input share the same half-open pixel bounds.
    #[test]
    fn scaled_fixed_canvas_matches_input_and_clipping() {
        let viewport = UiViewport::new(IVec2::new(1920, 1080), WindowLayoutMode::Fixed, 2.0);
        assert_eq!(viewport.logical_size, IVec2::new(640, 480));
        let clip = viewport.surface_rect(Rect::from_size(viewport.logical_size));
        assert_eq!(clip.position, IVec2::new(320, 60));
        assert_eq!(clip.size, IVec2::new(1280, 960));
        assert_eq!(
            viewport.surface_to_ui(Vec2::new(319.0, 59.0)),
            IVec2::NEG_ONE
        );
        assert_eq!(
            viewport.surface_to_ui(Vec2::new(1599.0, 1019.0)),
            IVec2::new(639, 479)
        );
        assert_eq!(
            viewport.surface_to_ui(clip.bottom_right().as_vec2()),
            viewport.logical_size
        );
    }

    /// Smaller surfaces crop the centered canvas without changing its layout.
    #[test]
    fn fixed_canvas_can_extend_past_the_surface() {
        let viewport = UiViewport::new(IVec2::new(320, 240), WindowLayoutMode::Fixed, 1.0);
        assert_eq!(viewport.surface_to_ui(Vec2::ZERO), IVec2::new(160, 120));
        assert_eq!(
            viewport.ui_to_surface(Vec2::new(320.0, 240.0)),
            Vec2::new(160.0, 120.0)
        );
    }

    /// Dynamic layout uses the space available at the requested scale.
    #[test]
    fn dynamic_canvas_starts_at_the_surface_origin() {
        let viewport = UiViewport::new(IVec2::new(1920, 1080), WindowLayoutMode::Dynamic, 1.5);
        assert_eq!(viewport.logical_size, IVec2::new(1280, 720));
        assert_eq!(viewport.origin, Vec2::ZERO);
        assert_eq!(
            viewport.ui_to_surface(viewport.logical_size.as_vec2()),
            viewport.surface_size.as_vec2()
        );
    }
}
