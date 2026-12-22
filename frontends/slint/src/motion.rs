//! The values of a view that move. Each frame names what it draws and where it should be; a value that is not there yet
//! travels on the profile's curves (the client's `Travel`), and the view asks for the next frame only while one does.

use std::{
    collections::{HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    time::Instant,
};

use crate::el::Window;
use kurashi_client::{Curves, Role, Travel};

use crate::look::Look;

struct Entry {
    travel: Travel,
    seen: bool,
}

#[derive(Default)]
pub struct Motion {
    entries: HashMap<u64, Entry>,
    curves: Curves,
    last: Option<Instant>,
}

pub fn key(parts: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    parts.hash(&mut hasher);
    hasher.finish()
}

impl Motion {
    pub fn begin(&mut self, look: &Look) {
        self.curves = look.curves.clone();
        let now = Instant::now();
        let ms = self.last.map_or(0.0, |last| (now - last).as_secs_f64() * 1000.0);
        for entry in self.entries.values_mut() {
            entry.seen = false;
            if entry.travel.running() {
                // A stalled frame does not make the value jump over its way.
                entry.travel.step(ms.min(50.0));
            }
        }
        self.last = Some(now);
    }

    pub fn end(&mut self, window: &mut Window) {
        self.entries.retain(|_, entry| entry.seen);
        if self.running() {
            window.request_animation_frame();
        } else {
            self.last = None;
        }
    }

    pub fn running(&self) -> bool {
        self.entries.values().any(|entry| entry.travel.running())
    }

    /// The value now, on its way to `target`. A value seen for the first time stands at its target.
    pub fn to(&mut self, key_: impl Hash, target: f32, role: Role) -> f32 {
        self.enter(key_, target, target, role)
    }

    /// As `to`; a value seen for the first time starts at `start`.
    pub fn enter(&mut self, key_: impl Hash, start: f32, target: f32, role: Role) -> f32 {
        let entry =
            self.entries.entry(key(key_)).or_insert_with(|| Entry { travel: Travel::at(start as f64), seen: true });
        entry.seen = true;
        if entry.travel.target() != target as f64 {
            entry.travel.go(target as f64, &self.curves, role);
        }
        entry.travel.value() as f32
    }

    /// Whether the value has arrived (or is not known).
    pub fn still(&self, key_: impl Hash) -> bool {
        self.entries.get(&key(key_)).is_none_or(|entry| !entry.travel.running())
    }

    /// 0 → 1 while `on`.
    pub fn on(&mut self, key_: impl Hash, on: bool) -> f32 {
        self.to(key_, on as u8 as f32, Role::Effects)
    }
}
