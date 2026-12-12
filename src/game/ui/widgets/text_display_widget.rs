use glam::IVec2;

use crate::game::ui::{
    render::window_renderer::{Font, FontColor, WindowRenderItems},
    widgets::widget::WidgetBehavior,
    windows::window::WindowRenderContext,
};

use super::widget::WidgetCommon;

#[derive(Default)]
pub struct TextDisplayWidget {
    pub text: Vec<u8>,
    pub font: Font,
    pub color: FontColor,
}

impl TextDisplayWidget {
    pub fn new(text: impl Into<Vec<u8>>, font: Font, color: FontColor) -> Self {
        Self {
            text: text.into(),
            font,
            color,
        }
    }
}

impl WidgetBehavior for TextDisplayWidget {
    fn render(
        &mut self,
        widget: &mut WidgetCommon,
        _origin: IVec2,
        _delta_time_ms: i32,
        window_render_context: &mut WindowRenderContext<'_>,
        window_render_items: &mut WindowRenderItems,
    ) {
        let width = window_render_context
            .window_renderer
            .measure_text_width(&self.text, self.font);

        let height = window_render_context
            .window_renderer
            .measure_text_height(&self.text, self.font);

        let offset = (widget.rect.size - IVec2::new(width, height)) / 2;

        let pos = widget.rect.position + offset;
        window_render_items.render_text(pos, self.text.as_slice(), self.font, self.color);
    }
}
