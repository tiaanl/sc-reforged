use std::sync::Arc;

use glam::IVec2;

use winit::event::MouseButton;

use crate::{
    engine::{
        assets::AssetError,
        input::{InputEvent, KeyCode},
        renderer::{RenderContext, RenderTarget},
        storage::{Handle, Storage},
    },
    game::{
        config::window_base::WindowBase,
        data::{campaign::Campaign, team_manager::TeamManager},
        globals,
        ui::{
            WidgetResult,
            dragable::{Dragable, DropRequest},
            rect::Rect,
            render::window_renderer::{WindowRenderItems, WindowRenderer},
            ui_viewport::{UiViewport, WindowLayoutMode},
            windows::{
                actions::WindowManagerAction,
                window::{Window, WindowBehavior, WindowCommon},
                window_manager_context::WindowManagerContext,
            },
        },
    },
};

/// Read-only game data available to windows during a frame.
pub struct WindowUpdateContext<'a> {
    pub team_manager: &'a TeamManager,
    pub campaign: Option<&'a Campaign>,
}

/// Logical dimensions available to window layout expressions.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowLayoutContext {
    pub screen_size: IVec2,
}

impl WindowLayoutContext {
    /// Creates a context for the current logical canvas.
    pub fn new(screen_size: IVec2) -> Self {
        Self { screen_size }
    }

    /// Resolves a screen dimension used by a window base.
    pub fn resolve(&self, name: &str) -> Option<i32> {
        if name.eq_ignore_ascii_case("screen_dx") {
            return Some(self.screen_size.x);
        }

        if name.eq_ignore_ascii_case("screen_dy") {
            return Some(self.screen_size.y);
        }

        None
    }
}

/// Minimum pointer travel in framebuffer pixels before a payload starts moving.
const DRAG_THRESHOLD: i32 = 4;

/// A mouse interaction waiting for the initiating button to be released.
enum MouseInteraction {
    /// Route the release to the window that captured the press.
    Capture {
        window: Handle<Window>,
        button: MouseButton,
    },
    /// Keep the source captured until the pointer crosses the drag threshold.
    PendingDrag {
        window: Handle<Window>,
        button: MouseButton,
        origin: IVec2,
        preview_rect: Rect,
        payload: Box<dyn Dragable>,
    },
    /// Offer the payload to the widget under the pointer on release.
    Drag {
        button: MouseButton,
        payload: Box<dyn Dragable>,
        /// Bounds relative to the pointer at mouse-down, in logical UI units.
        preview_rect: Rect,
    },
}

impl MouseInteraction {
    /// Returns the button that started the capture or drag.
    fn button(&self) -> MouseButton {
        match self {
            Self::Capture { button, .. }
            | Self::PendingDrag { button, .. }
            | Self::Drag { button, .. } => *button,
        }
    }
}

#[derive(Default)]
pub struct WindowManager {
    /// Defines the logical UI size and maps UI coordinates to and from framebuffer pixels.
    viewport: UiViewport,

    /// The layout mode used to position and size the windows.
    layout_mode: WindowLayoutMode,

    window_manager_context: WindowManagerContext,

    /// All windows owned by the manager. Ordering is defined by `z_order`.
    windows: Storage<Window>,

    /// Window handles in bottom-to-top z-order.
    z_order: Vec<Handle<Window>>,

    /// The index of the current modal window in `z_order`, if any.
    modal_window: Option<usize>,

    /// Only one button can own a capture or drag at a time.
    mouse_interaction: Option<MouseInteraction>,

    /// The current position of the mouse in surface coordinates. None if the
    /// mouse has left the surface.
    mouse_position: Option<IVec2>,

    /// Draw items collected for each frame, reusing the same buffer.
    window_render_items_cache: WindowRenderItems,
}

impl WindowManager {
    /// Initializes layout before the first window is created.
    pub fn new(surface_size: IVec2, layout_mode: WindowLayoutMode) -> Self {
        Self {
            viewport: UiViewport::new(surface_size, layout_mode, 2.0),
            layout_mode,
            ..Self::default()
        }
    }

    /// Returns the logical screen dimensions for window factories.
    pub fn layout_context(&self) -> WindowLayoutContext {
        WindowLayoutContext::new(self.viewport.logical_size)
    }

