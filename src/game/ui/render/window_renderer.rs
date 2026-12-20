use glam::{IVec2, UVec2, Vec2, Vec4};

use crate::{
    engine::{
        renderer::{RenderContext, RenderTarget, SurfaceDesc},
        storage::Handle,
    },
    game::{
        assets::sprites::Sprite3d,
        globals,
        render::textures::Texture,
        ui::{rect::Rect, u32_to_color},
    },
};

use super::ui_mesh_renderer::{UiMesh, UiMeshRenderer};

/// Glyphs are drawn this many pixels below the requested text position, as in
/// the original engine's `Draw_Text`.
const GLYPH_TOP_OFFSET: i32 = 3;

/// One of the five bitmap fonts available in the original engine.
#[derive(Clone, Copy, Debug, Default)]
pub enum Font {
    #[default]
    Default,
    Small,
    Clock,
    TwelvePoint,
    FifteenPoint,
}

impl Font {
    /// The sprite name used in `image_defs.txt`.
    fn sprite_name(self) -> &'static str {
        match self {
            Font::Default => "default_font_3d",
            Font::Small => "small_font_3d",
            Font::Clock => "font_clock",
            Font::TwelvePoint => "font_12_point",
            Font::FifteenPoint => "font_15_point",
        }
    }

    /// Per-character letter spacing adjustment matching the original engine.
    fn letter_spacing(self) -> i32 {
        match self {
            Font::TwelvePoint => -2,
            _ => 0,
        }
    }

    /// Measures the pixel width of a text string in the given font, matching
    /// the original engine's `Calculate_Text_Width` logic.
    pub fn measure_text_width(&self, text: &[u8]) -> i32 {
        let Some(handle) = globals::sprites().get_handle_by_name(self.sprite_name()) else {
            return 0;
        };
        let Some(font_sprite) = globals::sprites().get(handle) else {
            return 0;
        };

        let letter_spacing = self.letter_spacing();
        let mut width = 0;

        for &byte in text {
            if let Some(glyph) = font_sprite.frame(byte as usize) {
                let glyph_width = glyph.bottom_right.x - glyph.top_left.x;
                width += glyph_width + letter_spacing;
            }

            if byte == b' ' {
                width += 4;
            } else if byte == b'\t' {
                width += 12;
            }
        }

        width
    }

    /// Measures the pixel height of a text string in the given font, matching
    /// the original engine's `Calculate_Text_Height` logic: only the first
    /// non-space character is measured, and an empty or all-space string
    /// measures 1.
    pub fn measure_text_height(&self, text: &[u8]) -> i32 {
        let Some(byte) = first_measured_char(text) else {
            return 1;
        };

        let Some(handle) = globals::sprites().get_handle_by_name(self.sprite_name()) else {
            return 0;
        };
        let Some(font_sprite) = globals::sprites().get(handle) else {
            return 0;
        };

        font_sprite
            .frame(byte as usize)
            .map_or(0, |glyph| glyph.bottom_right.y - glyph.top_left.y)
    }

    pub fn measure_text_size(&self, text: &[u8]) -> IVec2 {
        // TODO: Combine the code, which should be an optimization only
        //       iterating over the chracters once.

        IVec2::new(
            self.measure_text_width(text),
            self.measure_text_height(text),
        )
    }

    /// The font's default primary color (RGBA).
    #[inline]
    pub const fn primary_color(&self) -> Vec4 {
        u32_to_color(match self {
            Font::Default | Font::Small => 0xffffffff,
            Font::Clock => 0xff19ff19,
            Font::TwelvePoint | Font::FifteenPoint => 0xff4c99ff,
        })
    }

    /// The font's default secondary color (RGBA).
    #[inline]
    pub const fn secondary_color(self) -> Vec4 {
        u32_to_color(0xffffffff)
    }
}

#[derive(Clone, Copy, Default)]
pub enum FontColor {
    #[default]
    Primary,
    Secondary,
    Custom(Vec4),
}

impl From<Option<Vec4>> for FontColor {
    fn from(value: Option<Vec4>) -> Self {
        if let Some(color) = value {
            Self::Custom(color)
        } else {
            Self::Primary
        }
    }
}

/// A list of render items that make up the window.
#[derive(Clone, Default)]
pub struct WindowRenderItems(Vec<WindowRenderItem>);

