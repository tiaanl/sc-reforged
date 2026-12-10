use glam::{IVec2, Vec4};

use crate::game::ui::{
    Rect, WidgetRef, WidgetResult,
    render::window_renderer::{Font, WindowRenderItems, WindowRenderer},
    u32_to_color,
    widgets::{
        widget::WidgetCommon,
        widget_message::{WidgetMessage, WidgetMessageKind},
    },
    windows::{window::WindowRenderContext, window_manager_context::WindowManagerContext},
};

use super::widget::WidgetBehavior;

const TEXT_LINE_HEIGHT: i32 = 15;

pub enum ListBoxItemKind {
    Text {
        font: Font,
        lines: Vec<String>,
        color: Option<Vec4>,
    },
}

pub struct ListBoxItem {
    height: i32,
    kind: ListBoxItemKind,
}

impl ListBoxItem {
    /// Creates a single-line text row.
    pub fn text(text: impl Into<String>, font: Font, color: Option<Vec4>) -> Self {
        Self::text_lines(vec![text.into()], font, color, 0)
    }

    /// Creates a row tall enough for all lines and any requested minimum height.
    pub fn text_lines(
        lines: Vec<String>,
        font: Font,
        color: Option<Vec4>,
        min_height: i32,
    ) -> Self {
        Self {
            height: min_height.max(lines.len().max(1) as i32 * TEXT_LINE_HEIGHT),
            kind: ListBoxItemKind::Text { font, lines, color },
        }
    }

    fn desired_size(&self, window_renderer: &WindowRenderer) -> IVec2 {
        match self.kind {
            ListBoxItemKind::Text {
                font, ref lines, ..
            } => {
                let width = lines
                    .iter()
                    .map(|line| window_renderer.measure_text_width(line.as_bytes(), font))
                    .max()
                    .unwrap_or_default();
                IVec2::new(width, self.height)
            }
        }
    }

    fn render(&self, rect: Rect, window_render_items: &mut WindowRenderItems) {
        match self.kind {
            ListBoxItemKind::Text {
                font,
                ref lines,
                color,
            } => {
                for (line_index, line) in lines.iter().enumerate() {
                    let position =
                        rect.position + IVec2::Y * (line_index as i32 * TEXT_LINE_HEIGHT);
                    window_render_items.render_text(position, line.as_bytes(), font, color);
                }
            }
        }
    }
}

#[derive(Default)]
pub struct ListBoxWidget {
    items: Vec<ListBoxItem>,

    scroll_offset: IVec2,
    selected_index: Option<usize>,

    /// When the scroll offset changes, we send messages to this widget.
    pub scroll_bar_widget: Option<WidgetRef>,

    pub render_panel_background: bool,
    pub force_flat_background: bool,
    pub draw_border: bool,
    pub snap_scroll_to_item_extent: bool,
    pub input_disabled: bool,
    pub mouse_wheel_disabled: bool,
    pub horizontal: bool,
}

impl ListBoxWidget {
    pub fn horizontal() -> Self {
        Self {
            horizontal: true,
            ..Default::default()
        }
    }

    pub fn vertical() -> Self {
        Self::default()
    }

    /// Appends a row to the list.
    pub fn add_item(&mut self, item: ListBoxItem) {
        self.items.push(item);
    }

    /// Replaces all rows and resets the selection and scroll position.
    pub fn set_items(&mut self, items: Vec<ListBoxItem>) {
        self.items = items;
        self.selected_index = None;
        self.scroll_offset = IVec2::ZERO;
    }

    /// Returns the index of the selected row.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    /// Selects the given row, or clears selection if the index is absent or out of bounds.
    pub fn set_selected_index(&mut self, index: Option<usize>) {
        self.selected_index = index.filter(|&index| index < self.items.len());
    }
}

