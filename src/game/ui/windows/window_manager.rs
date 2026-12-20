use glam::IVec2;

use winit::event::MouseButton;

use crate::{
    engine::{
        input::InputEvent,
        renderer::{RenderContext, RenderTarget},
        storage::{Handle, Storage},
    },
    game::{
        data::Data,
        ui::{
            WidgetResult,
            render::window_renderer::{WindowRenderItems, WindowRenderer},
            windows::{
                actions::WindowManagerAction, window::Window,
                window_manager_context::WindowManagerContext,
            },
        },
    },
};

/// Resolution context for [`WindowBase::layout`]: the named values that `%foo`
/// substitutions in window-base expressions look up.
#[derive(Debug, Clone, Copy)]
pub struct WindowLayoutContext {
    pub screen_dx: i32,
    pub screen_dy: i32,
}

impl WindowLayoutContext {
    pub fn new(size: IVec2) -> Self {
        Self {
            screen_dx: size.x,
            screen_dy: size.y,
        }
    }

    fn lookup(&self, name: &str) -> Option<i32> {
        match name {
            "screen_dx" => Some(self.screen_dx),
            "screen_dy" => Some(self.screen_dy),
            _ => None,
        }
    }
}

/// A window whose widget captured a mouse button, waiting for the release.
#[derive(Debug, Clone, Copy)]
struct MouseCapture {
    window: Handle<Window>,
    button: MouseButton,
}

#[derive(Default)]
pub struct WindowManager {
    window_manager_context: WindowManagerContext,

    /// All windows owned by the manager. Ordering is defined by `z_order`.
    windows: Storage<Window>,

    /// Window handles in bottom-to-top z-order.
    z_order: Vec<Handle<Window>>,

    /// The index of the current modal window in `z_order`, if any.
    modal_window: Option<usize>,

    /// The window whose widget captured a mouse-down, and the button that was
    /// pressed. The matching mouse-up is sent to this window wherever the
    /// pointer is released. Only one button can be captured at a time.
    capture: Option<MouseCapture>,

    /// The current position of the mouse in surface coordinates. None if the
    /// mouse has left the surface.
    mouse_position: Option<IVec2>,

    /// Keep a memory buffer around that we reuse for collecting items to the
    /// rendered.
    window_render_items_cache: WindowRenderItems,
}

impl WindowManager {
    pub const UI_SIZE: IVec2 = IVec2::new(640, 480);

    /// Clear all windows.
    pub fn clear(&mut self) {
        self.windows.clear();
        self.z_order.clear();
        self.modal_window = None;
        self.capture = None;
    }

    /// Push a new window onto the stack. Modal and always-on-top windows go on
    /// top of every other window; other windows go below the always-on-top
    /// windows.
    ///
    /// # Panics
    ///
    /// Panics if the window would be placed above the open modal window, or if
    /// a modal window is pushed while another modal window is open.
    pub fn push(&mut self, window: Window) {
        let is_modal = window.common.modal;
        let is_always_on_top = window.common.always_on_top;

        let insert_index = if is_modal || is_always_on_top {
            // On top of all other windows.
            self.z_order.len()
        } else {
            // Directly below the first always-on-top window.
            self.z_order
                .iter()
                .position(|handle| {
                    self.windows
                        .get(*handle)
                        .is_some_and(|w| w.common.always_on_top)
                })
                .unwrap_or(self.z_order.len())
        };

        if let Some(modal_index) = self.modal_window
            && insert_index > modal_index
        {
            panic!("cannot insert a window above a modal window");
        }

        if is_modal && self.modal_window.is_some() {
            panic!("cannot push a modal window while another modal window exists");
        }

        let window_handle = self.windows.insert(window);
        self.z_order.insert(insert_index, window_handle);

        // Keep the modal index pointing at the same window if this one was
        // inserted below it.
        if let Some(modal_index) = &mut self.modal_window
            && insert_index <= *modal_index
        {
            *modal_index += 1;
        }

        if is_modal {
            self.modal_window = Some(insert_index);
        }

        self.update_hover();
    }

    /// Updates the UI dimensions and re-lays out windows after a framebuffer resize.
    pub fn resize(&mut self, size: glam::UVec2, window_renderer: &mut WindowRenderer) {
        window_renderer.resize(size);
        for (_, window) in self.windows.iter_mut() {
            window.on_resize(size.as_ivec2());
        }
        self.update_hover();
    }

