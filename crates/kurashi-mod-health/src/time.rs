//! The mod's clock: now, today and a local date's minute as epoch ms. The daemon's is the system clock in the session's
//! zone; the tests set a fixed time, or one they move.

use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, FixedOffset, Local, NaiveDate, NaiveTime, TimeZone};

#[derive(Clone)]
pub struct Clock {
    kind: Kind,
}

#[derive(Clone)]
enum Kind {
    System,
    Set(Arc<Mutex<DateTime<FixedOffset>>>),
}

impl Clock {
    pub fn system() -> Self {
        Self { kind: Kind::System }
    }

    /// A clock that stays at `rfc3339` until [`Clock::advance`] or [`Clock::set`] moves it.
    pub fn fixed(rfc3339: &str) -> Self {
        let t = DateTime::parse_from_rfc3339(rfc3339).expect("a valid RFC 3339 time");
        Self {
            kind: Kind::Set(Arc::new(Mutex::new(t))),
        }
    }

    pub fn advance(&self, by: Duration) {
        if let Kind::Set(t) = &self.kind {
            let mut t = t.lock().expect("clock");
            *t += by;
        }
    }

    pub fn set(&self, rfc3339: &str) {
        if let Kind::Set(t) = &self.kind {
            *t.lock().expect("clock") =
                DateTime::parse_from_rfc3339(rfc3339).expect("a valid RFC 3339 time");
        }
    }

    pub fn now(&self) -> DateTime<FixedOffset> {
        match &self.kind {
            Kind::System => Local::now().fixed_offset(),
            Kind::Set(t) => *t.lock().expect("clock"),
        }
    }

    pub fn now_ms(&self) -> i64 {
        self.now().timestamp_millis()
    }

    pub fn today(&self) -> NaiveDate {
        self.now().date_naive()
    }

    /// Minute `minute` of the local date `d` as epoch ms (minutes past 1440 run into the next day).
    pub fn at(&self, d: NaiveDate, minute: i64) -> i64 {
        let midnight = d.and_time(NaiveTime::MIN);
        let base = match &self.kind {
            Kind::System => Local
                .from_local_datetime(&midnight)
                .earliest()
                .map_or(0, |t| t.timestamp_millis()),
            Kind::Set(t) => {
                let offset = *t.lock().expect("clock").offset();
                offset
                    .from_local_datetime(&midnight)
                    .earliest()
                    .map_or(0, |t| t.timestamp_millis())
            }
        };
        base + minute * 60_000
    }

    /// The local date of `ms`.
    pub fn date_of(&self, ms: i64) -> NaiveDate {
        self.local(ms).date_naive()
    }

    /// The minute of the local day of `ms`.
    pub fn minute_of(&self, ms: i64) -> u16 {
        let t = self.local(ms);
        (t.time().signed_duration_since(NaiveTime::MIN).num_minutes()).clamp(0, 1439) as u16
    }

    fn local(&self, ms: i64) -> DateTime<FixedOffset> {
        let utc = DateTime::from_timestamp_millis(ms).unwrap_or_default();
        match &self.kind {
            Kind::System => utc.with_timezone(&Local).fixed_offset(),
            Kind::Set(t) => utc.with_timezone(t.lock().expect("clock").offset()),
        }
    }
}
