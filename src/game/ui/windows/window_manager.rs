use glam::IVec2;
use winit::event::MouseButton;

use crate::{
    engine::{
        input::InputEvent,
        renderer::{RenderContext, RenderTarget},
        storage::{Handle, Storage},
    },
    game::ui::{
        WidgetResult,
        render::window_renderer::{WindowRenderItems, WindowRenderer},
        windows::{
            actions::WindowManagerAction, window::Window,
            window_manager_context::WindowManagerContext,
        },
    },
};

use super::window::WindowRenderContext;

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

#[derive(Default)]
pub struct WindowManager {
    window_render_items_cache: WindowRenderItems,

    pub window_manager_context: WindowManagerContext,

    /// All windows owned by the manager. Ordering is defined by `z_order`.
    windows: Storage<Window>,

    /// Window handles in bottom-to-top z-order.
    z_order: Vec<Handle<Window>>,

    /// The index of the current modal window in `z_order`, if any.
    modal_window: Option<usize>,

    /// The current position of the mouse in surface coordinates. None if the
    /// mouse has left the surface.
    mouse_position: Option<IVec2>,

    /// Track the down state of the used mouse buttons.
    primary_button_down: bool,
    secondary_button_down: bool,
}

impl WindowManager {
    pub const UI_SIZE: IVec2 = IVec2::new(640, 480);

    /// Clear all windows.
    pub fn clear(&mut self) {
        self.windows.clear();
        self.z_order.clear();
        self.modal_window = None;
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

                self.modal_window.is_some()
                    || self
                        .mouse_position
                        .and_then(|mouse| self.top_level_window(mouse))
                        .is_some()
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

    pub fn take_actions(&mut self) -> Vec<WindowManagerAction> {
        self.window_manager_context.take_actions()
    }

    fn dispatch_mouse_down(&mut self, button: MouseButton) -> bool {
        let Some(position) = self.mouse_position else {
            return self.modal_window.is_some();
        };

        match button {
            MouseButton::Left => self.primary_button_down = true,
            MouseButton::Right => self.secondary_button_down = true,
            _ => {}
        }

        if let Some(modal_index) = self.modal_window
            && let Some(window) = self
                .z_order
                .get(modal_index)
                .and_then(|handle| self.windows.get_mut(*handle))
        {
            let _ = Self::try_mouse_down_on_window(
                window,
                position,
                button,
                &mut self.window_manager_context,
            );
            return true;
        }

        for handle in self.z_order.iter().rev() {
            let Some(window) = self.windows.get_mut(*handle) else {
                continue;
            };

            match Self::try_mouse_down_on_window(
                window,
                position,
                button,
                &mut self.window_manager_context,
            ) {
                None => {}
                Some(_) => return true,
            }

            // TODO: Handle dragging and capture results.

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
        }

        false
    }

    fn try_mouse_down_on_window(
        window: &mut Window,
        position: IVec2,
        button: MouseButton,
        context: &mut WindowManagerContext,
    ) -> Option<WidgetResult> {
        if !is_input_candidate(window, position) {
            return None;
        }

        let local = position - window.common.rect.position;

        Some(match button {
            MouseButton::Left => window.on_primary_mouse_down(local, context),
            MouseButton::Right => window.on_secondary_mouse_down(local, context),
            _ => WidgetResult::Ignored,
        })
    }

    fn dispatch_mouse_up(&mut self, button: MouseButton) -> bool {
        match button {
            MouseButton::Left => self.primary_button_down = false,
            MouseButton::Right => self.secondary_button_down = false,
            _ => {}
        }

        let Some(mouse_position) = self.mouse_position else {
            return self.modal_window.is_some();
        };

        // TODO: Match the original manager more closely once we track mouse
        // capture / drag state. In Ghidra the mouse-up path is routed through
        // the captured or mouse-down window, not by re-hit-testing the current
        // topmost window under the cursor.
        let Some(window) = self
            .top_level_window(mouse_position)
            .and_then(|handle| self.windows.get_mut(handle))
        else {
            return self.modal_window.is_some();
        };

        let local = mouse_position - window.common.rect.position;

        let context = &mut self.window_manager_context;

        match button {
            MouseButton::Left => {
                let _ = window.on_primary_mouse_up(local, context);
            }
            MouseButton::Right => {
                let _ = window.on_secondary_mouse_up(local, context);
            }
            _ => {}
        }

        // TODO: Clear transient drag items and finalize any captured-mouse
        // state like the original manager does after mouse-up.
        true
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
    pub fn update(&mut self, delta_time: f32) {
        self.update_hover();
        for handle in self.z_order.iter() {
            if let Some(window) = self.windows.get_mut(*handle) {
                window.update(delta_time, &mut self.window_manager_context);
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

        let mut ctx = WindowRenderContext {
            render_context,
            window_renderer,
        };
        // Render bottom-to-top so higher windows draw over lower ones.
        for handle in self.z_order.iter() {
            if let Some(window) = self.windows.get_mut(*handle) {
                window.render(&mut ctx, &mut self.window_render_items_cache);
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