    /// Dispatches input in framebuffer pixel coordinates and reports whether the UI consumed it.
    pub fn input(&mut self, event: &InputEvent) -> bool {
        match *event {
            InputEvent::MouseMove(position) => {
                self.mouse_position = Some(position.as_ivec2());
                self.update_hover();
                self.ui_under_cursor()
            }
            InputEvent::MouseLeave => {
                self.mouse_position = None;
                self.update_hover();
                self.modal_window.is_some()
            }
            InputEvent::MouseDown(button) => self.dispatch_mouse_down(button),
            InputEvent::MouseUp(button) => self.dispatch_mouse_up(button),
            InputEvent::KeyDown(_key) => self.modal_window.is_some(),
            InputEvent::KeyUp(_key) => self.modal_window.is_some(),
            InputEvent::MouseWheel(delta) => self.dispatch_mouse_wheel(delta as i32),
        }
    }

    /// Drains actions emitted during input or update in the order they were posted.
    pub fn take_actions(&mut self) -> Vec<WindowManagerAction> {
        self.window_manager_context.take_actions()
    }

    /// Returns true if the pointer is over a window, or a modal window is
    /// open, so input at the pointer belongs to the UI.
    fn ui_under_cursor(&self) -> bool {
        self.modal_window.is_some()
            || self
                .mouse_position
                .and_then(|mouse| self.top_level_window(mouse))
                .is_some()
    }

    /// Sends a mouse-down to the topmost window under the cursor. While a
    /// modal window is open, only the modal window can receive it and all
    /// mouse-downs are consumed. Every button is passed on; while one button
    /// is captured, presses of any other button are ignored.
    fn dispatch_mouse_down(&mut self, button: MouseButton) -> bool {
        if let Some(capture) = self.capture {
            if capture.button != button {
                // Only one button can be captured at a time; other buttons
                // are ignored until the captured one is released.
                return true;
            }

            // The captured button was pressed again, so its release was never
            // delivered (e.g. focus loss). Cancel the stale capture.
            self.release_capture(None);
        }

        let Some(position) = self.mouse_position else {
            return self.modal_window.is_some();
        };
        let Some(handle) = self.top_level_window(position) else {
            return self.modal_window.is_some();
        };
        let Some(window) = self.windows.get_mut(handle) else {
            return self.modal_window.is_some();
        };

        let local = position - window.common.rect.position;
        let result = window.on_mouse_down(button, local, &mut self.window_manager_context);

        if matches!(result, WidgetResult::Capture) {
            self.capture = Some(MouseCapture {
                window: handle,
                button,
            });
        }

        // TODO: Handle dragging and the remaining capture results.

        /*
        switch (result) {
        case Begin_Window_Drag:
            m_mouse_down_window = window;
            m_mouse_down_mode = Drag_Window;
            m_drag_start_local_x = local_x;
            m_drag_start_local_y = local_y;
            Bring_Window_To_Front(true);
            return true;

        case Capture_Mouse:
        case Capture_Mouse_Alternate:
            m_mouse_down_window = window;
            m_mouse_down_mode = Captured_Mouse;
            Bring_Window_To_Front(true);
            return true;

        case Capture_Mouse_No_Focus:
            m_mouse_down_window = window;
            m_mouse_down_mode = Special_Capture;
            Bring_Window_To_Front(false);
            return true;

        default:
            // Even if no capture/drag state is entered,
            // the click was still consumed by this window.
            return true;
        }
        */

        // The click was consumed by this window even if no widget took it.
        true
    }

    /// Sends a mouse-up to the window that captured the matching mouse-down,
    /// wherever the pointer is. Releases that don't match the capture are
    /// ignored.
    fn dispatch_mouse_up(&mut self, button: MouseButton) -> bool {
        if let Some(capture) = self.capture {
            if capture.button == button {
                self.release_capture(self.mouse_position);
            }
            return true;
        }

        // TODO: Clear transient drag items like the original manager does
        // after mouse-up.
        self.ui_under_cursor()
    }

    /// Sends the release of the captured button at the surface `position`
    /// (`None` if the pointer is off the surface) to the capture window, if
    /// any, and clears the capture.
    fn release_capture(&mut self, position: Option<IVec2>) {
        let Some(capture) = self.capture.take() else {
            return;
        };

        if let Some(window) = self.windows.get_mut(capture.window) {
            let local = position.map(|position| position - window.common.rect.position);
            let _ = window.on_mouse_up(capture.button, local, &mut self.window_manager_context);
        }
    }

