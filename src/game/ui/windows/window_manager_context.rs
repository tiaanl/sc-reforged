use crate::game::ui::windows::actions::WindowManagerAction;

#[derive(Default)]
pub struct WindowManagerContext {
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
}
