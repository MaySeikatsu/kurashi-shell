//! kurashi: ext-session-lock-v1 for GPUI, which has no window kind for it. A window opened as a layer surface with the
//! namespace [`NAMESPACE`] becomes the lock surface of its output instead; the first one asks the compositor for the lock,
//! [`unlock`] ends it. Windows that close, or a process that dies, never unlock: the compositor keeps the session locked.

use std::cell::RefCell;

use anyhow::Context as _;
use gpui::layer_shell::LayerShellNotSupportedError;
use wayland_client::{Proxy, protocol::{wl_output, wl_surface}};
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_surface_v1::ExtSessionLockSurfaceV1, ext_session_lock_v1::ExtSessionLockV1,
};

use super::client::Globals;

/// The namespace that makes a layer window a lock surface.
pub const NAMESPACE: &str = "ext-session-lock-v1";

struct Held {
    lock: ExtSessionLockV1,
    /// The compositor said that the session is locked; before that an unlock is a protocol error.
    locked: bool,
    leaving: bool,
}

thread_local! {
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

/// Ends the lock, at once or as soon as the compositor has confirmed it.
pub fn unlock() {
    HELD.with_borrow_mut(|held| {
        match held {
            Some(Held { lock, locked: true, .. }) => lock.unlock_and_destroy(),
            Some(held) => {
                held.leaving = true;
                return;
            }
            None => return,
        }
        *held = None;
    });
}

/// Whether this process holds the lock, or has asked for it.
pub fn held() -> bool {
    HELD.with_borrow(|held| held.as_ref().is_some_and(|held| !held.leaving))
}

pub(super) fn surface(
    globals: &Globals,
    surface: &wl_surface::WlSurface,
    output: Option<&wl_output::WlOutput>,
) -> anyhow::Result<ExtSessionLockSurfaceV1> {
    let manager = globals.session_lock.as_ref().ok_or(LayerShellNotSupportedError)?;
    let output = output.context("a lock surface needs its output")?;
    HELD.with_borrow_mut(|held| {
        let held = held.get_or_insert_with(|| Held {
            lock: manager.lock(&globals.qh, ()),
            locked: false,
            leaving: false,
        });
        held.leaving = false;
        Ok(held.lock.get_lock_surface(surface, output, &globals.qh, surface.id()))
    })
}

pub(super) fn locked() {
    let leave = HELD.with_borrow_mut(|held| {
        held.as_mut().is_some_and(|held| {
            held.locked = true;
            held.leaving
        })
    });
    if leave {
        unlock();
    }
}

/// The compositor will not lock for us (another locker holds the session), or has ended the lock itself.
pub(super) fn finished() {
    log::warn!("the compositor ended the session lock");
    HELD.with_borrow_mut(|held| match held.take() {
        Some(Held { lock, locked: true, .. }) => lock.unlock_and_destroy(),
        Some(Held { lock, .. }) => lock.destroy(),
        None => {}
    });
}