impl WindowRenderItems {
    /// Clears all queued window render items.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Appends another list of window render items, preserving their order.
    pub fn extend_from(&mut self, other: &Self) {
        self.0.extend(other.0.iter().cloned());
    }

    /// Pushes an offset relative to the current origin for subsequent items.
    pub fn push_origin(&mut self, offset: IVec2) {
        self.0.push(WindowRenderItem::PushOrigin { offset });
    }

    /// Restores the previous origin.
    pub fn pop_origin(&mut self) {
        self.0.push(WindowRenderItem::PopOrigin);
    }

    /// Pushes a clip rect in the current coordinate space, intersected with
    /// the active clip. The resulting clip stays fixed if the origin changes.
    pub fn push_clip_rect(&mut self, clip_rect: Rect) {
        self.0.push(WindowRenderItem::PushClipRect { clip_rect });
    }

    /// Restores the previous clip rect.
    pub fn pop_clip_rect(&mut self) {
        self.0.push(WindowRenderItem::PopClipRect);
    }

    /// Queues a textured rectangle drawn from a window-base geometry block.
    pub fn render_textured_rect(
        &mut self,
        rect: Rect,
        texture: Handle<Texture>,
        uv_min: Vec2,
        uv_max: Vec2,
        color: Vec4,
    ) {
        self.0.push(WindowRenderItem::TexturedRect {
            rect,
            texture,
            uv_min,
            uv_max,
            color,
        });
    }

    /// Queues a solid-color rectangle.
    pub fn render_solid_rect(&mut self, rect: Rect, color: Vec4) {
        self.0.push(WindowRenderItem::SolidRect { rect, color });
    }

    /// Queues a solid-color border drawn inside the target rectangle.
    pub fn render_border(&mut self, rect: Rect, thickness: i32, color: Vec4) {
        self.0.push(WindowRenderItem::Border {
            rect,
            thickness,
            color,
        });
    }

    /// Queues a sprite item.
    pub fn render_sprite(
        &mut self,
        pos: IVec2,
        sprite: Handle<Sprite3d>,
        frame: usize,
        alpha: f32,
    ) {
        self.0.push(WindowRenderItem::Sprite {
            pos,
            sprite,
            frame,
            alpha,
        });
    }

    /// Queues a text string. Uses the font's default color unless overridden.
    pub fn render_text(
        &mut self,
        pos: IVec2,
        text: &[u8],
        font: Font,
        color: impl Into<FontColor>,
    ) {
        self.0.push(WindowRenderItem::Text {
            pos,
            text: text.to_vec(),
            font,
            color: match color.into() {
                FontColor::Primary => font.primary_color(),
                FontColor::Secondary => font.secondary_color(),
                FontColor::Custom(color) => color,
            },
        });
    }

    /// Queues a prebuilt UI mesh in the current coordinate space.
    pub fn render_mesh(&mut self, mesh: UiMesh) {
        self.0.push(WindowRenderItem::Mesh { mesh });
    }
}

/// The selected UI mode. Both modes use top-left framebuffer pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiMode {
    Fixed,
    Dynamic,
}

/// Renders window items in framebuffer pixels with the origin at the top left.
pub struct WindowRenderer {
    ui_mesh_renderer: UiMeshRenderer,
    surface_size: UVec2,
    ui_mode: UiMode,
}

impl WindowRenderer {
    /// Creates the window renderer with [`UiMode::Fixed`] selected.
    pub fn new(surface_desc: &SurfaceDesc) -> Self {
        Self {
            ui_mesh_renderer: UiMeshRenderer::new(surface_desc),
            surface_size: surface_desc.size,
            ui_mode: UiMode::Fixed,
        }
    }

    /// Updates the framebuffer size used for window layout.
    pub fn resize(&mut self, surface_size: UVec2) {
        self.surface_size = surface_size;
    }

    /// Stores the selected UI mode.
    pub fn set_ui_mode(&mut self, ui_mode: UiMode) {
        self.ui_mode = ui_mode;
    }

    /// Returns the framebuffer dimensions used for window layout in pixels.
    pub fn ui_size(&self) -> UVec2 {
        self.surface_size
    }

    /// Returns the selected UI mode.
    pub fn ui_mode(&self) -> UiMode {
        self.ui_mode
    }

