use glam::{IVec2, Vec2, Vec4};

use crate::{
    engine::storage::Handle,
    game::{
        assets::sprites::Sprite3d,
        globals,
        ui::{
            Rect, WidgetResult,
            render::{
                ui_mesh_renderer::{UiBlendMode, UiMesh},
                window_renderer::WindowRenderItems,
            },
            widgets::{
                text_button::TextButtonBehavior,
                widget::{Widget, WidgetBehavior, WidgetCommon},
            },
            windows::{
                actions::WindowManagerAction, window::WindowRenderContext,
                window_manager_context::WindowManagerContext,
            },
        },
    },
};

/// Creates a layered main-menu button using the original widget bounds calculation.
pub fn create_main_menu_button(
    position: IVec2,
    bullet: ButtonLayer,
    text: ButtonLayer,
    shadow: ButtonLayer,
    action: Option<WindowManagerAction>,
) -> Widget {
    let rect = Rect::new(position, {
        let bullet_size = bullet.rect.size;
        let text_size = text.rect.size;
        IVec2::new(bullet_size.x + text_size.x, text_size.y)
    });

    let mut text_pressed = text.clone();
    text_pressed.frame += 2;
    let mut bullet_pressed = bullet.clone();
    bullet_pressed.frame += 2;

    Widget {
        common: WidgetCommon {
            rect,
            ..Default::default()
        },
        behavior: Some(Box::new(MainMenuButtonBehavior {
            text_button: TextButtonBehavior {
                action,
                ..Default::default()
            },
            bullet,
            shadow,
            text,
            text_pressed,
            bullet_pressed,
            hover_animation: HoverAnimation::default(),
        })),
    }
}

pub struct MainMenuButtonBehavior {
    text_button: TextButtonBehavior,

    bullet: ButtonLayer,
    shadow: ButtonLayer,
    text: ButtonLayer,
    text_pressed: ButtonLayer,
    bullet_pressed: ButtonLayer,
    hover_animation: HoverAnimation,
}

/// Linear shadow travel with a slower return when the pointer leaves.
#[derive(Default)]
struct HoverAnimation {
    progress_ms: f32,
}

impl HoverAnimation {
    /// Advances in seconds without discarding fractional milliseconds.
    fn update(&mut self, hovered: bool, delta_time: f32) {
        let rate = if hovered { 1.0 } else { -1.0 / 3.0 };
        self.progress_ms =
            (self.progress_ms + delta_time.max(0.0) * 1000.0 * rate).clamp(0.0, 250.0);
    }

    /// Moves the shadow from its resting position to the text anchor.
    fn shadow_position(&self, text: IVec2, shadow: IVec2) -> Vec2 {
        let remaining = 250.0 - self.progress_ms;
        text.as_vec2() + (shadow - text).as_vec2() * 0.004 * remaining
    }

    /// Returns inverse diffuse alpha, saturating the fully faded endpoint.
    fn layer_alphas(&self) -> (f32, f32) {
        let progress = self.progress_ms as i32;
        let shadow = (200.0 - progress as f32 * 0.8) as i32;
        let text = (200.0 + progress as f32 * 0.22) as i32;
        // Negating a positive byte packs 256 - value into ARGB. Saturate at
        // zero intensity so the shadow fades out instead of wrapping to opaque.
        let packed_alpha = |value: i32| (256 - value).clamp(0, 255) as f32 / 255.0;
        (packed_alpha(shadow), packed_alpha(text))
    }
}

impl WidgetBehavior for MainMenuButtonBehavior {
    fn on_primary_mouse_down(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WindowManagerContext,
    ) -> WidgetResult {
        tracing::info!("Mouse down on {}!", &self.text_button.text);
        self.text_button
            .on_primary_mouse_down(widget, position, context)
    }

    fn on_primary_mouse_up(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WindowManagerContext,
    ) -> WidgetResult {
        self.text_button
            .on_primary_mouse_up(widget, position, context)
    }

    fn update(&mut self, widget: &mut WidgetCommon, delta_time: f32) {
        self.hover_animation
            .update(widget.hovered && !self.text_button.is_disabled, delta_time);
    }

    fn render(
        &mut self,
        _widget: &mut WidgetCommon,
        origin: IVec2,
        _delta_time_ms: i32,
        _window_render_context: &mut WindowRenderContext<'_>,
        window_render_items: &mut WindowRenderItems,
    ) {
        if self.text_button.is_disabled {
            return;
        }
        let is_pressed = self.text_button.is_pressed;
        let (shadow_alpha, text_alpha) = self.hover_animation.layer_alphas();
        let shadow_position = self
            .hover_animation
            .shadow_position(self.text.rect.position, self.shadow.rect.position);

        // Keep layer anchors fixed so reversing hover never accumulates drift.
        self.shadow.render(
            window_render_items,
            origin.as_vec2() + shadow_position - self.shadow.rect.position.as_vec2(),
            shadow_alpha,
        );
        if is_pressed {
            &self.text_pressed
        } else {
            &self.text
        }
        .render(window_render_items, origin.as_vec2(), text_alpha);
        if is_pressed {
            &self.bullet_pressed
        } else {
            &self.bullet
        }
        .render(window_render_items, origin.as_vec2(), 1.0 / 255.0);
    }
}

