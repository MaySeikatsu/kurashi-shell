//! Slint's platform on Wayland's own surfaces. Slint has no layer shell, no session lock and no blur, so each window here is
//! a `wl_surface` of ours (layer, lock or toplevel) that Slint's software renderer draws into shared memory. A window is
//! drawn when something on it changed and the compositor asked for a frame; at rest nothing runs.

use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::VecDeque,
    os::fd::AsFd,
    rc::{Rc, Weak},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use calloop::{EventLoop, LoopHandle};
use calloop_wayland_source::WaylandSource;
use i_slint_core::{
    InternalToken,
    cursor::{MouseCursorHandling, MouseCursorInner},
    input::{InternalKeyEvent, KeyEventType, TouchPhase},
    items::BuiltInMouseCursor,
    lengths::{LogicalPoint, LogicalRect, LogicalSize as LogicalLength},
    platform::InternalEvent,
    renderer::RendererSealed,
    window::{InputMethodRequest, WindowAdapterInternal, WindowInner},
};
use slint::{
    LogicalPosition, LogicalSize, PhysicalSize, PlatformError, SharedString,
    platform::{
        Clipboard as Board, EventLoopProxy, Key, Platform, PointerEventButton, Renderer, WindowAdapter,
        WindowEvent,
        software_renderer::{PremultipliedRgbaColor, RepaintBufferType, SoftwareRenderer},
    },
};
pub use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use smithay_client_toolkit::{
    background_effect::{BackgroundEffectHandler, BackgroundEffectState},
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_registry,
    dispatch2::Dispatch2,
    globals::GlobalData,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer},
        touch::TouchHandler,
    },
    session_lock::{
        SessionLock, SessionLockHandler, SessionLockState, SessionLockSurface, SessionLockSurfaceConfigure,
    },
    shell::{
        WaylandSurface,
        wlr_layer::{LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
        xdg::{
            XdgShell,
            window::{Window as XdgWindow, WindowConfigure, WindowDecorations, WindowHandler},
        },
    },
    shm::{Shm, ShmHandler},
};
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{
        wl_buffer::{self, WlBuffer},
        wl_callback::{self, WlCallback},
        wl_keyboard::WlKeyboard,
        wl_output::{self, WlOutput},
        wl_pointer::WlPointer,
        wl_seat::WlSeat,
        wl_shm::{self, WlShm},
        wl_shm_pool::{self, WlShmPool},
        wl_surface::WlSurface,
        wl_touch::WlTouch,
    },
};
use wayland_protocols::{
    ext::background_effect::v1::client::{
        ext_background_effect_manager_v1::{Capability as Effects, ExtBackgroundEffectManagerV1},
        ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
    },
    wp::{
        fractional_scale::v1::client::{
            wp_fractional_scale_manager_v1::{self, WpFractionalScaleManagerV1},
            wp_fractional_scale_v1::{self, WpFractionalScaleV1},
        },
        keyboard_shortcuts_inhibit::zv1::client::{
            zwp_keyboard_shortcuts_inhibit_manager_v1::{self, ZwpKeyboardShortcutsInhibitManagerV1},
            zwp_keyboard_shortcuts_inhibitor_v1::{self, ZwpKeyboardShortcutsInhibitorV1},
        },
        text_input::zv3::client::{
            zwp_text_input_manager_v3::{self, ZwpTextInputManagerV3},
            zwp_text_input_v3::{self, ZwpTextInputV3},
        },
        viewporter::client::{
            wp_viewport::{self, WpViewport},
            wp_viewporter::{self, WpViewporter},
        },
    },
};

use crate::paper::{self, Change, Inks, Rect, Sheet};
use crate::showcase;
use crate::{
    app,
    units::{Bounds, Pixels},
};

/// What a window is to the compositor.
#[derive(Debug, Clone, PartialEq)]
pub enum Role {
    Layer(Spec),
    Lock,
    Toplevel { title: String, app_id: String, size: (f32, f32) },
}

/// Where a layer window stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub layer: Layer,
    pub anchor: Anchor,
    pub width: f32,
    pub height: f32,
    /// top, right, bottom, left
    pub margin: [f32; 4],
    pub zone: f32,
    pub keys: KeyboardInteractivity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    pub id: u32,
    pub name: SharedString,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub logo: bool,
}

/// A key as the views read it: a name (`escape`, `up`, `a`) and what it types.
#[derive(Debug, Clone, Default)]
pub struct Press {
    pub key: String,
    pub text: Option<String>,
    pub mods: Mods,
    pub repeat: bool,
}

enum Ev {
    Pointer(WlSurface, WindowEvent),
    Hover(WlSurface, bool),
    Key(WlSurface, Press, Option<SharedString>),
    KeyUp(WlSurface, SharedString),
    Mods(WlSurface, Mods, bool),
    Active(WlSurface, bool),
    Touch(WlSurface, i32, (f64, f64), TouchPhase),
    Compose { surface: WlSurface, commit: Option<String>, preedit: String, cursor: (i32, i32) },
    Outputs,
    Closed(WlSurface),
    Call(Box<dyn FnOnce() + Send>),
}

enum Hold {
    Layer(LayerSurface),
    Lock(SessionLockSurface),
    Toplevel(XdgWindow),
}

impl Hold {
    fn surface(&self) -> &WlSurface {
        match self {
            Hold::Layer(s) => s.wl_surface(),
            Hold::Lock(s) => s.wl_surface(),
            Hold::Toplevel(s) => s.wl_surface(),
        }
    }
}

/// One piece of shared memory the size of the window.
struct Buffer {
    wl: WlBuffer,
    map: memmap2::MmapMut,
    size: (u32, u32),
    blank: bool,
    /// The compositor still reads it.
    busy: Arc<AtomicBool>,
    /// What was drawn into another buffer since this one was drawn, in physical pixels.
    stale: Vec<(i32, i32, i32, i32)>,
}

impl Buffer {
    fn pixels(&mut self) -> &mut [PremultipliedRgbaColor] {
        let len = self.size.0 as usize * self.size.1 as usize;
        // SAFETY: the mapping is page aligned and as long as the frame; the type is four bytes in the order of ABGR8888,
        // which is what the buffer was made as.
        unsafe { std::slice::from_raw_parts_mut(self.map.as_mut_ptr().cast::<PremultipliedRgbaColor>(), len) }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        self.wl.destroy();
    }
}

pub struct Win {
    hold: OnceCell<Hold>,
    window: slint::Window,
    renderer: SoftwareRenderer,
    viewport: OnceCell<WpViewport>,
    fraction: OnceCell<WpFractionalScaleV1>,
    effect: RefCell<Option<ExtBackgroundEffectSurfaceV1>>,
    size: Cell<(f32, f32)>,
    scale: Cell<f64>,
    configured: Cell<bool>,
    /// A frame was sent and the compositor has not asked for the next one.
    waiting: Cell<bool>,
    asked: Cell<bool>,
    dirty: Cell<bool>,
    buffers: RefCell<Vec<Buffer>>,
    /// Nothing in it is to be seen: it only takes presses, or waits.
    blank: Cell<bool>,
    last: Cell<usize>,
    /// The size of the last frame.
    stood: Cell<(f32, f32)>,
    name: String,
    title: RefCell<String>,
    /// On electronic paper: what is printed, since when a part of it stands inverted, and when it last changed.
    sheet: RefCell<Option<Sheet>>,
    turned: Cell<Option<Instant>>,
    changed: Cell<Option<Instant>>,
    region: RefCell<Vec<(i32, i32, i32, i32)>>,
    region_changed: Cell<bool>,
    cursor: Cell<CursorIcon>,
    hovered: Cell<bool>,
    frames: Cell<u64>,
    me: Weak<Win>,
}

