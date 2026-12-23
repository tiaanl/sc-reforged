use std::{any::Any, fmt::Debug};

use glam::IVec2;

use crate::game::ui::render::window_renderer::WindowRenderItems;

/// A payload that can draw its own drag preview.
pub trait Dragable: Any + Debug {
    /// Returns the dimensions of the drag preview.
    fn measure(&self) -> IVec2;

    /// Renders the drag preview in local coordinates.
    fn render(&self, items: &mut WindowRenderItems);
}

/// A payload offered to a single widget. Unclaimed payloads are discarded
/// when the request goes out of scope.
pub struct DropRequest {
    /// Pointer position relative to the receiving window's origin.
    pub position: IVec2,
    payload: Option<Box<dyn Dragable>>,
}

impl DropRequest {
    /// Creates a drop request with an unclaimed payload.
    pub fn new(position: IVec2, payload: Box<dyn Dragable>) -> Self {
        Self {
            position,
            payload: Some(payload),
        }
    }

    /// Borrows the payload if it has the requested type.
    pub fn payload<T: Dragable>(&self) -> Option<&T> {
        let payload: &dyn Any = self.payload.as_deref()?;
        payload.downcast_ref::<T>()
    }

    /// Accepts the drop and takes the payload. A type mismatch leaves it unclaimed.
    pub fn take<T: Dragable>(&mut self) -> Option<Box<T>> {
        self.payload::<T>()?;

        let payload: Box<dyn Any> = self.payload.take()?;
        payload.downcast::<T>().ok()
    }

    /// Returns true if the receiving widget accepted the payload.
    pub fn accepted(&self) -> bool {
        self.payload.is_none()
    }
}
