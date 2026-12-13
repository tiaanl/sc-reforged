use glam::IVec2;

use crate::game::{
    campaign::CampaignRef,
    ui::{
        render::window_renderer::{Font, FontColor, WindowRenderItems},
        widgets::widget::WidgetBehavior,
        windows::window::WindowRenderContext,
    },
};

use super::widget::WidgetCommon;

pub enum TimeDisplayAlignment {
    Center,
    Right,
}

pub struct TimeDisplayWidget {
    pub campaign: CampaignRef,
    pub font: Font,
    pub alignment: TimeDisplayAlignment,
    pub show_seconds: bool,
}

impl TimeDisplayWidget {
    fn format_time(&self) -> Vec<u8> {
        let game_time = &self.campaign.borrow().starting_time;

        let s = if self.show_seconds {
            format!(
                "{:02}:{:02}:{:02}",
                game_time.hours, game_time.minutes, game_time.seconds
            )
        } else {
            format!("{:02}:{:02}", game_time.hours, game_time.minutes)
        };

        s.as_bytes().to_vec()
    }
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
        let text = self.format_time();

        let width = window_render_context
            .window_renderer
            .measure_text_width(&text, self.font);
        let height = window_render_context
            .window_renderer
            .measure_text_height(&text, self.font);

        let text_y = widget.rect.size.y / 2 - height / 2;
        let text_x = match self.alignment {
            TimeDisplayAlignment::Center => widget.rect.size.x / 2 - width / 2,
            TimeDisplayAlignment::Right => widget.rect.size.x - width,
        };

        window_render_items.render_text(
            widget.rect.position + IVec2::new(text_x, text_y),
            &text,
            self.font,
            FontColor::Primary,
        );
    }
}