    /// Resolves window render items into UI meshes and submits them for drawing.
    pub fn submit_render_items(
        &mut self,
        render_context: &mut RenderContext,
        render_target: &RenderTarget,
        items: &WindowRenderItems,
    ) {
        let white_texture = self.ui_mesh_renderer.solid_white_texture();
        let meshes = Self::resolve_render_items(items, white_texture);
        self.ui_mesh_renderer
            .submit(render_context, render_target, meshes.as_slice());
    }

    /// Resolves local draw coordinates and clip rectangles into framebuffer pixels.
    fn resolve_render_items(
        items: &WindowRenderItems,
        white_texture: Handle<Texture>,
    ) -> Vec<UiMesh> {
        let mut meshes = Vec::new();
        let mut origin_stack = Vec::new();
        let mut clip_stack: Vec<Rect> = Vec::new();

        for item in items.0.iter() {
            let origin = origin_stack.last().copied().unwrap_or(IVec2::ZERO);
            let clip_rect = clip_stack.last().copied();
            match item {
                WindowRenderItem::PushOrigin { offset } => {
                    origin_stack.push(origin + *offset);
                }
                WindowRenderItem::PopOrigin => {
                    origin_stack.pop();
                }
                WindowRenderItem::PushClipRect {
                    clip_rect: local_clip,
                } => {
                    let rect = local_clip.offset(origin);
                    clip_stack.push(clip_rect.map_or(rect, |parent| parent.intersection(rect)));
                }
                WindowRenderItem::PopClipRect => {
                    clip_stack.pop();
                }
                WindowRenderItem::TexturedRect {
                    rect,
                    texture,
                    uv_min,
                    uv_max,
                    color,
                } => {
                    let mesh = with_clip_rect(
                        UiMesh::textured_rect(
                            rect.offset(origin),
                            *texture,
                            *uv_min,
                            *uv_max,
                            *color,
                        ),
                        clip_rect,
                    );
                    meshes.push(mesh);
                }
                WindowRenderItem::SolidRect { rect, color } => {
                    let mesh = with_clip_rect(
                        UiMesh::textured_rect(
                            rect.offset(origin),
                            white_texture,
                            Vec2::ZERO,
                            Vec2::ONE,
                            *color,
                        ),
                        clip_rect,
                    );

                    meshes.push(mesh);
                }
                WindowRenderItem::Border {
                    rect,
                    thickness,
                    color,
                } => push_border_meshes(
                    &mut meshes,
                    white_texture,
                    rect.offset(origin),
                    *thickness,
                    *color,
                    clip_rect,
                ),
                WindowRenderItem::Sprite {
                    pos,
                    sprite,
                    frame,
                    alpha,
                } => {
                    let Some(sprite_data) = globals::sprites().get(*sprite) else {
                        continue;
                    };
                    let Some(sprite_frame) = sprite_data.frame(*frame) else {
                        continue;
                    };
                    let Some(texture) = globals::textures().get(sprite_data.texture) else {
                        continue;
                    };

                    let texture_size = texture.size.as_vec2();
                    let uv_min = sprite_frame.top_left.as_vec2() / texture_size;
                    let uv_max = sprite_frame.bottom_right.as_vec2() / texture_size;
                    let size = sprite_frame.bottom_right - sprite_frame.top_left;

                    let color = Vec4::ONE.with_w(*alpha);

                    let mesh = with_clip_rect(
                        UiMesh::textured_rect(
                            Rect::new(*pos + origin, size),
                            sprite_data.texture,
                            uv_min,
                            uv_max,
                            color,
                        ),
                        clip_rect,
                    );

                    meshes.push(mesh);
                }
                WindowRenderItem::Text {
                    pos,
                    text,
                    font,
                    color,
                } => {
                    let Some(font_sprite_handle) =
                        globals::sprites().get_handle_by_name(font.sprite_name())
                    else {
                        continue;
                    };
                    let Some(font_sprite) = globals::sprites().get(font_sprite_handle) else {
                        continue;
                    };
                    let Some(texture_data) = globals::textures().get(font_sprite.texture) else {
                        continue;
                    };

                    let texture_size = texture_data.size.as_vec2();
                    let letter_spacing = font.letter_spacing();
                    let pos = *pos + origin;
                    let mut x = pos.x;

                    for byte in text {
                        let frame_index = *byte as usize;
                        let Some(glyph_frame) = font_sprite.frame(frame_index) else {
                            continue;
                        };

                        let glyph_size = glyph_frame.bottom_right - glyph_frame.top_left;

                        // Skip zero-size glyphs (control characters, unmapped).
                        if glyph_size.x > 0 && glyph_size.y > 0 {
                            let uv_min = glyph_frame.top_left.as_vec2() / texture_size;
                            let uv_max = glyph_frame.bottom_right.as_vec2() / texture_size;

                            let mesh = with_clip_rect(
                                UiMesh::textured_rect(
                                    Rect::new(IVec2::new(x, pos.y + GLYPH_TOP_OFFSET), glyph_size),
                                    font_sprite.texture,
                                    uv_min,
                                    uv_max,
                                    *color,
                                ),
                                clip_rect,
                            );

                            meshes.push(mesh);
                        }

                        x += glyph_size.x + letter_spacing;

                        // Extra spacing for space and tab, matching the original engine.
                        if *byte == b' ' {
                            x += 4;
                        } else if *byte == b'\t' {
                            x += 12;
                        }
                    }
                }
                WindowRenderItem::Mesh { mesh } => {
                    let mut mesh = mesh.clone();
                    if origin != IVec2::ZERO {
                        let offset = origin.as_vec2();
                        for vertex in &mut mesh.vertices {
                            vertex.pos = (Vec2::from_array(vertex.pos) + offset).to_array();
                        }
                    }
                    mesh.clip_rect = match mesh.clip_rect {
                        Some(local_clip) => {
                            let rect = local_clip.offset(origin);
                            Some(clip_rect.map_or(rect, |parent| parent.intersection(rect)))
                        }
                        None => clip_rect,
                    };
                    meshes.push(mesh);
                }
            }
        }

        meshes
    }
}

