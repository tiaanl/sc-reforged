use std::{path::PathBuf, sync::Arc};

use glam::{IVec2, Vec2};

use crate::{
    engine::{
        assets::AssetError,
        renderer::RenderContext,
        storage::{Handle, Storage},
    },
    game::{
        config::window_base as config,
        globals,
        ui::{
            Rect, WidgetResult,
            geometries::{Geometries, GeometryBase, GeometryTiled},
            render::{
                ui_mesh_renderer::{UiMesh, UiVertex},
                window_renderer::{WindowRenderItems, WindowRenderer},
            },
            u32_to_color,
            widgets::{
                widget::Widget,
                widget_event::{QueuedWidgetEvent, WidgetContext, WidgetEvent, WidgetEventQueue},
            },
            windows::{
                window_manager::WindowLayoutContext, window_manager_context::WindowManagerContext,
            },
        },
    },
};

/// Resources passed to each window during the render phase. Carries enough to
/// drive direct GPU work (e.g. world rendering into a gbuffer) in addition to
/// emitting window render items.
pub struct WindowRenderContext<'a> {
    pub render_context: &'a mut RenderContext,
    pub window_renderer: &'a WindowRenderer,
}

/// Maximum number of times queued widget events are drained in one dispatch.
/// Delivering an event can queue more events; this stops widgets that keep
/// notifying each other from hanging the game.
const MAX_EVENT_PASSES: usize = 8;

pub trait WindowBehavior {
    /// Allow each [Window] to have its own update behavior.
    fn update(&mut self, window: &mut WindowCommon, delta: f32) {
        let _ = window;
        let _ = delta;
        window.update_widgets(delta);
    }

    /// Allows each [Window] to have its own render behavior.
    fn render(
        &mut self,
        window: &mut WindowCommon,
        context: &mut WindowRenderContext<'_>,
        render_items: &mut WindowRenderItems,
    ) {
        window.render_geometries(render_items);
        window.render_widgets(context, render_items);
    }

    /// Handles an event that the widget `source` sent to this window, e.g.
    /// [`WidgetEvent::Clicked`]. Use [`WindowCommon::send_event`] to pass
    /// events on to other widgets.
    fn on_widget_event(
        &mut self,
        window: &mut WindowCommon,
        source: Handle<Widget>,
        event: &WidgetEvent,
        context: &mut WindowManagerContext,
    ) {
        let _ = window;
        let _ = source;
        let _ = event;
        let _ = context;
    }
}

pub struct DefaultWindowBehavior;

impl WindowBehavior for DefaultWindowBehavior {
    fn render(
        &mut self,
        window: &mut WindowCommon,
        context: &mut WindowRenderContext<'_>,
        render_items: &mut WindowRenderItems,
    ) {
        render_items.render_solid_rect(window.rect, u32_to_color(0xff4c4c4c));
        window.render_widgets(context, render_items);
    }
}

/// Data shared between all [Window]s.
pub struct WindowCommon {
    pub rect: Rect,

    pub visible: bool,
    pub enabled: bool,
    pub modal: bool,
    pub always_on_top: bool,

    pub window_base: Option<Arc<config::WindowBase>>,

    pub geometries: Geometries,

    /// All widgets owned by the window. Ordering is defined by `z_order`.
    pub widgets: Storage<Widget>,
    /// Widget handles in bottom-to-top z-order.
    pub z_order: Vec<Handle<Widget>>,

    /// The widget that captured the mouse on mouse-down, if any.
    pub capture_widget: Option<Handle<Widget>>,

    /// Events waiting to be delivered to this window's widgets or behavior.
    events: WidgetEventQueue,
}

impl WindowCommon {
    /// Adds a widget on top of all existing widgets and returns its handle.
    pub fn push_widget(&mut self, widget: Widget) -> Handle<Widget> {
        let handle = self.widgets.insert(widget);
        self.z_order.push(handle);
        handle
    }

    /// Queues `event` for the widget `target`. It is delivered after the
    /// current input or update call returns.
    pub fn send_event(&mut self, target: Handle<Widget>, event: WidgetEvent) {
        self.events.send_to_widget(target, event);
    }