impl WindowAdapter for Win {
    fn window(&self) -> &slint::Window {
        &self.window
    }

    fn renderer(&self) -> &dyn Renderer {
        &self.renderer
    }

    fn size(&self) -> PhysicalSize {
        let (w, h) = self.physical();
        PhysicalSize::new(w, h)
    }

    fn request_redraw(&self) {
        self.dirty.set(true);
    }

    fn internal(&self, _: InternalToken) -> Option<&dyn WindowAdapterInternal> {
        Some(self)
    }
}

impl WindowAdapterInternal for Win {
    fn set_mouse_cursor(&self, cursor: MouseCursorInner) -> MouseCursorHandling {
        let icon = match cursor {
            MouseCursorInner::BuiltIn(cursor) => match cursor {
                BuiltInMouseCursor::Pointer => CursorIcon::Pointer,
                BuiltInMouseCursor::Text => CursorIcon::Text,
                BuiltInMouseCursor::Crosshair => CursorIcon::Crosshair,
                BuiltInMouseCursor::Grab => CursorIcon::Grab,
                BuiltInMouseCursor::Grabbing => CursorIcon::Grabbing,
                BuiltInMouseCursor::NotAllowed => CursorIcon::NotAllowed,
                BuiltInMouseCursor::Move => CursorIcon::Move,
                BuiltInMouseCursor::ColResize => CursorIcon::ColResize,
                BuiltInMouseCursor::RowResize => CursorIcon::RowResize,
                _ => CursorIcon::Default,
            },
            _ => CursorIcon::Default,
        };
        if self.cursor.replace(icon) != icon {
            shared(|s| s.show_cursor(icon));
        }
        MouseCursorHandling::Platform
    }

    fn input_method_request(&self, request: InputMethodRequest) {
        shared(|s| {
            let Some(input) = &*s.text_input.borrow() else { return };
            match request {
                InputMethodRequest::Enable(at) | InputMethodRequest::Update(at) => {
                    let (o, z) = (at.cursor_rect_origin, at.cursor_rect_size);
                    if !s.composing.replace(true) {
                        input.enable();
                    }
                    let kind = match at.input_type {
                        slint::private_unstable_api::re_exports::InputType::Password => {
                            zwp_text_input_v3::ContentPurpose::Password
                        }
                        _ => zwp_text_input_v3::ContentPurpose::Normal,
                    };
                    input.set_content_type(zwp_text_input_v3::ContentHint::None, kind);
                    input.set_cursor_rectangle(o.x as i32, o.y as i32, z.width as i32, z.height as i32);
                }
                InputMethodRequest::Disable => {
                    s.composing.set(false);
                    input.disable();
                }
                _ => return,
            }
            input.commit();
        });
    }
}

impl Win {
    pub fn surface(&self) -> &WlSurface {
        self.hold.get().expect("the surface is made with the window").surface()
    }

    pub fn size(&self) -> (f32, f32) {
        self.size.get()
    }

    pub fn scale(&self) -> f32 {
        self.scale.get() as f32
    }

    pub fn hovered(&self) -> bool {
        self.hovered.get()
    }

    pub fn configured(&self) -> bool {
        self.configured.get()
    }

    pub fn waiting(&self) -> bool {
        self.waiting.get()
    }

    /// Slint's own walk through what can have the keyboard.
    pub fn walk(&self, back: bool) {
        let text = SharedString::from(char::from(if back { Key::Backtab } else { Key::Tab }));
        self.window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        self.window.dispatch_event(WindowEvent::KeyReleased { text });
    }

    /// The compositor took a frame since the last look: what moves goes on with this one.
    pub fn fresh(&self) -> bool {
        self.asked.replace(false)
    }

    /// The window is closed; its surface goes with the last of those who hold it.
    pub fn forget(&self) {
        self.configured.set(false);
        shared(|s| s.wins.borrow_mut().retain(|w| !std::ptr::eq(w.as_ptr(), self)));
        // (attached to nothing it is gone from the screen now, not when the last closure lets go of it)
        if !matches!(self.hold.get(), Some(Hold::Lock(_))) {
            self.surface().attach(None, 0, 0);
            self.surface().commit();
        }
    }

    fn physical(&self) -> (u32, u32) {
        let ((w, h), scale) = (self.size.get(), self.scale.get());
        (((w as f64 * scale).round() as u32).max(1), ((h as f64 * scale).round() as u32).max(1))
    }

    fn resized(&self, w: f32, h: f32) {
        let first = !self.configured.replace(true);
        if (w, h) != self.size.get() || first {
            self.size.set((w, h));
            self.window.dispatch_event(WindowEvent::Resized { size: LogicalSize::new(w, h) });
            self.dirty.set(true);
            app::resized(self.surface());
        }
    }

