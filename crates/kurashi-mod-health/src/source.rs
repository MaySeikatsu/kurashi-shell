//! Where the figures come from (K168). One trait, so the views and the nudges never know the vendor: the demo source
//! today; Garmin's Personal API (`garmin`) and a Bluetooth or ANT+ heart-rate sensor are the integration still to come
//! (docs/ux/health.md "Plan"). A source answers one local day at a time; the history asks for what it lacks.

use chrono::NaiveDate;
use kurashi_mod_api::BoxFuture;

use crate::model::Day;
use crate::time::Clock;

/// The refusal of a source that is not built yet (Shōjiki: it says so instead of showing nothing).
pub const PENDING: &str = "mod-health.source.pending";

pub trait Source: Send + Sync + 'static {
    /// `demo` or `garmin`: the `source` setting's value.
    fn id(&self) -> &'static str;
    /// Made-up data: every view marks it.
    fn demo(&self) -> bool;
    /// The record of local day `d` as the source has it now, `None` when it has nothing for that day, an i18n key when
    /// it cannot answer (not connected, offline, refused).
    fn fetch(&self, d: NaiveDate) -> BoxFuture<Result<Option<Day>, String>>;
    /// The pause between two requests of a backfill (Ma, and a real API's limits).
    fn pace_ms(&self) -> u64;
}

pub struct Demo {
    pub clock: Clock,
}

impl Source for Demo {
    fn id(&self) -> &'static str {
        "demo"
    }
    fn demo(&self) -> bool {
        true
    }
    fn fetch(&self, d: NaiveDate) -> BoxFuture<Result<Option<Day>, String>> {
        let day = crate::demo::day(d, &self.clock);
        Box::pin(async move { Ok(day) })
    }
    fn pace_ms(&self) -> u64 {
        0
    }
}

/// Garmin Connect's Personal API (docs/ux/health.md "Feasibility"): not built yet; it answers that it is pending.
pub struct Garmin;

impl Source for Garmin {
    fn id(&self) -> &'static str {
        "garmin"
    }
    fn demo(&self) -> bool {
        false
    }
    fn fetch(&self, _d: NaiveDate) -> BoxFuture<Result<Option<Day>, String>> {
        Box::pin(async { Err(PENDING.to_string()) })
    }
    fn pace_ms(&self) -> u64 {
        10_000
    }
}

/// The source the `source` setting names.
pub fn by_id(id: &str, clock: &Clock) -> Box<dyn Source> {
    match id {
        "garmin" => Box::new(Garmin),
        _ => Box::new(Demo {
            clock: clock.clone(),
        }),
    }
}