    fn dispatch_mouse_wheel(&mut self, delta: i32) -> bool {
        // In Ghidra the wheel goes to the captured window if one exists,
        // otherwise to the hovered window. We do not track either yet, so use
        // the current topmost eligible window under the cursor as a first pass.
        let Some(mouse) = self.mouse_position else {
            return self.modal_window.is_some();
        };

        let Some(window) = self
            .top_level_window(mouse)
            .and_then(|handle| self.windows.get_mut(handle))
        else {
            return self.modal_window.is_some();
        };

        let local = mouse - window.common.rect.position;

        let context = &mut self.window_manager_context;
        let _ = window.on_mouse_wheel(local, delta, context);

        // TODO: Route wheel input to the captured or hovered window once the
        // manager tracks those states explicitly.
        true
    }

    /// Get the top most window at the given `position`. While a modal window
    /// is open, only the modal window is considered.
    fn top_level_window(&self, position: IVec2) -> Option<Handle<Window>> {
        if let Some(index) = self.modal_window {
            let handle = *self.z_order.get(index)?;
            let window = self.windows.get(handle)?;
            return is_input_candidate(window, position).then_some(handle);
        }

        self.z_order.iter().rev().copied().find(|handle| {
            self.windows
                .get(*handle)
                .is_some_and(|window| is_input_candidate(window, position))
        })
    }

    /// Recomputes hover after pointer, layout, or window-stack changes.
    fn update_hover(&mut self) {
        let hovered_window = self
            .mouse_position
            .and_then(|mouse| self.top_level_window(mouse));
        for (handle, window) in self.windows.iter_mut() {
            let position = self
                .mouse_position
                .filter(|_| hovered_window == Some(handle));
            window.update_hover(position.map(|mouse| mouse - window.common.rect.position));
        }
    }

    /// Updates hover and advances windows using elapsed seconds.
    pub fn update(&mut self, delta_time: f32, data: &Data) {
        self.update_hover();
        for handle in self.z_order.iter() {
            if let Some(window) = self.windows.get_mut(*handle) {
                window.update(delta_time, data, &mut self.window_manager_context);
            }
        }
    }

    pub fn render(
        &mut self,
        render_context: &mut RenderContext,
        render_target: &RenderTarget,
        window_renderer: &mut WindowRenderer,
    ) {
        self.window_render_items_cache.clear();

        // Render bottom-to-top so higher windows draw over lower ones.
        for handle in self.z_order.iter() {
            if let Some(window) = self.windows.get_mut(*handle) {
                window.render(&mut self.window_render_items_cache);
            }
        }

        window_renderer.submit_render_items(
            render_context,
            render_target,
            &self.window_render_items_cache,
        );
    }
}