    /// Clears all windows and cancels any active capture or drag.
    pub fn clear(&mut self) {
        self.windows.clear();
        self.z_order.clear();
        self.modal_window = None;
        self.mouse_interaction = None;
    }

    /// Pushes modal and always-on-top windows above all other windows.
    /// Other windows go below the always-on-top windows.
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

    /// Builds a window in the current layout and adds it to the stack.
    pub fn create_window<B: WindowBehavior + 'static>(
        &mut self,
        mut factory: impl FnMut(&mut WindowCommon, &WindowLayoutContext) -> Result<B, AssetError>,
    ) -> Result<(), AssetError> {
        let mut common = WindowCommon::new(Rect::default());

        let behavior = Box::new(factory(&mut common, &self.layout_context())?);

        self.push(Window { common, behavior });

        Ok(())
    }

    /// Resolves the window base and its widgets against the same logical canvas.
    pub fn create_window_with_base<B: WindowBehavior + 'static>(
        &mut self,
        base_name: &str,
        mut factory: impl FnMut(
            &WindowBase,
            &mut WindowCommon,
            &WindowLayoutContext,
        ) -> Result<B, AssetError>,
    ) -> Result<(), AssetError> {
        let window_base = globals::window_bases().get(base_name)?;

        let context = self.layout_context();
        let mut common = WindowCommon::new(window_base.resolve_layout_rect(&context));
        common.set_window_base(Arc::clone(&window_base), &context)?;

        let behavior = Box::new(factory(&window_base, &mut common, &context)?);

        self.push(Window { common, behavior });

        Ok(())
    }

    /// Changes the canvas layout on the current surface.
    pub fn set_layout_mode(&mut self, mode: WindowLayoutMode) {
        self.layout_mode = mode;
        self.resize(self.viewport.surface_size);
    }

    /// Returns the number of framebuffer pixels per logical UI unit.
    pub fn scale(&self) -> f32 {
        self.viewport.scale
    }

    /// Applies a positive, finite UI scale to the current surface.
    pub fn set_scale(&mut self, scale: f32) {
        self.update_viewport(self.viewport.surface_size, scale);
    }

    /// Preserves the UI scale when the framebuffer changes size.
    pub fn resize(&mut self, size: IVec2) {
        self.update_viewport(size, self.viewport.scale);
    }

    /// Repositions the canvas and rebuilds windows only when their logical size changes.
    fn update_viewport(&mut self, size: IVec2, scale: f32) {
        let previous_size = self.viewport.logical_size;
        self.viewport = UiViewport::new(size, self.layout_mode, scale);
        if self.viewport.logical_size != previous_size {
            for (_, window) in self.windows.iter_mut() {
                window.on_resize(self.viewport.logical_size);
            }
        }

        self.update_hover();
    }

    /// Dispatches input in framebuffer pixel coordinates and reports whether the UI consumed it.
    pub fn input(&mut self, event: &InputEvent) -> bool {
        match *event {
            InputEvent::FocusLost => {
                self.release_interaction(None);
                self.mouse_position = None;
                self.update_hover();
                // The world also needs to clear its held keys and buttons.
                false
            }
            InputEvent::MouseMove(position) => {
                let position = position.as_ivec2();
                self.mouse_position = Some(position);
                self.try_start_drag(position);
                self.update_hover();
                self.has_drag_payload() || self.ui_under_cursor()
            }
            InputEvent::MouseLeave => {
                self.mouse_position = None;
                self.update_hover();
                self.modal_window.is_some()
            }
            InputEvent::MouseDown(button) => self.dispatch_mouse_down(button),
            InputEvent::MouseUp(button) => self.dispatch_mouse_up(button),
            InputEvent::KeyDown(KeyCode::Escape) if self.has_drag_payload() => {
                self.release_interaction(None);
                true
            }
            InputEvent::KeyDown(_) | InputEvent::KeyUp(_) => self.modal_window.is_some(),
            InputEvent::MouseWheel(delta) => {
                self.has_drag_payload() || self.dispatch_mouse_wheel(delta as i32)
            }
        }
    }

    /// Pending and active drags both own pointer input and can be cancelled.
    fn has_drag_payload(&self) -> bool {
        matches!(
            self.mouse_interaction,
            Some(MouseInteraction::PendingDrag { .. } | MouseInteraction::Drag { .. })
        )
    }

    /// Cancel the source click once the pointer has moved far enough to drag.
    fn try_start_drag(&mut self, position: IVec2) {
        let Some(MouseInteraction::PendingDrag { origin, .. }) = &self.mouse_interaction else {
            return;
        };
        // Bound each component before squaring to avoid overflow on large pointer jumps.
        let limit = IVec2::splat(DRAG_THRESHOLD);
        let delta = position.saturating_sub(*origin).clamp(-limit, limit);
        if delta.length_squared() < DRAG_THRESHOLD.pow(2) {
            return;
        }

        if let Some(MouseInteraction::PendingDrag {
            window,
            button,
            preview_rect,
            payload,
            ..
        }) = self.mouse_interaction.take()
        {
            if let Some(source) = self.windows.get_mut(window) {
                source.on_mouse_up(button, None, &mut self.window_manager_context);
            }
            self.mouse_interaction = Some(MouseInteraction::Drag {
                button,
                preview_rect,
                payload,
            });
        }
    }

    /// Drains actions emitted during input or update in the order they were posted.
    pub fn take_actions(&mut self) -> Vec<WindowManagerAction> {
        self.window_manager_context.take_actions()
    }

    /// Maps the last surface position through the current viewport, excluding the margins.
    fn ui_mouse_position(&self) -> Option<IVec2> {
        let surface = self.mouse_position?;
        if !Rect::from_size(self.viewport.surface_size).contains(surface) {
            return None;
        }
        let position = self.viewport.surface_to_ui(surface.as_vec2());
        Rect::from_size(self.viewport.logical_size)
            .contains(position)
            .then_some(position)
    }

    /// Returns true if the pointer is over a window, or a modal window is
    /// open, so input at the pointer belongs to the UI.
    fn ui_under_cursor(&self) -> bool {
        self.modal_window.is_some()
            || self
                .ui_mouse_position()
                .and_then(|mouse| self.top_level_window(mouse))
                .is_some()
    }

    /// Sends a press to the topmost eligible window. A modal window consumes
    /// all presses. During a capture or drag, presses of other buttons are
    /// ignored and a repeated press cancels the stale interaction first.
    fn dispatch_mouse_down(&mut self, button: MouseButton) -> bool {
        if let Some(ref interaction) = self.mouse_interaction {
            if interaction.button() != button {
                return true;
            }

            // The previous release was never delivered.
            self.release_interaction(None);
        }

        let Some((surface_position, position)) = self.mouse_position.zip(self.ui_mouse_position())
        else {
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

        self.mouse_interaction = match result {
            WidgetResult::Capture => Some(MouseInteraction::Capture {
                window: handle,
                button,
            }),

            WidgetResult::CaptureWithPayload {
                payload,
                preview_rect,
            } => Some(MouseInteraction::PendingDrag {
                window: handle,
                button,
                origin: surface_position,
                preview_rect,
                payload,
            }),

            WidgetResult::Ignored | WidgetResult::Handled => None,
        };

        // The click was consumed by this window even if no widget took it.
        true
    }

    /// Consumes releases during a capture or drag. Only the initiating
    /// button's release ends the interaction.
    fn dispatch_mouse_up(&mut self, button: MouseButton) -> bool {
        if let Some(ref interaction) = self.mouse_interaction {
            if interaction.button() == button {
                self.release_interaction(self.ui_mouse_position());
            }

            return true;
        }

        self.ui_under_cursor()
    }

    /// Routes a captured release to the original window or a drop to the
    /// window at the logical position. Passing `None` cancels either interaction.
    fn release_interaction(&mut self, position: Option<IVec2>) {
        let Some(interaction) = self.mouse_interaction.take() else {
            return;
        };

        match interaction {
            MouseInteraction::Capture { window, button }
            | MouseInteraction::PendingDrag { window, button, .. } => {
                if let Some(window) = self.windows.get_mut(window) {
                    let local = position.map(|p| p - window.common.rect.position);

                    window.on_mouse_up(button, local, &mut self.window_manager_context);
                }
            }

            MouseInteraction::Drag { payload, .. } => {
                let Some(position) = position else {
                    return;
                };

                let Some(handle) = self.top_level_window(position) else {
                    return;
                };

                let Some(window) = self.windows.get_mut(handle) else {
                    return;
                };

                let local = position - window.common.rect.position;
                let mut request = DropRequest::new(local, payload);

                window.on_drop(&mut request, &mut self.window_manager_context);
            }
        }
    }

    /// Sends wheel input to the window under the pointer when no drag is active.
    fn dispatch_mouse_wheel(&mut self, delta: i32) -> bool {
        let Some(mouse) = self.ui_mouse_position() else {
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

        true
    }

    /// Finds the topmost visible, enabled window at the logical position.
    /// While a modal window is open, only that window is considered.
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
        let mouse = self.ui_mouse_position();
        let hovered_window = mouse.and_then(|mouse| self.top_level_window(mouse));
        for (handle, window) in self.windows.iter_mut() {
            let position = mouse.filter(|_| hovered_window == Some(handle));
            window.update_hover(position.map(|mouse| mouse - window.common.rect.position));
        }
    }

    /// Updates hover and advances windows using elapsed seconds.
    pub fn update(&mut self, delta_time: f32, context: &WindowUpdateContext<'_>) {
        self.update_hover();
        for handle in self.z_order.iter() {
            if let Some(window) = self.windows.get_mut(*handle) {
                window.update(delta_time, context, &mut self.window_manager_context);
            }
        }
    }

    /// Draws windows in stacking order, starting with the bottom window.
    pub fn render(
        &mut self,
        render_context: &mut RenderContext,
        render_target: &RenderTarget,
        window_renderer: &mut WindowRenderer,
    ) {
        let mouse = self.ui_mouse_position();
        let render_items = &mut self.window_render_items_cache;
        render_items.clear();
        render_items.push_clip_rect(Rect::from_size(self.viewport.logical_size));

        // Render bottom-to-top so higher windows draw over lower ones.
        for handle in self.z_order.iter() {
            if let Some(window) = self.windows.get_mut(*handle) {
                window.render(render_items);
            }
        }

        if let Some(MouseInteraction::Drag {
            ref payload,
            preview_rect,
            ..
        }) = self.mouse_interaction
            && let Some(mouse) = mouse
        {
            payload.render(preview_rect.offset(mouse), render_items);
        }

        render_items.pop_clip_rect();
        window_renderer.submit_render_items(
            render_context,
            render_target,
            render_items,
            &self.viewport,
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
        rect::Rect,
        render::window_renderer::WindowRenderItems,
        widgets::{
            list_box::{ListBoxItem, ListBoxWidget},
            text_button::TextButtonBehavior,
            widget::{Widget, WidgetBehavior, WidgetCommon},
            widget_event::WidgetContext,
        },
        windows::window::{DefaultWindowBehavior, WindowCommon},
    };

    /// Mouse calls received by a [`RecordingBehavior`].
    #[derive(Debug, PartialEq)]
    enum Call {
        Down(MouseButton),
        Up(MouseButton),
        Wheel(i32),
        Leave,
        Drop(MouseButton, IVec2),
    }

    /// Carries the initiating button so the receiver can verify the payload.
    #[derive(Debug)]
    struct TestPayload(MouseButton);

    impl Dragable for TestPayload {
        fn measure(&self) -> IVec2 {
            IVec2::new(16, 8)
        }

        fn render(&self, _: Rect, _: &mut WindowRenderItems) {}
    }

    struct DragSource;

    impl WidgetBehavior for DragSource {
        /// Offers a drag payload on any button press.
        fn on_mouse_down(
            &mut self,
            _widget: &mut WidgetCommon,
            button: MouseButton,
            _position: IVec2,
            _context: &mut WidgetContext<'_>,
        ) -> WidgetResult {
            let payload = TestPayload(button);
            let size = payload.measure();
            WidgetResult::CaptureWithPayload {
                payload: Box::new(payload),
                preview_rect: Rect::new(-size / 2, size),
            }
        }

        fn render(&mut self, _widget: &mut WidgetCommon, _items: &mut WindowRenderItems) {}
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

        /// Records scrolls that reach the widget.
        fn on_mouse_wheel(
            &mut self,
            _widget: &mut WidgetCommon,
            wheel_steps: i32,
            _context: &mut WidgetContext<'_>,
        ) -> WidgetResult {
            self.0.borrow_mut().push(Call::Wheel(wheel_steps));
            WidgetResult::Handled
        }

        /// Records the accepted payload and the receiving window's local position.
        fn on_drop(
            &mut self,
            _widget: &mut WidgetCommon,
            request: &mut DropRequest,
            _context: &mut WidgetContext<'_>,
        ) {
            let payload = request.take::<TestPayload>().unwrap();
            self.0
                .borrow_mut()
                .push(Call::Drop(payload.0, request.position));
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

    /// Starts a drag in a separate window to the right of the origin.
    fn start_drag(manager: &mut WindowManager) {
        let mut common = WindowCommon::new(Rect::new(IVec2::new(200, 0), IVec2::splat(100)));
        common.push_widget(Widget::new(BUTTON_RECT, DragSource));
        manager.push(Window::new(common, DefaultWindowBehavior));
        move_to(manager, 220, 15);
        press(manager);
        move_to(manager, 224, 15);
        assert!(matches!(
            manager.mouse_interaction,
            Some(MouseInteraction::Drag { .. })
        ));
    }

    /// Sends a press or release of the given button.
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

    /// Checks whether a test button posted its click action.
    fn clicked(manager: &mut WindowManager) -> bool {
        manager
            .take_actions()
            .iter()
            .any(|action| matches!(action, WindowManagerAction::Quit))
    }

    /// A fixed window accepts clicks at its centered position before any resize event.
    #[test]
    fn initial_viewport_positions_windows_and_input_together() {
        let mut manager = WindowManager::new(IVec2::new(1600, 900), WindowLayoutMode::Fixed);
        manager
            .create_window(|common, context| {
                assert_eq!(context.resolve("screen_dx"), Some(640));
                assert_eq!(context.resolve("screen_dy"), Some(480));
                common.rect = Rect::from_size(context.screen_size);
                common.push_widget(Widget::new(
                    BUTTON_RECT,
                    TextButtonBehavior {
                        action: Some(WindowManagerAction::Quit),
                        ..Default::default()
                    },
                ));
                Ok(DefaultWindowBehavior)
            })
            .unwrap();
        assert!(!manager.input(&InputEvent::MouseMove(UVec2::new(479, 225))));
        move_to(&mut manager, 500, 225);
        press(&mut manager);
        release(&mut manager);
        assert!(clicked(&mut manager));
    }

    /// Zoom remaps the stationary cursor and survives mode and surface changes.
    #[test]
    fn zoom_updates_pointer_and_dynamic_layout() {
        let mut manager = WindowManager::new(IVec2::new(1280, 960), WindowLayoutMode::Fixed);
        manager.push(window_with_button(Rect::from_size(IVec2::splat(100))));
        move_to(&mut manager, 40, 30);
        assert_eq!(manager.ui_mouse_position(), None);
        manager.set_scale(2.0);
        press(&mut manager);
        release(&mut manager);
        assert!(clicked(&mut manager));
        manager.set_layout_mode(WindowLayoutMode::Dynamic);
        manager.resize(IVec2::new(1600, 900));
        assert_eq!(manager.layout_context().screen_size, IVec2::new(800, 450));
    }

    /// A stationary cursor follows the current viewport even during capture.
    #[test]
    fn resizing_and_switching_modes_remap_the_last_pointer_position() {
        let mut manager = WindowManager::default();
        manager.push(window_with_button(Rect::from_size(IVec2::splat(100))));
        move_to(&mut manager, 20, 15);
        press(&mut manager);
        manager.resize(IVec2::new(800, 600));
        assert_eq!(manager.layout_context().screen_size, UiViewport::FIXED_SIZE);
        release(&mut manager);
        assert!(!clicked(&mut manager));

        manager.set_layout_mode(WindowLayoutMode::Dynamic);
        assert_eq!(manager.layout_context().screen_size, IVec2::new(800, 600));
        press(&mut manager);
        release(&mut manager);
        assert!(clicked(&mut manager));
        manager.resize(IVec2::new(1280, 720));
        assert_eq!(manager.layout_context().screen_size, IVec2::new(1280, 720));
    }

    /// Exercises click handling with and without a pending drag.
    struct ClickRow {
        draggable: bool,
    }

    impl ListBoxItem for ClickRow {
        fn desired_size(&self) -> IVec2 {
            IVec2::new(40, 15)
        }

        fn render(&self, _: Rect, _: bool, _: &mut WindowRenderItems) {}

        fn payload_factory(&self) -> Option<Box<dyn Dragable>> {
            if self.draggable {
                Some(Box::new(TestPayload(MouseButton::Left)))
            } else {
                None
            }
        }
    }

    /// Create a list that reports double-clicks and fails on unexpected drops.
    fn manager_with_list(draggable: bool) -> WindowManager {
        let mut list = ListBoxWidget::vertical();
        list.add_item(ClickRow { draggable });
        list.on_item_double_click = Some(Box::new(|index, context| {
            assert_eq!(index, 0);
            context.post_action(WindowManagerAction::Quit);
        }));
        list.on_item_drop = Some(Box::new(|_, _, _| panic!("unexpected drop")));
        let mut common = WindowCommon::new(Rect::from_size(IVec2::splat(100)));
        common.push_widget(Widget::new(BUTTON_RECT, list));
        let mut manager = WindowManager::default();
        manager.push(Window::new(common, DefaultWindowBehavior));
        move_to(&mut manager, 20, 15);
        manager
    }

    /// A partially clipped row keeps its original grab point and full list width.
    #[test]
    fn list_drag_preserves_scrolled_row_bounds() {
        let mut list = ListBoxWidget::vertical();
        for _ in 0..3 {
            list.add_item(ClickRow { draggable: true });
        }
        let mut common = WindowCommon::new(Rect::new(IVec2::new(30, 20), IVec2::splat(100)));
        common.push_widget(Widget::new(BUTTON_RECT, list));
        let mut manager = WindowManager::default();
        manager.push(Window::new(common, DefaultWindowBehavior));

        // Scrolling 45 pixels of rows to the bottom of a 20-pixel list
        // puts the second row at (40, 20), ten pixels above the list.
        move_to(&mut manager, 81, 32);
        manager.input(&InputEvent::MouseWheel(-1.0));
        press(&mut manager);
        move_to(&mut manager, 88, 36);
        let Some(MouseInteraction::Drag { preview_rect, .. }) = manager.mouse_interaction else {
            panic!("expected an active row drag");
        };
        assert_eq!(preview_rect.position, IVec2::new(-41, -12));
        assert_eq!(preview_rect.size, IVec2::new(50, 15));
        assert_eq!(
            preview_rect.offset(IVec2::new(88, 36)).position,
            IVec2::new(47, 24)
        );
    }

    /// Slight movement should still allow double-clicks with or without a payload.
    #[test]
    fn list_double_click_fires_once_on_second_release() {
        for draggable in [false, true] {
            let mut manager = manager_with_list(draggable);
            press(&mut manager);
            move_to(&mut manager, 23, 15);
            release(&mut manager);
            press(&mut manager);
            assert!(!clicked(&mut manager));
            release(&mut manager);
            assert_eq!(manager.take_actions().len(), 1);
            press(&mut manager);
            release(&mut manager);
            assert!(!clicked(&mut manager));
        }
    }

    /// Escape clears the click sequence both before and after the threshold.
    #[test]
    fn cancelling_list_drag_breaks_double_click_sequence() {
        for distance in [3, 4] {
            let mut manager = manager_with_list(true);
            press(&mut manager);
            release(&mut manager);
            press(&mut manager);
            move_to(&mut manager, 20 + distance, 15);
            assert_eq!(
                matches!(
                    manager.mouse_interaction,
                    Some(MouseInteraction::Drag { .. })
                ),
                distance == 4
            );
            assert!(manager.input(&InputEvent::KeyDown(KeyCode::Escape)));
            release(&mut manager);
            press(&mut manager);
            release(&mut manager);
            assert!(!clicked(&mut manager));
        }
    }

    #[test]
    fn drag_across_windows_drops_once_at_local_position() {
        let (mut manager, calls) = manager_with_recorder();
        let target = manager.z_order[0];
        manager
            .windows
            .get_mut(target)
            .unwrap()
            .common
            .rect
            .position = IVec2::new(50, 100);
        start_drag(&mut manager);

        move_to(&mut manager, 70, 115);
        mouse(&mut manager, false, MouseButton::Right);
        assert!(calls.borrow().is_empty());
        release(&mut manager);
        release(&mut manager);

        assert_eq!(
            *calls.borrow(),
            [Call::Drop(MouseButton::Left, IVec2::new(20, 15))]
        );
        assert!(manager.mouse_interaction.is_none());
    }

    #[test]
    fn rejected_drop_ends_drag_without_clicking_button() {
        let mut manager = WindowManager::default();
        manager.push(window_with_button(Rect::from_size(IVec2::splat(100))));
        start_drag(&mut manager);

        move_to(&mut manager, 20, 15);
        release(&mut manager);

        assert!(manager.mouse_interaction.is_none());
        assert!(!clicked(&mut manager));
    }

    #[test]
    fn drag_consumes_movement_between_windows_and_wheel_input() {
        let (mut manager, calls) = manager_with_recorder();
        let between_windows = InputEvent::MouseMove(UVec2::new(150, 15));
        let wheel = InputEvent::MouseWheel(1.0);
        assert!(!manager.input(&between_windows));
        assert!(!manager.input(&wheel));

        start_drag(&mut manager);
        assert!(manager.input(&between_windows));
        assert!(manager.input(&wheel));
        manager.input(&InputEvent::MouseLeave);
        move_to(&mut manager, 20, 15);
        assert!(manager.input(&wheel));
        assert!(calls.borrow().is_empty());

        release(&mut manager);
        assert!(manager.input(&wheel));
        assert_eq!(
            *calls.borrow(),
            [
                Call::Drop(MouseButton::Left, IVec2::new(20, 15)),
                Call::Wheel(1)
            ]
        );
    }

    #[test]
    fn escape_cancels_drag_without_dropping_on_hovered_widget() {
        let (mut manager, calls) = manager_with_recorder();
        let escape = InputEvent::KeyDown(KeyCode::Escape);
        start_drag(&mut manager);
        move_to(&mut manager, 20, 15);

        assert!(manager.input(&escape));
        assert!(manager.mouse_interaction.is_none());
        release(&mut manager);
        assert!(calls.borrow().is_empty());
        assert!(!manager.input(&escape));
    }

    #[test]
    fn focus_loss_cancels_drag_and_reaches_the_world() {
        let (mut manager, calls) = manager_with_recorder();
        start_drag(&mut manager);
        move_to(&mut manager, 20, 15);

        assert!(!manager.input(&InputEvent::FocusLost));
        assert!(manager.mouse_interaction.is_none());
        assert!(manager.mouse_position.is_none());
        move_to(&mut manager, 20, 15);
        release(&mut manager);
        assert!(calls.borrow().is_empty());
    }

    #[test]
    fn focus_loss_cancels_capture_without_activating_the_widget() {
        let (mut manager, calls) = manager_with_recorder();
        move_to(&mut manager, 20, 15);
        press(&mut manager);
        manager.input(&InputEvent::FocusLost);
        assert!(manager.mouse_interaction.is_none());
        assert_eq!(
            *calls.borrow(),
            [Call::Down(MouseButton::Left), Call::Leave]
        );
    }

    #[test]
    fn release_off_surface_discards_drag() {
        let (mut manager, calls) = manager_with_recorder();
        start_drag(&mut manager);
        move_to(&mut manager, 20, 15);
        manager.input(&InputEvent::MouseLeave);
        release(&mut manager);

        assert!(manager.mouse_interaction.is_none());
        assert!(calls.borrow().is_empty());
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
        assert!(manager.mouse_interaction.is_none());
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
        assert!(manager.mouse_interaction.is_none());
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
        assert!(manager.mouse_interaction.is_none());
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
        assert!(manager.mouse_interaction.is_none());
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
        assert!(manager.mouse_interaction.is_none());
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
        assert!(manager.mouse_interaction.is_none());
    }
}