    pub fn update_widgets(&mut self, delta: f32) {
        for (_, widget) in self.widgets.iter_mut() {
            widget.update(delta);
        }
    }

    pub fn render_geometries(&mut self, render_items: &mut WindowRenderItems) {
        self.geometries.render(self.rect.position, render_items);
    }

    pub fn render_widgets(
        &mut self,
        context: &mut WindowRenderContext,
        render_items: &mut WindowRenderItems,
    ) {
        for handle in self.z_order.iter() {
            if let Some(widget) = self.widgets.get_mut(*handle) {
                widget.render(self.rect.position, context, render_items);
            }
        }
    }
}

pub struct Window {
    pub common: WindowCommon,
    pub behavior: Box<dyn WindowBehavior>,
}

impl Window {
    /// Updates widget hover flags using a window-local pointer, or clears them.
    pub fn update_hover(&mut self, position: Option<IVec2>) {
        let hovered = position.and_then(|position| self.top_level_input_widget(position));
        for (handle, widget) in self.common.widgets.iter_mut() {
            widget.common.hovered = hovered == Some(handle);
        }
    }

    /// Return true if the global coordinates are within the bounds of the
    /// window.
    pub fn hit_test(&self, position: IVec2) -> bool {
        self.common.rect.contains(position)
    }

    pub fn on_resize(&mut self, size: IVec2) {
        if let Some(window_base) = &self.common.window_base {
            let layout_context = WindowLayoutContext::new(size);
            self.common.rect = window_base.resolve_layout_rect(&layout_context);

            if let Err(error) =
                populate_geometries(&mut self.common.geometries, window_base, &layout_context)
            {
                tracing::warn!(
                    "failed to refresh window base '{}' during resize: {error}",
                    window_base.name
                );
            }
        }
    }

    /// Sends a primary click to the topmost widget at the window-local position.
    pub fn on_primary_mouse_down(
        &mut self,
        position: IVec2,
        context: &mut WindowManagerContext,
    ) -> WidgetResult {
        // TODO: Handle double-click.

        let Some(top_level_handle) = self.top_level_input_widget(position) else {
            return WidgetResult::Ignored;
        };

        let result = self.call_widget(top_level_handle, context, |widget, context| {
            widget.on_primary_mouse_down(position, context)
        });

        if matches!(result, WidgetResult::Capture) {
            self.common.capture_widget = Some(top_level_handle);
        }

        result
    }

    pub fn on_primary_mouse_up(
        &mut self,
        position: IVec2,
        context: &mut WindowManagerContext,
    ) -> WidgetResult {
        if let Some(handle) = self.common.capture_widget.take() {
            self.call_widget(handle, context, |widget, context| {
                widget.on_primary_mouse_up(position, context)
            });
        }

        // for widget in self.common.widgets.iter_mut().rev() {
        //     let result = widget.on_primary_mouse_down(position, context);
        //     if !result.ignored() {
        //         return result;
        //     }
        // }

        // // Give the remaining widgets a chance to clear any pressed state even
        // // when the cursor was released outside their bounds.
        // for widget in self.common.widgets.iter_mut().rev() {
        //     // let result = widget.on_primary_mouse_up(position, context);

        //     // if matches!(result, EventResult::Handled) {
        //     //     return result;
        //     // }
        //     todo!()
        // }

        WidgetResult::Ignored
    }

    pub fn on_secondary_mouse_down(
        &mut self,
        _position: IVec2,
        _context: &mut WindowManagerContext,
    ) -> WidgetResult {
        WidgetResult::Ignored
    }

    pub fn on_secondary_mouse_up(
        &mut self,
        _position: IVec2,
        _context: &mut WindowManagerContext,
    ) -> WidgetResult {
        WidgetResult::Ignored
    }

    /// Sends wheel input to the topmost widget at the window-local position.
    pub fn on_mouse_wheel(
        &mut self,
        position: IVec2,
        wheel_steps: i32,
        context: &mut WindowManagerContext,
    ) -> WidgetResult {
        let Some(handle) = self.top_level_input_widget(position) else {
            return WidgetResult::Ignored;
        };
        self.call_widget(handle, context, |widget, context| {
            widget.on_mouse_wheel(wheel_steps, context)
        })
    }

