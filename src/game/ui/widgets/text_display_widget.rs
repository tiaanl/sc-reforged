use crate::game::ui::{
    render::window_renderer::{Font, FontColor, WindowRenderItems},
    widgets::widget::WidgetBehavior,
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
    fn render(&mut self, widget: &mut WidgetCommon, items: &mut WindowRenderItems) {
        let offset = (widget.rect.size - self.font.measure_text_size(&self.text)) / 2;

        let pos = widget.rect.position + offset;
        items.render_text(pos, self.text.as_slice(), self.font, self.color);
    }
}
