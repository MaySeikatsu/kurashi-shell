//! The clock facts: the minute of the day, the weekday, the month, night (the sun below the horizon at the shell's
//! place), and the next moment any of them changes — the one deadline the engine sleeps to (Ma: no ticker).

use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveDate, TimeZone, Timelike, Utc};

use crate::model::Minute;

pub fn minute_of(t: &DateTime<FixedOffset>) -> Minute {
    (t.hour() * 60 + t.minute()) as Minute
}

/// Whether minute `m` is in `[from, to)`, which may wrap midnight.
pub fn in_range(m: Minute, from: Minute, to: Minute) -> bool {
    if from <= to {
        m >= from && m < to
    } else {
        m >= from || m < to
    }
}

/// The next moment after `t` at which the minute of the day is `m` (today or tomorrow), at second 0.
pub fn next_minute(t: &DateTime<FixedOffset>, m: Minute) -> DateTime<FixedOffset> {
    let day = t.date_naive();
    let at = |d: NaiveDate| {
        let naive = d
            .and_hms_opt(u32::from(m / 60), u32::from(m % 60), 0)
            .expect("a minute of the day");
        t.timezone()
            .from_local_datetime(&naive)
            .single()
            .expect("a fixed offset has one local time")
    };
    let today = at(day);
    if today > *t {
        today
    } else {
        at(day + Duration::days(1))
    }
}

/// The next local midnight after `t` (weekday and month change there).
pub fn next_midnight(t: &DateTime<FixedOffset>) -> DateTime<FixedOffset> {
    next_minute(t, 0)
}

/// Sunrise and sunset (UTC) on `date` at `lat`, `lon` (the sunrise equation, en.wikipedia.org/wiki/Sunrise_equation,
/// with the −0.833° of refraction and the sun's disc). `Err(true)`: the sun does not set that day (midnight sun);
/// `Err(false)`: it does not rise (polar night).
pub fn sun_times(
    date: NaiveDate,
    lat: f64,
    lon: f64,
) -> Result<(DateTime<Utc>, DateTime<Utc>), bool> {
    let rad = std::f64::consts::PI / 180.0;
    let noon = Utc
        .from_utc_datetime(&date.and_hms_opt(12, 0, 0).expect("noon"))
        .timestamp() as f64;
    let jd = noon / 86_400.0 + 2_440_587.5;
    let n = (jd - 2_451_545.0 + 0.0008).round();
    let j_star = n - lon / 360.0;
    let m = (357.5291 + 0.985_600_28 * j_star).rem_euclid(360.0);
    let c =
        1.9148 * (m * rad).sin() + 0.02 * (2.0 * m * rad).sin() + 0.0003 * (3.0 * m * rad).sin();
    let lambda = (m + c + 180.0 + 102.9372).rem_euclid(360.0);
    let transit =
        2_451_545.0 + j_star + 0.0053 * (m * rad).sin() - 0.0069 * (2.0 * lambda * rad).sin();
    let decl = ((lambda * rad).sin() * (23.4397 * rad).sin()).asin();
    let cos_w =
        ((-0.833 * rad).sin() - (lat * rad).sin() * decl.sin()) / ((lat * rad).cos() * decl.cos());
    if cos_w < -1.0 {
        return Err(true);
    }
    if cos_w > 1.0 {
        return Err(false);
    }
    let w = cos_w.acos() / rad;
    let to_utc = |j: f64| {
        let secs = ((j - 2_440_587.5) * 86_400.0).round() as i64;
        Utc.timestamp_opt(secs, 0).single().expect("a moment")
    };
    Ok((to_utc(transit - w / 360.0), to_utc(transit + w / 360.0)))
}

