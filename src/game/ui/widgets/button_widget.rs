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
            },
            windows::{
                actions::WindowManagerAction, window::WindowRenderContext,
                window_manager::WindowLayoutContext, window_manager_context::WindowManagerContext,
            },
        },
    },
};

use super::widget::WidgetCommon;

pub struct ButtonSprite {
    pub sprite: Handle<Sprite3d>,
    pub normal_frame: usize,
    pub pressed_frame: usize,
    pub disabled_frame: usize,
    pub hover_frame: usize,
    pub size: IVec2,
    pub hidden: bool,
}

#[derive(Default)]
pub struct ButtonWidgetBehavior {
    pub text_button: TextButtonBehavior,

    pub sprite: Option<ButtonSprite>,
}

pub fn create_button_widget(
    window_base: &WindowBase,
    advice: &str,
    _window_manager_action: Option<WindowManagerAction>,
    // callback:
    context: &WindowLayoutContext,
) -> Widget {
    let mut rect = None;

    if let Some(advice) = window_base.button_advices.get(advice) {
        rect = advice.resolve_rect(window_base, context);
        let sequence = advice
            .sprite
            .as_ref()
            .map(|sprite| sprite.as_3d_index)
            .unwrap_or(20);
        let _sprite = if (0..20).contains(&sequence) { 0 } else { 1 };
    }

    let rect = rect.unwrap_or(Rect::new(IVec2::splat(4), IVec2::ZERO));

    /*
    Button_Advice* advice = base ? base->Get_Button_Advice(Hash_String(advice_name)) : NULL;
    i32 sequence = advice ? advice->m_sequence_index : 20;
    Anim_Sprite_3D* sprite =
        sequence >= 0 && sequence < 20 ? g_interface_textures->Get_Sprite(sequence) : NULL;
    Button_Widget* button = new Button_Widget(
        advice ? advice->m_left : 4, advice ? advice->m_top : 4, advice ? advice->m_right : 0,
        advice ? advice->m_bottom : 0, sprite, advice ? advice->m_unpressed_frame : -1,
        advice ? advice->m_pressed_frame : -1, event_code, CAPTION_MODE_CUSTOM_TEXT, 0, callback,
        context);
    if (advice) {
      button->m_left = advice->m_offset_x;
      button->m_top = advice->m_offset_y;
      if (sprite && advice->m_unknown_24 >= 0 && advice->m_unknown_24 < sprite->m_frame_count) {
        button->m_disabled_frame = advice->m_unknown_24;
      }
      if (sprite && advice->m_unknown_28 >= 0 && advice->m_unknown_28 < sprite->m_frame_count) {
        button->m_hover_frame = advice->m_unknown_28;
      }
    }
    return button;
    */

    Widget::new(
        rect,
        Box::new(ButtonWidgetBehavior {
            text_button: TextButtonBehavior::default(),
            sprite: None,
        }),
    )
}

impl WidgetBehavior for ButtonWidgetBehavior {
    fn on_primary_mouse_down(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WindowManagerContext,
    ) -> crate::game::ui::WidgetResult {
        self.text_button
            .on_primary_mouse_down(widget, position, context)
    }

    fn on_secondary_mouse_down(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WindowManagerContext,
    ) -> crate::game::ui::WidgetResult {
        self.text_button
            .on_secondary_mouse_down(widget, position, context)
    }

    fn on_primary_mouse_up(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WindowManagerContext,
    ) -> crate::game::ui::WidgetResult {
        self.text_button
            .on_primary_mouse_up(widget, position, context)
    }

    fn on_secondary_mouse_up(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WindowManagerContext,
    ) -> crate::game::ui::WidgetResult {
        self.text_button
            .on_secondary_mouse_up(widget, position, context)
    }

    fn on_mouse_wheel(
        &mut self,
        widget: &mut WidgetCommon,
        wheel_steps: i32,
        context: &mut WindowManagerContext,
    ) -> crate::game::ui::WidgetResult {
        self.text_button
            .on_mouse_wheel(widget, wheel_steps, context)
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
        self.text_button.render(
            widget,
            origin,
            delta_time_ms,
            window_render_context,
            window_render_items,
        )
    }
}