    fn rescale(&self, scale: f64) {
        if (self.scale.replace(scale) - scale).abs() > f64::EPSILON {
            self.window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale as f32 });
            let (w, h) = self.size.get();
            self.window.dispatch_event(WindowEvent::Resized { size: LogicalSize::new(w, h) });
            self.dirty.set(true);
            app::resized(self.surface());
        }
    }

    /// The parts of the window that take the pointer; None for all of it. It goes out with the next frame.
    pub fn set_input_region(&self, rects: Option<&[Bounds<Pixels>]>) {
        shared(|s| {
            let Some(rects) = rects else {
                self.surface().set_input_region(None);
                return;
            };
            if let Ok(region) = Region::new(&s.compositor) {
                for b in rects.iter().filter(|b| f32::from(b.size.width) > 0.0) {
                    let (x, y) = (f32::from(b.origin.x), f32::from(b.origin.y));
                    let (r, t) = (x + f32::from(b.size.width), y + f32::from(b.size.height));
                    region.add(
                        x.floor() as i32,
                        y.floor() as i32,
                        (r.ceil() - x.floor()) as i32,
                        (t.ceil() - y.floor()) as i32,
                    );
                }
                self.surface().set_input_region(Some(region.wl_region()));
            }
        });
        // (double-buffered: it counts from a commit on, and nothing else may change now)
        self.region_changed.set(true);
    }

    /// The parts whose background the compositor blurs, as rectangles.
    pub fn set_blur(&self, rects: Vec<(i32, i32, i32, i32)>) {
        if *self.region.borrow() == rects {
            return;
        }
        shared(|s| {
            if !s.can_blur() {
                return;
            }
            let mut effect = self.effect.borrow_mut();
            if effect.is_none() {
                *effect = s.effects.as_ref().map(|m| m.get_background_effect(self.surface(), &s.qh, GlobalData));
            }
            let Some(effect) = &*effect else { return };
            if rects.is_empty() {
                effect.set_blur_region(None);
            } else if let Ok(region) = Region::new(&s.compositor) {
                for &(x, y, w, h) in &rects {
                    region.add(x, y, w, h);
                }
                effect.set_blur_region(Some(region.wl_region()));
            }
            self.region_changed.set(true);
        });
        self.region.replace(rects);
    }

    pub fn set_title(&self, title: &str) {
        if let Some(Hold::Toplevel(window)) = self.hold.get()
            && self.title.replace(title.to_owned()) != title
        {
            window.set_title(title);
        }
    }

    /// While on, the compositor's own shortcuts come here as keys.
    pub fn grab_shortcuts(&self, on: bool) {
        shared(|s| {
            let mut held = s.inhibitor.borrow_mut();
            if let Some(held) = held.take() {
                held.destroy();
            }
            if on && let (Some(manager), Some(seat)) = (&s.inhibit, &*s.seat.borrow()) {
                *held = Some(manager.inhibit_shortcuts(self.surface(), seat, &s.qh, Quiet));
            }
        });
    }

    fn draw(&self, s: &Shared) {
        if !self.configured.get() || self.waiting.get() {
            return;
        }
        if !self.dirty.replace(false) {
            if self.region_changed.replace(false) && self.frames.get() > 0 {
                self.surface().commit();
            }
            return;
        }
        let mut buffers = self.buffers.borrow_mut();
        if self.blank.get() && self.viewport.get().is_some() {
            return self.draw_blank(s, &mut buffers);
        }
        let paper = s.paper.borrow().clone();
        if let Some((inks, still)) = paper {
            return self.print(s, &mut buffers, &inks, still);
        }
        let size = self.physical();
        buffers.retain(|b| b.size == size && !b.blank);
        let at = match buffers.iter().position(|b| !b.busy.load(Ordering::Acquire)) {
            Some(at) => at,
            None => match s.buffer(size) {
                Ok(mut buffer) => {
                    let all = (0, 0, size.0 as i32, size.1 as i32);
                    if buffers.is_empty() {
                        self.last.set(0);
                        let whole = LogicalRect::new(Default::default(), LogicalLength::new(1e5, 1e5));
                        self.renderer.mark_dirty_region(whole.into());
                    } else {
                        buffer.stale.push(all);
                    }
                    buffers.push(buffer);
                    buffers.len() - 1
                }
                Err(error) => {
                    log::error!("no memory for a frame of {size:?}: {error}");
                    return;
                }
            },
        };
        let stride = size.0 as usize * 4;
        // What the others were given since: copied, so the renderer draws only what is new.
        let last = self.last.get();
        let stale = std::mem::take(&mut buffers[at].stale);
        if !stale.is_empty() && last != at && last < buffers.len() {
            let [from, to] = buffers.get_disjoint_mut([last, at]).expect("two buffers");
            for (x, y, w, h) in stale {
                for line in y as usize..(y + h) as usize {
                    let range = line * stride + x as usize * 4..line * stride + (x + w) as usize * 4;
                    to.map[range.clone()].copy_from_slice(&from.map[range]);
                }
            }
        }
        let pixels = buffers[at].pixels();
        let drawn = self.render(pixels, size);
        self.dirty.set(false);
        let surface = self.surface();
        if drawn.is_empty() && self.frames.get() > 0 {
            if self.region_changed.replace(false) {
                surface.commit();
            }
            return;
        }
        for (i, other) in buffers.iter_mut().enumerate() {
            if i != at {
                other.stale.extend(&drawn);
                if other.stale.len() > 32 {
                    other.stale = vec![(0, 0, size.0 as i32, size.1 as i32)];
                }
            }
        }
        for (x, y, w, h) in drawn {
            surface.damage_buffer(x, y, w, h);
        }
        self.last.set(at);
        self.send(s, &buffers[at]);
    }

    /// Has Slint draw what is new; gives where that was.
    fn render(&self, pixels: &mut [PremultipliedRgbaColor], size: (u32, u32)) -> Vec<Rect> {
        let drawn = self.renderer.render(pixels, size.0 as usize);
        drawn
            .iter()
            .map(|(o, z)| (o.x.max(0), o.y.max(0), z.width as i32, z.height as i32))
            .map(|(x, y, w, h)| (x, y, w.min(size.0 as i32 - x), h.min(size.1 as i32 - y)))
            .filter(|r| r.2 > 0 && r.3 > 0)
            .collect()
    }

    /// The same on electronic paper (`src/paper.rs`): Slint draws on a page of ours, and the frame gets its print.
    fn print(&self, s: &Shared, buffers: &mut Vec<Buffer>, inks: &Rc<Inks>, still: bool) {
        let started = Instant::now();
        let size = self.physical();
        let all = (0, 0, size.0 as i32, size.1 as i32);
        buffers.retain(|b| b.size == size && !b.blank);
        let mut sheet = self.sheet.borrow_mut();
        if !sheet.as_ref().is_some_and(|of| of.is_of(size, inks)) {
            *sheet = Some(Sheet::new(size, inks.clone()));
            self.turned.set(None);
            buffers.clear();
        }
        let sheet = sheet.as_mut().expect("just made");
        let (page, whole) = sheet.page();
        if whole {
            self.renderer
                .mark_dirty_region(LogicalRect::new(Default::default(), LogicalLength::new(1e5, 1e5)).into());
        }
        let drawn = self.render(page, size);
        self.dirty.set(false);
        let (changed, pixels) = sheet.print(&drawn);
        let mut damage = changed.clone();
        if self.turned.get().is_some_and(|at| at.elapsed() >= paper::FLASH) {
            self.turned.set(None);
            damage.append(&mut sheet.inverted);
        }
        if paper::worth(&changed) {
            // One inversion for a change after a pause, and one for all windows; what goes on changing is only printed.
            let calm = self.changed.replace(Some(started)).is_none_or(|at| at.elapsed() > paper::CALM);
            let calm = calm && s.turned.get().is_none_or(|at| at.elapsed() > paper::CALM);
            if calm && !still {
                sheet.inverted = changed;
                self.turned.set(Some(started));
                s.turned.set(Some(started));
                let me = self.me.clone();
                slint::Timer::single_shot(paper::FLASH + Duration::from_millis(1), move || {
                    if let Some(me) = me.upgrade() {
                        me.dirty.set(true);
                    }
                });
            }
        }
        if damage.is_empty() {
            if self.region_changed.replace(false) && self.frames.get() > 0 {
                self.surface().commit();
            }
            return;
        }
        let at = match buffers.iter().position(|b| !b.busy.load(Ordering::Acquire)) {
            Some(at) => at,
            None => match s.buffer(size) {
                Ok(mut buffer) => {
                    buffer.stale.push(all);
                    buffers.push(buffer);
                    buffers.len() - 1
                }
                Err(error) => return log::error!("no memory for a frame of {size:?}: {error}"),
            },
        };
        for buffer in buffers.iter_mut() {
            buffer.stale.extend(&damage);
            if buffer.stale.len() > 32 || buffer.stale.contains(&all) {
                buffer.stale = vec![all];
            }
        }
        let stale = std::mem::take(&mut buffers[at].stale);
        let frame = buffers[at].pixels();
        stale.into_iter().for_each(|part| sheet.show(part, frame));
        for (x, y, w, h) in damage {
            self.surface().damage_buffer(x, y, w, h);
        }
        self.send(s, &buffers[at]);
        // (what tells of a change is no change itself)
        if pixels > 0 && !matches!(self.name.as_str(), showcase::COLOPHON | "kurashi-peek") {
            let ms = started.elapsed().as_secs_f32() * 1000.0;
            let of = size.0 as u64 * size.1 as u64;
            s.cost.replace(Some((self.name.clone(), of, Change { pixels, ms })));
        }
    }

    /// A few clear pixels stretched over all of it, in the place of a frame as large as the screen.
    fn draw_blank(&self, s: &Shared, buffers: &mut Vec<Buffer>) {
        self.dirty.set(false);
        if let [only] = &buffers[..]
            && only.blank
            && self.stood.get() == self.size.get()
        {
            if self.region_changed.replace(false) {
                self.surface().commit();
            }
            return;
        }
        match s.buffer(BLANK) {
            Ok(mut buffer) => {
                buffer.blank = true;
                self.sheet.take();
                self.surface().damage_buffer(0, 0, BLANK.0 as i32, BLANK.1 as i32);
                buffers.clear();
                buffers.push(buffer);
                self.send(s, &buffers[0]);
            }
            Err(error) => log::error!("no memory for a clear frame: {error}"),
        }
    }

    fn send(&self, s: &Shared, buffer: &Buffer) {
        let surface = self.surface();
        surface.frame(&s.qh, Asked(self.me.as_ptr() as usize));
        buffer.busy.store(true, Ordering::Release);
        surface.attach(Some(&buffer.wl), 0, 0);
        if let Some(viewport) = self.viewport.get() {
            let (w, h) = self.size.get();
            viewport.set_destination(w.round().max(1.0) as i32, h.round().max(1.0) as i32);
        }
        surface.commit();
        self.stood.set(self.size.get());
        self.region_changed.set(false);
        self.waiting.set(true);
        self.frames.set(self.frames.get() + 1);
        s.rest.start(slint::TimerMode::SingleShot, REST, rest);
    }

    /// Makes the elements of the last build, so that they tell their places. A drawn frame does this too, but a blank
    /// window draws none.
    pub fn settle(&self) {
        WindowInner::from_pub(&self.window).ensure_tree_instantiated();
    }

    pub fn set_blank(&self, blank: bool) {
        if self.blank.replace(blank) != blank {
            self.dirty.set(true);
        }
    }
}

