use glam::{IVec2, Vec4};

use crate::{
    engine::storage::Handle,
    game::ui::{
        Rect,
        render::window_renderer::WindowRenderItems,
        widgets::{
            widget::{Widget, WidgetBehavior, WidgetCommon},
            widget_event::{WidgetContext, WidgetEvent},
        },
        windows::window::WindowRenderContext,
    },
};

/// Height of the thumb, in pixels, when it can't be derived from the content.
const THUMB_HEIGHT: i32 = 8;

/// A vertical scroll bar that shows, and can change, the scroll position of a
/// sibling widget such as a list box.
#[derive(Default)]
pub struct ScrollBarWidgetBehavior {
    /// Sibling widget sent [`WidgetEvent::ScrollFraction`] when the user moves
    /// the scroll bar.
    pub target: Option<Handle<Widget>>,
    /// Current position, from `0.0` (top) to `1.0` (bottom).
    fraction: f32,
}

impl ScrollBarWidgetBehavior {
    /// Creates a scroll bar that controls `target`.
    pub fn new(target: Option<Handle<Widget>>) -> Self {
        Self {
            target,
            fraction: 0.0,
        }
    }

    /// Returns the current position, from `0.0` (top) to `1.0` (bottom).
    pub fn fraction(&self) -> f32 {
        self.fraction
    }

    /// Moves the scroll bar to `fraction` and tells the target widget to
    /// scroll to the same position.
    pub fn set_fraction(&mut self, fraction: f32, context: &mut WidgetContext<'_>) {
        self.fraction = fraction.clamp(0.0, 1.0);
        if let Some(target) = self.target {
            context.send(target, WidgetEvent::ScrollFraction(self.fraction));
        }
    }
}

impl WidgetBehavior for ScrollBarWidgetBehavior {
    fn on_event(
        &mut self,
        _widget: &mut WidgetCommon,
        event: &WidgetEvent,
        _context: &mut WidgetContext<'_>,
    ) {
        if let WidgetEvent::ScrollFraction(fraction) = *event {
            // Only follow the target; don't notify it back.
            self.fraction = fraction.clamp(0.0, 1.0);
        }
    }

    fn render(
        &mut self,
        widget: &mut WidgetCommon,
        origin: IVec2,
        _delta_time_ms: i32,
        _window_render_context: &mut WindowRenderContext<'_>,
        window_render_items: &mut WindowRenderItems,
    ) {
        let rect = widget.rect.offset(origin);
        window_render_items.render_border(rect, 1, Vec4::ONE);

        // TODO: Draw the sprite thumb from the button advice.
        let thumb_height = THUMB_HEIGHT.min(rect.size.y);
        let travel = rect.size.y - thumb_height;
        let thumb = Rect::new(
            rect.position + IVec2::new(0, (travel as f32 * self.fraction) as i32),
            IVec2::new(rect.size.x, thumb_height),
        );
        window_render_items.render_solid_rect(thumb, Vec4::ONE);
    }
}
