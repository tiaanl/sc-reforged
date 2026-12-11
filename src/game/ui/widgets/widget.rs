use std::any::Any;

use glam::IVec2;

use crate::game::ui::{
    Rect, WidgetResult,
    render::window_renderer::WindowRenderItems,
    widgets::widget_event::{WidgetContext, WidgetEvent},
    windows::window::WindowRenderContext,
};

pub trait WidgetBehavior: Any {
    fn on_primary_mouse_down(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        let _ = widget;
        let _ = position;
        let _ = context;
        WidgetResult::Ignored
    }

    fn on_secondary_mouse_down(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        let _ = widget;
        let _ = position;
        let _ = context;
        WidgetResult::Ignored
    }

    fn on_primary_mouse_up(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        let _ = widget;
        let _ = position;
        let _ = context;
        WidgetResult::Ignored
    }

    fn on_secondary_mouse_up(
        &mut self,
        widget: &mut WidgetCommon,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        let _ = widget;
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

    /// Called when the widget holds the mouse capture and the pointer is no
    /// longer over it, e.g. when the primary button is released outside the
    /// widget. Widgets should drop any pressed state here without activating.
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

    fn update(&mut self, widget: &mut WidgetCommon, delta_time: f32) {
        let _ = widget;
        let _ = delta_time;
    }

    fn render(
        &mut self,
        widget: &mut WidgetCommon,
        origin: IVec2,
        delta_time_ms: i32,
        window_render_context: &mut WindowRenderContext<'_>,
        window_render_items: &mut WindowRenderItems,
    );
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

    pub fn on_primary_mouse_down(
        &mut self,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        self.behavior
            .on_primary_mouse_down(&mut self.common, position, context)
    }

    pub fn on_secondary_mouse_down(
        &mut self,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        self.behavior
            .on_secondary_mouse_down(&mut self.common, position, context)
    }

    pub fn on_primary_mouse_up(
        &mut self,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        self.behavior
            .on_primary_mouse_up(&mut self.common, position, context)
    }

    pub fn on_secondary_mouse_up(
        &mut self,
        position: IVec2,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        self.behavior
            .on_secondary_mouse_up(&mut self.common, position, context)
    }

    pub fn on_mouse_wheel(
        &mut self,
        wheel_steps: i32,
        context: &mut WidgetContext<'_>,
    ) -> WidgetResult {
        self.behavior
            .on_mouse_wheel(&mut self.common, wheel_steps, context)
    }

    /// Tells the widget that the pointer left it while it held the mouse
    /// capture.
    pub fn on_mouse_leave(&mut self) {
        self.behavior.on_mouse_leave(&mut self.common);
    }

    /// Delivers an event to the widget's behavior.
    pub fn on_event(&mut self, event: &WidgetEvent, context: &mut WidgetContext<'_>) {
        self.behavior.on_event(&mut self.common, event, context)
    }

    pub fn update(&mut self, delta: f32) {
        self.behavior.update(&mut self.common, delta);
    }

    pub fn render(
        &mut self,
        origin: IVec2,
        context: &mut WindowRenderContext,
        render_items: &mut WindowRenderItems,
    ) {
        self.behavior
            .render(&mut self.common, origin, 0, context, render_items)
    }
}