#[derive(Clone)]
enum WindowRenderItem {
    PushOrigin {
        offset: IVec2,
    },
    PopOrigin,
    PushClipRect {
        clip_rect: Rect,
    },
    PopClipRect,
    TexturedRect {
        rect: Rect,
        texture: Handle<Texture>,
        uv_min: Vec2,
        uv_max: Vec2,
        color: Vec4,
    },
    SolidRect {
        rect: Rect,
        color: Vec4,
    },
    Border {
        rect: Rect,
        thickness: i32,
        color: Vec4,
    },
    Sprite {
        pos: IVec2,
        sprite: Handle<Sprite3d>,
        frame: usize,
        alpha: f32,
    },
    Text {
        pos: IVec2,
        text: Vec<u8>,
        font: Font,
        color: Vec4,
    },
    Mesh {
        mesh: UiMesh,
    },
}

pub struct TiledGeometry {
    texture: Handle<Texture>,
    render_size: IVec2,
    // We store dimensions, because it came from the window base, but we don't
    // use it for rendering.
    _dimensions: IVec2,
    // Same as dimensions.
    _chunk_dimensions: IVec2,
}

fn push_border_meshes(
    meshes: &mut Vec<UiMesh>,
    white_texture: Handle<Texture>,
    rect: Rect,
    thickness: i32,
    color: Vec4,
    clip_rect: Option<Rect>,
) {
    if thickness == 0 || rect.size.x == 0 || rect.size.y == 0 {
        return;
    }

    let horizontal_thickness = thickness.min(rect.size.y);
    let vertical_thickness = thickness.min(rect.size.x);
    let inner_height = rect
        .size
        .y
        .saturating_sub(horizontal_thickness.saturating_mul(2));

    push_solid_rect(
        meshes,
        white_texture,
        Rect::new(rect.position, IVec2::new(rect.size.x, horizontal_thickness)),
        color,
        clip_rect,
    );
    push_solid_rect(
        meshes,
        white_texture,
        Rect::new(
            IVec2::new(
                rect.position.x,
                rect.position.y + rect.size.y.saturating_sub(horizontal_thickness),
            ),
            IVec2::new(rect.size.x, horizontal_thickness),
        ),
        color,
        clip_rect,
    );

    if inner_height > 0 {
        push_solid_rect(
            meshes,
            white_texture,
            Rect::new(
                IVec2::new(rect.position.x, rect.position.y + horizontal_thickness),
                IVec2::new(vertical_thickness, inner_height),
            ),
            color,
            clip_rect,
        );
        push_solid_rect(
            meshes,
            white_texture,
            Rect::new(
                IVec2::new(
                    rect.position.x + rect.size.x.saturating_sub(vertical_thickness),
                    rect.position.y + horizontal_thickness,
                ),
                IVec2::new(vertical_thickness, inner_height),
            ),
            color,
            clip_rect,
        );
    }
}

