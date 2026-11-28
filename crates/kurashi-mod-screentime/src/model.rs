//! A day of screen time as the history keeps it (docs/ux/screen-time.md "History"): milliseconds, so nothing is lost
//! to rounding; the total is always the apps, the private apps and "no window" summed.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

fn zero(n: &u64) -> bool {
    *n == 0
}

fn none(n: &u32) -> bool {
    *n == 0
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Day {
    /// `yyyy-mm-dd`, local.
    pub date: String,
    /// Every counted ms of the day.
    #[serde(default)]
    pub total_ms: u64,
    /// Counted with no window focused (an empty workspace, the desktop).
    #[serde(default, skip_serializing_if = "zero")]
    pub bare_ms: u64,
    /// Counted while something held idle back (a video, music, caffeine): part of the total, said apart.
    #[serde(default, skip_serializing_if = "zero")]
    pub awake_ms: u64,
    /// The apps the user keeps private: their time, never their names.
    #[serde(default, skip_serializing_if = "zero")]
    pub private_ms: u64,
    /// App id → ms.
    #[serde(default)]
    pub apps: BTreeMap<String, u64>,
    /// ms per local hour, 24 of them.
    #[serde(default)]
    pub hours: Vec<u64>,
    /// Times the session was taken up after a minute or more away (a session that crosses midnight counts on both days).
    #[serde(default, skip_serializing_if = "none")]
    pub pickups: u32,
    #[serde(default, skip_serializing_if = "none")]
    pub unlocks: u32,
    /// The first and the last counted moment (epoch ms).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_ms: Option<i64>,
    /// The longest run of use without a minute away.
    #[serde(default, skip_serializing_if = "zero")]
    pub longest_ms: u64,
    /// The limits already said today (an app id, `*day` for the daily one), so a restart does not say them again.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub said: BTreeSet<String>,
}

/// Where a piece of time goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owner {
    App(String),
    Private,
    Bare,
}

impl Day {
    pub fn new(date: &str) -> Self {
        Day {
            date: date.into(),
            hours: vec![0; 24],
            ..Default::default()
        }
    }

    /// `ms` of use in local hour `hour`, ending at `end_ms`.
    pub fn add(&mut self, owner: &Owner, awake: bool, hour: usize, ms: u64, end_ms: i64) {
        if ms == 0 {
            return;
        }
        if self.hours.len() != 24 {
            self.hours.resize(24, 0);
        }
        self.total_ms += ms;
        self.hours[hour.min(23)] += ms;
        if awake {
            self.awake_ms += ms;
        }
        match owner {
            Owner::App(a) => *self.apps.entry(a.clone()).or_default() += ms,
            Owner::Private => self.private_ms += ms,
            Owner::Bare => self.bare_ms += ms,
        }
        let start = end_ms - ms as i64;
        self.first_ms = Some(self.first_ms.map_or(start, |f| f.min(start)));
        self.last_ms = Some(self.last_ms.map_or(end_ms, |l| l.max(end_ms)));
    }

    /// Takes `ms` of hour `hour` back out (use the idle policy found was absence), ending at `end_ms`.
    pub fn take(&mut self, owner: &Owner, awake: bool, hour: usize, ms: u64, end_ms: i64) {
        let sub = |v: &mut u64| *v = v.saturating_sub(ms);
        sub(&mut self.total_ms);
        if let Some(h) = self.hours.get_mut(hour) {
            sub(h);
        }
        if awake {
            sub(&mut self.awake_ms);
        }
        match owner {
            Owner::App(a) => {
                if let Some(v) = self.apps.get_mut(a) {
                    sub(v);
                    if *v == 0 {
                        self.apps.remove(a);
                    }
                }
            }
            Owner::Private => sub(&mut self.private_ms),
            Owner::Bare => sub(&mut self.bare_ms),
        }
        let start = end_ms - ms as i64;
        if self.last_ms.is_some_and(|l| l > start) {
            self.last_ms = Some(start);
        }
        if self.total_ms == 0 {
            self.first_ms = None;
            self.last_ms = None;
        }
    }

    /// Takes one app's time out of the day (Forget), the hours lowered in proportion.
    pub fn forget_app(&mut self, app: &str) {
        let Some(ms) = self.apps.remove(app) else {
            return;
        };
        if self.total_ms > 0 {
            let keep = (self.total_ms - ms.min(self.total_ms)) as f64 / self.total_ms as f64;
            for h in &mut self.hours {
                *h = (*h as f64 * keep).round() as u64;
            }
        }
        self.total_ms -= ms.min(self.total_ms);
        self.said.remove(app);
    }

    /// The apps by time, most first (ties by id).
    pub fn ranked(&self) -> Vec<(&str, u64)> {
        let mut list: Vec<(&str, u64)> = self.apps.iter().map(|(a, m)| (a.as_str(), *m)).collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_total_is_the_parts_and_forget_lowers_it() {
        let mut d = Day::new("2026-11-28");
        d.add(&Owner::App("firefox".into()), false, 9, 60_000, 1000);
        d.add(&Owner::App("foot".into()), true, 9, 30_000, 2000);
        d.add(&Owner::Bare, false, 10, 10_000, 3000);
        d.add(&Owner::Private, false, 10, 5_000, 4000);
        assert_eq!(d.total_ms, 105_000);
        assert_eq!(d.awake_ms, 30_000);
        assert_eq!(d.hours[9], 90_000);
        assert_eq!(d.ranked()[0], ("firefox", 60_000));
        assert_eq!(d.first_ms, Some(1000 - 60_000));
        assert_eq!(d.last_ms, Some(4000));
        d.forget_app("firefox");
        assert_eq!(d.total_ms, 45_000);
        assert_eq!(d.hours.iter().sum::<u64>(), 45_000);
    }
}
