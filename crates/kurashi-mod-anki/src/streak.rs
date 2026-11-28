//! Days with reviews and the streak (docs/ux/anki.md "Beyond the basic job"), from AnkiConnect's
//! `getNumCardsReviewedByDay` (`[[day, count], …]`, newest first, the day already shifted by the hour Anki's day starts).
//! The streak counts today while it lasts: a streak that ended yesterday is still alive until today is over.

use chrono::{Duration, NaiveDate};
use serde_json::{Value, json};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Streak {
    /// Days in a row up to today (or yesterday, while today has no review yet).
    pub days: u32,
    /// Today has reviews.
    pub today: bool,
    pub best: u32,
    /// Days with reviews within the last 365.
    pub learned: u32,
    /// The streak's first day.
    pub since: Option<NaiveDate>,
}

/// The rows as dates and counts; a row that is not a date is skipped.
pub fn parse(rows: &Value) -> Vec<(NaiveDate, u32)> {
    let mut out: Vec<(NaiveDate, u32)> = rows
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let day = NaiveDate::parse_from_str(r.get(0)?.as_str()?, "%Y-%m-%d").ok()?;
            let n = r.get(1)?.as_u64()? as u32;
            (n > 0).then_some((day, n))
        })
        .collect();
    out.sort_by_key(|d| std::cmp::Reverse(d.0));
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

/// The streak on `today` (Anki's date) from `days`, newest first.
pub fn streak(days: &[(NaiveDate, u32)], today: NaiveDate) -> Streak {
    let has_today = days.first().is_some_and(|d| d.0 == today);
    let mut s = Streak {
        today: has_today,
        ..Streak::default()
    };
    // The current run: from today (or yesterday) back while every day has reviews.
    let start = if has_today {
        today
    } else {
        today - Duration::days(1)
    };
    let mut want = start;
    for (day, _) in days.iter().skip_while(|d| d.0 > start) {
        if *day == want {
            s.days += 1;
            s.since = Some(*day);
            want -= Duration::days(1);
        } else {
            break;
        }
    }
    // The longest run anywhere.
    let mut run = 0u32;
    let mut prev: Option<NaiveDate> = None;
    for (day, _) in days {
        run = match prev {
            Some(p) if p - Duration::days(1) == *day => run + 1,
            _ => 1,
        };
        s.best = s.best.max(run);
        prev = Some(*day);
    }
    s.learned = days
        .iter()
        .filter(|d| d.0 > today - Duration::days(365) && d.0 <= today)
        .count() as u32;
    s
}

impl Streak {
    pub fn to_json(&self) -> Value {
        let mut v = json!({"days": self.days, "today": self.today, "best": self.best, "learned": self.learned});
        if let Some(since) = self.since {
            v["since"] = json!(since.format("%Y-%m-%d").to_string());
        }
        v
    }
}

/// The last `n` days up to `today` that had reviews, as `{date: count}` for the heat map and the clock's day marks.
pub fn recent(days: &[(NaiveDate, u32)], today: NaiveDate, n: i64) -> Value {
    let from = today - Duration::days(n - 1);
    let mut m = serde_json::Map::new();
    for (d, c) in days.iter().filter(|d| d.0 >= from && d.0 <= today) {
        m.insert(d.format("%Y-%m-%d").to_string(), json!(c));
    }
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn a_streak_counts_back_from_today_and_the_best_anywhere() {
        let days = parse(&json!([
            ["2026-11-28", 40],
            ["2026-11-27", 12],
            ["2026-11-26", 3],
            ["2026-11-24", 9],
            ["2026-10-03", 1],
            ["2026-10-02", 1],
            ["2026-10-01", 1],
            ["2026-09-30", 1]
        ]));
        let s = streak(&days, d("2026-11-28"));
        assert_eq!((s.days, s.today, s.best, s.learned), (3, true, 4, 8));
        assert_eq!(s.since, Some(d("2026-11-26")));
    }

    #[test]
    fn a_streak_lives_through_today_until_it_is_over() {
        let days = parse(&json!([["2026-11-27", 5], ["2026-11-26", 5]]));
        let s = streak(&days, d("2026-11-28"));
        assert_eq!((s.days, s.today), (2, false));
        let gone = streak(&days, d("2026-11-29"));
        assert_eq!(gone.days, 0);
        assert_eq!(gone.best, 2);
    }

    #[test]
    fn no_reviews_is_no_streak_and_junk_rows_are_skipped() {
        let days = parse(&json!([["not a day", 3], ["2026-11-28", 0], 7]));
        assert!(days.is_empty());
        assert_eq!(streak(&days, d("2026-11-28")), Streak::default());
        let recent_days = recent(
            &parse(&json!([["2026-11-28", 4], ["2026-01-01", 2]])),
            d("2026-11-28"),
            30,
        );
        assert_eq!(recent_days, json!({"2026-11-28": 4}));
    }
}
