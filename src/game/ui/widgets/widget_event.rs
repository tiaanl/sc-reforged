//! Events passed between widgets of the same window, and from widgets to the
//! window that owns them.
//!
//! Widgets never hold references to each other. Instead, a widget queues an
//! event for a sibling (by [`Handle<Widget>`]) or for its owning window through
//! the [`WidgetContext`] it receives in every callback. The window delivers the
//! queued events once the callback returns.

use crate::{
    engine::storage::Handle,
    game::{
        assets::image::Image,
        ui::{
            widgets::widget::Widget,
            windows::{actions::WindowManagerAction, window_manager_context::WindowManagerContext},
        },
    },
};

/// An event sent to a widget, or from a widget to its owning window.
#[derive(Clone, Debug, PartialEq)]
pub enum WidgetEvent {
    /// Scroll position as a fraction of the scrollable range, from `0.0` (the
    /// start) to `1.0` (the end).
    ///
    /// Receivers update their position without sending a `ScrollFraction`
    /// back, so two linked widgets (e.g. a list box and its scroll bar) don't
    /// keep notifying each other.
    ScrollFraction(f32),
    /// Asks a list box to select the given row, or clear its selection with
    /// `None`. The list box then notifies its window with
    /// [`WidgetEvent::ListBoxSelectionChanged`], exactly as if the user had
    /// clicked the row.
    ///
    /// Useful when no [`WidgetContext`] is available, e.g. to set the initial
    /// selection while a window is being built.
    SetListBoxSelection(Option<usize>),
    /// The selected item in a list box has changed.
    ListBoxSelectionChanged(Option<usize>),
    /// The image on an ImageDisplayWidget should change.
    ChangeImage(Option<Handle<Image>>),
    /// The widget was clicked.
    Clicked,
}

/// An event waiting in a [`WidgetEventQueue`] to be delivered.
#[derive(Debug)]
pub enum QueuedWidgetEvent {
    /// Deliver `event` to the widget `target`.
    ToWidget {
        target: Handle<Widget>,
        event: WidgetEvent,
    },
    /// Deliver `event`, sent by the widget `source`, to the owning window.
    ToWindow {
        source: Handle<Widget>,
        event: WidgetEvent,
    },
}

/// Events waiting to be delivered within a single window.
#[derive(Debug, Default)]
pub struct WidgetEventQueue {
    events: Vec<QueuedWidgetEvent>,
}

impl WidgetEventQueue {
    /// Queues `event` for the widget `target`.
    pub fn send_to_widget(&mut self, target: Handle<Widget>, event: WidgetEvent) {
        self.events
            .push(QueuedWidgetEvent::ToWidget { target, event });
    }

    /// Queues `event`, sent by the widget `source`, for the owning window.
    pub fn send_to_window(&mut self, source: Handle<Widget>, event: WidgetEvent) {
        self.events
            .push(QueuedWidgetEvent::ToWindow { source, event });
    }

    /// Removes and returns all queued events, oldest first.
    pub fn take(&mut self) -> Vec<QueuedWidgetEvent> {
        std::mem::take(&mut self.events)
    }

    /// Returns true if no events are waiting.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Drops all queued events.
    pub fn clear(&mut self) {
        self.events.clear();
    }
}

/// Passed to every widget callback. Lets the widget send events to its
/// siblings and its owning window, and post actions to the window manager.
pub struct WidgetContext<'a> {
    widget: Handle<Widget>,
    events: &'a mut WidgetEventQueue,
    manager: &'a mut WindowManagerContext,
}

impl<'a> WidgetContext<'a> {
    /// Creates a context for calling into the widget `widget`.
    pub fn new(
        widget: Handle<Widget>,
        events: &'a mut WidgetEventQueue,
        manager: &'a mut WindowManagerContext,
    ) -> Self {
        Self {
            widget,
            events,
            manager,
        }
    }

    /// The handle of the widget currently being called.
    pub fn widget(&self) -> Handle<Widget> {
        self.widget
    }

    /// Queues `event` for the sibling widget `target`. It is delivered after
    /// the current callback returns.
    pub fn send(&mut self, target: Handle<Widget>, event: WidgetEvent) {
        self.events.send_to_widget(target, event);
    }

    /// Queues `event` for the window that owns this widget. It is delivered
    /// after the current callback returns.
    pub fn notify_window(&mut self, event: WidgetEvent) {
        self.events.send_to_window(self.widget, event);
    }

    /// Posts an action for the game to handle after input processing.
    pub fn post_action(&mut self, action: WindowManagerAction) {
        self.manager.post_action(action);
    }
}
