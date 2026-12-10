use glam::IVec2;

use super::super::WidgetRef;

pub enum WidgetMessageKind {
    ListScrollOffsetChanged(IVec2),
}

pub struct WidgetMessage {
    widget_ref: WidgetRef,
    kind: WidgetMessageKind,
}

impl WidgetMessage {
    pub fn new(widget_ref: WidgetRef, kind: WidgetMessageKind) -> Self {
        Self { widget_ref, kind }
    }
}
