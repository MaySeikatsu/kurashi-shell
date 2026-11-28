//! The counting itself (docs/ux/screen-time.md "What is counted"), without documents or files: the scene in, the
//! pieces of credited time out. A stretch opens when use begins and closes on every change of what it is credited to;
//! it is credited from where it began, for the smaller of its wall-clock and its monotonic length (a suspend counts
//! nothing), less the idle policy's timeout when the session went idle on its own (the user left that long before the
//! policy noticed). Pickups are uses taken up after a minute or more away.

use crate::clock::Clock;
use crate::model::Owner;

/// A minute away or more makes the next use a pickup.
pub const PICKUP_GAP_MS: i64 = 60_000;

/// What the shell says about the session now.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Scene {
    /// `svc.idle.stage == "active"`.
    pub active: bool,
    pub locked: bool,
    pub paused: bool,
    /// Whom the time goes to: the focused window's app, the private apps, or no window.
    pub owner: Option<Owner>,
    /// Something holds idle back (`svc.idle.inhibitors` or caffeine).
    pub awake: bool,
}

impl Scene {
    pub fn counting(&self) -> bool {
        self.active && !self.locked && !self.paused
    }
}

/// A piece of use to put in the history: `ms` ending at `end_ms` — or, `back`, to take out of it again (the idle
/// policy noticed the absence after a checkpoint had already credited part of it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credit {
    pub owner: Owner,
    pub awake: bool,
    pub end_ms: i64,
    pub ms: u64,
    pub back: bool,
}

/// What a step did besides the credits: a pickup began, or the session was unlocked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub pickup_at: Option<i64>,
    pub unlock_at: Option<i64>,
}

#[derive(Clone, Debug)]
struct Stretch {
    owner: Owner,
    awake: bool,
    /// Where the part not yet credited began.
    wall: i64,
    mono: i64,
    /// What checkpoints of this stretch already credited, and where that ended.
    credited: u64,
    credited_end: i64,
}

#[derive(Default)]
pub struct Counter {
    open: Option<Stretch>,
    last: Scene,
    /// When use last ended (wall ms, after the idle back-dating).
    away_since: Option<i64>,
    /// The length of the use since the last pickup.
    pub session_ms: u64,
}

impl Counter {
    /// The owner and the start of the stretch being counted, if any.
    pub fn open(&self) -> Option<(&Owner, i64)> {
        self.open.as_ref().map(|s| (&s.owner, s.wall))
    }

