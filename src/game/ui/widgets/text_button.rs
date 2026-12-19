use glam::{IVec2, Vec4};

use winit::event::MouseButton;

use crate::game::ui::{
    WidgetResult,
    render::window_renderer::{Font, WindowRenderItems},
    widgets::widget::{WidgetBehavior, WidgetCommon},
    widgets::widget_event::{WidgetContext, WidgetEvent},
    windows::actions::WindowManagerAction,
};

#[derive(Default)]
pub struct TextButtonBehavior {
    pub is_pressed: bool,
    pub is_disabled: bool,

    pub action: Option<WindowManagerAction>,
    pub on_click: Option<Box<dyn FnMut()>>,

    pub text: Vec<u8>,
    pub font: Font,
    pub custom_color: Option<Vec4>,
}

impl TextButtonBehavior {
    fn calculate_text_offset(text: &[u8], size: IVec2, font: Font) -> IVec2 {
        (size / 2) - font.measure_text_size(text) / 2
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
        let was_pressed = self.is_pressed;
        self.is_pressed = false;

        if !was_pressed {
            return WidgetResult::Ignored;
        }

        if let Some(action) = &self.action {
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

    fn render(&mut self, widget: &mut WidgetCommon, items: &mut WindowRenderItems) {
        let color = if let Some(custom_color) = self.custom_color {
            custom_color
        } else {
            self.font.primary_color()
        };
        items.render_border(widget.rect, 1, color);

        // TODO: Match the original button render states more closely. The
        // current button only nudges the text when pressed instead of using
        // the original style flags and pressed-state visuals.
        let text_offset = Self::calculate_text_offset(&self.text, widget.rect.size, self.font)
            + IVec2::splat(self.is_pressed as i32);

        items.render_text(
            widget.rect.position + text_offset,
            &self.text,
            self.font,
            self.custom_color,
        );
    }
}
