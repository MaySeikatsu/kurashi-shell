//! `ext-background-effect-v1` with a region of our own. gpui asks for blur under a whole window; the shell's windows are
//! larger than what they draw (a card on the stage, a bar beside its fillets), so the region has to follow the shapes.
//! gpui hands out its `wl_display` and `wl_surface`: a second queue on the same connection binds the manager, and the
//! region is part of the surface's next commit, the one that shows the frame it was set in.

use std::cell::OnceCell;

use gpui::{Bounds, Pixels, Window};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_compositor::WlCompositor, wl_region::WlRegion, wl_registry, wl_surface::WlSurface,
    },
};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::{self, ExtBackgroundEffectManagerV1},
    ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
};

struct State;

struct Effects {
    conn: Connection,
    qh: QueueHandle<State>,
    compositor: WlCompositor,
    manager: ExtBackgroundEffectManagerV1,
}

thread_local! {
    static EFFECTS: OnceCell<Option<Effects>> = const { OnceCell::new() };
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore WlCompositor);
delegate_noop!(State: ignore WlRegion);
delegate_noop!(State: ignore ExtBackgroundEffectSurfaceV1);

impl Dispatch<ExtBackgroundEffectManagerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ExtBackgroundEffectManagerV1,
        _: ext_background_effect_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Effects {
    fn bind(window: &Window) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: gpui's own wl_display, open for as long as the process has windows; this side only adds a queue to it.
        let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
        let conn = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<State>(&conn).ok()?;
        let qh = queue.handle();
        let compositor = globals.bind(&qh, 1..=6, ()).ok()?;
        let manager = globals.bind(&qh, 1..=1, ()).ok();
        if manager.is_none() {
            log::info!(
                "the compositor has no ext-background-effect-v1: surfaces are drawn without blur"
            );
        }
        Some(Effects {
            conn,
            qh,
            compositor,
            manager: manager?,
        })
    }
}

/// Whether what a surface lets through is blurred here. Without it a see-through surface would only be hard to read.
pub fn available(window: &Window) -> bool {
    EFFECTS.with(|e| e.get_or_init(|| Effects::bind(window)).is_some())
}

/// A window's blurred region.
#[derive(Default)]
pub struct Region {
    effect: Option<ExtBackgroundEffectSurfaceV1>,
    rects: Vec<[i32; 4]>,
}

/// A rounded rectangle as rows: the corners a pixel at a time, the middle in one.
fn rows(bounds: &Bounds<Pixels>, radius: f32, out: &mut Vec<[i32; 4]>) {
    let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    if w < 1.0 || h < 1.0 {
        return;
    }
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0).floor();
    for row in 0..r as i32 {
        let up = r - row as f32 - 0.5;
        let cut = (r - (r * r - up * up).max(0.0).sqrt()).ceil();
        let (left, width) = ((x + cut).ceil() as i32, (w - 2.0 * cut).floor() as i32);
        if width > 0 {
            out.push([left, y.ceil() as i32 + row, width, 1]);
            out.push([left, (y + h).floor() as i32 - 1 - row, width, 1]);
        }
    }
    let middle = (h - 2.0 * r).floor() as i32;
    if middle > 0 {
        out.push([
            x.ceil() as i32,
            (y + r).ceil() as i32,
            w.floor() as i32,
            middle,
        ]);
    }
}

impl Region {
    pub fn set(&mut self, shapes: &[(Bounds<Pixels>, f32)], window: &Window) {
        let mut rects = Vec::new();
        for (bounds, radius) in shapes {
            rows(bounds, *radius, &mut rects);
        }
        if rects == self.rects {
            return;
        }
        EFFECTS.with(|effects| {
            let Some(effects) = effects.get_or_init(|| Effects::bind(window)) else {
                return;
            };
            if self.effect.is_none() {
                self.effect = surface(effects, window).map(|surface| {
                    effects
                        .manager
                        .get_background_effect(&surface, &effects.qh, ())
                });
            }
            let Some(effect) = &self.effect else { return };
            let region = effects.compositor.create_region(&effects.qh, ());
            for [x, y, w, h] in &rects {
                region.add(*x, *y, *w, *h);
            }
            effect.set_blur_region(Some(&region));
            region.destroy();
        });
        self.rects = rects;
    }
}

impl Drop for Region {
    fn drop(&mut self) {
        if let Some(effect) = self.effect.take() {
            effect.destroy();
        }
    }
}

fn surface(effects: &Effects, window: &Window) -> Option<WlSurface> {
    let RawWindowHandle::Wayland(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    // SAFETY: the wl_surface of a window that is being drawn, so it is alive; from_ptr checks its interface.
    let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), handle.surface.as_ptr().cast()) }
        .ok()?;
    WlSurface::from_id(&effects.conn, id).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    #[test]
    fn a_rounded_shape_is_covered_inside_its_corners() {
        let mut out = Vec::new();
        rows(
            &Bounds::new(point(px(10.0), px(20.0)), size(px(100.0), px(40.0))),
            8.0,
            &mut out,
        );
        let area: i32 = out.iter().map(|r| r[2] * r[3]).sum();
        assert!(area < 4000 && area > 3900, "{area}");
        assert!(
            out.iter()
                .all(|r| r[0] >= 10 && r[0] + r[2] <= 110 && r[1] >= 20 && r[1] + r[3] <= 60)
        );
        out.clear();
        rows(
            &Bounds::new(point(px(0.0), px(0.0)), size(px(0.4), px(9.0))),
            8.0,
            &mut out,
        );
        assert!(out.is_empty());
    }
}