/// Whose change it was, how many pixels that window has, and what it took.
type Cost = (String, u64, Change);

pub fn last_change() -> Option<Cost> {
    shared(|s| s.cost.borrow().clone())
}

/// Prints every window on electronic paper from now on. True when the inks are others than before.
pub fn paper(inks: Inks, still: bool) -> bool {
    shared(|s| {
        let mut paper = s.paper.borrow_mut();
        let same = paper.as_ref().filter(|(of, _)| **of == inks).map(|(of, _)| of.clone());
        let new = same.is_none();
        *paper = Some((same.unwrap_or_else(|| Rc::new(inks)), still));
        if new {
            s.all().iter().for_each(|win| win.dirty.set(true));
        }
        new
    })
}

const BLANK: (u32, u32) = (24, 24);

/// How long after the last frame of any window the memory of the frames goes back.
const REST: Duration = Duration::from_secs(2);

/// The compositor has its own copy of what is on the screen, so at rest the frames are given up; the next one is drawn
/// whole.
fn rest() {
    unsafe extern "C" {
        fn malloc_trim(pad: usize) -> i32;
    }
    shared(|s| {
        for win in s.all() {
            let mut buffers = win.buffers.borrow_mut();
            if buffers.iter().all(|b| !b.blank && !b.busy.load(Ordering::Acquire)) {
                buffers.clear();
                if let Some(sheet) = &mut *win.sheet.borrow_mut() {
                    sheet.rest();
                }
            }
        }
    });
    // SAFETY: glibc's own, callable at any time.
    unsafe { malloc_trim(0) };
}

impl Drop for Win {
    fn drop(&mut self) {
        if let Some(effect) = self.effect.borrow_mut().take() {
            effect.destroy();
        }
        if let Some(fraction) = self.fraction.get() {
            fraction.destroy();
        }
        if let Some(viewport) = self.viewport.get() {
            viewport.destroy();
        }
    }
}

/// What windows need of the connection. It outlives them all.
pub struct Shared {
    conn: Connection,
    qh: QueueHandle<Wl>,
    compositor: CompositorState,
    layers: Option<LayerShell>,
    xdg: Option<XdgShell>,
    locks: SessionLockState,
    lock: RefCell<Option<SessionLock>>,
    effects: Option<ExtBackgroundEffectManagerV1>,
    blurs: Cell<bool>,
    viewporter: Option<WpViewporter>,
    fractions: Option<WpFractionalScaleManagerV1>,
    inhibit: Option<ZwpKeyboardShortcutsInhibitManagerV1>,
    inhibitor: RefCell<Option<ZwpKeyboardShortcutsInhibitorV1>>,
    text_inputs: Option<ZwpTextInputManagerV3>,
    text_input: RefCell<Option<ZwpTextInputV3>>,
    composing: Cell<bool>,
    seat: RefCell<Option<WlSeat>>,
    pointer: RefCell<Option<ThemedPointer>>,
    shm: WlShm,
    wins: RefCell<Vec<Weak<Win>>>,
    outputs: RefCell<Vec<(WlOutput, Output)>>,
    queue: RefCell<VecDeque<Ev>>,
    calls: calloop::channel::Sender<Ev>,
    clipboard: OnceCell<smithay_clipboard::Clipboard>,
    quit: Cell<bool>,
    mods: Cell<Mods>,
    rest: slint::Timer,
    /// The inks of the electronic paper, while the showcase is on, and whether nothing may flash.
    paper: RefCell<Option<(Rc<Inks>, bool)>>,
    cost: RefCell<Option<Cost>>,
    /// When a part of any window was last inverted.
    turned: Cell<Option<Instant>>,
}

thread_local! {
    static SHARED: OnceCell<Rc<Shared>> = const { OnceCell::new() };
    /// The role of the window that Slint is about to ask an adapter for.
    static NEXT: RefCell<Option<Rc<Win>>> = const { RefCell::new(None) };
}

fn shared<R>(f: impl FnOnce(&Shared) -> R) -> R {
    let shared = SHARED.with(|s| s.get().cloned()).expect("the platform runs");
    f(&shared)
}

impl Shared {
    fn show_cursor(&self, icon: CursorIcon) {
        if let Some(pointer) = &*self.pointer.borrow() {
            let _ = pointer.set_cursor(&self.conn, icon);
        }
    }

    fn can_blur(&self) -> bool {
        self.blurs.get()
    }

    fn buffer(&self, size: (u32, u32)) -> std::io::Result<Buffer> {
        let (w, h) = (size.0 as i32, size.1 as i32);
        let len = w as usize * h as usize * 4;
        let fd = rustix::fs::memfd_create("kurashi-slint", rustix::fs::MemfdFlags::CLOEXEC)?;
        rustix::fs::ftruncate(&fd, len as u64)?;
        // SAFETY: the file is ours alone but for the compositor, which only reads it.
        let map = unsafe { memmap2::MmapMut::map_mut(&fd)? };
        let pool = self.shm.create_pool(fd.as_fd(), len as i32, &self.qh, Quiet);
        let busy = Arc::new(AtomicBool::new(false));
        let wl = pool.create_buffer(0, w, h, w * 4, wl_shm::Format::Abgr8888, &self.qh, Released(busy.clone()));
        pool.destroy();
        Ok(Buffer { wl, map, size, blank: false, busy, stale: Vec::new() })
    }

    fn win(&self, surface: &WlSurface) -> Option<Rc<Win>> {
        self.wins.borrow().iter().filter_map(Weak::upgrade).find(|w| w.surface() == surface)
    }

    fn all(&self) -> Vec<Rc<Win>> {
        let mut wins = self.wins.borrow_mut();
        wins.retain(|w| w.strong_count() > 0);
        wins.iter().filter_map(Weak::upgrade).collect()
    }
}

