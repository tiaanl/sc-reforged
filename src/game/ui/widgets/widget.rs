use std::any::Any;

use glam::IVec2;

use winit::event::MouseButton;

use crate::game::ui::{
    WidgetResult,
    dragable::DropRequest,
    rect::Rect,
    render::window_renderer::WindowRenderItems,
    widgets::widget_event::{WidgetContext, WidgetEvent},
};

pub trait WidgetBehavior: Any {
    /// Handles a press at the window-local `position`. Ignore unused buttons.
    /// Return [`WidgetResult::Capture`] to receive [`Self::on_mouse_up`] or
    /// [`Self::on_mouse_leave`] on cancellation. Return
    /// [`WidgetResult::CaptureWithPayload`] to allow dragging. Starting a drag
    /// cancels capture and routes the drop to the widget under the pointer.
    fn on_mouse_down(
        &mut self,
        widget: &mut WidgetCommon,
        button: MouseButton,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        let _ = widget;
        let _ = button;
        let _ = position;
        let _ = context;
        WidgetResult::Ignored
    }

    /// Handles the release of the captured `button` over the widget, at the
    /// window-local `position`.
    fn on_mouse_up(
        &mut self,
        widget: &mut WidgetCommon,
        button: MouseButton,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        let _ = widget;
        let _ = button;
        let _ = position;
        let _ = context;
        WidgetResult::Ignored
    }

    fn on_mouse_wheel(
        &mut self,
        widget: &mut WidgetCommon,
        wheel_steps: i32,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        let _ = widget;
        let _ = wheel_steps;
        let _ = context;
        WidgetResult::Ignored
    }

    /// Called when a capture is cancelled or the button is released outside
    /// the widget. Clear any pressed state without activating the widget.
    fn on_mouse_leave(&mut self, widget: &mut WidgetCommon) {
        let _ = widget;
    }

    /// Handles an event sent to this widget by a sibling widget or by the
    /// owning window.
    fn on_event(
        &mut self,
        widget: &mut WidgetCommon,
        event: &WidgetEvent,
        context: &mut WidgetContext<'_>,
    ) {
        let _ = widget;
        let _ = event;
        let _ = context;
    }

    /// Offers a payload at a window-local position. Call [`DropRequest::take`]
    /// to accept the drop. The default behavior leaves the payload unclaimed.
    fn on_drop(
        &mut self,
        widget: &mut WidgetCommon,
        request: &mut DropRequest,
        context: &mut WidgetContext<'_>,
    ) {
        let _ = widget;
        let _ = request;
        let _ = context;
    }

    /// Advances the widget's behavior by the elapsed time in seconds.
    fn update(&mut self, widget: &mut WidgetCommon, delta_time: f32) {
        let _ = widget;
        let _ = delta_time;
    }

    /// Queues draw items using window-local coordinates.
    fn render(&mut self, widget: &mut WidgetCommon, items: &mut WindowRenderItems);
}

pub struct WidgetCommon {
    pub rect: Rect,
    pub color: u32,
    pub parent_index: Option<usize>,
    pub visible: bool,
    pub accepts_input: bool,
    pub hovered: bool,
    pub group_index: Option<usize>,
}

impl Default for WidgetCommon {
    fn default() -> Self {
        Self {
            rect: Rect::default(),
            color: 0x00000000,
            parent_index: None,
            visible: true,
            accepts_input: true,
            hovered: false,
            group_index: None,
        }
    }
}

impl WidgetCommon {
    pub fn new(rect: Rect) -> Self {
        Self {
            rect,
            ..Default::default()
        }
    }
}

impl From<Rect> for WidgetCommon {
    fn from(value: Rect) -> Self {
        Self::new(value)
    }
}

pub struct Widget {
    pub common: WidgetCommon,
    pub behavior: Box<dyn WidgetBehavior>,
}

impl Widget {
    pub fn new(common: impl Into<WidgetCommon>, behavior: impl WidgetBehavior + 'static) -> Self {
        Self {
            common: common.into(),
            behavior: Box::new(behavior),
        }
    }

    /// Borrows the behavior if it has the concrete type `B`.
    pub fn behavior<B: WidgetBehavior>(&self) -> Option<&B> {
        // Deref the box first so the downcast checks the behavior's type,
        // not the type of the `Box` itself.
        let behavior: &dyn Any = &*self.behavior;
        behavior.downcast_ref::<B>()
    }

    /// Mutably borrows the behavior if it has the concrete type `B`.
    pub fn behavior_mut<B: WidgetBehavior>(&mut self) -> Option<&mut B> {
        let behavior: &mut dyn Any = &mut *self.behavior;
        behavior.downcast_mut::<B>()
    }

    /// Delivers a press of `button` at the window-local `position`.
    pub fn on_mouse_down(
        &mut self,
        button: MouseButton,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        self.behavior
            .on_mouse_down(&mut self.common, button, position, context)
    }

    /// Delivers the release of the captured `button` at the window-local
    /// `position`.
    pub fn on_mouse_up(
        &mut self,
        button: MouseButton,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        self.behavior
            .on_mouse_up(&mut self.common, button, position, context)
    }

    pub fn on_mouse_wheel(
        &mut self,
        wheel_steps: i32,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        self.behavior
            .on_mouse_wheel(&mut self.common, wheel_steps, context)
    }

    /// Cancels the widget's pressed state without activating it.
    pub fn on_mouse_leave(&mut self) {
        self.behavior.on_mouse_leave(&mut self.common);
    }

    /// Delivers an event to the widget's behavior.
    pub fn on_event(&mut self, event: &WidgetEvent, context: &mut WidgetContext<'_>) {
        self.behavior.on_event(&mut self.common, event, context)
    }

    /// Offers the drop request to the widget's behavior.
    pub fn on_drop(&mut self, request: &mut DropRequest, context: &mut WidgetContext<'_>) {
        self.behavior.on_drop(&mut self.common, request, context)
    }

    /// Advances the widget by the elapsed time in seconds.
    pub fn update(&mut self, delta: f32) {
        self.behavior.update(&mut self.common, delta);
    }

    /// Queues the widget's draw items within the window's origin scope.
    pub fn render(&mut self, render_items: &mut WindowRenderItems) {
        if !self.common.visible {
            return;
        }

        self.behavior.render(&mut self.common, render_items)
    }
}
