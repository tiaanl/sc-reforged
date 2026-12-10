use glam::{Vec4, prelude::IVec2};

use crate::game::ui::{
    render::window_renderer::WindowRenderItems, widgets::widget::WidgetBehavior,
    windows::window::WindowRenderContext,
};

use super::widget::WidgetCommon;

pub struct ScrollBarWidgetBehavior;

impl WidgetBehavior for ScrollBarWidgetBehavior {
    fn render(
        &mut self,
        widget: &mut WidgetCommon,
        _origin: IVec2,
        _delta_time_ms: i32,
        _window_render_context: &mut WindowRenderContext<'_>,
        window_render_items: &mut WindowRenderItems,
    ) {
        window_render_items.render_border(widget.rect, 1, Vec4::ONE);
    }
}
