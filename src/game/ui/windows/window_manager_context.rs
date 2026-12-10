use crate::game::ui::{
    widgets::widget_message::WidgetMessage, windows::actions::WindowManagerAction,
};

#[derive(Default)]
pub struct WindowManagerContext {
    messages: Vec<WidgetMessage>,
    actions: Vec<WindowManagerAction>,
}

impl WindowManagerContext {
    /// Take the action posted thus far and reset the list.
    #[inline]
    pub fn take_actions(&mut self) -> Vec<WindowManagerAction> {
        std::mem::take(&mut self.actions)
    }

    pub fn post_action(&mut self, action: WindowManagerAction) {
        self.actions.push(action);
    }

    /// Take the action posted thus far and reset the list.
    #[inline]
    pub fn take_messages(&mut self) -> Vec<WidgetMessage> {
        std::mem::take(&mut self.messages)
    }

    pub fn post_message(&mut self, action: WidgetMessage) {
        self.messages.push(action);
    }
}
