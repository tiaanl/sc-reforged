use glam::prelude::IVec2;

use crate::{
    engine::storage::Handle,
    game::{
        assets::sprites::Sprite3d,
        config::window_base::WindowBase,
        globals,
        ui::{
            Rect,
            render::window_renderer::WindowRenderItems,
            widgets::{
                text_button::TextButtonBehavior,
                widget::{Widget, WidgetBehavior},
                widget_event::WidgetContext,
            },
            windows::{
                actions::WindowManagerAction, window::WindowRenderContext,
                window_manager::WindowLayoutContext,
            },
        },
    },
};

use super::widget::WidgetCommon;

/// Size used for a button whose sprite could not be resolved.
const DEFAULT_BUTTON_SIZE: IVec2 = IVec2::new(64, 32);

/// Sprite art for a [`ButtonWidgetBehavior`], with the frame to draw in each
/// button state.
pub struct ButtonSprite {
    /// Interface sprite the frames are taken from.
    pub sprite: Handle<Sprite3d>,
    /// Frame drawn in the normal state. `None` draws nothing in that state.
    pub normal_frame: Option<usize>,
    /// Frame drawn while the button is held down. `None` draws nothing.
    pub pressed_frame: Option<usize>,
    /// Frame drawn while the button is disabled. `None` draws nothing.
    pub disabled_frame: Option<usize>,
    /// Frame drawn while the mouse is over the button. `None` falls back to
    /// the normal frame.
    pub hover_frame: Option<usize>,
    /// Size of the pressed frame , used as the button size when the advice
    /// doesn't specify one.
    pub size: IVec2,
    /// Skip drawing the sprite entirely.
    pub hidden: bool,
}

impl ButtonSprite {
    /// Builds a button sprite from the frame indices of a button advice.
    ///
    /// Frame indices that don't name a frame of `sprite` (including `-1`) are
    /// set to `None`, so nothing is drawn in that state. The size is taken
    /// from the pressed frame, or is 64x32 without one.
    pub fn new(
        handle: Handle<Sprite3d>,
        sprite: &Sprite3d,
        normal_frame: i32,
        pressed_frame: i32,
    ) -> Self {
        let frame_index = |index: i32| {
            usize::try_from(index)
                .ok()
                .filter(|&i| i < sprite.frames.len())
        };

        let normal_frame = frame_index(normal_frame);
        let pressed_frame = frame_index(pressed_frame);

        let size = pressed_frame
            .and_then(|i| sprite.frame(i))
            .map_or(DEFAULT_BUTTON_SIZE, |frame| frame.size());

        Self {
            sprite: handle,
            normal_frame,
            pressed_frame,
            disabled_frame: None,
            hover_frame: None,
            size,
            hidden: false,
        }
    }
}

#[derive(Default)]
pub struct ButtonWidgetBehavior {
    pub text_button: TextButtonBehavior,

    pub sprite: Option<ButtonSprite>,
}

/// Creates a button laid out by the button advice named `advice` in
/// `window_base`.
///
/// If the advice names an interface sprite, the button is drawn with that
/// sprite. Otherwise it is a text button captioned "Bad AS3D" until the caller
/// sets its own text.
/// Without an advice the button is placed at `(4, 4)`. A zero width or height
/// is replaced with the sprite's frame size, or 64x32 without a sprite.
pub fn create_button_widget(
    window_base: &WindowBase,
    advice: &str,
    _window_manager_action: Option<WindowManagerAction>,
    // callback:
    context: &WindowLayoutContext,
) -> Widget {
    let advice = window_base.button_advice(advice);

    let rect = advice
        .and_then(|advice| advice.resolve_rect(window_base, context))
        .unwrap_or(Rect::new(IVec2::splat(4), IVec2::ZERO));

    let advice_sprite = advice.and_then(|advice| advice.sprite.as_ref());

    let sprite = advice_sprite
        .and_then(|s| {
            // Negative or out of range indices mean the button has no sprite.
            let index = usize::try_from(s.as_3d_index).ok()?;
            let handle = globals::interface_textures().sprite(index)?;
            let sprite = globals::sprites().get(handle)?;
            Some((handle, sprite, s))
        })
        .ok_or("Bad AS3D")
        .map(|(handle, sprite, s)| ButtonSprite::new(handle, sprite, s.unpressed, s.pressed));

    let (sprite, text) = match sprite {
        Ok(sprite) => (Some(sprite), String::new()),
        Err(text) => (None, text.to_string()),
    };

    let default_size = sprite
        .as_ref()
        .map_or(DEFAULT_BUTTON_SIZE, |sprite| sprite.size);

    let mut rect = rect;
    if rect.size.x == 0 {
        rect.size.x = default_size.x;
    }
    if rect.size.y == 0 {
        rect.size.y = default_size.y;
    }

    let behavior = ButtonWidgetBehavior {
        text_button: TextButtonBehavior {
            text,
            ..Default::default()
        },
        sprite,
    };

    Widget::new(rect, behavior)
}

impl WidgetBehavior for ButtonWidgetBehavior {
    fn on_primary_mouse_down(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> crate::game::ui::WidgetResult {
        self.text_button
            .on_primary_mouse_down(widget, position, context)
    }

    fn on_secondary_mouse_down(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> crate::game::ui::WidgetResult {
        self.text_button
            .on_secondary_mouse_down(widget, position, context)
    }

    fn on_primary_mouse_up(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> crate::game::ui::WidgetResult {
        self.text_button
            .on_primary_mouse_up(widget, position, context)
    }

    fn on_secondary_mouse_up(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> crate::game::ui::WidgetResult {
        self.text_button
            .on_secondary_mouse_up(widget, position, context)
    }

    fn on_mouse_wheel(
        &mut self,
        widget: &mut WidgetCommon,
        wheel_steps: i32,
        context: &mut WidgetContext<'_>,
    ) -> crate::game::ui::WidgetResult {
        self.text_button
            .on_mouse_wheel(widget, wheel_steps, context)
    }

    fn on_mouse_leave(&mut self, widget: &mut WidgetCommon) {
        self.text_button.on_mouse_leave(widget)
    }

    fn update(&mut self, widget: &mut WidgetCommon, delta_time: f32) {
        self.text_button.update(widget, delta_time)
    }

    fn render(
        &mut self,
        widget: &mut WidgetCommon,
        origin: IVec2,
        delta_time_ms: i32,
        window_render_context: &mut WindowRenderContext<'_>,
        window_render_items: &mut WindowRenderItems,
    ) {
        let Some(ref sprite) = self.sprite else {
            self.text_button.render(
                widget,
                origin,
                delta_time_ms,
                window_render_context,
                window_render_items,
            );
            return;
        };

        if sprite.hidden {
            return;
        }

        // TODO: Hovering needs testing.
        let frame_index = if self.text_button.is_disabled {
            sprite.disabled_frame
        } else if self.text_button.is_pressed {
            sprite.pressed_frame
        } else if widget.hovered {
            sprite.hover_frame.or(sprite.normal_frame)
        } else {
            sprite.normal_frame
        };

        let Some(frame_index) = frame_index else {
            return;
        };

        window_render_items.render_sprite(
            widget.rect.position + origin,
            sprite.sprite,
            frame_index,
            1.0,
        );
    }
}
