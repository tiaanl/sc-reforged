use glam::IVec2;

use crate::game::ui::{
    render::window_renderer::{Font, WindowRenderItems},
    widgets::widget::WidgetBehavior,
    windows::window::WindowRenderContext,
};

use super::widget::WidgetCommon;

pub struct TimeDisplayWidget;

impl WidgetBehavior for TimeDisplayWidget {
    fn render(
        &mut self,
        widget: &mut WidgetCommon,
        origin: IVec2,
        _delta_time_ms: i32,
        window_render_context: &mut WindowRenderContext<'_>,
        window_render_items: &mut WindowRenderItems,
    ) {
        let text = b"00:00:00";

        let width = window_render_context
            .window_renderer
            .measure_text_width(text, Font::Clock);
        let height = window_render_context
            .window_renderer
            .measure_text_height(text, Font::Clock);

        let text_y = widget.rect.size.y / 2 - height / 2 + widget.rect.position.y + origin.y;
        let alignment = 0;
        let text_x = if alignment == 0 {
            widget.rect.size.x / 2 - width / 2 + widget.rect.position.x + origin.x
        } else {
            widget.rect.position.x + widget.rect.size.x - width
        };

        window_render_items.render_text(IVec2::new(text_x, text_y), text, Font::Clock, None);
    }
}