/// Whether it is night at `t` at the place, and when that next changes.
pub fn night(
    t: &DateTime<FixedOffset>,
    lat: f64,
    lon: f64,
) -> (bool, Option<DateTime<FixedOffset>>) {
    let now = t.with_timezone(&Utc);
    let day = now.date_naive();
    // The day's own times, then the next days' until a change is found (polar seasons may not have one soon).
    let mut is_night = None;
    for i in -1..=2 {
        let d = day + Duration::days(i);
        match sun_times(d, lat, lon) {
            Ok((rise, set)) => {
                if is_night.is_none() && i == 0 {
                    is_night = Some(now < rise || now >= set);
                }
                if i >= 0 {
                    let next = [rise, set].into_iter().filter(|x| *x > now).min();
                    if let (Some(n), Some(_)) = (next, is_night) {
                        return (
                            is_night.unwrap_or(false),
                            Some(n.with_timezone(&t.timezone())),
                        );
                    }
                }
            }
            Err(never_sets) => {
                if i == 0 {
                    is_night = Some(!never_sets);
                }
            }
        }
    }
    (is_night.unwrap_or(false), Some(next_midnight(t)))
}

/// The ISO weekday (1 = Monday) and the month (1 = January) of `t`.
pub fn weekday_month(t: &DateTime<FixedOffset>) -> (u8, u8) {
    (t.weekday().number_from_monday() as u8, t.month() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> DateTime<FixedOffset> {
        DateTime::parse_from_rfc3339(s).unwrap()
    }

    #[test]
    fn a_range_may_wrap_midnight() {
        assert!(in_range(23 * 60, 22 * 60, 7 * 60));
        assert!(in_range(60, 22 * 60, 7 * 60));
        assert!(!in_range(12 * 60, 22 * 60, 7 * 60));
        assert!(in_range(9 * 60, 9 * 60, 10 * 60));
        assert!(!in_range(10 * 60, 9 * 60, 10 * 60));
    }

    #[test]
    fn the_next_minute_is_today_or_tomorrow() {
        let t = at("2026-11-28T21:30:10+09:00");
        assert_eq!(next_minute(&t, 22 * 60), at("2026-11-28T22:00:00+09:00"));
        assert_eq!(next_minute(&t, 7 * 60), at("2026-11-29T07:00:00+09:00"));
        assert_eq!(next_midnight(&t), at("2026-11-29T00:00:00+09:00"));
    }

    #[test]
    fn kyoto_has_its_sun_at_the_right_hours() {
        // Kyoto, 2026-11-28: sunrise about 06:40, sunset about 16:45 JST (NAOJ's tables).
        let (rise, set) = sun_times(
            NaiveDate::from_ymd_opt(2026, 11, 28).unwrap(),
            35.01,
            135.77,
        )
        .unwrap();
        let jst = FixedOffset::east_opt(9 * 3600).unwrap();
        let (r, s) = (rise.with_timezone(&jst), set.with_timezone(&jst));
        assert!(
            (6 * 60 + 30..6 * 60 + 50).contains(&(minute_of(&r) as i32)),
            "{r}"
        );
        assert!(
            (16 * 60 + 35..16 * 60 + 55).contains(&(minute_of(&s) as i32)),
            "{s}"
        );

        let (n, next) = night(&at("2026-11-28T20:00:00+09:00"), 35.01, 135.77);
        assert!(n);
        assert_eq!(
            next.unwrap().date_naive(),
            NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()
        );
        let (n, next) = night(&at("2026-11-28T12:00:00+09:00"), 35.01, 135.77);
        assert!(!n);
        assert_eq!(minute_of(&next.unwrap()) / 60, 16);
    }

    #[test]
    fn the_polar_night_is_night_all_day() {
        // Tromsø in December: the sun does not rise.
        let (n, _) = night(&at("2026-12-20T12:00:00+01:00"), 69.65, 18.96);
        assert!(n);
        // And in June it does not set.
        let (n, _) = night(&at("2026-06-20T00:30:00+02:00"), 69.65, 18.96);
        assert!(!n);
    }
}