    /// Advances the window and delivers any widget events queued while doing
    /// so.
    pub fn update(&mut self, delta: f32, context: &mut WindowManagerContext) {
        self.behavior.update(&mut self.common, delta);
        self.dispatch_events(context);
    }

    /// Delivers queued widget events until none are left. Events queued while
    /// delivering are delivered too, up to [`MAX_EVENT_PASSES`] rounds; any
    /// still waiting after that are dropped with a warning.
    pub fn dispatch_events(&mut self, context: &mut WindowManagerContext) {
        for _ in 0..MAX_EVENT_PASSES {
            let events = self.common.events.take();
            if events.is_empty() {
                return;
            }

            for event in events {
                match event {
                    QueuedWidgetEvent::ToWidget { target, event } => {
                        let Some(widget) = self.common.widgets.get_mut(target) else {
                            tracing::warn!(
                                "widget event {event:?} sent to missing widget {target}"
                            );
                            continue;
                        };
                        let mut widget_context =
                            WidgetContext::new(target, &mut self.common.events, context);
                        widget.on_event(&event, &mut widget_context);
                    }
                    QueuedWidgetEvent::ToWindow { source, event } => {
                        self.behavior
                            .on_widget_event(&mut self.common, source, &event, context);
                    }
                }
            }
        }

        if !self.common.events.is_empty() {
            tracing::warn!(
                "widget events still queued after {MAX_EVENT_PASSES} passes; dropping them"
            );
            self.common.events.clear();
        }
    }

    pub fn render(
        &mut self,
        context: &mut WindowRenderContext<'_>,
        render_items: &mut WindowRenderItems,
    ) {
        self.behavior
            .render(&mut self.common, context, render_items);
    }

    /// Calls `f` with the widget `handle` and a [`WidgetContext`] for it, then
    /// delivers any events it queued. Returns [`WidgetResult::Ignored`] if the
    /// widget doesn't exist.
    fn call_widget(
        &mut self,
        handle: Handle<Widget>,
        context: &mut WindowManagerContext,
        f: impl FnOnce(&mut Widget, &mut WidgetContext<'_>) -> WidgetResult,
    ) -> WidgetResult {
        let Some(widget) = self.common.widgets.get_mut(handle) else {
            return WidgetResult::Ignored;
        };

        let mut widget_context = WidgetContext::new(handle, &mut self.common.events, context);
        let result = f(widget, &mut widget_context);

        self.dispatch_events(context);

        result
    }

    /// Returns the topmost visible, input-accepting widget at the window-local
    /// `position`.
    fn top_level_input_widget(&self, position: IVec2) -> Option<Handle<Widget>> {
        self.common.z_order.iter().rev().copied().find(|handle| {
            self.common.widgets.get(*handle).is_some_and(|widget| {
                widget.common.visible
                    && widget.common.accepts_input
                    && widget.common.rect.contains(position)
            })
        })
    }
}

fn populate_geometries(
    geometries: &mut Geometries,
    window_base: &config::WindowBase,
    layout_context: &WindowLayoutContext,
) -> Result<(), AssetError> {
    geometries.clear();

    for geometry in window_base.geometries.iter() {
        match geometry {
            config::Geometry::Tiled(config::GeometryTiled {
                jpg_name,
                dimensions,
                ..
            }) => {
                let image = globals::images().load(
                    PathBuf::from("textures")
                        .join("interface")
                        .join(jpg_name)
                        .with_extension("jpg"),
                )?;

                let Some(image_size) = globals::images().get(image).map(|image| image.size) else {
                    tracing::warn!("Frame JPG image could not be loaded");
                    continue;
                };

                let Some(texture) = globals::textures().create_from_image(image) else {
                    tracing::warn!("Frame JPG texture could not be loaded");
                    continue;
                };

                geometries.tiled.push(GeometryTiled {
                    texture,
                    size: dimensions.min(image_size.as_ivec2()),
                });
            }

            config::Geometry::Base(geometry) => {
                let mesh = build_geometry_base_mesh(window_base, geometry, layout_context)?;
                geometries.base.push(GeometryBase { mesh });
            }
        }
    }

    Ok(())
}

fn build_geometry_base_mesh(
    window_base: &config::WindowBase,
    geometry: &config::GeometryBase,
    layout_context: &WindowLayoutContext,
) -> Result<UiMesh, AssetError> {
    let image = globals::images().load(
        PathBuf::from("textures")
            .join("interface")
            .join(&geometry.texture),
    )?;

    let texture = globals::textures()
        .create_from_image(image)
        .ok_or_else(|| {
            AssetError::Custom(
                PathBuf::from("textures")
                    .join("interface")
                    .join(&geometry.texture),
                String::from("Window base normal geometry texture could not be loaded"),
            )
        })?;

    let pack_dx = geometry.texture_pack_dx.max(1) as f32;
    let pack_dy = geometry.texture_pack_dy.max(1) as f32;

    let vertices = geometry
        .vertices
        .iter()
        .map(|vertex| {
            let x = window_base.resolve(&vertex.x, layout_context).unwrap_or(0) as f32;
            let y = window_base.resolve(&vertex.y, layout_context).unwrap_or(0) as f32;
            let u = vertex.u.unwrap_or(0) as f32 / pack_dx;
            let v = vertex.v.unwrap_or(0) as f32 / pack_dy;

            UiVertex {
                pos: [x, y],
                uv: [u, v],
                color: [vertex.r, vertex.g, vertex.b, vertex.a],
            }
        })
        .collect();

    let indices = geometry
        .polygons
        .iter()
        .flat_map(|polygon| [polygon.i0 as u32, polygon.i1 as u32, polygon.i2 as u32])
        .collect();

    Ok(UiMesh {
        vertices,
        indices,
        texture,
        clip_rect: None,
        blend_mode: Default::default(),
    })
}

fn offset_mesh(mesh: &mut UiMesh, offset: Vec2) {
    for vertex in mesh.vertices.iter_mut() {
        vertex.pos[0] += offset.x;
        vertex.pos[1] += offset.y;
    }
}

struct WindowBaseDetails<'a> {
    window_base: Arc<config::WindowBase>,
    context: &'a WindowLayoutContext,
}