/// Makes the surface and runs `build`, which makes the Slint component that lives on it.
pub fn open<R>(
    role: Role,
    namespace: &str,
    output: Option<u32>,
    build: impl FnOnce() -> R,
) -> Option<(Rc<Win>, R)> {
    let win = shared(|s| {
        let on = s.outputs.borrow().iter().find(|(_, o)| Some(o.id) == output).map(|(wl, _)| wl.clone());
        let surface = s.compositor.create_surface(&s.qh);
        let mut size = (0.0, 0.0);
        let hold = match &role {
            Role::Layer(spec) => {
                let layers = s.layers.as_ref()?;
                let layer = layers.create_layer_surface(
                    &s.qh,
                    surface,
                    spec.layer,
                    Some(namespace.to_owned()),
                    on.as_ref(),
                );
                layer.set_anchor(spec.anchor);
                layer.set_size(spec.width.round().max(0.0) as u32, spec.height.round().max(0.0) as u32);
                let [t, r, b, l] = spec.margin.map(|m| m.round() as i32);
                layer.set_margin(t, r, b, l);
                layer.set_exclusive_zone(spec.zone.round() as i32);
                layer.set_keyboard_interactivity(spec.keys);
                Hold::Layer(layer)
            }
            Role::Lock => {
                let mut lock = s.lock.borrow_mut();
                if lock.is_none() {
                    *lock = s.locks.lock(&s.qh).ok();
                }
                Hold::Lock(lock.as_ref()?.create_lock_surface(surface, &on?, &s.qh))
            }
            Role::Toplevel { title, app_id, size: want } => {
                let window = s.xdg.as_ref()?.create_window(surface, WindowDecorations::ServerDefault, &s.qh);
                window.set_title(title.as_str());
                window.set_app_id(app_id.as_str());
                size = *want;
                Hold::Toplevel(window)
            }
        };
        let win = Rc::new_cyclic(|me: &Weak<Win>| Win {
            hold: OnceCell::new(),
            window: slint::Window::new(me.clone()),
            renderer: SoftwareRenderer::new_with_repaint_buffer_type(RepaintBufferType::ReusedBuffer),
            viewport: OnceCell::new(),
            fraction: OnceCell::new(),
            effect: RefCell::default(),
            size: Cell::new(size),
            scale: Cell::new(1.0),
            configured: Cell::new(false),
            waiting: Cell::new(false),
            asked: Cell::new(true),
            dirty: Cell::new(true),
            buffers: RefCell::default(),
            blank: Cell::new(false),
            last: Cell::new(0),
            stood: Cell::default(),
            name: namespace.to_owned(),
            title: RefCell::default(),
            sheet: RefCell::default(),
            turned: Cell::default(),
            changed: Cell::default(),
            region: RefCell::default(),
            region_changed: Cell::new(false),
            cursor: Cell::new(CursorIcon::Default),
            hovered: Cell::new(false),
            frames: Cell::new(0),
            me: me.clone(),
        });
        let id = Rc::as_ptr(&win) as usize;
        if let Some(viewporter) = &s.viewporter {
            let _ = win.viewport.set(viewporter.get_viewport(hold.surface(), &s.qh, Quiet));
            if let Some(fractions) = &s.fractions {
                let _ = win.fraction.set(fractions.get_fractional_scale(hold.surface(), &s.qh, Asked(id)));
            }
        }
        match &hold {
            Hold::Layer(layer) => layer.commit(),
            Hold::Toplevel(window) => window.commit(),
            // (a lock surface is configured without a commit, and one before that is an error)
            Hold::Lock(_) => {}
        }
        let _ = win.hold.set(hold);
        s.wins.borrow_mut().push(Rc::downgrade(&win));
        Some(win)
    })?;
    NEXT.set(Some(win.clone()));
    let built = build();
    NEXT.set(None);
    Some((win, built))
}

/// Puts another place on a layer window that is open.
pub fn place(win: &Win, spec: &Spec) {
    if let Some(Hold::Layer(layer)) = win.hold.get() {
        layer.set_anchor(spec.anchor);
        layer.set_size(spec.width.round().max(0.0) as u32, spec.height.round().max(0.0) as u32);
        let [t, r, b, l] = spec.margin.map(|m| m.round() as i32);
        layer.set_margin(t, r, b, l);
        layer.set_exclusive_zone(spec.zone.round() as i32);
        layer.set_keyboard_interactivity(spec.keys);
        layer.set_layer(spec.layer);
        layer.commit();
    }
}

pub fn outputs() -> Vec<Output> {
    shared(|s| s.outputs.borrow().iter().map(|(_, o)| o.clone()).collect())
}

pub fn can_blur() -> bool {
    shared(Shared::can_blur)
}

/// Whether this process holds the session lock.
pub fn held() -> bool {
    shared(|s| s.lock.borrow().is_some())
}

/// Ends the session lock. Its surfaces go after this.
pub fn unlock() {
    shared(|s| {
        if let Some(lock) = s.lock.borrow_mut().take() {
            lock.unlock();
            // (the compositor must have it before the surfaces go)
            let _ = s.conn.roundtrip();
        }
    });
}

/// Runs a closure on the thread of the windows.
pub fn caller() -> impl Fn(Box<dyn FnOnce() + Send>) + Send + Clone + 'static {
    let calls = shared(|s| s.calls.clone());
    move |f| {
        let _ = calls.send(Ev::Call(f));
    }
}

pub fn quit() {
    shared(|s| s.quit.set(true));
}

impl Shared {
    /// Made on first use: it has a thread and a queue of its own.
    fn board(&self) -> Option<&smithay_clipboard::Clipboard> {
        Some(self.clipboard.get_or_init(|| {
            // SAFETY: the display lives as long as the process does.
            unsafe { smithay_clipboard::Clipboard::new(self.conn.backend().display_ptr().cast()) }
        }))
    }
}

struct Plat {
    calls: calloop::channel::Sender<Ev>,
}

impl Platform for Plat {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        match NEXT.take() {
            Some(win) => Ok(win),
            None => Err(PlatformError::Other("a window is opened by platform::open only".into())),
        }
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        struct Proxy(calloop::channel::Sender<Ev>);
        impl EventLoopProxy for Proxy {
            fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
                self.invoke_from_event_loop(Box::new(quit))
            }

            fn invoke_from_event_loop(&self, f: Box<dyn FnOnce() + Send>) -> Result<(), slint::EventLoopError> {
                self.0.send(Ev::Call(f)).map_err(|_| slint::EventLoopError::EventLoopTerminated)
            }
        }
        Some(Box::new(Proxy(self.calls.clone())))
    }

    /// The caret stands still: a blinking one would draw a frame twice a second for as long as a field is open.
    fn cursor_flash_cycle(&self) -> Duration {
        Duration::ZERO
    }

    fn set_clipboard_text(&self, text: &str, board: Board) {
        shared(|s| {
            let Some(c) = s.board() else { return };
            match board {
                Board::DefaultClipboard => c.store(text),
                _ => c.store_primary(text),
            }
        });
    }

    fn clipboard_text(&self, board: Board) -> Option<String> {
        shared(|s| match board {
            Board::DefaultClipboard => s.board()?.load().ok(),
            _ => s.board()?.load_primary().ok(),
        })
    }
}

/// The state SCTK's handlers work on; what they learn goes into the queue, and is told to the windows after them.
pub struct Wl {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    shm: Shm,
    effects: BackgroundEffectState,
    shared: Rc<Shared>,
    handle: LoopHandle<'static, Wl>,
    keyboard: Option<WlKeyboard>,
    focus: Option<WlSurface>,
    /// As the compositor last said, before the views have heard of it: a key may come in the same turn.
    held: Mods,
    touch: Option<WlTouch>,
    touched: Vec<(i32, WlSurface, (f64, f64))>,
    /// What an input method is composing, until its `done`.
    commit: Option<String>,
    preedit: (String, i32, i32),
    had_preedit: bool,
}

