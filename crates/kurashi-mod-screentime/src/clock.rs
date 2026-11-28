//! The mod's two clocks: the wall clock (epoch ms, in the session's zone for days and hours) and a monotonic one, which
//! stops while the machine sleeps — a stretch of use is credited with the smaller of the two, so a suspend is never
//! screen time. The tests' clock follows tokio's paused time from a date they give, in a fixed zone, and can jump the
//! wall clock alone ([`Clock::suspend`]).

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use chrono::{
    DateTime, Duration, FixedOffset, Local, NaiveDate, NaiveDateTime, TimeZone, Timelike,
};
use tokio::time::Instant;

#[derive(Clone)]
pub struct Clock {
    origin: Instant,
    zone: Zone,
}

#[derive(Clone)]
enum Zone {
    /// The system's wall clock and zone.
    System,
    /// The tests': a wall clock that starts at `start_ms` and runs with tokio's clock, plus the jumps of `suspend`.
    Fixed {
        start_ms: i64,
        jumped: Arc<AtomicI64>,
        offset: FixedOffset,
    },
}

impl Clock {
    pub fn system() -> Self {
        Self {
            origin: Instant::now(),
            zone: Zone::System,
        }
    }

    /// A clock at `rfc3339` now that runs with tokio's (paused) time, in that time's offset.
    pub fn starting(rfc3339: &str) -> Self {
        let t = DateTime::parse_from_rfc3339(rfc3339).expect("an RFC 3339 time");
        Self {
            origin: Instant::now(),
            zone: Zone::Fixed {
                start_ms: t.timestamp_millis(),
                jumped: Arc::default(),
                offset: *t.offset(),
            },
        }
    }

    /// The tests' suspend: the wall clock moves on by `ms`, the monotonic clock does not.
    pub fn suspend(&self, ms: i64) {
        if let Zone::Fixed { jumped, .. } = &self.zone {
            jumped.fetch_add(ms, Ordering::SeqCst);
        }
    }

    /// Milliseconds on the monotonic clock since the clock was made.
    pub fn mono_ms(&self) -> i64 {
        self.origin.elapsed().as_millis() as i64
    }

    /// The wall clock, epoch ms.
    pub fn now_ms(&self) -> i64 {
        match &self.zone {
            Zone::System => Local::now().timestamp_millis(),
            Zone::Fixed {
                start_ms, jumped, ..
            } => start_ms + self.mono_ms() + jumped.load(Ordering::SeqCst),
        }
    }

    fn local(&self, ms: i64) -> NaiveDateTime {
        let utc = DateTime::from_timestamp_millis(ms).unwrap_or_default();
        match &self.zone {
            Zone::System => utc.with_timezone(&Local).naive_local(),
            Zone::Fixed { offset, .. } => utc.with_timezone(offset).naive_local(),
        }
    }

    fn epoch(&self, t: NaiveDateTime) -> i64 {
        let pick = |r: chrono::LocalResult<i64>| r.earliest().unwrap_or(0);
        match &self.zone {
            Zone::System => pick(Local.from_local_datetime(&t).map(|x| x.timestamp_millis())),
            Zone::Fixed { offset, .. } => {
                pick(offset.from_local_datetime(&t).map(|x| x.timestamp_millis()))
            }
        }
    }

    pub fn date_of(&self, ms: i64) -> NaiveDate {
        self.local(ms).date()
    }

    pub fn today(&self) -> NaiveDate {
        self.date_of(self.now_ms())
    }

    /// The local hour (0..24) of `ms`.
    pub fn hour_of(&self, ms: i64) -> usize {
        self.local(ms).hour() as usize
    }

    /// The first local hour boundary after `ms`, epoch ms (always later than `ms`).
    pub fn next_hour(&self, ms: i64) -> i64 {
        let t = self.local(ms);
        let top = t.date().and_hms_opt(t.hour(), 0, 0).unwrap_or(t) + Duration::hours(1);
        self.epoch(top).max(ms + 1)
    }

    /// The start of the local hour `ms` is in, epoch ms.
    pub fn hour_start(&self, ms: i64) -> i64 {
        let t = self.local(ms);
        self.epoch(t.date().and_hms_opt(t.hour(), 0, 0).unwrap_or(t))
            .min(ms)
    }

    /// Local midnight at the start of `d`, epoch ms.
    pub fn midnight(&self, d: NaiveDate) -> i64 {
        self.epoch(d.and_hms_opt(0, 0, 0).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn the_test_clock_runs_with_tokio_and_a_suspend_moves_the_wall_alone() {
        let c = Clock::starting("2026-11-28T09:59:30+01:00");
        let wall = c.now_ms();
        tokio::time::advance(std::time::Duration::from_secs(60)).await;
        assert_eq!(c.now_ms() - wall, 60_000);
        assert_eq!(c.hour_of(c.now_ms()), 10);
        c.suspend(3_600_000);
        assert_eq!(c.mono_ms(), 60_000);
        assert_eq!(c.now_ms() - wall, 3_660_000);
        let ten = c.next_hour(wall);
        assert_eq!(ten - wall, 30_000, "the next hour is 10:00");
        assert_eq!(c.date_of(c.midnight(c.today())), c.today());
    }
}
