use glam::IVec2;

use crate::game::ui::{
    render::window_renderer::{Font, FontColor, WindowRenderItems},
    widgets::widget::WidgetBehavior,
    windows::window::WindowRenderContext,
};

use super::widget::WidgetCommon;

pub enum TimeDisplayAlignment {
    Center,
    Right,
}

pub struct TimeDisplayWidget {
    pub font: Font,
    pub alignment: TimeDisplayAlignment,
    pub show_seconds: bool,
}

impl WidgetBehavior for TimeDisplayWidget {
    fn render(
        &mut self,
        widget: &mut WidgetCommon,
        _origin: IVec2,
        _delta_time_ms: i32,
        window_render_context: &mut WindowRenderContext<'_>,
        window_render_items: &mut WindowRenderItems,
    ) {
        let text: &[u8] = if self.show_seconds {
            b"00:00:00"
        } else {
            b"00:00"
        };

        let width = window_render_context
            .window_renderer
            .measure_text_width(text, self.font);
        let height = window_render_context
            .window_renderer
            .measure_text_height(text, self.font);

        let text_y = widget.rect.size.y / 2 - height / 2;
        let text_x = match self.alignment {
            TimeDisplayAlignment::Center => widget.rect.size.x / 2 - width / 2,
            TimeDisplayAlignment::Right => widget.rect.size.x - width,
        };

        window_render_items.render_text(
            widget.rect.position + IVec2::new(text_x, text_y),
            text,
            self.font,
            FontColor::Primary,
        );
    }
}