pub struct WindowBuilder<'a> {
    rect: Rect,
    window_base_details: Option<WindowBaseDetails<'a>>,
    modal: bool,
    always_on_top: bool,
}

impl<'a> WindowBuilder<'a> {
    pub fn new(rect: Rect) -> WindowBuilder<'a> {
        Self {
            rect,
            window_base_details: None,
            modal: false,
            always_on_top: false,
        }
    }

    pub fn with_window_base(
        mut self,
        window_base: Arc<config::WindowBase>,
        context: &'a WindowLayoutContext,
    ) -> Self {
        self.window_base_details = Some(WindowBaseDetails {
            window_base,
            context,
        });
        self
    }

    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    pub fn always_on_top(mut self, always_on_top: bool) -> Self {
        self.always_on_top = always_on_top;
        self
    }

    pub fn build<B>(
        self,
        create: impl FnOnce(&mut WindowCommon) -> Result<B, AssetError>,
    ) -> Result<Window, AssetError>
    where
        B: WindowBehavior + 'static,
    {
        let mut geometries = Geometries::default();
        let mut maybe_window_base = None;
        if let Some(WindowBaseDetails {
            window_base,
            context,
        }) = self.window_base_details
        {
            populate_geometries(&mut geometries, window_base.as_ref(), context)?;
            maybe_window_base = Some(window_base);
        }

        let mut common = WindowCommon {
            rect: self.rect,

            visible: true,
            enabled: true,
            modal: self.modal,
            always_on_top: self.always_on_top,

            window_base: maybe_window_base,
            geometries,

            widgets: Storage::default(),
            z_order: Vec::default(),
            capture_widget: None,

            events: WidgetEventQueue::default(),
        };

        let behavior = Box::new(create(&mut common)?);

        let window = Window { common, behavior };

        Ok(window)
    }

    pub fn build_default(self) -> Result<Window, AssetError> {
        self.build(|_| Ok(DefaultWindowBehavior))
    }
}
