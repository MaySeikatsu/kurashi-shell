//! Presses on the empty desktop. An iced window there would keep full-screen images only to be pressed, so these surfaces are
//! made by hand, on a connection of their own: one see-through pixel, stretched over the output by the compositor.

use std::{
    fs::File,
    io::Write as _,
    os::fd::AsFd as _,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalList, GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_output::{self, WlOutput},
        wl_pointer::{self, WlPointer},
        wl_registry::{self, WlRegistry},
        wl_seat::{self, WlSeat},
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
        wl_surface::WlSurface,
    },
};
use wayland_protocols::wp::{
    cursor_shape::v1::client::{
        wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
        wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
    },
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, Anchor, ZwlrLayerSurfaceV1},
};

use crate::{MouseButton, Point, Size, point, px, size};

/// A button went down on an output's desktop.
#[derive(Clone, Debug)]
pub struct Press {
    pub output: String,
    pub button: MouseButton,
    pub at: Point,
    /// The output's.
    pub size: Size,
}

/// The surfaces under everything but the wallpaper; they end with this.
pub struct Catch {
    conn: Connection,
    queue: QueueHandle<State>,
    places: Arc<Mutex<Places>>,
}

struct Place {
    output: String,
    size: Size,
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
    view: WpViewport,
}

impl Drop for Place {
    fn drop(&mut self) {
        self.view.destroy();
        self.layer.destroy();
        self.surface.destroy();
    }
}

struct Places {
    namespace: &'static str,
    compositor: WlCompositor,
    shell: ZwlrLayerShellV1,
    viewporter: WpViewporter,
    pixel: WlBuffer,
    /// The registry's number, and the name once it was said.
    outputs: Vec<(u32, WlOutput, String)>,
    wanted: Vec<String>,
    open: Vec<Place>,
}

impl Places {
    /// A surface on every wanted output that is there, and no other.
    fn settle(&mut self, queue: &QueueHandle<State>) {
        let Places { outputs, wanted, open, .. } = self;
        open.retain(|p| wanted.contains(&p.output) && outputs.iter().any(|o| o.2 == p.output));
        for (_, output, name) in outputs {
            if !wanted.contains(name) || open.iter().any(|p| p.output == *name) {
                continue;
            }
            let surface = self.compositor.create_surface(queue, ());
            let view = self.viewporter.get_viewport(&surface, queue, ());
            let space = self.namespace.to_owned();
            let layer = self.shell.get_layer_surface(&surface, Some(output), Layer::Background, space, queue, ());
            layer.set_anchor(Anchor::all());
            layer.set_exclusive_zone(-1);
            surface.commit();
            open.push(Place { output: name.clone(), size: Size::default(), surface, layer, view });
        }
    }
}

struct State {
    places: Arc<Mutex<Places>>,
    heard: Box<dyn Fn(Press) + Send>,
    cursors: Option<WpCursorShapeManagerV1>,
    pointer: Option<(WlPointer, Option<WpCursorShapeDeviceV1>)>,
    /// The surface under the pointer, and where on it.
    over: Option<(WlSurface, Point)>,
}

fn lock(places: &Mutex<Places>) -> MutexGuard<'_, Places> {
    places.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Catch {
    /// Nothing without the protocols it takes. `heard` is called on a thread that sleeps between two presses.
    pub fn new(namespace: &'static str, heard: impl Fn(Press) + Send + 'static) -> Option<Self> {
        let conn = Connection::connect_to_env().ok()?;
        let (globals, mut events) = registry_queue_init::<State>(&conn).ok()?;
        let queue = events.handle();
        let places = Places::bind(namespace, &globals, &queue)?;
        let places = Arc::new(Mutex::new(places));
        let _: Option<WlSeat> = globals.bind(&queue, 1..=5, ()).ok();
        let cursors = globals.bind(&queue, 1..=1, ()).ok();
        let mut state =
            State { places: places.clone(), heard: Box::new(heard), cursors, pointer: None, over: None };
        std::thread::Builder::new()
            .name("desktop".into())
            .spawn(move || while events.blocking_dispatch(&mut state).is_ok() {})
            .ok()?;
        Some(Catch { conn, queue, places })
    }

    /// The outputs whose desktops are listened to.
    pub fn on(&self, outputs: Vec<String>) {
        let mut places = lock(&self.places);
        if places.wanted != outputs {
            places.wanted = outputs;
            places.settle(&self.queue);
            let _ = self.conn.flush();
        }
    }
}

