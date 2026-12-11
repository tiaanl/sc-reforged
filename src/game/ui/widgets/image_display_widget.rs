use glam::{IVec2, Vec2, Vec4};

use crate::{
    engine::storage::Handle,
    game::{
        assets::image::Image,
        globals,
        render::textures::Texture,
        ui::{
            render::window_renderer::WindowRenderItems, widgets::widget::WidgetBehavior,
            windows::window::WindowRenderContext,
        },
    },
};

use super::{
    widget::WidgetCommon,
    widget_event::{WidgetContext, WidgetEvent},
};

#[derive(Default)]
pub struct ImageDisplayWidget {
    image: Option<Handle<Image>>,
    texture: Option<Handle<Texture>>,
}

impl ImageDisplayWidget {
    fn change_image(&mut self, image: Handle<Image>) {
        self.texture = globals::textures().create_from_image(image);
    }
}

impl WidgetBehavior for ImageDisplayWidget {
    fn on_event(
        &mut self,
        _widget: &mut WidgetCommon,
        event: &WidgetEvent,
        _context: &mut WidgetContext<'_>,
    ) {
        if let WidgetEvent::ChangeImage(image) = event {
            self.image = *image;
            if let Some(image) = self.image {
                self.change_image(image)
            }
        }
    }

    fn render(
        &mut self,
        widget: &mut WidgetCommon,
        _origin: IVec2,
        _delta_time_ms: i32,
        _window_render_context: &mut WindowRenderContext<'_>,
        window_render_items: &mut WindowRenderItems,
    ) {
        window_render_items.render_border(widget.rect, 1, Vec4::ONE);

        if let Some(texture) = self.texture {
            window_render_items.render_textured_rect(
                widget.rect,
                texture,
                Vec2::ZERO,
                Vec2::ONE,
                Vec4::ONE,
            );
        }
    }
}