/// Connects, makes the platform Slint's, runs `start`, then the loop until [`quit`].
pub fn run(start: impl FnOnce()) -> Result<(), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init::<Wl>(&conn)?;
    let qh = queue.handle();
    let mut events: EventLoop<'static, Wl> = EventLoop::try_new()?;
    let handle = events.handle();
    WaylandSource::new(conn.clone(), queue).insert(handle.clone()).map_err(|e| e.error)?;
    let (calls, inbox) = calloop::channel::channel::<Ev>();
    handle
        .insert_source(inbox, |event, _, wl| {
            if let calloop::channel::Event::Msg(event) = event {
                wl.shared.queue.borrow_mut().push_back(event);
            }
        })
        .map_err(|e| e.error)?;
    slint::platform::set_platform(Box::new(Plat { calls: calls.clone() }))?;
    let shm = Shm::bind(&globals, &qh)?;
    let effects = BackgroundEffectState::new(&globals, &qh);
    let shared = Rc::new(Shared {
        conn: conn.clone(),
        compositor: CompositorState::bind(&globals, &qh)?,
        layers: LayerShell::bind(&globals, &qh).ok(),
        xdg: XdgShell::bind(&globals, &qh).ok(),
        locks: SessionLockState::new(&globals, &qh),
        lock: RefCell::default(),
        effects: effects.ext_background_effect_manager_v1().ok().cloned(),
        blurs: Cell::new(false),
        viewporter: globals.bind(&qh, 1..=1, Quiet).ok(),
        fractions: globals.bind(&qh, 1..=1, Quiet).ok(),
        inhibit: globals.bind(&qh, 1..=1, Quiet).ok(),
        inhibitor: RefCell::default(),
        text_inputs: globals.bind(&qh, 1..=1, Quiet).ok(),
        text_input: RefCell::default(),
        composing: Cell::new(false),
        seat: RefCell::default(),
        pointer: RefCell::default(),
        shm: shm.wl_shm().clone(),
        wins: RefCell::default(),
        outputs: RefCell::default(),
        queue: RefCell::default(),
        calls,
        clipboard: OnceCell::new(),
        quit: Cell::new(false),
        mods: Cell::default(),
        rest: slint::Timer::default(),
        paper: RefCell::default(),
        cost: RefCell::default(),
        turned: Cell::default(),
        qh: qh.clone(),
    });
    SHARED.with(|s| s.set(shared.clone())).map_err(|_| "the platform runs twice")?;
    let mut wl = Wl {
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        shm,
        effects,
        shared: shared.clone(),
        handle,
        keyboard: None,
        focus: None,
        held: Mods::default(),
        touch: None,
        touched: Vec::new(),
        commit: None,
        preedit: Default::default(),
        had_preedit: false,
    };
    // (the outputs' names and the blur capability come with the first two answers)
    for _ in 0..2 {
        events.dispatch(Some(Duration::from_millis(50)), &mut wl)?;
        conn.roundtrip()?;
    }
    start();
    while !shared.quit.get() {
        slint::platform::update_timers_and_animations();
        loop {
            let next = shared.queue.borrow_mut().pop_front();
            let Some(event) = next else { break };
            deliver(&shared, event);
        }
        app::turn();
        for win in shared.all() {
            win.draw(&shared);
            // Slint's own transitions: another frame when the compositor asks for it.
            if win.window.has_active_animations() {
                win.dirty.set(true);
            }
        }
        conn.flush()?;
        let mut wait = slint::platform::duration_until_next_timer_update();
        if !shared.queue.borrow().is_empty() {
            wait = Some(Duration::ZERO);
        } else if let Some(soon) = app::wait() {
            wait = Some(wait.map_or(soon, |w| w.min(soon)));
        } else if shared.all().iter().any(|w| w.dirty.get() && w.configured.get() && !w.waiting.get()) {
            wait = Some(wait.map_or(Duration::from_millis(8), |w| w.min(Duration::from_millis(8))));
        }
        events.dispatch(wait, &mut wl)?;
    }
    conn.flush()?;
    Ok(())
}

fn deliver(s: &Shared, event: Ev) {
    match event {
        Ev::Call(f) => f(),
        Ev::Outputs => app::outputs_changed(),
        Ev::Closed(surface) => app::closed(&surface),
        Ev::Pointer(surface, event) => {
            if let Some(win) = s.win(&surface) {
                win.window.dispatch_event(event);
            }
        }
        Ev::Hover(surface, on) => {
            if let Some(win) = s.win(&surface) {
                win.hovered.set(on);
                if on {
                    s.show_cursor(win.cursor.get());
                }
                app::hovered(&surface);
            }
        }
        Ev::Touch(surface, id, at, phase) => {
            if let Some(win) = s.win(&surface) {
                win.window.dispatch_event(WindowEvent::internal(InternalEvent::Touch {
                    id,
                    position: LogicalPoint::new(at.0 as f32, at.1 as f32),
                    phase,
                    event_time: None,
                    history: Default::default(),
                }));
            }
        }
        Ev::Active(surface, on) => {
            if let Some(win) = s.win(&surface) {
                win.window.dispatch_event(WindowEvent::WindowActiveChanged(on));
                app::active(&surface, on);
            }
        }
        Ev::Mods(surface, mods, caps) => {
            if let Some(win) = s.win(&surface) {
                let was = s.mods.replace(mods);
                for (key, was, now) in [
                    (Key::Shift, was.shift, mods.shift),
                    (Key::Control, was.ctrl, mods.ctrl),
                    (Key::Alt, was.alt, mods.alt),
                    (Key::Meta, was.logo, mods.logo),
                ] {
                    let text = SharedString::from(char::from(key));
                    if now && !was {
                        win.window.dispatch_event(WindowEvent::KeyPressed { text });
                    } else if was && !now {
                        win.window.dispatch_event(WindowEvent::KeyReleased { text });
                    }
                }
                app::modifiers(&surface, mods, caps);
            }
        }
        Ev::Key(surface, press, text) => {
            let Some(win) = s.win(&surface) else { return };
            if app::key(&surface, &press, true) {
                return;
            }
            let repeat = press.repeat;
            let taken = text.is_some_and(|text| {
                let event =
                    if repeat { WindowEvent::KeyPressRepeated { text } } else { WindowEvent::KeyPressed { text } };
                matches!(
                    win.window.dispatch_event_with_result(event),
                    Ok(slint::platform::WindowEventDispatchResult::Accepted)
                )
            });
            if !taken {
                app::key(&surface, &press, false);
            }
        }
        Ev::KeyUp(surface, text) => {
            if let Some(win) = s.win(&surface) {
                win.window.dispatch_event(WindowEvent::KeyReleased { text });
            }
        }
        Ev::Compose { surface, commit, preedit, cursor } => {
            let Some(win) = s.win(&surface) else { return };
            if let Some(text) = commit {
                let mut event =
                    InternalKeyEvent { event_type: KeyEventType::CommitComposition, ..Default::default() };
                event.key_event.text = text.into();
                win.window.dispatch_event(WindowEvent::internal(InternalEvent::Key(event)));
            }
            let event = InternalKeyEvent {
                event_type: KeyEventType::UpdateComposition,
                preedit_selection: (cursor.0 >= 0).then_some(cursor.0..cursor.1.max(cursor.0)),
                preedit_text: preedit.into(),
                ..Default::default()
            };
            win.window.dispatch_event(WindowEvent::internal(InternalEvent::Key(event)));
        }
    }
}

// ---------------------------------------------------------------- what the compositor says

/// Objects whose events tell nothing a window needs.
struct Quiet;

macro_rules! quiet {
    ($($proxy:ty => $event:ty),* $(,)?) => {$(
        impl Dispatch2<$proxy, Wl> for Quiet {
            fn event(&self, _: &mut Wl, _: &$proxy, _: $event, _: &Connection, _: &QueueHandle<Wl>) {}
        }
    )*};
}

