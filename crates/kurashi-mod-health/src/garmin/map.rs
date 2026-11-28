//! Garmin's answers → one [`Day`] (K168). **Unverified (I618):** the Personal API's reference publishes paths, not
//! answer shapes, and its paths are those of Garmin Connect's own web app. The field names below are the ones that app's
//! answers are known to carry (`dailySleepDTO`, `hrvSummary`, `heartRateValues` …), each with the alternatives that are
//! likely; a field that is not found is left out, never guessed (Shōjiki). When real answers are at hand
//! (`health.garmin.sample` writes them), this file and its fixtures are the only things to correct.

use chrono::{NaiveDate, NaiveDateTime};
use serde_json::Value;

use crate::model::{Activity, Day, Hrv, Point, Sleep, Stage};
use crate::time::Clock;

/// The answers for one day, by part (`summary`, `sleep`, `hrv`, `heart_rate`, `body_battery`, `stress`, `spo2`,
/// `vo2max`, `activities`); a part Garmin had nothing for is absent.
#[derive(Debug, Default, Clone)]
pub struct Answers {
    pub parts: Vec<(&'static str, Value)>,
}

impl Answers {
    pub fn get(&self, part: &str) -> Option<&Value> {
        self.parts.iter().find(|(p, _)| *p == part).map(|(_, v)| v)
    }
}

/// The value at `path` (`a.b.0.c`).
fn at<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.')
        .try_fold(v, |v, k| match k.parse::<usize>() {
            Ok(i) => v.get(i),
            Err(_) => v.get(k),
        })
}

/// The first number among `paths`.
fn num(v: &Value, paths: &[&str]) -> Option<f64> {
    paths
        .iter()
        .find_map(|p| at(v, p).and_then(Value::as_f64))
        .filter(|n| n.is_finite())
}

fn text<'a>(v: &'a Value, paths: &[&str]) -> Option<&'a str> {
    paths.iter().find_map(|p| at(v, p).and_then(Value::as_str))
}

/// A whole number in `lo..=hi`, rounded; anything else is no value (a `-1` "not measured", a unit mix-up).
fn whole(n: Option<f64>, lo: f64, hi: f64) -> Option<u32> {
    n.filter(|n| (lo..=hi).contains(n))
        .map(|n| n.round() as u32)
}

/// The day's record: one object, the first of a list, or the first of `data` (an answer's wrapper varies by part).
fn record(v: &Value) -> &Value {
    if let Some(first) = v.get("data").and_then(|d| d.get(0)) {
        return first;
    }
    v.get(0).unwrap_or(v)
}

/// A timestamp: epoch ms, or Garmin's GMT text (`2026-11-26T22:31:00.0`, `2026-11-26 07:12:00`).
fn time_ms(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_f64() {
        return Some(n as i64);
    }
    let s = v.as_str()?.trim().trim_end_matches('Z');
    [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
    ]
    .iter()
    .find_map(|f| NaiveDateTime::parse_from_str(s, f).ok())
    .map(|t| t.and_utc().timestamp_millis())
}

fn time_at(v: &Value, paths: &[&str]) -> Option<i64> {
    paths.iter().find_map(|p| at(v, p).and_then(time_ms))
}

/// `[[ms, value], …]` (or `[ms, "MEASURED", value, …]`, Body Battery's form) → the samples of local day `d`, in
/// `lo..=hi`.
fn samples(v: Option<&Value>, d: NaiveDate, clock: &Clock, lo: f64, hi: f64) -> Vec<(i64, f64)> {
    let Some(arr) = v.and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|p| {
            let p = p.as_array()?;
            let ms = p.first().and_then(time_ms)?;
            let value = p.iter().skip(1).find_map(Value::as_f64)?;
            ((lo..=hi).contains(&value) && clock.date_of(ms) == d).then_some((ms, value))
        })
        .collect()
}

