//! Where the figures come from (K168). One trait, so the views and the nudges never know the vendor: the demo source,
//! and Garmin's Personal API (`garmin`, [`crate::garmin`]; built, its answers' shapes still to check against a real
//! account, I618). A Bluetooth or ANT+ heart-rate sensor for live heart rate is still to come (I619). A source answers
//! one local day at a time; the history asks for what it lacks.

use chrono::NaiveDate;
use kurashi_mod_api::BoxFuture;

use crate::model::Day;
use crate::time::Clock;

/// The refusal of a part that is not built yet (live heart rate from a sensor; Shōjiki: it says so instead of showing
/// nothing).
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

/// The source the `source` setting names: `garmin`, else the demo.
pub fn by_id(id: &str, clock: &Clock, garmin: &crate::garmin::Garmin) -> Box<dyn Source> {
    match id {
        "garmin" => Box::new(garmin.clone()),
        _ => Box::new(Demo {
            clock: clock.clone(),
        }),
    }
}
