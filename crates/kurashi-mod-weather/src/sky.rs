//! The weather in the time family (W103, docs/ux/time-and-weather.md "Weather"): the sky claims the frame's edge only when
//! it matters — rain within the hour (filling towards the onset) or a thunderstorm in the next three hours (a warning
//! mark). Fair weather, rain that already falls and old data claim nothing (Ma: no noise). Pure: the service applies it
//! after each forecast, through the mod's `ambient:sky` handle.

use chrono::{Duration, NaiveDateTime};
use kurashi_mod_api::{Ambient, AmbientLevel, AmbientRole};
use kurashi_mod_kit::texts::Texts;

use crate::api::Forecast;
use crate::rain::{self, Nowcast};

/// The daemon-side strings (K153: the catalogue reader is the kit's).
pub const TEXTS: &str = "mod-weather.toml";
/// How far ahead a storm is told (hours).
pub const STORM_HOURS: i64 = 3;
/// The rain's span on the edge starts this long before its onset (the nowcast's horizon), so every forecast of the
/// same onset draws the same fill.
const RAIN_LEAD_MIN: i64 = 60;

fn is_storm(wmo: u32) -> bool {
    (95..=99).contains(&wmo)
}

/// The claim for `forecast` seen at `now` (Unix s); `hhmm` formats the place's local clock time.
pub fn claim(
    forecast: &Forecast,
    now: i64,
    tx: &Texts,
    hhmm: &dyn Fn(NaiveDateTime) -> String,
) -> Option<Ambient> {
    let local = crate::doc::local_at(now, forecast.utc_offset_s);
    let unix = |t: NaiveDateTime| now + (t - local).num_seconds();
    let ms = |s: i64| u64::try_from(s.max(0)).unwrap_or(0) * 1000;
    // A storm first: it is the warning.
    let horizon = local + Duration::hours(STORM_HOURS);
    let storm = forecast
        .hours
        .iter()
        .filter(|h| h.time + Duration::hours(1) > local && h.time <= horizon && is_storm(h.wmo))
        .min_by_key(|h| h.time);
    if let Some(h) = storm {
        let label = if h.time <= local {
            tx.t("mod-weather.sky.storm_now", &[])
        } else {
            tx.t("mod-weather.sky.storm", &[("time", hhmm(h.time).as_str())])
        };
        return Some(
            Ambient::new(AmbientLevel::Sky, AmbientRole::Warning, label)
                .icon("thunderstorm")
                .until(ms(unix(h.time + Duration::hours(1)))),
        );
    }
    match rain::nowcast(&forecast.steps, local) {
        Nowcast::Soon {
            from,
            in_min,
            intensity,
        } => {
            let onset = unix(from);
            let label = tx.t(
                "mod-weather.sky.rain",
                &[
                    ("min", in_min.to_string().as_str()),
                    (
                        "intensity",
                        tx.t(&format!("mod-weather.sky.{}", intensity.key()), &[])
                            .as_str(),
                    ),
                ],
            );
            Some(
                Ambient::new(AmbientLevel::Sky, AmbientRole::Secondary, label)
                    .icon("rainy")
                    .span(ms(onset - RAIN_LEAD_MIN * 60), ms(onset))
                    .until(ms(onset)),
            )
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Hour, Step};

    fn tx() -> Texts {
        Texts::load(&kurashi_mod_kit::texts::i18n_root(), "en", TEXTS)
    }

    fn at(h: u32, m: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 28)
            .unwrap()
            .and_hms_opt(h, m, 0)
            .unwrap()
    }

    /// A forecast whose local clock is UTC, with `steps` of 15 minutes from 12:00 and `hours` from 12:00.
    fn forecast(steps: &[f64], hours: &[u32]) -> Forecast {
        let mut f =
            crate::api::parse_forecast(include_str!("../tests/fixtures/forecast_tokyo.json"))
                .unwrap();
        f.utc_offset_s = 0;
        f.steps = steps
            .iter()
            .enumerate()
            .map(|(i, mm)| Step {
                time: at(12, 0) + Duration::minutes(15 * i as i64),
                precip_mm: *mm,
            })
            .collect();
        f.hours = hours
            .iter()
            .enumerate()
            .map(|(i, wmo)| Hour {
                time: at(12, 0) + Duration::hours(i as i64),
                temp: 10.0,
                feels: None,
                wmo: *wmo,
                is_day: true,
                pop: None,
                uv: None,
            })
            .collect();
        f
    }

    fn noon() -> i64 {
        at(12, 5).and_utc().timestamp()
    }

    fn hhmm(t: NaiveDateTime) -> String {
        t.format("%H:%M").to_string()
    }

    #[test]
    fn rain_within_the_hour_fills_towards_its_onset() {
        let f = forecast(&[0.0, 0.0, 0.6, 0.6, 0.6], &[3, 3, 3, 3]);
        let a = claim(&f, noon(), &tx(), &hhmm).unwrap();
        assert_eq!(a.level, AmbientLevel::Sky);
        assert_eq!(a.role, AmbientRole::Secondary);
        let onset = at(12, 30).and_utc().timestamp() as u64 * 1000;
        assert_eq!(a.end_ms, Some(onset));
        assert_eq!(a.start_ms, Some(onset - 3_600_000));
        assert_eq!(a.until_ms, Some(onset), "it goes when the rain starts");
        assert_eq!(a.label, "Rain in 30 min · light");
    }

    #[test]
    fn fair_weather_and_rain_that_falls_claim_nothing() {
        assert!(claim(&forecast(&[0.0; 5], &[0, 1, 2, 3]), noon(), &tx(), &hhmm).is_none());
        assert!(
            claim(
                &forecast(&[1.0; 5], &[61, 61, 61, 61]),
                noon(),
                &tx(),
                &hhmm
            )
            .is_none()
        );
    }

    #[test]
    fn a_storm_ahead_is_a_warning_mark_and_wins_over_rain() {
        let f = forecast(&[0.0, 0.0, 0.6, 0.6, 0.6], &[3, 3, 95, 3, 3]);
        let a = claim(&f, noon(), &tx(), &hhmm).unwrap();
        assert_eq!(a.role, AmbientRole::Warning);
        assert_eq!(a.start_ms, None, "a mark: no span");
        assert_eq!(a.label, "Thunderstorm from 14:00");
        let far = forecast(&[0.0; 5], &[3, 3, 3, 3, 95]);
        assert!(
            claim(&far, noon(), &tx(), &hhmm).is_none(),
            "beyond three hours: nothing yet"
        );
    }
}