/// Samples → 15-minute averages, as the demo's series are.
fn quarters(samples: &[(i64, f64)], clock: &Clock) -> Vec<Point> {
    let mut sums: std::collections::BTreeMap<u16, (f64, u32)> = Default::default();
    for (ms, v) in samples {
        let q = clock.minute_of(*ms) / 15 * 15;
        let e = sums.entry(q).or_default();
        e.0 += v;
        e.1 += 1;
    }
    sums.into_iter()
        .map(|(m, (sum, n))| (m, (sum / n as f64).round() as u16))
        .collect()
}

fn sleep(v: &Value) -> Option<Sleep> {
    let s = v.get("dailySleepDTO").unwrap_or(v);
    let start_ms = time_at(
        s,
        &["sleepStartTimestampGMT", "sleepStartTimestamp", "startGMT"],
    )?;
    let end_ms = time_at(s, &["sleepEndTimestampGMT", "sleepEndTimestamp", "endGMT"])?;
    if end_ms <= start_ms {
        return None;
    }
    let score = whole(
        num(
            s,
            &[
                "sleepScores.overall.value",
                "sleepScore",
                "overallSleepScore.value",
                "overallScore",
            ],
        ),
        0.0,
        100.0,
    )
    .unwrap_or(0) as u16;
    let levels = v
        .get("sleepLevels")
        .or_else(|| s.get("sleepLevels"))
        .and_then(Value::as_array);
    let stages = levels
        .map(|l| {
            l.iter()
                .filter_map(|x| {
                    let from_ms = time_at(x, &["startGMT", "start"])?;
                    let to_ms = time_at(x, &["endGMT", "end"])?;
                    // Garmin's levels: 0 deep, 1 light, 2 REM, 3 awake.
                    let kind = match num(x, &["activityLevel", "level"])?.round() as i64 {
                        0 => "deep",
                        1 => "light",
                        2 => "rem",
                        3 => "awake",
                        _ => return None,
                    };
                    (to_ms > from_ms).then(|| Stage {
                        kind: kind.into(),
                        from_ms,
                        to_ms,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Sleep {
        start_ms,
        end_ms,
        score,
        stages,
    })
}

fn hrv(v: &Value) -> Option<Hrv> {
    let s = v.get("hrvSummary").unwrap_or(v);
    let last = whole(num(s, &["lastNightAvg", "lastNightAverage"]), 1.0, 300.0)?;
    let week = whole(num(s, &["weeklyAvg", "weeklyAverage"]), 1.0, 300.0).unwrap_or(last);
    let low = whole(
        num(s, &["baseline.balancedLow", "baseline.low"]),
        1.0,
        300.0,
    );
    let high = whole(
        num(s, &["baseline.balancedUpper", "baseline.high"]),
        1.0,
        300.0,
    );
    Some(Hrv {
        last_night: last as u16,
        week_avg: week as u16,
        low: low.unwrap_or(0) as u16,
        high: high.unwrap_or(0) as u16,
        status: text(s, &["status", "hrvStatus"])
            .unwrap_or("")
            .to_ascii_lowercase(),
    })
}

/// Garmin's activity types → the views' kinds; another type keeps its own name.
fn kind(type_key: &str) -> String {
    let k = type_key.to_ascii_lowercase();
    if k.contains("run") {
        "run"
    } else if k.contains("walk") || k.contains("hik") {
        "walk"
    } else if k.contains("cycl") || k.contains("bik") || k.contains("ride") {
        "ride"
    } else if k.contains("strength") {
        "strength"
    } else if k.contains("yoga") {
        "yoga"
    } else {
        return k;
    }
    .into()
}

fn activities(v: &Value, d: NaiveDate, clock: &Clock) -> Vec<Activity> {
    let list = v
        .as_array()
        .or_else(|| v.get("activities").and_then(Value::as_array));
    let Some(list) = list else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|a| {
            let start_ms = time_at(a, &["beginTimestamp", "startTimeGMT", "startTime"])?;
            if clock.date_of(start_ms) != d {
                return None;
            }
            let id = at(a, "activityId").map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })?;
            Some(Activity {
                id,
                kind: kind(
                    text(a, &["activityType.typeKey", "activityType", "sportType"])
                        .unwrap_or("other"),
                ),
                start_ms,
                duration_s: whole(
                    num(a, &["duration", "elapsedDuration", "movingDuration"]),
                    0.0,
                    1e7,
                )?,
                distance_m: whole(num(a, &["distance"]), 1.0, 1e7),
                avg_hr: whole(
                    num(a, &["averageHR", "avgHr", "averageHeartRate"]),
                    0.0,
                    250.0,
                )
                .unwrap_or(0) as u16,
                max_hr: whole(num(a, &["maxHR", "maxHr", "maxHeartRate"]), 0.0, 250.0).unwrap_or(0)
                    as u16,
                calories: whole(num(a, &["calories"]), 0.0, 20000.0).unwrap_or(0) as u16,
                effect_x10: whole(
                    num(a, &["aerobicTrainingEffect", "trainingEffect"]).map(|e| e * 10.0),
                    0.0,
                    50.0,
                )
                .unwrap_or(0) as u16,
                route: Vec::new(),
                hr: Vec::new(),
                splits: Vec::new(),
            })
        })
        .collect()
}

/// The record of day `d` from its answers, `None` when no answer had anything for it. `now_ms` is when it was fetched.
pub fn day(d: NaiveDate, a: &Answers, clock: &Clock, now_ms: i64) -> Option<Day> {
    let empty = Value::Null;
    let summary = a.get("summary").map(record).unwrap_or(&empty);
    let hr_doc = a.get("heart_rate").map(record).unwrap_or(&empty);
    let stress_doc = a.get("stress").map(record).unwrap_or(&empty);
    let sleep_doc = a.get("sleep").unwrap_or(&empty);

    let hr_samples = samples(hr_doc.get("heartRateValues"), d, clock, 25.0, 250.0);
    // Negative stress values mean "not rated" (activity, off the wrist): out of range, so left out.
    let stress_samples = samples(
        stress_doc
            .get("stressValuesArray")
            .or_else(|| summary.get("stressValuesArray")),
        d,
        clock,
        0.0,
        100.0,
    );
    let bb_doc = a.get("body_battery").map(record).unwrap_or(&empty);
    let bb_samples = samples(bb_doc.get("bodyBatteryValuesArray"), d, clock, 0.0, 100.0);

    let mut day = Day {
        date: d.format("%Y-%m-%d").to_string(),
        synced_ms: now_ms,
        resting_hr: whole(
            num(summary, &["restingHeartRate", "restingHeartRateValue"])
                .or_else(|| num(hr_doc, &["restingHeartRate"])),
            20.0,
            200.0,
        )
        .map(|n| n as u16),
        hr_max: whole(
            num(summary, &["maxHeartRate"]).or_else(|| num(hr_doc, &["maxHeartRate"])),
            40.0,
            250.0,
        )
        .map(|n| n as u16),
        steps: whole(
            num(summary, &["totalSteps", "steps", "totalStepCount"]),
            0.0,
            500_000.0,
        ),
        steps_goal: whole(
            num(summary, &["dailyStepGoal", "stepGoal", "totalStepGoal"]),
            1.0,
            500_000.0,
        ),
        stress_avg: whole(
            num(summary, &["averageStressLevel", "avgStressLevel"]).or_else(|| {
                num(
                    stress_doc,
                    &[
                        "values.overallStressLevel",
                        "overallStressLevel",
                        "avgStressLevel",
                    ],
                )
            }),
            0.0,
            100.0,
        )
        .map(|n| n as u16),
        stress_max: whole(
            num(summary, &["maxStressLevel"])
                .or_else(|| num(stress_doc, &["maxStressLevel", "values.maxStressLevel"])),
            0.0,
            100.0,
        )
        .map(|n| n as u16),
        stress: quarters(&stress_samples, clock),
        body_battery: quarters(&bb_samples, clock),
        hr: quarters(&hr_samples, clock),
        spo2: whole(
            a.get("spo2")
                .map(record)
                .and_then(|s| {
                    num(
                        s,
                        &[
                            "averageSpO2",
                            "averageSpo2",
                            "avgSleepSpO2",
                            "averageSpO2Value",
                        ],
                    )
                })
                .or_else(|| num(summary, &["averageSpo2", "averageSpO2"])),
            50.0,
            100.0,
        )
        .map(|n| n as u16),
        respiration_x10: whole(
            num(
                summary,
                &["avgWakingRespirationValue", "averageRespirationValue"],
            )
            .or_else(|| {
                num(
                    sleep_doc,
                    &[
                        "dailySleepDTO.averageRespirationValue",
                        "averageRespirationValue",
                    ],
                )
            })
            .map(|r| r * 10.0),
            30.0,
            600.0,
        )
        .map(|n| n as u16),
        sleep: a.get("sleep").and_then(sleep),
        hrv: a.get("hrv").and_then(hrv),
        vo2max_x10: whole(
            a.get("vo2max")
                .map(record)
                .and_then(|v| {
                    num(
                        v,
                        &[
                            "generic.vo2MaxPreciseValue",
                            "generic.vo2MaxValue",
                            "vo2MaxPreciseValue",
                            "vo2MaxValue",
                        ],
                    )
                })
                .map(|v| v * 10.0),
            100.0,
            1000.0,
        )
        .map(|n| n as u16),
        // Not in the Personal API's published paths (I618): left out until one is found.
        training_status: None,
        recovery_h: None,
        activities: a
            .get("activities")
            .map(|v| activities(v, d, clock))
            .unwrap_or_default(),
        ..Day::default()
    };
    let has_any = day.resting_hr.is_some()
        || day.steps.is_some()
        || day.stress_avg.is_some()
        || !day.hr.is_empty()
        || !day.body_battery.is_empty()
        || day.sleep.is_some()
        || day.hrv.is_some()
        || day.vo2max_x10.is_some()
        || !day.activities.is_empty();
    if !has_any {
        return None;
    }
    let today = clock.date_of(now_ms);
    let end_of_day = clock.at(d, 24 * 60);
    let last_sample = hr_samples
        .iter()
        .chain(&stress_samples)
        .chain(&bb_samples)
        .map(|(ms, _)| *ms)
        .max();
    day.until_ms = if d == today {
        last_sample.unwrap_or(now_ms).min(now_ms)
    } else {
        end_of_day
    };
    // A past day is final once the next morning's sync has surely run (its night is the day after's).
    day.complete =
        d < today - chrono::Duration::days(1) || (d < today && now_ms >= clock.at(today, 12 * 60));
    Some(day)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn known_shapes_become_a_day_and_odd_values_are_left_out() {
        let clock = Clock::fixed("2026-11-26T15:00:00+01:00");
        let d = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let ms = |hm: &str| {
            chrono::DateTime::parse_from_rfc3339(&format!("2026-11-26T{hm}:00+01:00"))
                .unwrap()
                .timestamp_millis()
        };
        let a = Answers {
            parts: vec![
                (
                    "summary",
                    json!({"data": [{"totalSteps": 6123, "dailyStepGoal": 8000, "restingHeartRate": 52,
                                             "averageStressLevel": 31, "maxStressLevel": 88}]}),
                ),
                (
                    "heart_rate",
                    json!({"heartRateValues": [[ms("09:00"), 60], [ms("09:05"), 70], [ms("09:20"), 90],
                                                           [ms("09:25"), null], [ms("09:30"), -1]]}),
                ),
                (
                    "stress",
                    json!([{"stressValuesArray": [[ms("10:00"), 40], [ms("10:10"), -2]]}]),
                ),
                (
                    "body_battery",
                    json!([{"bodyBatteryValuesArray": [[ms("08:00"), "MEASURED", 71, 2.0]]}]),
                ),
                (
                    "sleep",
                    json!({"dailySleepDTO": {"sleepStartTimestampGMT": ms("00:10") - 3_600_000,
                                                   "sleepEndTimestampGMT": ms("07:00"),
                                                   "sleepScores": {"overall": {"value": 81}}},
                                 "sleepLevels": [{"startGMT": "2026-11-25T22:10:00.0", "endGMT": "2026-11-25T23:00:00.0", "activityLevel": 1},
                                                 {"startGMT": "2026-11-25T23:00:00.0", "endGMT": "2026-11-26T00:00:00.0", "activityLevel": 0}]}),
                ),
                (
                    "hrv",
                    json!({"hrvSummary": {"lastNightAvg": 48, "weeklyAvg": 50, "status": "BALANCED",
                                              "baseline": {"balancedLow": 44, "balancedUpper": 58}}}),
                ),
                ("vo2max", json!([{"generic": {"vo2MaxPreciseValue": 51.4}}])),
                (
                    "activities",
                    json!([{"activityId": 123, "activityType": {"typeKey": "trail_running"},
                                       "startTimeGMT": "2026-11-26 06:30:00", "duration": 2712.4, "distance": 7012.9,
                                       "averageHR": 151, "maxHR": 178, "calories": 540, "aerobicTrainingEffect": 3.2},
                                      {"activityId": 9, "startTimeGMT": "2026-11-20 06:30:00", "duration": 60}]),
                ),
            ],
        };
        let day = day(d, &a, &clock, clock.now_ms()).unwrap();
        assert_eq!(day.steps, Some(6123));
        assert_eq!(day.steps_goal, Some(8000));
        assert_eq!(day.resting_hr, Some(52));
        assert_eq!((day.stress_avg, day.stress_max), (Some(31), Some(88)));
        assert_eq!(
            day.hr,
            vec![(540, 65), (555, 90)],
            "quarter-hour averages; null and -1 left out"
        );
        assert_eq!(day.stress, vec![(600, 40)]);
        assert_eq!(day.body_battery, vec![(480, 71)]);
        let s = day.sleep.unwrap();
        assert_eq!(s.score, 81);
        assert_eq!((s.in_stage("light"), s.in_stage("deep")), (50, 60));
        let h = day.hrv.unwrap();
        assert_eq!((h.last_night, h.week_avg, h.low, h.high), (48, 50, 44, 58));
        assert_eq!(h.status, "balanced");
        assert_eq!(day.vo2max_x10, Some(514));
        assert_eq!(
            day.activities.len(),
            1,
            "an activity of another day is not this day's"
        );
        let r = &day.activities[0];
        assert_eq!((r.id.as_str(), r.kind.as_str()), ("123", "run"));
        assert_eq!(
            (r.duration_s, r.distance_m, r.effect_x10),
            (2712, Some(7013), 32)
        );
        assert_eq!(day.until_ms, ms("10:00"), "today runs to its last sample");
        assert!(!day.complete);
        assert_eq!(day.training_status, None);
    }

    #[test]
    fn nothing_found_is_no_day_and_a_past_day_completes_at_noon() {
        let clock = Clock::fixed("2026-11-26T11:00:00+01:00");
        let d = NaiveDate::from_ymd_opt(2026, 11, 25).unwrap();
        let none = Answers {
            parts: vec![("summary", json!({"data": []})), ("sleep", json!({}))],
        };
        assert!(day(d, &none, &clock, clock.now_ms()).is_none());
        let some = Answers {
            parts: vec![("summary", json!([{"totalSteps": 100}]))],
        };
        let early = day(d, &some, &clock, clock.now_ms()).unwrap();
        assert!(!early.complete, "yesterday may still change before noon");
        assert_eq!(early.until_ms, clock.at(d, 24 * 60));
        clock.set("2026-11-26T12:30:00+01:00");
        assert!(day(d, &some, &clock, clock.now_ms()).unwrap().complete);
    }
}