quiet! {
    WlShmPool => wl_shm_pool::Event,
    WpViewporter => wp_viewporter::Event,
    WpViewport => wp_viewport::Event,
    WpFractionalScaleManagerV1 => wp_fractional_scale_manager_v1::Event,
    ZwpKeyboardShortcutsInhibitManagerV1 => zwp_keyboard_shortcuts_inhibit_manager_v1::Event,
    ZwpKeyboardShortcutsInhibitorV1 => zwp_keyboard_shortcuts_inhibitor_v1::Event,
    ZwpTextInputManagerV3 => zwp_text_input_manager_v3::Event,
}

/// The compositor is done with a buffer.
struct Released(Arc<AtomicBool>);

impl Dispatch2<WlBuffer, Wl> for Released {
    fn event(&self, _: &mut Wl, _: &WlBuffer, _: wl_buffer::Event, _: &Connection, _: &QueueHandle<Wl>) {
        self.0.store(false, Ordering::Release);
    }
}

/// An answer for the window at this address (compared only, never followed).
struct Asked(usize);

impl Asked {
    fn win(&self, wl: &Wl) -> Option<Rc<Win>> {
        wl.shared.wins.borrow().iter().find(|w| w.as_ptr() as usize == self.0).and_then(Weak::upgrade)
    }
}

impl Dispatch2<WlCallback, Wl> for Asked {
    fn event(&self, wl: &mut Wl, _: &WlCallback, _: wl_callback::Event, _: &Connection, _: &QueueHandle<Wl>) {
        if let Some(win) = self.win(wl) {
            win.waiting.set(false);
            win.asked.set(true);
        }
    }
}

impl Dispatch2<WpFractionalScaleV1, Wl> for Asked {
    fn event(
        &self,
        wl: &mut Wl,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &Connection,
        _: &QueueHandle<Wl>,
    ) {
        if let (wp_fractional_scale_v1::Event::PreferredScale { scale }, Some(win)) = (event, self.win(wl)) {
            win.rescale(scale as f64 / 120.0);
        }
    }
}

struct Typing;

impl Dispatch2<ZwpTextInputV3, Wl> for Typing {
    fn event(
        &self,
        wl: &mut Wl,
        input: &ZwpTextInputV3,
        event: zwp_text_input_v3::Event,
        _: &Connection,
        _: &QueueHandle<Wl>,
    ) {
        use zwp_text_input_v3::Event;
        match event {
            Event::Enter { .. } => {
                if wl.shared.composing.get() {
                    input.enable();
                    input.commit();
                }
            }
            Event::Leave { .. } => {
                input.disable();
                input.commit();
            }
            Event::PreeditString { text, cursor_begin, cursor_end } => {
                wl.preedit = (text.unwrap_or_default(), cursor_begin, cursor_end);
            }
            Event::CommitString { text } => wl.commit = text,
            Event::Done { .. } => {
                let (preedit, a, b) = std::mem::take(&mut wl.preedit);
                let commit = wl.commit.take();
                if let Some(surface) = wl.focus.clone()
                    && (commit.is_some() || !preedit.is_empty() || wl.had_preedit)
                {
                    wl.had_preedit = !preedit.is_empty();
                    wl.shared.queue.borrow_mut().push_back(Ev::Compose {
                        surface,
                        commit,
                        preedit,
                        cursor: (a, b),
                    });
                }
            }
            _ => {}
        }
    }
}

impl CompositorHandler for Wl {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &WlSurface, scale: i32) {
        // Without fractional scales the whole one is all there is.
        if let Some(win) = self.shared.win(surface).filter(|w| w.fraction.get().is_none()) {
            if win.viewport.get().is_none() {
                surface.set_buffer_scale(scale);
            }
            win.rescale(scale as f64);
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: wl_output::Transform) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
}

impl Wl {
    fn read_outputs(&mut self) {
        let list: Vec<_> = self
            .outputs
            .outputs()
            .filter_map(|wl| {
                let info = self.outputs.info(&wl)?;
                let (w, h) = info.logical_size.or_else(|| {
                    let mode = info.modes.iter().find(|m| m.current)?;
                    Some((
                        mode.dimensions.0 / info.scale_factor.max(1),
                        mode.dimensions.1 / info.scale_factor.max(1),
                    ))
                })?;
                let name = info.name.unwrap_or_else(|| "*".into()).into();
                Some((wl, Output { id: info.id, name, width: w as f32, height: h as f32 }))
            })
            .collect();
        if *self.shared.outputs.borrow() != list {
            self.shared.outputs.replace(list);
            self.shared.queue.borrow_mut().push_back(Ev::Outputs);
        }
    }

    fn tell(&self, event: Ev) {
        self.shared.queue.borrow_mut().push_back(event);
    }
}

impl OutputHandler for Wl {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        self.read_outputs();
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        self.read_outputs();
    }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        self.shared.outputs.borrow_mut().retain(|(o, _)| *o != output);
        self.tell(Ev::Outputs);
    }
}

impl LayerShellHandler for Wl {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        self.tell(Ev::Closed(layer.wl_surface().clone()));
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        c: LayerSurfaceConfigure,
        _: u32,
    ) {
        if let Some(win) = self.shared.win(layer.wl_surface()) {
            win.resized(c.new_size.0.max(1) as f32, c.new_size.1.max(1) as f32);
        }
    }
}

impl WindowHandler for Wl {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, window: &XdgWindow) {
        self.tell(Ev::Closed(window.wl_surface().clone()));
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, window: &XdgWindow, c: WindowConfigure, _: u32) {
        if let Some(win) = self.shared.win(window.wl_surface()) {
            let (w, h) = win.size.get();
            let pick = |new: Option<std::num::NonZeroU32>, old: f32| new.map_or(old, |n| n.get() as f32);
            win.resized(pick(c.new_size.0, w), pick(c.new_size.1, h));
        }
    }
}

impl SessionLockHandler for Wl {
    fn locked(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {}
    fn finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        log::warn!("the compositor ended the session lock, or another program holds it");
        self.shared.lock.replace(None);
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: SessionLockSurface,
        c: SessionLockSurfaceConfigure,
        _: u32,
    ) {
        if let Some(win) = self.shared.win(surface.wl_surface()) {
            win.resized(c.new_size.0.max(1) as f32, c.new_size.1.max(1) as f32);
        }
    }
}

impl BackgroundEffectHandler for Wl {
    fn background_effect_state(&mut self) -> &mut BackgroundEffectState {
        &mut self.effects
    }
    fn update_capabilities(&mut self) {
        let blurs = self.effects.capabilities().is_some_and(|c| c.contains(Effects::Blur));
        self.shared.blurs.set(blurs);
    }
}