#[inline]
fn is_input_candidate(window: &Window, position: IVec2) -> bool {
    window.common.visible && window.common.enabled && window.hit_test(position)
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use glam::UVec2;

    use super::*;
    use crate::game::ui::{
        Rect,
        render::window_renderer::WindowRenderItems,
        widgets::{
            text_button::TextButtonBehavior,
            widget::{Widget, WidgetBehavior, WidgetCommon},
            widget_event::{WidgetContext, WidgetEvent},
        },
        windows::window::{DefaultWindowBehavior, WindowCommon},
    };

    /// Mouse calls received by a [`RecordingBehavior`].
    #[derive(Debug, PartialEq)]
    enum Call {
        Down(MouseButton),
        Up(MouseButton),
        Leave,
    }

    /// A widget that captures every press and records the mouse calls it
    /// receives.
    struct RecordingBehavior(Rc<RefCell<Vec<Call>>>);

    impl WidgetBehavior for RecordingBehavior {
        fn on_mouse_down(
            &mut self,
            _widget: &mut WidgetCommon,
            button: MouseButton,
            _position: IVec2,
            _context: &mut WidgetContext<'_>,
        ) -> WidgetResult {
            self.0.borrow_mut().push(Call::Down(button));
            WidgetResult::Capture
        }

        fn on_mouse_up(
            &mut self,
            _widget: &mut WidgetCommon,
            button: MouseButton,
            _position: IVec2,
            _context: &mut WidgetContext<'_>,
        ) -> WidgetResult {
            self.0.borrow_mut().push(Call::Up(button));
            WidgetResult::Handled
        }

        fn on_mouse_leave(&mut self, _widget: &mut WidgetCommon) {
            self.0.borrow_mut().push(Call::Leave);
        }

        fn render(&mut self, _widget: &mut WidgetCommon, _items: &mut WindowRenderItems) {}
    }

    /// Creates a manager with one window holding a [`RecordingBehavior`] at
    /// [`BUTTON_RECT`], and returns the calls it records.
    fn manager_with_recorder() -> (WindowManager, Rc<RefCell<Vec<Call>>>) {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let mut common = WindowCommon::new(Rect::from_size(IVec2::splat(100)));
        common.push_widget(Widget::new(
            BUTTON_RECT,
            RecordingBehavior(Rc::clone(&calls)),
        ));

        let mut manager = WindowManager::default();
        manager.push(Window::new(common, DefaultWindowBehavior));
        (manager, calls)
    }

    fn mouse(manager: &mut WindowManager, down: bool, button: MouseButton) {
        manager.input(&if down {
            InputEvent::MouseDown(button)
        } else {
            InputEvent::MouseUp(button)
        });
    }

    /// Window-local rect of the test button.
    const BUTTON_RECT: Rect = Rect {
        position: IVec2::new(10, 10),
        size: IVec2::new(50, 20),
    };

    /// Creates a window at `rect` holding a single button that posts
    /// [`WindowManagerAction::Quit`] when clicked.
    fn window_with_button(rect: Rect) -> Window {
        let mut common = WindowCommon::new(rect);
        common.push_widget(Widget::new(
            BUTTON_RECT,
            TextButtonBehavior {
                action: Some(WindowManagerAction::Quit),
                ..Default::default()
            },
        ));
        Window::new(common, DefaultWindowBehavior)
    }

    /// Returns the pressed state of the button in the window at `z_index`.
    fn button_pressed(manager: &WindowManager, z_index: usize) -> bool {
        let window = manager.windows.get(manager.z_order[z_index]).unwrap();
        let handle = window.common.z_order[0];
        window
            .common
            .widgets
            .get(handle)
            .and_then(|widget| widget.behavior::<TextButtonBehavior>())
            .unwrap()
            .is_pressed
    }

    fn move_to(manager: &mut WindowManager, x: u32, y: u32) {
        manager.input(&InputEvent::MouseMove(UVec2::new(x, y)));
    }

    fn press(manager: &mut WindowManager) {
        mouse(manager, true, MouseButton::Left);
    }

    fn release(manager: &mut WindowManager) {
        mouse(manager, false, MouseButton::Left);
    }

    fn clicked(manager: &mut WindowManager) -> bool {
        manager
            .take_actions()
            .iter()
            .any(|action| matches!(action, WindowManagerAction::Quit))
    }

    #[test]
    fn update_emits_queued_actions_once_in_order_without_input() {
        struct ActionEmitter;

        impl WidgetBehavior for ActionEmitter {
            fn on_event(
                &mut self,
                _widget: &mut WidgetCommon,
                _event: &WidgetEvent,
                context: &mut WidgetContext<'_>,
            ) {
                context.post_action(WindowManagerAction::ShowMissionHr);
                context.post_action(WindowManagerAction::ShowMissionPlanning);
            }

            fn render(&mut self, _: &mut WidgetCommon, _: &mut WindowRenderItems) {}
        }

        let mut common = WindowCommon::new(Rect::from_size(IVec2::splat(100)));
        let widget = common.push_widget(Widget::new(BUTTON_RECT, ActionEmitter));
        common.send_event(widget, WidgetEvent::Clicked);
        let mut manager = WindowManager::default();
        manager.push(Window::new(common, DefaultWindowBehavior));

        manager.update(0.0, &Data::default());
        assert!(matches!(
            manager.take_actions().as_slice(),
            [
                WindowManagerAction::ShowMissionHr,
                WindowManagerAction::ShowMissionPlanning
            ]
        ));
        assert!(manager.take_actions().is_empty());
    }

    #[test]
    fn release_on_button_clicks() {
        let mut manager = WindowManager::default();
        manager.push(window_with_button(Rect::new(
            IVec2::new(100, 50),
            IVec2::splat(100),
        )));

        move_to(&mut manager, 120, 65);
        press(&mut manager);
        assert!(button_pressed(&manager, 0));
        release(&mut manager);

        assert!(clicked(&mut manager));
        assert!(!button_pressed(&manager, 0));
        assert!(manager.capture.is_none());
    }

    #[test]
    fn release_off_button_in_same_window_cancels_click() {
        let mut manager = WindowManager::default();
        manager.push(window_with_button(Rect::from_size(IVec2::splat(100))));

        move_to(&mut manager, 20, 15);
        press(&mut manager);
        move_to(&mut manager, 80, 80);
        release(&mut manager);

        assert!(!clicked(&mut manager));
        assert!(!button_pressed(&manager, 0));
    }

    #[test]
    fn release_over_other_window_cancels_click_and_capture() {
        let mut manager = WindowManager::default();
        manager.push(window_with_button(Rect::from_size(IVec2::splat(100))));
        manager.push(window_with_button(Rect::new(
            IVec2::new(200, 0),
            IVec2::splat(100),
        )));

        move_to(&mut manager, 20, 15);
        press(&mut manager);
        // Release over the second window's button.
        move_to(&mut manager, 220, 15);
        release(&mut manager);

        assert!(!clicked(&mut manager));
        assert!(!button_pressed(&manager, 0));
        assert!(!button_pressed(&manager, 1));

        // A later release over the first button, without a press, must not
        // click it through a stale capture.
        move_to(&mut manager, 20, 15);
        release(&mut manager);
        assert!(!clicked(&mut manager));
    }

    #[test]
    fn release_off_surface_cancels_click() {
        let mut manager = WindowManager::default();
        manager.push(window_with_button(Rect::from_size(IVec2::splat(100))));

        move_to(&mut manager, 20, 15);
        press(&mut manager);
        manager.input(&InputEvent::MouseLeave);
        release(&mut manager);

        assert!(!clicked(&mut manager));
        assert!(!button_pressed(&manager, 0));
        assert!(manager.capture.is_none());
    }

    #[test]
    fn other_button_is_ignored_while_one_is_captured() {
        use MouseButton::{Left, Right};

        let (mut manager, calls) = manager_with_recorder();
        move_to(&mut manager, 20, 15);

        mouse(&mut manager, true, Left);
        mouse(&mut manager, true, Right);
        mouse(&mut manager, false, Right);
        mouse(&mut manager, false, Left);

        assert_eq!(
            *calls.borrow(),
            [Call::Down(MouseButton::Left), Call::Up(MouseButton::Left)]
        );
        assert!(manager.capture.is_none());
    }

    #[test]
    fn right_button_captures_like_left() {
        use MouseButton::Right;

        let (mut manager, calls) = manager_with_recorder();
        move_to(&mut manager, 20, 15);
        mouse(&mut manager, true, Right);
        // Releasing off the widget cancels instead of activating.
        move_to(&mut manager, 80, 80);
        mouse(&mut manager, false, Right);

        assert_eq!(
            *calls.borrow(),
            [Call::Down(MouseButton::Right), Call::Leave]
        );
        assert!(manager.capture.is_none());
    }

    #[test]
    fn repeated_press_cancels_stale_capture() {
        use MouseButton::Left;

        let (mut manager, calls) = manager_with_recorder();
        move_to(&mut manager, 20, 15);
        // The first release is lost, e.g. because the window lost focus.
        mouse(&mut manager, true, Left);
        mouse(&mut manager, true, Left);
        mouse(&mut manager, false, Left);

        assert_eq!(
            *calls.borrow(),
            [
                Call::Down(MouseButton::Left),
                Call::Leave,
                Call::Down(MouseButton::Left),
                Call::Up(MouseButton::Left),
            ]
        );
    }

    #[test]
    fn right_button_does_not_click_text_button() {
        let mut manager = WindowManager::default();
        manager.push(window_with_button(Rect::from_size(IVec2::splat(100))));

        move_to(&mut manager, 20, 15);
        mouse(&mut manager, true, MouseButton::Right);
        assert!(!button_pressed(&manager, 0));
        mouse(&mut manager, false, MouseButton::Right);

        assert!(!clicked(&mut manager));
        assert!(manager.capture.is_none());
    }

    #[test]
    fn every_button_reaches_widgets_and_can_capture() {
        use MouseButton::{Left, Middle};

        let (mut manager, calls) = manager_with_recorder();
        move_to(&mut manager, 20, 15);

        mouse(&mut manager, true, Middle);
        // Left is ignored while the middle button holds the capture.
        mouse(&mut manager, true, Left);
        mouse(&mut manager, false, Left);
        mouse(&mut manager, false, Middle);

        assert_eq!(*calls.borrow(), [Call::Down(Middle), Call::Up(Middle)]);
        assert!(manager.capture.is_none());
    }
}