    /// The scene changed (or a checkpoint: the same scene again). `idle_back_ms` is the idle policy's first timeout,
    /// taken back when the session went idle on its own.
    pub fn step(
        &mut self,
        clock: &Clock,
        scene: &Scene,
        idle_back_ms: u64,
        credits: &mut Vec<Credit>,
    ) -> Marks {
        let (wall, mono) = (clock.now_ms(), clock.mono_ms());
        let mut marks = Marks::default();
        if self.last.locked && !scene.locked {
            marks.unlock_at = Some(wall);
        }
        // The idle policy moved the stage on its own (a lock by hand leaves the stage active).
        let went_idle = self.last.active && !scene.active;
        let same = scene.counting()
            && self
                .open
                .as_ref()
                .is_some_and(|s| Some(&s.owner) == scene.owner.as_ref() && s.awake == scene.awake);
        if let Some(s) = self.open.take() {
            let ran = (wall - s.wall).min(mono - s.mono).max(0) as u64;
            let back = if went_idle {
                idle_back_ms.min(s.credited + ran)
            } else {
                0
            };
            let end = if back <= ran {
                let ms = ran - back;
                if ms > 0 {
                    credits.push(Credit {
                        owner: s.owner.clone(),
                        awake: s.awake,
                        end_ms: s.wall + ms as i64,
                        ms,
                        back: false,
                    });
                    self.session_ms += ms;
                }
                s.wall + ms as i64
            } else {
                // The absence began before the last checkpoint: take that part back out.
                let ms = back - ran;
                credits.push(Credit {
                    owner: s.owner.clone(),
                    awake: s.awake,
                    end_ms: s.credited_end,
                    ms,
                    back: true,
                });
                self.session_ms = self.session_ms.saturating_sub(ms);
                s.credited_end - ms as i64
            };
            if !scene.counting() {
                self.away_since = Some(end);
            } else if same {
                // A checkpoint: the stretch goes on from here.
                self.open = Some(Stretch {
                    wall,
                    mono,
                    credited: s.credited + ran,
                    credited_end: end,
                    ..s
                });
            }
        }
        if scene.counting() && self.open.is_none() {
            // Use taken up again (not another app in the same use): a pickup after a minute away, or the first.
            let gap = self.away_since.map(|a| wall - a);
            if !self.last.counting() && gap.is_none_or(|g| g >= PICKUP_GAP_MS) {
                marks.pickup_at = Some(wall);
                self.session_ms = 0;
            }
            self.away_since = None;
            self.open = Some(Stretch {
                owner: scene.owner.clone().unwrap_or(Owner::Bare),
                awake: scene.awake,
                wall,
                mono,
                credited: 0,
                credited_end: wall,
            });
        }
        self.last = scene.clone();
        marks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn app(a: &str) -> Scene {
        Scene {
            active: true,
            owner: Some(Owner::App(a.into())),
            ..Scene::default()
        }
    }

    async fn wait(s: u64) {
        tokio::time::advance(Duration::from_secs(s)).await;
    }

    #[tokio::test(start_paused = true)]
    async fn focus_idle_and_suspend_are_counted_as_the_brief_says() {
        let c = Clock::starting("2026-11-28T10:00:00+01:00");
        let mut n = Counter::default();
        let mut out = Vec::new();
        let m = n.step(&c, &app("firefox"), 240_000, &mut out);
        assert!(m.pickup_at.is_some(), "the first use is a pickup");
        wait(30).await;
        n.step(&c, &app("foot"), 240_000, &mut out);
        assert_eq!(out[0].ms, 30_000);
        assert_eq!(out[0].owner, Owner::App("firefox".into()));
        // 300 s in foot, of which the last 240 without input: the idle policy dims, the time is taken back.
        wait(300).await;
        let idle = Scene {
            active: false,
            ..app("foot")
        };
        n.step(&c, &idle, 240_000, &mut out);
        assert_eq!(out[1].ms, 60_000);
        // Back after 10 min: a pickup; then the lid closes without a lock (wall +8 h, monotonic +0).
        wait(600).await;
        let m = n.step(&c, &app("foot"), 240_000, &mut out);
        assert!(m.pickup_at.is_some());
        wait(5).await;
        c.suspend(8 * 3_600_000);
        n.step(&c, &app("firefox"), 240_000, &mut out);
        assert_eq!(out[2].ms, 5_000, "the night asleep is not screen time");
        // A checkpoint keeps the stretch; a lock ends it and the unlock is marked.
        wait(10).await;
        n.step(&c, &app("firefox"), 240_000, &mut out);
        assert_eq!(out[3].ms, 10_000);
        assert!(n.open().is_some());
        let locked = Scene {
            locked: true,
            ..app("firefox")
        };
        wait(2).await;
        n.step(&c, &locked, 240_000, &mut out);
        assert_eq!(out[4].ms, 2_000, "a lock by hand takes nothing back");
        wait(20).await;
        let m = n.step(&c, &app("firefox"), 240_000, &mut out);
        assert!(m.unlock_at.is_some());
        assert!(m.pickup_at.is_none(), "20 s away is the same session");
        assert_eq!(n.session_ms, 17_000);
    }

    #[tokio::test(start_paused = true)]
    async fn an_absence_found_after_a_checkpoint_is_taken_back_out() {
        let c = Clock::starting("2026-11-28T10:00:00+01:00");
        let mut n = Counter::default();
        let mut out = Vec::new();
        n.step(&c, &app("foot"), 240_000, &mut out);
        wait(200).await;
        n.step(&c, &app("foot"), 240_000, &mut out);
        wait(100).await;
        let idle = Scene {
            active: false,
            ..app("foot")
        };
        n.step(&c, &idle, 240_000, &mut out);
        assert_eq!((out[0].ms, out[0].back), (200_000, false));
        assert_eq!(
            (out[1].ms, out[1].back),
            (140_000, true),
            "300 s ran, 240 s of it absence: 140 s of the checkpoint go"
        );
        assert_eq!(n.session_ms, 60_000);
    }
}
