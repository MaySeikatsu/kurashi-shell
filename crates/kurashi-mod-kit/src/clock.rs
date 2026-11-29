//! A mod's clock (I653: health and screen time had one each): the wall clock as epoch ms and as a local time in the
//! session's zone — today, a local hour or minute, midnight — and a monotonic one, which stops while the machine sleeps
//! (screen time credits a stretch of use with the smaller of the two, so a suspend is never screen time). The daemon's is
//! the system clock. A test's clock has a fixed offset and either stays where it is set ([`Clock::fixed`], moved by
//! [`Clock::advance`] and [`Clock::set`]) or runs with tokio's paused time ([`Clock::starting`], whose wall clock alone a
//! [`Clock::suspend`] moves on).

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{
    DateTime, Duration, FixedOffset, Local, LocalResult, NaiveDate, NaiveDateTime, NaiveTime,
    TimeZone, Timelike,
};
use tokio::time::Instant;

#[derive(Clone)]
pub struct Clock {
    origin: Instant,
    kind: Kind,
}

#[derive(Clone)]
enum Kind {
    /// The system's wall clock and zone.
    System,
    /// A test's: a time that stays until it is moved.
    Set(Arc<Mutex<DateTime<FixedOffset>>>),
    /// A test's: a wall clock that starts at `start_ms` and runs with tokio's clock, plus the jumps of `suspend`.
    Running {
        start_ms: i64,
        jumped: Arc<AtomicI64>,
        offset: FixedOffset,
    },
}

fn parse(rfc3339: &str) -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339(rfc3339).expect("a valid RFC 3339 time")
}

impl Clock {
    pub fn system() -> Self {
        Self {
            origin: Instant::now(),
            kind: Kind::System,
        }
    }

    /// A clock that stays at `rfc3339` until [`Clock::advance`] or [`Clock::set`] moves it.
    pub fn fixed(rfc3339: &str) -> Self {
        Self {
            origin: Instant::now(),
            kind: Kind::Set(Arc::new(Mutex::new(parse(rfc3339)))),
        }
    }

    /// A clock at `rfc3339` now that runs with tokio's (paused) time, in that time's offset.
    pub fn starting(rfc3339: &str) -> Self {
        let t = parse(rfc3339);
        Self {
            origin: Instant::now(),
            kind: Kind::Running {
                start_ms: t.timestamp_millis(),
                jumped: Arc::default(),
                offset: *t.offset(),
            },
        }
    }

    /// A fixed clock moves on by `by`.
    pub fn advance(&self, by: Duration) {
        if let Kind::Set(t) = &self.kind {
            *t.lock().expect("clock") += by;
        }
    }

    /// A fixed clock is now `rfc3339`.
    pub fn set(&self, rfc3339: &str) {
        if let Kind::Set(t) = &self.kind {
            *t.lock().expect("clock") = parse(rfc3339);
        }
    }

    /// A running test clock's suspend: the wall clock moves on by `ms`, the monotonic clock does not.
    pub fn suspend(&self, ms: i64) {
        if let Kind::Running { jumped, .. } = &self.kind {
            jumped.fetch_add(ms, Ordering::SeqCst);
        }
    }

    /// Milliseconds on the monotonic clock since the clock was made.
    pub fn mono_ms(&self) -> i64 {
        self.origin.elapsed().as_millis() as i64
    }

    /// The wall clock, epoch ms.
    pub fn now_ms(&self) -> i64 {
        match &self.kind {
            Kind::System => Local::now().timestamp_millis(),
            Kind::Set(t) => t.lock().expect("clock").timestamp_millis(),
            Kind::Running {
                start_ms, jumped, ..
            } => start_ms + self.mono_ms() + jumped.load(Ordering::SeqCst),
        }
    }

    /// The wall clock as a local time.
    pub fn now(&self) -> DateTime<FixedOffset> {
        match &self.kind {
            Kind::System => Local::now().fixed_offset(),
            Kind::Set(t) => *t.lock().expect("clock"),
            Kind::Running { .. } => self.local(self.now_ms()),
        }
    }

    /// `ms` as a local time.
    pub fn local(&self, ms: i64) -> DateTime<FixedOffset> {
        let utc = DateTime::from_timestamp_millis(ms).unwrap_or_default();
        match &self.kind {
            Kind::System => utc.with_timezone(&Local).fixed_offset(),
            Kind::Set(t) => utc.with_timezone(t.lock().expect("clock").offset()),
            Kind::Running { offset, .. } => utc.with_timezone(offset),
        }
    }

    /// The local time `t` as epoch ms (the earlier of two, 0 for none).
    fn epoch(&self, t: NaiveDateTime) -> i64 {
        let pick = |r: LocalResult<i64>| r.earliest().unwrap_or(0);
        match &self.kind {
            Kind::System => pick(Local.from_local_datetime(&t).map(|x| x.timestamp_millis())),
            Kind::Set(_) | Kind::Running { .. } => pick(
                self.now()
                    .offset()
                    .from_local_datetime(&t)
                    .map(|x| x.timestamp_millis()),
            ),
        }
    }

    pub fn today(&self) -> NaiveDate {
        self.now().date_naive()
    }

    /// The local date of `ms`.
    pub fn date_of(&self, ms: i64) -> NaiveDate {
        self.local(ms).date_naive()
    }

    /// Local midnight at the start of `d`, epoch ms.
    pub fn midnight(&self, d: NaiveDate) -> i64 {
        self.epoch(d.and_time(NaiveTime::MIN))
    }

    /// Minute `minute` of the local date `d` as epoch ms (minutes past 1440 run into the next day).
    pub fn at(&self, d: NaiveDate, minute: i64) -> i64 {
        self.midnight(d) + minute * 60_000
    }

    /// The minute of the local day of `ms`.
    pub fn minute_of(&self, ms: i64) -> u16 {
        let t = self.local(ms);
        (t.time().signed_duration_since(NaiveTime::MIN).num_minutes()).clamp(0, 1439) as u16
    }

    /// The local hour (0..24) of `ms`.
    pub fn hour_of(&self, ms: i64) -> usize {
        self.local(ms).hour() as usize
    }

    /// The start of the local hour `ms` is in, epoch ms.
    pub fn hour_start(&self, ms: i64) -> i64 {
        let t = self.local(ms).naive_local();
        self.epoch(t.date().and_hms_opt(t.hour(), 0, 0).unwrap_or(t))
            .min(ms)
    }

    /// The first local hour boundary after `ms`, epoch ms (always later than `ms`).
    pub fn next_hour(&self, ms: i64) -> i64 {
        let t = self.local(ms).naive_local();
        let top = t.date().and_hms_opt(t.hour(), 0, 0).unwrap_or(t) + Duration::hours(1);
        self.epoch(top).max(ms + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn the_running_clock_follows_tokio_and_a_suspend_moves_the_wall_alone() {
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

    #[tokio::test(start_paused = true)]
    async fn the_fixed_clock_stays_until_it_is_moved() {
        let c = Clock::fixed("2026-11-26T08:10:00+01:00");
        tokio::time::advance(std::time::Duration::from_secs(60)).await;
        assert_eq!(c.now().to_rfc3339(), "2026-11-26T08:10:00+01:00");
        c.advance(Duration::minutes(5));
        assert_eq!(c.minute_of(c.now_ms()), 8 * 60 + 15);
        assert_eq!(c.at(c.today(), 8 * 60 + 15), c.now_ms());
        c.set("2026-11-27T23:59:00+01:00");
        assert_eq!(c.today(), NaiveDate::from_ymd_opt(2026, 11, 27).unwrap());
    }
}
