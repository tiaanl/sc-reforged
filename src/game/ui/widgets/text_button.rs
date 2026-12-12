use glam::{IVec2, Vec4};

use winit::event::MouseButton;

use crate::game::ui::{
    WidgetResult,
    render::window_renderer::{Font, WindowRenderItems, WindowRenderer},
    widgets::widget::{WidgetBehavior, WidgetCommon},
    widgets::widget_event::{WidgetContext, WidgetEvent},
    windows::{actions::WindowManagerAction, window::WindowRenderContext},
};

#[derive(Default)]
pub struct TextButtonBehavior {
    pub is_pressed: bool,
    pub is_disabled: bool,

    pub action: Option<WindowManagerAction>,
    pub on_click: Option<Box<dyn FnMut()>>,

    pub text: String,
    pub font: Font,
    pub custom_color: Option<Vec4>,
}

impl TextButtonBehavior {
    fn calculate_text_offset(
        text: &str,
        size: IVec2,
        font: Font,
        window_renderer: &WindowRenderer,
    ) -> IVec2 {
        let width = window_renderer.measure_text_width(text.as_bytes(), font);
        let height = window_renderer.measure_text_height(text.as_bytes(), font);

        (size / 2) - IVec2::new(width, height) / 2
    }
}

impl WidgetBehavior for TextButtonBehavior {
    fn on_mouse_down(
        &mut self,
        _widget: &mut WidgetCommon,
        button: MouseButton,
        _position: IVec2,
        _context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        // Text buttons are only pressed with the primary button.
        if self.is_disabled || button != MouseButton::Left {
            return WidgetResult::Ignored;
        }

        self.is_pressed = true;

        // TODO: sound_manager().play_sound(5);

        // TODO: Capture or CaptureWithPayload.
        WidgetResult::Capture
    }

    fn on_mouse_up(
        &mut self,
        _widget: &mut WidgetCommon,
        _button: MouseButton,
        _position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        tracing::info!("TextButton::on_mouse_up");

        let was_pressed = self.is_pressed;
        self.is_pressed = false;

        if !was_pressed {
            return WidgetResult::Ignored;
        }

        if let Some(action) = &self.action {
            println!("action");
            context.post_action(action.clone());
        }

        if let Some(on_click) = self.on_click.as_mut() {
            on_click();
        }

        context.notify_window(WidgetEvent::Clicked);

        WidgetResult::Capture
    }

    fn on_mouse_leave(&mut self, _widget: &mut WidgetCommon) {
        // Releasing the button away from the widget cancels the click.
        self.is_pressed = false;
    }

    fn render(
        &mut self,
        widget: &mut WidgetCommon,
        origin: IVec2,
        _delta_time_ms: i32,
        context: &mut WindowRenderContext<'_>,
        window_render_items: &mut WindowRenderItems,
    ) {
        let color = if let Some(custom_color) = self.custom_color {
            custom_color
        } else {
            self.font.primary_color()
        };
        window_render_items.render_border(widget.rect.offset(origin), 1, color);

        // TODO: Match the original button render states more closely. The
        // current button only nudges the text when pressed instead of using
        // the original style flags and pressed-state visuals.
        let text_offset = Self::calculate_text_offset(
            &self.text,
            widget.rect.size,
            self.font,
            context.window_renderer,
        ) + IVec2::splat(self.is_pressed as i32);

        window_render_items.render_text(
            origin + widget.rect.position + text_offset,
            self.text.as_bytes(),
            self.font,
            self.custom_color,
        );
    }
}