impl Places {
    fn bind(namespace: &'static str, globals: &GlobalList, queue: &QueueHandle<State>) -> Option<Self> {
        // (niri has no wp_single_pixel_buffer_manager_v1)
        let shm: WlShm = globals.bind(queue, 1..=1, ()).ok()?;
        let mut memory = File::from(rustix::fs::memfd_create("pixel", rustix::fs::MemfdFlags::CLOEXEC).ok()?);
        memory.write_all(&[0; 4]).ok()?;
        let pool = shm.create_pool(memory.as_fd(), 4, queue, ());
        let pixel = pool.create_buffer(0, 1, 1, 4, Format::Argb8888, queue, ());
        pool.destroy();
        let outputs = globals.contents().with_list(|all| {
            let outputs = all.iter().filter(|g| g.interface == WlOutput::interface().name && g.version >= 4);
            outputs.map(|g| (g.name, globals.registry().bind(g.name, 4, queue, g.name), String::new())).collect()
        });
        Some(Places {
            namespace,
            compositor: globals.bind(queue, 1..=4, ()).ok()?,
            shell: globals.bind(queue, 1..=4, ()).ok()?,
            viewporter: globals.bind(queue, 1..=1, ()).ok()?,
            pixel,
            outputs,
            wanted: Vec::new(),
            open: Vec::new(),
        })
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global { name, interface, version: 4.. }
                if interface == WlOutput::interface().name =>
            {
                let output = registry.bind(name, 4, queue, name);
                lock(&state.places).outputs.push((name, output, String::new()));
            }
            wl_registry::Event::GlobalRemove { name } => {
                let mut places = lock(&state.places);
                for (_, gone, _) in places.outputs.extract_if(.., |o| o.0 == name) {
                    gone.release();
                }
                places.settle(queue);
            }
            _ => {}
        }
    }
}

impl Dispatch<WlOutput, u32> for State {
    fn event(
        state: &mut Self,
        _: &WlOutput,
        event: wl_output::Event,
        number: &u32,
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event {
            let mut places = lock(&state.places);
            if let Some(output) = places.outputs.iter_mut().find(|o| o.0 == *number) {
                output.2 = name;
            }
            places.settle(queue);
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for State {
    fn event(
        state: &mut Self,
        layer: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let mut places = lock(&state.places);
        let Places { open, pixel, .. } = &mut *places;
        match event {
            zwlr_layer_surface_v1::Event::Configure { serial, width, height } => {
                layer.ack_configure(serial);
                if let Some(place) = open.iter_mut().find(|p| p.layer == *layer) {
                    place.size = size(px(width as f32), px(height as f32));
                    place.view.set_destination(width.max(1) as i32, height.max(1) as i32);
                    place.surface.attach(Some(pixel), 0, 0);
                    place.surface.damage(0, 0, i32::MAX, i32::MAX);
                    place.surface.commit();
                }
            }
            zwlr_layer_surface_v1::Event::Closed => open.retain(|p| p.layer != *layer),
            _ => {}
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities { capabilities: WEnum::Value(can) } = event else { return };
        let has = can.contains(wl_seat::Capability::Pointer);
        if has && state.pointer.is_none() {
            let pointer = seat.get_pointer(queue, ());
            let shape = state.cursors.as_ref().map(|c| c.get_pointer(&pointer, queue, ()));
            state.pointer = Some((pointer, shape));
        } else if !has {
            (state.pointer, state.over) = (None, None);
        }
    }
}

impl Dispatch<WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let to = |x: f64, y: f64| point(px(x as f32), px(y as f32));
        match event {
            wl_pointer::Event::Enter { serial, surface, surface_x, surface_y } => {
                state.over = Some((surface, to(surface_x, surface_y)));
                if let Some((_, Some(shape))) = &state.pointer {
                    shape.set_shape(serial, Shape::Default);
                }
            }
            wl_pointer::Event::Leave { .. } => state.over = None,
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => {
                if let Some((_, at)) = &mut state.over {
                    *at = to(surface_x, surface_y);
                }
            }
            wl_pointer::Event::Button { button, state: WEnum::Value(wl_pointer::ButtonState::Pressed), .. } => {
                let Some((surface, at)) = &state.over else { return };
                // (linux/input-event-codes.h)
                let button = match button {
                    0x110 => MouseButton::Left,
                    0x111 => MouseButton::Right,
                    0x112 => MouseButton::Middle,
                    _ => return,
                };
                let press = lock(&state.places).open.iter().find(|p| p.surface == *surface).map(|p| Press {
                    output: p.output.clone(),
                    button,
                    at: *at,
                    size: p.size,
                });
                if let Some(press) = press {
                    (state.heard)(press);
                }
            }
            _ => {}
        }
    }
}

delegate_noop!(State: WlCompositor);
delegate_noop!(State: WpViewporter);
delegate_noop!(State: WpViewport);
delegate_noop!(State: ZwlrLayerShellV1);
delegate_noop!(State: ignore WlShm);
delegate_noop!(State: WlShmPool);
delegate_noop!(State: WpCursorShapeManagerV1);
delegate_noop!(State: WpCursorShapeDeviceV1);
delegate_noop!(State: ignore WlSurface);
delegate_noop!(State: ignore WlBuffer);