impl WidgetBehavior for ListBoxWidget {
    fn on_primary_mouse_down(
        &mut self,
        widget: &mut WidgetCommon,
        mouse_position: IVec2,
        _context: &mut WindowManagerContext,
    ) -> WidgetResult {
        if self.input_disabled || self.horizontal || !widget.rect.contains(mouse_position) {
            return WidgetResult::Ignored;
        }

        let mut row_y = mouse_position.y - widget.rect.position.y + self.scroll_offset.y;
        for (index, item) in self.items.iter().enumerate() {
            if row_y < item.height {
                self.set_selected_index(Some(index));
                return WidgetResult::Handled;
            }
            row_y -= item.height;
        }
        WidgetResult::Ignored
    }

    fn on_mouse_wheel(
        &mut self,
        widget: &mut WidgetCommon,
        wheel_steps: i32,
        context: &mut WindowManagerContext,
    ) -> WidgetResult {
        if self.mouse_wheel_disabled || self.horizontal {
            return WidgetResult::Ignored;
        }

        let content_height: i32 = self.items.iter().map(|item| item.height).sum();
        let max_scroll = (content_height - widget.rect.size.y).max(0);
        let distance = wheel_steps.saturating_mul(3 * TEXT_LINE_HEIGHT);
        let target = self
            .scroll_offset
            .y
            .saturating_sub(distance)
            .clamp(0, max_scroll);
        if target == self.scroll_offset.y {
            return WidgetResult::Ignored;
        }

        if let Some(scroll_bar_ref) = self.scroll_bar_widget {
            context.post_message(WidgetMessage::new(
                scroll_bar_ref,
                WidgetMessageKind::ListScrollOffsetChanged(self.scroll_offset),
            ));
        }

        self.scroll_offset.y = target;
        WidgetResult::Handled
    }

    fn render(
        &mut self,
        widget: &mut WidgetCommon,
        origin: IVec2,
        _delta_time_ms: i32,
        context: &mut WindowRenderContext<'_>,
        window_render_items: &mut WindowRenderItems,
    ) {
        let rect = widget.rect.offset(origin);

        // 1. Draw list-box chrome.
        if self.render_panel_background && !self.force_flat_background {
            // Render_Panel_Pressed(x, y, width, height, g_interface_textures.m_window_motif_texture, 3, 0);
            // window_render_items.render_panel_pressed(rect);
        } else if self.draw_border {
            window_render_items.render_border(
                rect.offset(IVec2::NEG_ONE),
                1,
                u32_to_color(0xff263f99),
            );
        }

        // 2. Enable clipping for normal scrolling mode.
        if !self.snap_scroll_to_item_extent {
            window_render_items.push_clip_rect(rect);
        }

        let mut item_offset = IVec2::ZERO;
        let scroll_offset = self.scroll_offset;
        let viewport_size = rect.size;

        for (index, item) in self.items.iter().enumerate() {
            let item_size = item.desired_size(context.window_renderer);

            let (stop_now, item_is_visible) = if !self.snap_scroll_to_item_extent {
                (
                    item_offset.x > scroll_offset.x + viewport_size.x
                        || item_offset.y > scroll_offset.y + viewport_size.y,
                    scroll_offset.x <= item_offset.x + item_size.x
                        && scroll_offset.y <= item_offset.y + item_size.y,
                )
            } else {
                (
                    item_offset.x + item_size.x > scroll_offset.x + viewport_size.x
                        || item_offset.y + item_size.y > scroll_offset.y + viewport_size.y,
                    scroll_offset.x <= item_offset.x && scroll_offset.y <= item_offset.y,
                )
            };

            if stop_now {
                break;
            }

            if item_is_visible {
                let draw_position = rect.position + item_offset - scroll_offset;
                if self.selected_index() == Some(index) {
                    let width = if self.horizontal {
                        item_size.x
                    } else {
                        rect.size.x
                    };
                    window_render_items.render_solid_rect(
                        Rect::new(draw_position, IVec2::new(width, item_size.y)),
                        u32_to_color(0xff24435b),
                    );
                }
                item.render(Rect::new(draw_position, item_size), window_render_items);
            }

            if self.horizontal {
                item_offset.x += item_size.x;
            } else {
                item_offset.y += item_size.y;
            }
        }

        // Restore renderer state if we enabled clipping.
        if !self.snap_scroll_to_item_extent {
            window_render_items.pop_clip_rect();
        }
    }
}
