use std::time::{Duration, Instant};

use glam::IVec2;

use winit::event::MouseButton;

use crate::{
    engine::storage::Handle,
    game::ui::{
        WidgetResult,
        dragable::{Dragable, DropRequest},
        rect::Rect,
        render::window_renderer::WindowRenderItems,
        u32_to_color,
        widgets::{
            widget::{Widget, WidgetCommon},
            widget_event::{WidgetContext, WidgetEvent},
        },
    },
};

use super::widget::WidgetBehavior;

const TEXT_LINE_HEIGHT: i32 = 15;
const DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(400);
const DOUBLE_CLICK_RADIUS: i64 = 4;

/// Offset of an objective row's first text line from the row's top-left corner.
const OBJECTIVE_TEXT_OFFSET: IVec2 = IVec2::new(4, 2);

pub trait ListBoxItem: std::any::Any {
    fn desired_size(&self) -> IVec2;
    fn render(&self, rect: Rect, selected: bool, render_items: &mut WindowRenderItems);
    fn payload_factory(&self) -> Option<Box<dyn Dragable>>;
}

pub type ListBoxDropCallback =
    Box<dyn FnMut(&mut DropRequest, Option<usize>, &mut WidgetContext<'_>)>;

/// Receives the index of the double-clicked item.
pub type ListBoxDoubleClickCallback = Box<dyn FnMut(usize, &mut WidgetContext<'_>)>;

struct Click {
    index: usize,
    position: IVec2,
    time: Instant,
}

impl Click {
    /// Two releases must be close in time and space and belong to the same row.
    fn follows(&self, previous: &Self) -> bool {
        self.index == previous.index
            && self.time.duration_since(previous.time) <= DOUBLE_CLICK_INTERVAL
            && self
                .position
                .as_i64vec2()
                .distance_squared(previous.position.as_i64vec2())
                <= DOUBLE_CLICK_RADIUS.pow(2)
    }
}

#[derive(Default)]
pub struct ListBoxWidget {
    items: Vec<Box<dyn ListBoxItem>>,

    scroll_offset: IVec2,
    selected_index: Option<usize>,
    pressed_index: Option<usize>,
    last_click: Option<Click>,

    /// Sibling scroll bar that is sent [`WidgetEvent::ScrollFraction`]
    /// whenever the list scrolls itself (e.g. with the mouse wheel).
    pub scroll_bar_widget: Option<Handle<Widget>>,

    pub on_item_drop: Option<ListBoxDropCallback>,
    pub on_item_double_click: Option<ListBoxDoubleClickCallback>,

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

    /// Get the item at the given index.
    #[inline]
    pub fn item<T: ListBoxItem>(&self, index: usize) -> Option<&T> {
        let item = self.items.get(index)?;
        let item: &dyn std::any::Any = item.as_ref();
        item.downcast_ref::<T>()
    }

    /// Appends a row to the list.
    pub fn add_item<T: ListBoxItem>(&mut self, item: T) {
        self.items.push(Box::new(item));
    }

    /// Replaces all rows and resets the selection and scroll position.
    pub fn set_items(&mut self, items: Vec<Box<dyn ListBoxItem>>) {
        self.items = items;
        self.pressed_index = None;
        self.last_click = None;
        self.selected_index = None;
        self.scroll_offset = IVec2::ZERO;
    }

    /// Returns how far the content is scrolled, in pixels.
    pub fn scroll_offset(&self) -> IVec2 {
        self.scroll_offset
    }

    /// Returns the index of the selected row.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    /// Selects the given row, or clears selection if the index is absent or
    /// out of bounds, and notifies the owning window with
    /// [`WidgetEvent::ListBoxSelectionChanged`].
    ///
    /// Without a [`WidgetContext`] (e.g. while building a window), send the
    /// widget [`WidgetEvent::SetListBoxSelection`] instead.
    pub fn set_selected_index(&mut self, index: Option<usize>, context: &mut WidgetContext<'_>) {
        self.selected_index = index.filter(|&index| index < self.items.len());
        context.notify_window(WidgetEvent::ListBoxSelectionChanged(self.selected_index));
    }

    /// Returns the furthest the list can scroll vertically in a viewport of
    /// `viewport_height` pixels.
    fn max_scroll(&self, viewport_height: i32) -> i32 {
        let content_height: i32 = self.items.iter().map(|item| item.desired_size().y).sum();
        (content_height - viewport_height).max(0)
    }

    /// Returns the vertical scroll position as a fraction of the scrollable
    /// range, or `0.0` when the content fits in the viewport.
    fn scroll_fraction(&self, viewport_height: i32) -> f32 {
        let max_scroll = self.max_scroll(viewport_height);
        if max_scroll == 0 {
            0.0
        } else {
            self.scroll_offset.y as f32 / max_scroll as f32
        }
    }

    /// Scrolls vertically to `fraction` of the scrollable range. When
    /// `snap_scroll_to_item_extent` is set, the offset is rounded down to a
    /// multiple of the last item's height.
    fn scroll_to_fraction(&mut self, viewport_height: i32, fraction: f32) {
        let max_scroll = self.max_scroll(viewport_height);
        let mut position = ((max_scroll as f32 * fraction) as i32).min(max_scroll);

        if self.snap_scroll_to_item_extent
            && let Some(item_height) = self.items.last().map(|item| item.desired_size().y)
            && item_height > 0
        {
            position -= position % item_height;
        }

        self.scroll_offset.y = position.max(0);
    }

    /// Tells the linked scroll bar, if any, where the list is scrolled to.
    fn sync_scroll_bar(&self, viewport_height: i32, context: &mut WidgetContext<'_>) {
        if let Some(scroll_bar) = self.scroll_bar_widget {
            context.send(
                scroll_bar,
                WidgetEvent::ScrollFraction(self.scroll_fraction(viewport_height)),
            );
        }
    }

    /// Returns the hit row and its full window-local bounds, including any clipped portion.
    fn row_at_position(&self, rect: Rect, position: IVec2) -> Option<(usize, Rect)> {
        if self.horizontal || !rect.contains(position) {
            return None;
        }

        let mut origin = rect.position - self.scroll_offset;

        for (index, item) in self.items.iter().enumerate() {
            let height = item.desired_size().y;
            if position.y < origin.y + height {
                return Some((index, Rect::new(origin, IVec2::new(rect.size.x, height))));
            }
            origin.y += height;
        }

        None
    }

    fn item_at_position(&self, rect: Rect, position: IVec2) -> Option<usize> {
        self.row_at_position(rect, position).map(|(index, _)| index)
    }
}

impl WidgetBehavior for ListBoxWidget {
    fn on_mouse_down(
        &mut self,
        widget: &mut WidgetCommon,
        button: MouseButton,
        mouse_position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        if button != MouseButton::Left || self.input_disabled {
            return WidgetResult::Ignored;
        }

        let Some((index, row)) = self.row_at_position(widget.rect, mouse_position) else {
            self.last_click = None;
            return WidgetResult::Ignored;
        };

        self.set_selected_index(Some(index), context);
        self.pressed_index = Some(index);

        if let Some(payload) = self.items[index].payload_factory() {
            return WidgetResult::CaptureWithPayload {
                payload,
                preview_rect: row.offset(-mouse_position),
            };
        }

        WidgetResult::Capture
    }

    /// Complete a click only when the release lands on the pressed row.
    fn on_mouse_up(
        &mut self,
        widget: &mut WidgetCommon,
        button: MouseButton,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        let previous = self.last_click.take();
        let Some(index) = self.pressed_index.take() else {
            return WidgetResult::Ignored;
        };
        if self.input_disabled
            || button != MouseButton::Left
            || self.item_at_position(widget.rect, position) != Some(index)
        {
            return WidgetResult::Ignored;
        }

        let click = Click {
            index,
            position,
            time: Instant::now(),
        };
        if previous.is_some_and(|previous| click.follows(&previous)) {
            if let Some(callback) = &mut self.on_item_double_click {
                callback(index, context);
            }
        } else {
            self.last_click = Some(click);
        }
        WidgetResult::Handled
    }

    /// A cancelled press or a drag breaks the double-click sequence.
    fn on_mouse_leave(&mut self, _widget: &mut WidgetCommon) {
        self.pressed_index = None;
        self.last_click = None;
    }

    fn on_mouse_wheel(
        &mut self,
        widget: &mut WidgetCommon,
        wheel_steps: i32,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        if self.mouse_wheel_disabled || self.horizontal {
            return WidgetResult::Ignored;
        }

        let max_scroll = self.max_scroll(widget.rect.size.y);
        let distance = wheel_steps.saturating_mul(3 * TEXT_LINE_HEIGHT);
        let target = self
            .scroll_offset
            .y
            .saturating_sub(distance)
            .clamp(0, max_scroll);
        if target == self.scroll_offset.y {
            return WidgetResult::Ignored;
        }

        self.scroll_offset.y = target;
        self.sync_scroll_bar(widget.rect.size.y, context);

        WidgetResult::Handled
    }

    fn on_event(
        &mut self,
        widget: &mut WidgetCommon,
        event: &WidgetEvent,
        context: &mut WidgetContext<'_>,
    ) {
        match *event {
            // TODO: Horizontal list boxes don't scroll yet.
            WidgetEvent::ScrollFraction(fraction) if !self.horizontal => {
                // Don't sync the scroll bar here; it is the one that sent this.
                self.scroll_to_fraction(widget.rect.size.y, fraction);
            }
            WidgetEvent::SetListBoxSelection(index) => {
                self.set_selected_index(index, context);
            }
            _ => {}
        }
    }

    fn on_drop(
        &mut self,
        widget: &mut WidgetCommon,
        request: &mut DropRequest,
        context: &mut WidgetContext<'_>,
    ) {
        if self.input_disabled || self.horizontal {
            return;
        };

        let index = self.item_at_position(widget.rect, request.position);

        if let Some(ref mut callback) = self.on_item_drop {
            callback(request, index, context);
        }
    }

    fn render(&mut self, widget: &mut WidgetCommon, items: &mut WindowRenderItems) {
        let rect = widget.rect;

        // 1. Draw list-box chrome.
        if self.render_panel_background && !self.force_flat_background {
            // Render_Panel_Pressed(x, y, width, height, g_interface_textures.m_window_motif_texture, 3, 0);
            // window_render_items.render_panel_pressed(rect);
        } else if self.draw_border {
            items.render_border(rect.offset(IVec2::NEG_ONE), 1, u32_to_color(0xff263f99));
        }

        // 2. Enable clipping for normal scrolling mode.
        if !self.snap_scroll_to_item_extent {
            items.push_clip_rect(rect);
        }

        let mut item_offset = IVec2::ZERO;
        let scroll_offset = self.scroll_offset;
        let viewport_size = rect.size;

        for (index, item) in self.items.iter().enumerate() {
            let mut item_size = item.desired_size();
            if self.horizontal {
                item_size.y = widget.rect.size.y;
            } else {
                item_size.x = widget.rect.size.x;
            }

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

                let selected = self.selected_index() == Some(index);
                item.render(Rect::new(draw_position, item_size), selected, items);
            }

            if self.horizontal {
                item_offset.x += item_size.x;
            } else {
                item_offset.y += item_size.y;
            }
        }

        // Restore renderer state if we enabled clipping.
        if !self.snap_scroll_to_item_extent {
            items.pop_clip_rect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ui::windows::{
        window::{Window, WindowBehavior, WindowCommon},
        window_manager_context::WindowManagerContext,
    };

    /// Fixed-size row for input tests that run without loaded font sprites.
    struct TestRow<T>(T);

    impl<T: 'static> ListBoxItem for TestRow<T> {
        fn desired_size(&self) -> IVec2 {
            IVec2::new(40, 15)
        }

        fn render(&self, _: Rect, _: bool, _: &mut WindowRenderItems) {}

        fn payload_factory(&self) -> Option<Box<dyn Dragable>> {
            None
        }
    }

    /// Typed lookup checks both the index and the concrete row type.
    #[test]
    fn item_downcasts_only_matching_rows() {
        let mut list = ListBoxWidget::vertical();
        list.set_items(vec![Box::new(TestRow(42_u32))]);
        list.add_item(TestRow("second"));

        assert_eq!(list.item::<TestRow<u32>>(0).unwrap().0, 42);
        assert_eq!(list.item::<TestRow<&str>>(1).unwrap().0, "second");
        assert!(list.item::<TestRow<u32>>(1).is_none());
        assert!(list.item::<TestRow<u32>>(2).is_none());
    }

    /// Widget events received by a window, shared with the test.
    type Received = std::rc::Rc<std::cell::RefCell<Vec<(Handle<Widget>, WidgetEvent)>>>;

    /// Records every widget event the window receives.
    #[derive(Default)]
    struct RecordingBehavior {
        received: Received,
    }

    impl WindowBehavior for RecordingBehavior {
        fn on_widget_event(
            &mut self,
            _window: &mut WindowCommon,
            source: Handle<Widget>,
            event: &WidgetEvent,
            _context: &mut WindowManagerContext,
        ) {
            self.received.borrow_mut().push((source, event.clone()));
        }
    }

    /// Builds a window holding a list box with `item_count` rows.
    fn window_with_list(item_count: usize) -> (Window, Handle<Widget>, Received) {
        let mut list = ListBoxWidget::vertical();
        list.set_items(
            (0..item_count)
                .map(|i| Box::new(TestRow(i)) as Box<dyn ListBoxItem>)
                .collect(),
        );

        let mut common = WindowCommon::new(Rect::default());
        let handle = common.push_widget(Widget::new(Rect::default(), list));

        let behavior = RecordingBehavior::default();
        let received = behavior.received.clone();
        (Window::new(common, behavior), handle, received)
    }

    fn selected_index(window: &Window, handle: Handle<Widget>) -> Option<usize> {
        window
            .common
            .widgets
            .get(handle)
            .and_then(|widget| widget.behavior::<ListBoxWidget>())
            .and_then(ListBoxWidget::selected_index)
    }

    /// Check time, distance and row boundaries without sleeping.
    #[test]
    fn double_click_requires_nearby_releases_on_the_same_row() {
        let first = Click {
            index: 0,
            position: IVec2::ZERO,
            time: Instant::now(),
        };
        let mut next = Click {
            index: 0,
            position: IVec2::new(4, 0),
            time: first.time + Duration::from_millis(400),
        };
        assert!(next.follows(&first));
        next.index = 1;
        assert!(!next.follows(&first));
        next.index = 0;
        next.position.y = 1;
        assert!(!next.follows(&first));
        next.position = IVec2::ZERO;
        next.time += Duration::from_millis(1);
        assert!(!next.follows(&first));
    }

    #[test]
    fn set_selection_event_selects_row_and_notifies_window() {
        let (mut window, handle, received) = window_with_list(3);

        window
            .common
            .send_event(handle, WidgetEvent::SetListBoxSelection(Some(1)));
        // Nothing happens until the queue is dispatched.
        assert_eq!(selected_index(&window, handle), None);

        window.dispatch_events(&mut WindowManagerContext::default());

        assert_eq!(selected_index(&window, handle), Some(1));
        assert_eq!(
            *received.borrow(),
            vec![(handle, WidgetEvent::ListBoxSelectionChanged(Some(1)))]
        );
    }

    #[test]
    fn set_selection_event_out_of_bounds_clears_selection() {
        let (mut window, handle, received) = window_with_list(2);

        window
            .common
            .send_event(handle, WidgetEvent::SetListBoxSelection(Some(5)));
        window.dispatch_events(&mut WindowManagerContext::default());

        assert_eq!(selected_index(&window, handle), None);
        assert_eq!(
            *received.borrow(),
            vec![(handle, WidgetEvent::ListBoxSelectionChanged(None))]
        );
    }
}