#[derive(Clone)]
pub struct ButtonLayer {
    sprite: Handle<Sprite3d>,
    frame: usize,
    rect: Rect,
}

impl ButtonLayer {
    /// Creates a sprite layer anchored in window-local coordinates.
    pub fn new(sprite: Handle<Sprite3d>, frame: usize, position: IVec2) -> Self {
        let size = globals::sprites()
            .get(sprite)
            .and_then(|sprite| sprite.frame(frame))
            .map(|frame| frame.size())
            .unwrap_or_default();

        Self {
            sprite,
            frame,
            rect: Rect::new(position, size),
        }
    }

    /// Queues a decal-alpha layer with a fractional offset and inverse alpha.
    fn render(&self, render_items: &mut WindowRenderItems, origin: Vec2, alpha: f32) {
        let Some(sprite) = globals::sprites().get(self.sprite) else {
            return;
        };
        let Some(frame) = sprite.frame(self.frame) else {
            return;
        };
        let Some(texture) = globals::textures().get(sprite.texture) else {
            return;
        };
        let texture_size = texture.size.as_vec2();
        // Main-menu quads supply black diffuse RGB and their own alpha rather
        // than the sprite definition's default opacity.
        let mut mesh = UiMesh::textured_rect(
            Rect::new(self.rect.position, frame.size()),
            sprite.texture,
            frame.top_left.as_vec2() / texture_size,
            frame.bottom_right.as_vec2() / texture_size,
            Vec4::new(0.0, 0.0, 0.0, alpha),
        );
        // Preserve subpixel shadow travel all the way to the GPU vertices.
        for vertex in &mut mesh.vertices {
            vertex.pos = (Vec2::from_array(vertex.pos) + origin).to_array();
        }
        mesh.blend_mode = UiBlendMode::MainMenu;
        render_items.render_mesh(mesh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_alphas_preserve_argb_values_and_saturate_faded_shadow() {
        for (progress_ms, shadow_byte, text_byte) in [
            (0.0, 56, 56),
            (125.0, 156, 29),
            (249.0, 255, 2),
            (250.0, 255, 1),
        ] {
            let animation = HoverAnimation { progress_ms };
            assert_eq!(
                animation.layer_alphas(),
                (shadow_byte as f32 / 255.0, text_byte as f32 / 255.0)
            );
        }
    }

    #[test]
    fn shadow_strength_fades_monotonically_through_hover_endpoint() {
        let mut previous_strength = 1.0;
        for progress in 0..=250 {
            let animation = HoverAnimation {
                progress_ms: progress as f32,
            };
            let strength = 1.0 - animation.layer_alphas().0;
            assert!(strength <= previous_strength);
            previous_strength = strength;
        }
        assert_eq!(previous_strength, 0.0);
    }

    #[test]
    fn shadow_position_retains_fractional_travel_near_hover_endpoint() {
        let animation = HoverAnimation { progress_ms: 249.0 };
        let text = IVec2::new(30, 5);
        let shadow = IVec2::new(43, 13);
        let offset = animation.shadow_position(text, shadow) - text.as_vec2();
        assert!((offset - Vec2::new(0.052, 0.032)).length() < 0.00001);
    }

    #[test]
    fn shadow_reaches_text_after_250_ms_and_returns_after_750_ms() {
        let mut animation = HoverAnimation::default();
        let text = IVec2::new(30, 5);
        let shadow = IVec2::new(43, 13);
        assert_eq!(animation.shadow_position(text, shadow), shadow.as_vec2());

        animation.update(true, 0.125);
        assert_eq!(
            animation.shadow_position(text, shadow),
            Vec2::new(36.5, 9.0)
        );
        animation.update(true, 0.125);
        assert_eq!(animation.shadow_position(text, shadow), text.as_vec2());
        animation.update(false, 0.75);
        assert_eq!(animation.shadow_position(text, shadow), shadow.as_vec2());
    }

    #[test]
    fn reversing_hover_preserves_progress_and_clamps_at_endpoints() {
        let mut animation = HoverAnimation::default();
        animation.update(true, 0.125);
        animation.update(false, 0.1875);
        assert_eq!(animation.progress_ms, 62.5);
        animation.update(true, 0.0625);
        assert_eq!(animation.progress_ms, 125.0);
        animation.update(true, 10.0);
        assert_eq!(animation.progress_ms, 250.0);
        animation.update(false, 10.0);
        assert_eq!(animation.progress_ms, 0.0);
    }

    #[test]
    fn return_keeps_fractional_progress_at_high_frame_rates() {
        let mut animation = HoverAnimation::default();
        animation.update(true, 0.25);
        for _ in 0..1500 {
            animation.update(false, 0.0005);
        }
        assert!(animation.progress_ms < 0.01);
    }
}