fn push_solid_rect(
    meshes: &mut Vec<UiMesh>,
    white_texture: Handle<Texture>,
    rect: Rect,
    color: Vec4,
    clip_rect: Option<Rect>,
) {
    if rect.size.x == 0 || rect.size.y == 0 {
        return;
    }

    meshes.push(with_clip_rect(
        UiMesh::textured_rect(rect, white_texture, Vec2::ZERO, Vec2::ONE, color),
        clip_rect,
    ));
}

fn with_clip_rect(mut mesh: UiMesh, clip_rect: Option<Rect>) -> UiMesh {
    mesh.clip_rect = clip_rect;
    mesh
}

/// Returns the character whose glyph determines the height of `text`: the
/// first one that is not a space.
fn first_measured_char(text: &[u8]) -> Option<u8> {
    text.iter().copied().find(|&byte| byte != b' ')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::storage::Storage;

    #[test]
    fn nested_origins_restore_draw_positions_and_keep_clips_fixed() {
        let texture = Storage::<Texture, ()>::default().insert(());
        let rect = Rect::from_size(IVec2::splat(20));
        let mut items = WindowRenderItems::default();

        items.render_solid_rect(rect, Vec4::ONE);
        items.push_clip_rect(rect.offset(IVec2::new(0, 10)));
        items.push_origin(IVec2::new(12, 8));
        items.push_clip_rect(rect);
        items.push_origin(IVec2::new(3, 5));
        items.render_solid_rect(rect, Vec4::ONE);
        items.pop_origin();
        items.pop_clip_rect();
        items.render_solid_rect(rect, Vec4::ONE);
        items.pop_origin();
        items.pop_clip_rect();
        items.render_solid_rect(rect, Vec4::ONE);

        let meshes = WindowRenderer::resolve_render_items(&items, texture);
        let positions: Vec<_> = meshes.iter().map(|mesh| mesh.vertices[0].pos).collect();
        assert_eq!(
            positions,
            [[0.0, 0.0], [15.0, 13.0], [12.0, 8.0], [0.0, 0.0]]
        );
        let clips: Vec<_> = meshes
            .iter()
            .map(|mesh| mesh.clip_rect.map(|clip| (clip.position, clip.size)))
            .collect();
        assert_eq!(
            clips,
            [
                None,
                Some((IVec2::new(12, 10), IVec2::new(8, 18))),
                Some((IVec2::new(0, 10), IVec2::splat(20))),
                None,
            ]
        );
    }

    #[test]
    fn origin_translates_prebuilt_mesh_vertices_and_clip() {
        let texture = Storage::<Texture, ()>::default().insert(());
        let rect = Rect::from_size(IVec2::splat(10));
        let offset = IVec2::new(30, 40);
        let mut mesh = UiMesh::textured_rect(rect, texture, Vec2::ZERO, Vec2::ONE, Vec4::ONE)
            .with_clip_rect(rect);
        mesh.vertices[0].pos = [0.25, 0.5];

        let mut items = WindowRenderItems::default();
        items.push_origin(offset);
        items.push_clip_rect(rect.offset(IVec2::new(5, 0)));
        items.render_mesh(mesh);
        items.pop_clip_rect();
        items.pop_origin();

        let meshes = WindowRenderer::resolve_render_items(&items, texture);
        assert_eq!(meshes[0].vertices[0].pos, [30.25, 40.5]);
        let clip = meshes[0].clip_rect.unwrap();
        assert_eq!(clip.position, IVec2::new(35, 40));
        assert_eq!(clip.size, IVec2::new(5, 10));
    }

    #[test]
    fn text_height_uses_first_non_space_character() {
        assert_eq!(first_measured_char(b"12:30"), Some(b'1'));
        assert_eq!(first_measured_char(b"  gap"), Some(b'g'));
    }

    #[test]
    fn text_height_has_no_character_for_blank_text() {
        assert_eq!(first_measured_char(b""), None);
        assert_eq!(first_measured_char(b"   "), None);
    }
}