impl SeatHandler for Wl {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: WlSeat, cap: Capability) {
        self.shared.seat.replace(Some(seat.clone()));
        match cap {
            Capability::Keyboard if self.keyboard.is_none() => {
                let repeat = Box::new(|wl: &mut Wl, _: &WlKeyboard, event: KeyEvent| wl.pressed(event, true));
                self.keyboard =
                    self.seats.get_keyboard_with_repeat(qh, &seat, None, self.handle.clone(), repeat).ok();
                if let Some(manager) = &self.shared.text_inputs {
                    self.shared.text_input.replace(Some(manager.get_text_input(&seat, qh, Typing)));
                }
            }
            Capability::Pointer if self.shared.pointer.borrow().is_none() => {
                let surface = self.shared.compositor.create_surface(qh);
                let pointer = self
                    .seats
                    .get_pointer_with_theme::<_, ()>(qh, &seat, self.shm.wl_shm(), surface, ThemeSpec::default())
                    .ok();
                self.shared.pointer.replace(pointer);
            }
            Capability::Touch if self.touch.is_none() => self.touch = self.seats.get_touch(qh, &seat).ok(),
            _ => {}
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, cap: Capability) {
        match cap {
            Capability::Keyboard => {
                if let Some(keyboard) = self.keyboard.take() {
                    keyboard.release();
                }
                if let Some(input) = self.shared.text_input.take() {
                    input.destroy();
                }
            }
            Capability::Pointer => drop(self.shared.pointer.take()),
            Capability::Touch => {
                if let Some(touch) = self.touch.take() {
                    touch.release();
                }
            }
            _ => {}
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
}

/// The name a view knows a key by, and the key Slint knows it by.
fn named(k: Keysym) -> Option<(&'static str, Option<Key>)> {
    Some(match k {
        Keysym::Escape => ("escape", Some(Key::Escape)),
        Keysym::BackSpace => ("backspace", Some(Key::Backspace)),
        Keysym::Return | Keysym::KP_Enter => ("enter", Some(Key::Return)),
        Keysym::Tab => ("tab", Some(Key::Tab)),
        Keysym::ISO_Left_Tab => ("tab", Some(Key::Backtab)),
        Keysym::space => ("space", Some(Key::Space)),
        Keysym::Left | Keysym::KP_Left => ("left", Some(Key::LeftArrow)),
        Keysym::Right | Keysym::KP_Right => ("right", Some(Key::RightArrow)),
        Keysym::Up | Keysym::KP_Up => ("up", Some(Key::UpArrow)),
        Keysym::Down | Keysym::KP_Down => ("down", Some(Key::DownArrow)),
        Keysym::Home | Keysym::KP_Home => ("home", Some(Key::Home)),
        Keysym::End | Keysym::KP_End => ("end", Some(Key::End)),
        Keysym::Page_Up | Keysym::KP_Page_Up => ("pageup", Some(Key::PageUp)),
        Keysym::Page_Down | Keysym::KP_Page_Down => ("pagedown", Some(Key::PageDown)),
        Keysym::Delete | Keysym::KP_Delete => ("delete", Some(Key::Delete)),
        Keysym::Insert | Keysym::KP_Insert => ("insert", Some(Key::Insert)),
        Keysym::Menu => ("menu", Some(Key::Menu)),
        Keysym::Print => ("print", None),
        Keysym::Pause => ("pause", None),
        _ => return None,
    })
}

fn slint_text(event: &KeyEvent, mods: Mods) -> Option<SharedString> {
    if let Some((_, key)) = named(event.keysym) {
        return key.map(|key| SharedString::from(char::from(key)));
    }
    if mods.ctrl || mods.logo || mods.alt {
        // (with Ctrl held the typed text is a control character, not the letter)
        return event.keysym.key_char().map(SharedString::from);
    }
    event.utf8.as_deref().filter(|s| !s.is_empty() && !s.chars().any(char::is_control)).map(SharedString::from)
}

impl Wl {
    fn pressed(&mut self, event: KeyEvent, repeat: bool) {
        let Some(surface) = self.focus.clone() else { return };
        // (a modifier alone is no key: a shortcut that is being recorded would end with it)
        if event.keysym.is_modifier_key() {
            return;
        }
        let mods = self.held;
        let key = match named(event.keysym) {
            Some((name, _)) => name.to_owned(),
            None => match event.keysym.key_char() {
                Some(c) => c.to_lowercase().collect(),
                None => event.keysym.name().unwrap_or_default().trim_start_matches("XK_").to_lowercase(),
            },
        };
        let text = event.utf8.clone().filter(|s| !s.is_empty() && !s.chars().any(char::is_control));
        let slint = slint_text(&event, mods);
        self.tell(Ev::Key(surface, Press { key, text, mods, repeat }, slint));
    }
}

impl KeyboardHandler for Wl {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        surface: &WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        self.focus = Some(surface.clone());
        self.tell(Ev::Active(surface.clone(), true));
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, surface: &WlSurface, _: u32) {
        self.held = Mods::default();
        self.tell(Ev::Mods(surface.clone(), Mods::default(), false));
        self.tell(Ev::Active(surface.clone(), false));
        self.focus = None;
    }
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, event: KeyEvent) {
        self.pressed(event, false);
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, event: KeyEvent) {
        self.pressed(event, true);
    }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, event: KeyEvent) {
        if let (Some(surface), Some(text)) = (self.focus.clone(), slint_text(&event, self.held)) {
            self.tell(Ev::KeyUp(surface, text));
        }
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        let mods = Mods { ctrl: m.ctrl, alt: m.alt, shift: m.shift, logo: m.logo };
        self.held = mods;
        if let Some(surface) = self.focus.clone() {
            self.tell(Ev::Mods(surface, mods, m.caps_lock));
        }
    }
}

impl PointerHandler for Wl {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlPointer, events: &[PointerEvent]) {
        let button = |b: u32| match b {
            0x110 => PointerEventButton::Left,
            0x111 => PointerEventButton::Right,
            0x112 => PointerEventButton::Middle,
            _ => PointerEventButton::Other,
        };
        for e in events {
            let position = LogicalPosition::new(e.position.0 as f32, e.position.1 as f32);
            let event = match &e.kind {
                PointerEventKind::Enter { .. } => {
                    self.tell(Ev::Hover(e.surface.clone(), true));
                    WindowEvent::PointerMoved { position }
                }
                PointerEventKind::Leave { .. } => {
                    self.tell(Ev::Hover(e.surface.clone(), false));
                    WindowEvent::PointerExited
                }
                PointerEventKind::Motion { .. } => WindowEvent::PointerMoved { position },
                PointerEventKind::Press { button: b, .. } => {
                    WindowEvent::PointerPressed { position, button: button(*b) }
                }
                PointerEventKind::Release { button: b, .. } => {
                    WindowEvent::PointerReleased { position, button: button(*b) }
                }
                PointerEventKind::Axis { horizontal, vertical, .. } => {
                    let along = |a: &smithay_client_toolkit::seat::pointer::AxisScroll| {
                        // A notch is 48 px whatever the compositor makes of it; a touchpad says its pixels.
                        if a.value120 != 0 { a.value120 as f32 / 120.0 * 48.0 } else { a.absolute as f32 }
                    };
                    let (x, y) = (along(horizontal), along(vertical));
                    if x == 0.0 && y == 0.0 {
                        continue;
                    }
                    WindowEvent::PointerScrolled { position, delta_x: -x, delta_y: -y }
                }
            };
            self.tell(Ev::Pointer(e.surface.clone(), event));
        }
    }
}

impl TouchHandler for Wl {
    fn down(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlTouch,
        _: u32,
        _: u32,
        surface: WlSurface,
        id: i32,
        at: (f64, f64),
    ) {
        self.touched.push((id, surface.clone(), at));
        self.tell(Ev::Touch(surface, id, at, TouchPhase::Started));
    }
    fn up(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, _: u32, _: u32, id: i32) {
        if let Some(i) = self.touched.iter().position(|t| t.0 == id) {
            let (id, surface, at) = self.touched.remove(i);
            self.tell(Ev::Touch(surface, id, at, TouchPhase::Ended));
        }
    }
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, _: u32, id: i32, at: (f64, f64)) {
        if let Some(touch) = self.touched.iter_mut().find(|t| t.0 == id) {
            touch.2 = at;
            let surface = touch.1.clone();
            self.tell(Ev::Touch(surface, id, at, TouchPhase::Moved));
        }
    }
    fn shape(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, _: i32, _: f64, _: f64) {}
    fn orientation(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, _: i32, _: f64) {}
    fn cancel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch) {
        for (id, surface, at) in std::mem::take(&mut self.touched) {
            self.tell(Ev::Touch(surface, id, at, TouchPhase::Cancelled));
        }
    }
}

impl ShmHandler for Wl {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Wl {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

delegate_registry!(Wl);
smithay_client_toolkit::delegate_dispatch2!(Wl);
