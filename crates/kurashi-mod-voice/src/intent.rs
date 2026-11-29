//! What a spoken command means (docs/ux/voice.md "Understanding a command", step 1): a small grammar in English and
//! Japanese over the shell's own actions — timers, focus, do not disturb, lock, volume, brightness, media, apps, tasks,
//! notes, search, the wallpaper, the AI, a calendar entry, dictation by command, yes and no. Each understood sentence
//! names one action and its arguments; the engine runs it through the mod's reach (K175) and asks first where the
//! daemon's policy says so. What the grammar does not know goes to the catalogue and then, if allowed, to the AI.

use std::sync::LazyLock;

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Weekday};
use regex::Regex;
use serde_json::{Value, json};

/// What a sentence asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Intent {
    /// Run `action` with `args`; `say` is the result line (an i18n key under `mod-voice.did.` and its fields).
    Run {
        action: String,
        args: Value,
        say: Say,
    },
    /// Open the app the launcher finds for these words.
    App(String),
    /// Type these words (dictation by command: "type hello world").
    Dictate(String),
    /// A turn with the AI.
    Ask(String),
    /// A calendar entry: its title and when (`calendar.add`, asked for as a contract row).
    Calendar {
        title: String,
        start: Option<NaiveDateTime>,
        all_day: bool,
    },
    Yes,
    No,
    /// Stop speaking.
    Hush,
    /// Start a voice memo.
    Record,
    /// Stop the voice memo.
    RecordStop,
    /// Close the focused window (`window.close {id}`; the daemon's `ask` class).
    CloseWindow,
}

/// A result line: the i18n key (`mod-voice.did.<key>`) and its fields.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Say {
    pub key: String,
    pub fields: Vec<(String, String)>,
}

impl Say {
    fn new(key: &str) -> Self {
        Self {
            key: key.into(),
            fields: Vec::new(),
        }
    }
    fn with(mut self, k: &str, v: impl Into<String>) -> Self {
        self.fields.push((k.into(), v.into()));
        self
    }
}

fn run(action: &str, args: Value, say: Say) -> Intent {
    Intent::Run {
        action: action.into(),
        args,
        say,
    }
}

/// The sentence as the grammar reads it: lower case, the punctuation whisper adds gone, single spaces; Japanese
/// punctuation and spaces gone.
pub fn normalize(text: &str) -> String {
    let lower = text.trim().to_lowercase();
    let mut out = String::with_capacity(lower.len());
    for c in lower.chars() {
        match c {
            '.' | ',' | '!' | '?' | ';' | '"' | '“' | '”' | '…' => out.push(' '),
            '。' | '、' | '！' | '？' | '「' | '」' => {}
            '\u{3000}' => out.push(' '),
            _ => out.push(c),
        }
    }
    let joined = out.split_whitespace().collect::<Vec<_>>().join(" ");
    // A space between two Japanese characters is whisper's, not the speaker's.
    if joined.chars().any(is_cjk) {
        let chars: Vec<char> = joined.chars().collect();
        let mut s = String::new();
        for (i, c) in chars.iter().enumerate() {
            if *c == ' '
                && i > 0
                && i + 1 < chars.len()
                && (is_cjk(chars[i - 1]) || is_cjk(chars[i + 1]))
            {
                continue;
            }
            s.push(*c);
        }
        return s;
    }
    joined
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30ff | 0x3400..=0x9fff | 0xff66..=0xff9f)
}

static POLITE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:(?:hey|ok|okay) (?:kurashi|shell|computer) |please |can you |could you |would you |i want to |i'd like to |let's |kurashi )+").unwrap()
});
static POLITE_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r" (?:please|for me|thanks|thank you)$").unwrap());

/// The intent of `text`, or `None` for a sentence the grammar does not know. `today` dates a calendar entry.
pub fn parse(text: &str, today: NaiveDate) -> Option<Intent> {
    let n = normalize(text);
    if n.is_empty() {
        return None;
    }
    if n.chars().any(is_cjk) {
        return parse_ja(&n, today);
    }
    let mut s = POLITE.replace(&n, "").to_string();
    s = POLITE_END.replace(&s, "").to_string();
    parse_en(s.trim(), today)
}

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());
    };
}

re!(
    YES,
    r"^(?:yes|yeah|yep|yup|sure|do it|go ahead|ok|okay|confirm|correct)$"
);
re!(
    NO,
    r"^(?:no|nope|cancel|don't|do not|never mind|nevermind|stop)$"
);
re!(
    HUSH,
    r"^(?:stop (?:talking|speaking|reading)|be quiet|quiet|shut up|hush|silence)$"
);
re!(
    RECORD,
    r"^(?:start |begin |make )?(?:a )?(?:recording|record(?:ing)?(?: a)? (?:voice )?(?:memo|note)|voice memo|record)$"
);
re!(
    RECORD_STOP,
    r"^(?:stop|end|finish) (?:the )?(?:recording|memo|voice memo)$"
);
re!(
    STOP_TIMERS,
    r"^(?:stop|cancel|clear|end) (?:all )?(?:the |my )?timers?$"
);
re!(
    POMODORO,
    r"^(?:start |begin )?(?:a )?pomodoro(?: (?:session|timer))?(?: (?:called|named|for) (?P<label>.+))?$"
);
re!(
    FOCUS,
    r"^(?:start |begin )?(?:a )?focus(?: session| block| time| mode)?(?: for (?P<dur>.+))?$"
);
re!(
    TIMER_A,
    r"^(?:set |start |make |create )?(?:a |an )?(?:new )?(?:timer|countdown)(?: for| of)? (?P<dur>.+?)(?: (?:called|named|labell?ed|for) (?P<label>.+))?$"
);
re!(
    TIMER_B,
    r"^(?:set |start |make |create )?(?:a |an )?(?P<dur>.+?) (?:timer|countdown)(?: (?:called|named|labell?ed|for) (?P<label>.+))?$"
);
re!(
    REMIND,
    r"^remind me (?:in|after) (?P<dur>.+?) to (?P<label>.+)$"
);
re!(
    DND_ON,
    r"^(?:(?:turn|switch|put) on |enable |start |activate )(?:do not disturb|dnd|silent mode|quiet mode)(?: on)?$|^(?:do not disturb|dnd|silent mode|quiet mode)(?: on)?$|^(?:mute|silence|hold) (?:the )?notifications$"
);
re!(
    DND_OFF,
    r"^(?:(?:turn|switch) off |disable |stop |end |deactivate )(?:do not disturb|dnd|silent mode|quiet mode)$|^(?:do not disturb|dnd|silent mode|quiet mode) off$|^(?:turn |switch )?(?:do not disturb|dnd) off$|^(?:unmute|show|allow) (?:the )?notifications$"
);
re!(
    LOGOUT,
    r"^(?:log out|log me out|sign out|end (?:the|my) session)$"
);
re!(
    POWEROFF,
    r"^(?:shut down|shutdown|power off|turn off the (?:computer|pc))(?: the computer| now)?$"
);
re!(
    REBOOT,
    r"^(?:restart|reboot)(?: the (?:computer|pc))?(?: now)?$"
);
re!(
    SUSPEND,
    r"^(?:suspend|go to sleep|sleep)(?: the (?:computer|pc))?(?: now)?$"
);
re!(
    CLOSE_WINDOW,
    r"^close (?:this |the |that |my )?(?:window|app)$"
);
re!(
    LOCK,
    r"^lock(?: (?:the|my))?(?: (?:screen|computer|session|desktop|pc))?$"
);
re!(
    VOL_UP,
    r"^(?:turn (?:it |the volume )?up|volume up|louder|raise (?:the )?volume|increase (?:the )?volume)$"
);
re!(
    VOL_DOWN,
    r"^(?:turn (?:it |the volume )?down|volume down|quieter|softer|lower (?:the )?volume|decrease (?:the )?volume)$"
);
re!(
    MUTE,
    r"^(?:mute|unmute)(?: (?:the )?(?:sound|audio|volume|speakers))?$"
);
re!(
    BRIGHT_UP,
    r"^(?:brightness up|brighter|(?:raise|increase) (?:the )?brightness|(?:make )?(?:the )?screen brighter)$"
);
re!(
    BRIGHT_DOWN,
    r"^(?:brightness down|dimmer|darker|(?:lower|decrease|dim) (?:the )?(?:brightness|screen)|(?:make )?(?:the )?screen darker)$"
);
re!(
    PLAY,
    r"^(?:play|pause|resume|stop)(?: (?:the )?(?:music|media|song|track|playback|video))?$|^play pause$"
);
re!(
    NEXT,
    r"^(?:next|skip)(?: (?:the )?(?:song|track))?$|^skip (?:this )?(?:song|track)$"
);
re!(PREV, r"^(?:previous|last|go back)(?: (?:song|track))?$");
re!(
    WALL,
    r"^(?:next|another|new|change(?: the)?|switch(?: the)?) wallpaper$|^change (?:the )?background$"
);
re!(
    TASK,
    r"^(?:add (?:a )?(?:task|to ?do)|new (?:task|to ?do)|to ?do|task|remind me to)(?: to)? (?P<text>.+)$"
);
re!(
    TASK_B,
    r"^add (?P<text>.+) to (?:my |the )?(?:tasks|task list|to ?do(?: list)?|list)$"
);
re!(
    NOTE,
    r"^(?:(?:take|make|add|write) (?:a )?note|new note|note)(?: that)? (?P<text>.+)$"
);
re!(
    SEARCH,
    r"^(?:search(?: for)?|find|look up|look for) (?P<q>.+)$"
);
re!(
    ASK,
    r"^(?:ask(?: the)?(?: ai)?|hey ai|question|ai) (?P<q>.+)$"
);
re!(TYPE, r"^(?:type|write|dictate|insert) (?P<t>.+)$");
re!(
    OPEN,
    r"^(?:open|launch|start|run|show me) (?:the |my |up )?(?P<app>.+?)(?: app(?:lication)?)?$"
);
re!(
    CAL,
    r"^(?:add |create |make |put |schedule |new )?(?:an? )?(?:calendar entry|calendar event|event|appointment|meeting|entry in (?:my |the )?calendar)(?: for| called| named| about)? (?P<rest>.+)$"
);

fn parse_en(s: &str, today: NaiveDate) -> Option<Intent> {
    if YES.is_match(s) {
        return Some(Intent::Yes);
    }
    if NO.is_match(s) {
        return Some(Intent::No);
    }
    if HUSH.is_match(s) {
        return Some(Intent::Hush);
    }
    if RECORD_STOP.is_match(s) {
        return Some(Intent::RecordStop);
    }
    if RECORD.is_match(s) {
        return Some(Intent::Record);
    }
    if STOP_TIMERS.is_match(s) {
        return Some(run("timer.stop_all", json!({}), Say::new("timers_stopped")));
    }
    if let Some(c) = POMODORO.captures(s) {
        let mut args = json!({});
        if let Some(l) = c.name("label") {
            args["label"] = json!(l.as_str());
        }
        return Some(run("timer.pomodoro.start", args, Say::new("pomodoro")));
    }
    if let Some(c) = FOCUS.captures(s) {
        let mut args = json!({});
        let mut say = Say::new("focus");
        if let Some(d) = c.name("dur") {
            let secs = duration_en(d.as_str())?;
            let min = (secs / 60).max(1);
            args["minutes"] = json!(min);
            say = Say::new("focus_for").with("time", span(secs));
        }
        return Some(run("timer.focus", args, say));
    }
    if let Some(c) = REMIND.captures(s) {
        let secs = duration_en(&c["dur"])?;
        return Some(timer(secs, Some(c["label"].to_string())));
    }
    for re in [&*TIMER_A, &*TIMER_B] {
        if let Some(c) = re.captures(s)
            && let Some(secs) = duration_en(&c["dur"])
        {
            return Some(timer(secs, c.name("label").map(|l| l.as_str().to_string())));
        }
    }
    if DND_ON.is_match(s) {
        return Some(run("notify.dnd", json!({"on": true}), Say::new("dnd_on")));
    }
    if DND_OFF.is_match(s) {
        return Some(run("notify.dnd", json!({"on": false}), Say::new("dnd_off")));
    }
    if LOCK.is_match(s) {
        return Some(run("session.lock", json!({}), Say::new("locked")));
    }
    if LOGOUT.is_match(s) {
        return Some(run("session.logout", json!({}), Say::new("logout")));
    }
    if POWEROFF.is_match(s) {
        return Some(run("session.poweroff", json!({}), Say::new("poweroff")));
    }
    if REBOOT.is_match(s) {
        return Some(run("session.reboot", json!({}), Say::new("reboot")));
    }
    if SUSPEND.is_match(s) {
        return Some(run("session.suspend", json!({}), Say::new("suspend")));
    }
    if CLOSE_WINDOW.is_match(s) {
        return Some(Intent::CloseWindow);
    }
    if VOL_UP.is_match(s) {
        return Some(run("audio.volume.up", json!({}), Say::new("volume_up")));
    }
    if VOL_DOWN.is_match(s) {
        return Some(run("audio.volume.down", json!({}), Say::new("volume_down")));
    }
    if MUTE.is_match(s) {
        return Some(run("audio.mute.toggle", json!({}), Say::new("mute")));
    }
    if BRIGHT_UP.is_match(s) {
        return Some(run("brightness.up", json!({}), Say::new("brighter")));
    }
    if BRIGHT_DOWN.is_match(s) {
        return Some(run("brightness.down", json!({}), Say::new("dimmer")));
    }
    if PLAY.is_match(s) {
        return Some(run("media.play_pause", json!({}), Say::new("play_pause")));
    }
    if NEXT.is_match(s) {
        return Some(run("media.next", json!({}), Say::new("next")));
    }
    if PREV.is_match(s) {
        return Some(run("media.prev", json!({}), Say::new("prev")));
    }
    if WALL.is_match(s) {
        return Some(run("wallpaper.next", json!({}), Say::new("wallpaper")));
    }
    if let Some(c) = CAL.captures(s) {
        return Some(calendar_en(&c["rest"], today));
    }
    for re in [&*TASK_B, &*TASK] {
        if let Some(c) = re.captures(s) {
            let text = c["text"].to_string();
            return Some(run(
                "tasks.add",
                json!({"text": text}),
                Say::new("task").with("text", text),
            ));
        }
    }
    if let Some(c) = NOTE.captures(s) {
        let text = c["text"].to_string();
        return Some(run(
            "tasks.notes.add",
            json!({"text": text}),
            Say::new("note").with("text", text),
        ));
    }
    if let Some(c) = ASK.captures(s) {
        return Some(Intent::Ask(c["q"].to_string()));
    }
    if let Some(c) = TYPE.captures(s) {
        return Some(Intent::Dictate(c["t"].to_string()));
    }
    if let Some(c) = SEARCH.captures(s) {
        let q = c["q"].to_string();
        return Some(run(
            "launcher.open",
            json!({"query": q}),
            Say::new("search").with("text", q),
        ));
    }
    if let Some(c) = OPEN.captures(s) {
        return Some(Intent::App(c["app"].to_string()));
    }
    None
}

fn timer(secs: u64, label: Option<String>) -> Intent {
    let mut args = if secs % 60 == 0 && secs >= 60 {
        json!({"minutes": secs / 60})
    } else {
        json!({"seconds": secs.max(1)})
    };
    let mut say = Say::new("timer").with("time", span(secs));
    if let Some(l) = label.filter(|l| !l.trim().is_empty()) {
        args["label"] = json!(l.trim());
        say = Say::new("timer_named")
            .with("time", span(secs))
            .with("label", l.trim());
    }
    run("timer.start", args, say)
}

/// "1 h 30 min", "5 min", "45 s" — the face's short form, language-neutral units.
pub fn span(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    let mut parts = Vec::new();
    if h > 0 {
        parts.push(format!("{h} h"));
    }
    if m > 0 {
        parts.push(format!("{m} min"));
    }
    if s > 0 || parts.is_empty() {
        parts.push(format!("{s} s"));
    }
    parts.join(" ")
}

const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

/// One number word, a hyphenated or spaced pair ("twenty-five", "twenty five" is two tokens) or digits.
fn number_word(w: &str) -> Option<f64> {
    if let Ok(n) = w.parse::<f64>() {
        return Some(n);
    }
    match w {
        "a" | "an" | "one" => return Some(1.0),
        "half" => return Some(0.5),
        "couple" => return Some(2.0),
        "few" => return Some(3.0),
        "dozen" => return Some(12.0),
        "quarter" => return Some(0.25),
        _ => {}
    }
    if let Some(i) = ONES.iter().position(|o| *o == w) {
        return Some(i as f64);
    }
    if let Some((t, o)) = w.split_once('-') {
        let t = TENS.iter().position(|x| *x == t && !x.is_empty())?;
        let o = ONES.iter().position(|x| *x == o).filter(|i| *i < 10)?;
        return Some((t * 10 + o) as f64);
    }
    TENS.iter()
        .position(|x| *x == w && !x.is_empty())
        .map(|t| (t * 10) as f64)
}

fn unit_secs(w: &str) -> Option<f64> {
    match w {
        "s" | "sec" | "secs" | "second" | "seconds" => Some(1.0),
        "m" | "min" | "mins" | "minute" | "minutes" => Some(60.0),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some(3600.0),
        _ => None,
    }
}

/// A spoken length in seconds: "5 minutes", "five minutes", "an hour and a half", "half an hour", "1 hour 30 minutes",
/// "twenty five seconds", "90 seconds", "1:30" (minutes:seconds).
pub fn duration_en(text: &str) -> Option<u64> {
    let t = text.trim().replace(" and a half", " and half");
    if let Some((m, s)) = t.split_once(':')
        && let (Ok(m), Ok(s)) = (m.trim().parse::<u64>(), s.trim().parse::<u64>())
    {
        return Some(m * 60 + s);
    }
    let words: Vec<&str> = t
        .split(|c: char| c.is_whitespace())
        .filter(|w| !w.is_empty() && *w != "and" && *w != "of")
        .collect();
    let mut total = 0.0;
    let mut pending: Option<f64> = None;
    let mut last_unit: Option<f64> = None;
    let mut any = false;
    for w in words {
        // "5min", "10s"
        let (num, rest) = split_digits(w);
        if let (Some(n), Some(u)) = (num, unit_secs(rest)) {
            total += n * u;
            last_unit = Some(u);
            any = true;
            continue;
        }
        if let Some(u) = unit_secs(w) {
            total += pending.take().unwrap_or(1.0) * u;
            last_unit = Some(u);
            any = true;
            continue;
        }
        if let Some(n) = number_word(w) {
            // "twenty five": the second word adds to the first.
            pending = Some(match pending {
                Some(p) if p >= 20.0 && n < 10.0 => p + n,
                // "half an hour": the "an" is the half's.
                Some(p) if p == 0.5 && n == 1.0 => p,
                Some(p) if n == 0.5 => p + 0.5,
                _ => n,
            });
            continue;
        }
        return None;
    }
    // "an hour and half": the half is of the last unit.
    if let (Some(p), Some(u)) = (pending, last_unit) {
        total += p * u;
        pending = None;
    }
    if pending.is_some() || !any || total <= 0.0 {
        return None;
    }
    Some(total.round() as u64)
}

fn split_digits(w: &str) -> (Option<f64>, &str) {
    let end = w
        .char_indices()
        .find(|(_, c)| !c.is_ascii_digit() && *c != '.')
        .map_or(w.len(), |(i, _)| i);
    if end == 0 {
        return (None, w);
    }
    (w[..end].parse().ok(), &w[end..])
}

re!(
    AT_TIME,
    r"\b(?:at )?(?P<h>\d{1,2})(?::(?P<m>\d{2}))?(?: ?(?P<ap>am|pm|a m|p m|o'clock))?\b"
);
const WEEKDAYS: [(&str, Weekday); 7] = [
    ("monday", Weekday::Mon),
    ("tuesday", Weekday::Tue),
    ("wednesday", Weekday::Wed),
    ("thursday", Weekday::Thu),
    ("friday", Weekday::Fri),
    ("saturday", Weekday::Sat),
    ("sunday", Weekday::Sun),
];

fn next_weekday(today: NaiveDate, wd: Weekday) -> NaiveDate {
    let ahead =
        (7 + wd.num_days_from_monday() as i64 - today.weekday().num_days_from_monday() as i64) % 7;
    today + Duration::days(if ahead == 0 { 7 } else { ahead })
}

/// "dentist tomorrow at 3 pm", "standup on monday at 9:30", "lunch with mia at noon" → the title and the start.
fn calendar_en(rest: &str, today: NaiveDate) -> Intent {
    let mut words = format!(" {rest} ");
    let mut day: Option<NaiveDate> = None;
    for (w, d) in [
        (" today ", 0),
        (" tonight ", 0),
        (" tomorrow ", 1),
        (" day after tomorrow ", 2),
    ] {
        if words.contains(w) {
            day = Some(today + Duration::days(d));
            words = words.replace(w, " ");
        }
    }
    for (name, wd) in WEEKDAYS {
        for form in [
            format!(" on {name} "),
            format!(" next {name} "),
            format!(" {name} "),
        ] {
            if words.contains(&form) {
                day = Some(next_weekday(today, wd));
                words = words.replace(&form, " ");
            }
        }
    }
    let mut time: Option<NaiveTime> = None;
    for (w, h) in [(" at noon ", 12), (" at midnight ", 0), (" noon ", 12)] {
        if words.contains(w) {
            time = NaiveTime::from_hms_opt(h, 0, 0);
            words = words.replace(w, " ");
        }
    }
    if time.is_none()
        && let Some(c) = AT_TIME.captures(&words.clone())
        && (words.contains(" at ") || c.name("ap").is_some() || c.name("m").is_some())
    {
        let mut h: u32 = c["h"].parse().unwrap_or(0);
        let m: u32 = c.name("m").map_or(0, |m| m.as_str().parse().unwrap_or(0));
        match c.name("ap").map(|a| a.as_str().replace(' ', "")) {
            Some(a) if a == "pm" && h < 12 => h += 12,
            Some(a) if a == "am" && h == 12 => h = 0,
            // "at 3" for a meeting means the afternoon.
            None if (1..=7).contains(&h) => h += 12,
            _ => {}
        }
        time = NaiveTime::from_hms_opt(h, m, 0);
        let whole = c.get(0).unwrap();
        words.replace_range(whole.range(), " ");
    }
    let title = words
        .split_whitespace()
        .filter(|w| *w != "at" && *w != "on")
        .collect::<Vec<_>>()
        .join(" ");
    let day = day.or(time.map(|_| today));
    let start = day.map(|d| d.and_time(time.unwrap_or_default()));
    Intent::Calendar {
        title,
        start,
        all_day: time.is_none(),
    }
}

// ---- Japanese

re!(
    JA_YES,
    r"^(?:はい|うん|ええ|お願い(?:します)?|実行(?:して)?|オッケー|いいよ|そう)$"
);
re!(
    JA_NO,
    r"^(?:いいえ|いや|やめて|やめる|キャンセル|だめ|いらない|ストップ)$"
);
re!(
    JA_HUSH,
    r"^(?:黙って|静かに|読み上げを?(?:止めて|やめて)|話すのを?やめて)$"
);
re!(
    JA_REC_STOP,
    r"^(?:録音|ボイスメモ)を?(?:止めて|停止|終了|やめて)$"
);
re!(
    JA_REC,
    r"^(?:録音|ボイスメモ)(?:を)?(?:開始|して|始めて|スタート)?$"
);
re!(
    JA_STOP_TIMERS,
    r"^(?:全部の|すべての)?タイマーを?(?:止めて|停止|キャンセル|消して)$"
);
re!(JA_POMO, r"^ポモドーロ(?:を)?(?:開始|始めて|スタート)?$");
re!(
    JA_FOCUS,
    r"^(?:(?P<dur>.+?)(?:の|間)?)?集中(?:タイム|時間|モード)?(?:を)?(?:開始|始めて|スタート)?$"
);
re!(
    JA_TIMER_A,
    r"^(?P<dur>[0-9０-９一二三四五六七八九十百半]+.*?)(?:の)?タイマー(?:を)?(?:セット|設定|かけて|お願い|して|開始|スタート)?(?:して)?$"
);
re!(
    JA_TIMER_B,
    r"^タイマー(?:を)?(?P<dur>.+?)(?:で|に)?(?:セット|設定|かけて|お願い|して|開始|スタート)?(?:して)?$"
);
re!(
    JA_DND_OFF,
    r"^(?:おやすみモード|集中モード|サイレントモード|通知オフ)を?(?:オフ|解除|切って|やめて|終了)(?:にして|して)?$|^通知を?(?:オン|戻して)(?:にして|して)?$"
);
re!(
    JA_DND_ON,
    r"^(?:おやすみモード|集中モード|サイレントモード)(?:を)?(?:オン|開始|つけて|にして)?(?:にして)?$|^通知を?(?:オフ|切って|止めて)(?:にして)?$"
);
re!(JA_LOGOUT, r"^ログアウト(?:して)?$");
re!(
    JA_POWEROFF,
    r"^(?:シャットダウン|電源を切って|電源オフ)(?:して)?$"
);
re!(JA_REBOOT, r"^再起動(?:して)?$");
re!(JA_SUSPEND, r"^(?:スリープ|サスペンド)(?:して)?$");
re!(JA_CLOSE, r"^(?:この)?ウィンドウを?閉じて$");
re!(JA_LOCK, r"^(?:画面|パソコン|PC)?を?ロック(?:して)?$");
re!(
    JA_VOL_UP,
    r"^(?:音量|ボリューム)を?(?:上げて|大きく(?:して)?|アップ)$"
);
re!(
    JA_VOL_DOWN,
    r"^(?:音量|ボリューム)を?(?:下げて|小さく(?:して)?|ダウン)$"
);
re!(JA_MUTE, r"^(?:ミュート|消音)(?:して|解除)?$");
re!(
    JA_BRIGHT_UP,
    r"^(?:画面を?)?(?:明るく(?:して)?|明るさを?上げて)$"
);
re!(
    JA_BRIGHT_DOWN,
    r"^(?:画面を?)?(?:暗く(?:して)?|明るさを?下げて)$"
);
re!(JA_PLAY, r"^(?:音楽を?)?(?:再生|一時停止|停止)(?:して)?$");
re!(
    JA_NEXT,
    r"^次の?(?:曲|トラック)?(?:へ|に)?(?:スキップ)?$|^(?:曲を)?スキップ(?:して)?$"
);
re!(JA_PREV, r"^前の?(?:曲|トラック)(?:へ|に)?$");
re!(JA_WALL, r"^壁紙を?(?:変えて|次に(?:して)?|変更(?:して)?)$");
re!(
    JA_TASK,
    r"^(?P<text>.+?)を(?:タスク|やること|todo)(?:リスト)?に追加(?:して)?$|^(?:タスク|やること)(?:を追加|追加)?[:：]?(?P<text2>.+)$"
);
re!(
    JA_NOTE,
    r"^メモ(?:して|を追加)?[:：]?(?P<text>.+)$|^(?P<text2>.+?)(?:と|を)メモ(?:して)?$"
);
re!(JA_SEARCH, r"^(?P<q>.+?)を?(?:検索|調べて|探して)(?:して)?$");
re!(
    JA_ASK,
    r"^(?:ai|AI|エーアイ)に(?:質問|聞いて)?[:：]?(?P<q>.+)$|^質問[:：]?(?P<q2>.+)$"
);
re!(JA_TYPE, r"^(?P<t>.+?)(?:と)?(?:入力|タイプ)(?:して)?$");
re!(
    JA_OPEN,
    r"^(?P<app>.+?)を?(?:開いて|起動して|開く|起動|立ち上げて|開けて)$"
);
re!(
    JA_CAL,
    r"^(?P<rest>.+?)を?(?:カレンダーに(?:追加|登録|入れて)|予定に(?:追加|入れて)|予定を(?:追加|入れて))(?:して)?$"
);

fn parse_ja(s: &str, today: NaiveDate) -> Option<Intent> {
    let s = s.trim_end_matches("ください").trim_end_matches("下さい");
    let s = s.trim_end_matches("お願いします").trim();
    if s.is_empty() {
        return Some(Intent::Yes);
    }
    if JA_YES.is_match(s) {
        return Some(Intent::Yes);
    }
    if JA_NO.is_match(s) {
        return Some(Intent::No);
    }
    if JA_HUSH.is_match(s) {
        return Some(Intent::Hush);
    }
    if JA_REC_STOP.is_match(s) {
        return Some(Intent::RecordStop);
    }
    if JA_REC.is_match(s) {
        return Some(Intent::Record);
    }
    if JA_STOP_TIMERS.is_match(s) {
        return Some(run("timer.stop_all", json!({}), Say::new("timers_stopped")));
    }
    if JA_POMO.is_match(s) {
        return Some(run("timer.pomodoro.start", json!({}), Say::new("pomodoro")));
    }
    for re in [&*JA_TIMER_A, &*JA_TIMER_B] {
        if let Some(c) = re.captures(s)
            && let Some(secs) = duration_ja(&c["dur"])
        {
            return Some(timer(secs, None));
        }
    }
    if let Some(c) = JA_FOCUS.captures(s)
        && !s.contains("モードを")
        && !s.starts_with("集中モード")
    {
        let mut args = json!({});
        let mut say = Say::new("focus");
        if let Some(d) = c.name("dur") {
            let secs = duration_ja(d.as_str())?;
            args["minutes"] = json!((secs / 60).max(1));
            say = Say::new("focus_for").with("time", span(secs));
        }
        return Some(run("timer.focus", args, say));
    }
    if JA_DND_OFF.is_match(s) {
        return Some(run("notify.dnd", json!({"on": false}), Say::new("dnd_off")));
    }
    if JA_DND_ON.is_match(s) {
        return Some(run("notify.dnd", json!({"on": true}), Say::new("dnd_on")));
    }
    if JA_LOCK.is_match(s) {
        return Some(run("session.lock", json!({}), Say::new("locked")));
    }
    if JA_LOGOUT.is_match(s) {
        return Some(run("session.logout", json!({}), Say::new("logout")));
    }
    if JA_POWEROFF.is_match(s) {
        return Some(run("session.poweroff", json!({}), Say::new("poweroff")));
    }
    if JA_REBOOT.is_match(s) {
        return Some(run("session.reboot", json!({}), Say::new("reboot")));
    }
    if JA_SUSPEND.is_match(s) {
        return Some(run("session.suspend", json!({}), Say::new("suspend")));
    }
    if JA_CLOSE.is_match(s) {
        return Some(Intent::CloseWindow);
    }
    if JA_VOL_UP.is_match(s) {
        return Some(run("audio.volume.up", json!({}), Say::new("volume_up")));
    }
    if JA_VOL_DOWN.is_match(s) {
        return Some(run("audio.volume.down", json!({}), Say::new("volume_down")));
    }
    if JA_MUTE.is_match(s) {
        return Some(run("audio.mute.toggle", json!({}), Say::new("mute")));
    }
    if JA_BRIGHT_UP.is_match(s) {
        return Some(run("brightness.up", json!({}), Say::new("brighter")));
    }
    if JA_BRIGHT_DOWN.is_match(s) {
        return Some(run("brightness.down", json!({}), Say::new("dimmer")));
    }
    if JA_PLAY.is_match(s) {
        return Some(run("media.play_pause", json!({}), Say::new("play_pause")));
    }
    if JA_NEXT.is_match(s) {
        return Some(run("media.next", json!({}), Say::new("next")));
    }
    if JA_PREV.is_match(s) {
        return Some(run("media.prev", json!({}), Say::new("prev")));
    }
    if JA_WALL.is_match(s) {
        return Some(run("wallpaper.next", json!({}), Say::new("wallpaper")));
    }
    if let Some(c) = JA_CAL.captures(s) {
        return Some(calendar_ja(&c["rest"], today));
    }
    if let Some(c) = JA_TASK.captures(s) {
        let text = c.name("text").or(c.name("text2"))?.as_str().to_string();
        return Some(run(
            "tasks.add",
            json!({"text": text}),
            Say::new("task").with("text", text),
        ));
    }
    if let Some(c) = JA_NOTE.captures(s) {
        let text = c.name("text").or(c.name("text2"))?.as_str().to_string();
        return Some(run(
            "tasks.notes.add",
            json!({"text": text}),
            Say::new("note").with("text", text),
        ));
    }
    if let Some(c) = JA_ASK.captures(s) {
        return Some(Intent::Ask(
            c.name("q").or(c.name("q2"))?.as_str().to_string(),
        ));
    }
    if let Some(c) = JA_SEARCH.captures(s) {
        let q = c["q"].to_string();
        return Some(run(
            "launcher.open",
            json!({"query": q}),
            Say::new("search").with("text", q),
        ));
    }
    if let Some(c) = JA_OPEN.captures(s) {
        return Some(Intent::App(c["app"].to_string()));
    }
    if let Some(c) = JA_TYPE.captures(s) {
        return Some(Intent::Dictate(c["t"].to_string()));
    }
    None
}

/// A kanji or full-width number up to 9999 ("二十五", "百二十", "１５").
fn number_ja(s: &str) -> Option<u64> {
    let ascii: String = s
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
            _ => c,
        })
        .collect();
    if let Ok(n) = ascii.parse() {
        return Some(n);
    }
    let digit = |c: char| {
        "〇一二三四五六七八九"
            .chars()
            .position(|d| d == c)
            .map(|i| i as u64)
    };
    let (mut total, mut cur) = (0u64, 0u64);
    let mut any = false;
    for c in ascii.chars() {
        any = true;
        if let Some(d) = digit(c) {
            cur = cur * 10 + d;
            continue;
        }
        let mul = match c {
            '十' => 10,
            '百' => 100,
            '千' => 1000,
            _ => return None,
        };
        total += cur.max(1) * mul;
        cur = 0;
    }
    any.then_some(total + cur)
}

/// "5分", "五分", "1時間半", "1時間30分", "30秒", "２分半".
pub fn duration_ja(text: &str) -> Option<u64> {
    let t = text
        .trim()
        .trim_end_matches('間')
        .trim_end_matches("ぐらい")
        .trim_end_matches("くらい");
    let mut total = 0u64;
    let mut num = String::new();
    let mut last_unit = 0u64;
    let mut any = false;
    let chars: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '時' && chars.get(i + 1) == Some(&'間') {
            total += number_ja(&num)? * 3600;
            num.clear();
            last_unit = 3600;
            any = true;
            i += 2;
            continue;
        }
        match c {
            '分' => {
                total += number_ja(&num)? * 60;
                last_unit = 60;
            }
            '秒' => {
                total += number_ja(&num)?;
                last_unit = 1;
            }
            '半' if last_unit > 0 => {
                total += last_unit / 2;
            }
            '間' | 'の' => {}
            _ => {
                num.push(c);
                i += 1;
                continue;
            }
        }
        num.clear();
        any = true;
        i += 1;
    }
    (any && num.is_empty() && total > 0).then_some(total)
}

fn calendar_ja(rest: &str, today: NaiveDate) -> Intent {
    let mut s = rest.to_string();
    let mut day = None;
    for (w, d) in [
        ("明後日", 2),
        ("あさって", 2),
        ("明日", 1),
        ("あした", 1),
        ("今日", 0),
        ("きょう", 0),
    ] {
        if s.contains(w) {
            day = Some(today + Duration::days(d));
            s = s.replace(w, "");
            break;
        }
    }
    for (w, wd) in [
        ("月曜", Weekday::Mon),
        ("火曜", Weekday::Tue),
        ("水曜", Weekday::Wed),
        ("木曜", Weekday::Thu),
        ("金曜", Weekday::Fri),
        ("土曜", Weekday::Sat),
        ("日曜", Weekday::Sun),
    ] {
        if s.contains(w) {
            day = Some(next_weekday(today, wd));
            s = s.replace(&format!("{w}日"), "").replace(w, "");
        }
    }
    static JA_AT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?P<ap>午前|午後)?(?P<h>[0-9０-９一二三四五六七八九十]+)時(?:(?P<m>[0-9０-９一二三四五六七八九十]+)分|(?P<half>半))?(?:から|に)?").unwrap()
    });
    let mut time = None;
    if let Some(c) = JA_AT.captures(&s.clone()) {
        let mut h = number_ja(&c["h"]).unwrap_or(0) as u32;
        let m = if c.name("half").is_some() {
            30
        } else {
            c.name("m").and_then(|m| number_ja(m.as_str())).unwrap_or(0) as u32
        };
        if c.name("ap").is_some_and(|a| a.as_str() == "午後") && h < 12 {
            h += 12;
        }
        time = NaiveTime::from_hms_opt(h, m, 0);
        s.replace_range(c.get(0).unwrap().range(), "");
    }
    let title = s
        .trim_start_matches('の')
        .trim_start_matches('に')
        .trim_end_matches('の')
        .trim_end_matches('に')
        .trim()
        .to_string();
    let day = day.or(time.map(|_| today));
    Intent::Calendar {
        title,
        start: day.map(|d| d.and_time(time.unwrap_or_default())),
        all_day: time.is_none(),
    }
}

/// The catalogue's step (docs/ux/voice.md step 2): the action whose label (in words) the sentence names, when one is
/// clearly meant. `rows` is `(id, label in the session language)`. Every word of the label must be in the sentence (or
/// the sentence must be the label), and only one action may match that way.
pub fn from_catalogue<'a>(text: &str, rows: &'a [(String, String)]) -> Option<&'a str> {
    let n = normalize(text);
    let n = POLITE.replace(&n, "").to_string();
    if n.is_empty() {
        return None;
    }
    let words: Vec<&str> = n.split_whitespace().collect();
    let mut best: Vec<(&str, usize)> = Vec::new();
    for (id, label) in rows {
        let l = normalize(label);
        if l.is_empty() {
            continue;
        }
        let lw: Vec<&str> = l
            .split_whitespace()
            .filter(|w| w.len() > 2 || w.chars().any(is_cjk))
            .collect();
        let hit = if l.chars().any(is_cjk) {
            n.contains(&l)
        } else {
            !lw.is_empty() && lw.iter().all(|w| words.contains(w))
        };
        if hit {
            best.push((id, lw.len().max(1)));
        }
    }
    best.sort_by_key(|a| std::cmp::Reverse(a.1));
    match best.as_slice() {
        [] => None,
        [one] => Some(one.0),
        [a, b, ..] if a.1 > b.1 => Some(a.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d() -> NaiveDate {
        // A Sunday.
        NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()
    }

    fn act(text: &str) -> (String, Value) {
        match parse(text, d()) {
            Some(Intent::Run { action, args, .. }) => (action, args),
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn durations_in_words_and_digits() {
        assert_eq!(duration_en("5 minutes"), Some(300));
        assert_eq!(duration_en("five minutes"), Some(300));
        assert_eq!(duration_en("twenty five minutes"), Some(1500));
        assert_eq!(duration_en("twenty-five minutes"), Some(1500));
        assert_eq!(duration_en("an hour and a half"), Some(5400));
        assert_eq!(duration_en("half an hour"), Some(1800));
        assert_eq!(duration_en("1 hour 30 minutes"), Some(5400));
        assert_eq!(duration_en("90 seconds"), Some(90));
        assert_eq!(duration_en("10min"), Some(600));
        assert_eq!(duration_en("1:30"), Some(90));
        assert_eq!(duration_en("tea"), None);
        assert_eq!(duration_en("five"), None);
        assert_eq!(duration_ja("5分"), Some(300));
        assert_eq!(duration_ja("五分"), Some(300));
        assert_eq!(duration_ja("二十五分"), Some(1500));
        assert_eq!(duration_ja("1時間半"), Some(5400));
        assert_eq!(duration_ja("1時間30分"), Some(5400));
        assert_eq!(duration_ja("３０秒"), Some(30));
        assert_eq!(duration_ja("2分半"), Some(150));
    }

    #[test]
    fn timers() {
        assert_eq!(
            act("Set a timer for five minutes."),
            ("timer.start".into(), json!({"minutes": 5}))
        );
        assert_eq!(
            act("timer 10 minutes"),
            ("timer.start".into(), json!({"minutes": 10}))
        );
        assert_eq!(
            act("Please start a 25 minute timer"),
            ("timer.start".into(), json!({"minutes": 25}))
        );
        assert_eq!(
            act("timer for 90 seconds"),
            ("timer.start".into(), json!({"seconds": 90}))
        );
        assert_eq!(
            act("set a timer for 3 minutes called tea"),
            ("timer.start".into(), json!({"minutes": 3, "label": "tea"}))
        );
        assert_eq!(
            act("remind me in 10 minutes to check the oven"),
            (
                "timer.start".into(),
                json!({"minutes": 10, "label": "check the oven"})
            )
        );
        assert_eq!(
            act("5分のタイマー"),
            ("timer.start".into(), json!({"minutes": 5}))
        );
        assert_eq!(
            act("タイマーを3分でセットして"),
            ("timer.start".into(), json!({"minutes": 3}))
        );
        assert_eq!(
            act("十分タイマーお願いします"),
            ("timer.start".into(), json!({"minutes": 10}))
        );
        assert_eq!(act("stop all timers").0, "timer.stop_all");
        assert_eq!(
            act("focus for 50 minutes"),
            ("timer.focus".into(), json!({"minutes": 50}))
        );
        assert_eq!(act("start a pomodoro").0, "timer.pomodoro.start");
    }

    #[test]
    fn the_desk() {
        assert_eq!(
            act("Do not disturb on"),
            ("notify.dnd".into(), json!({"on": true}))
        );
        assert_eq!(
            act("turn off do not disturb"),
            ("notify.dnd".into(), json!({"on": false}))
        );
        assert_eq!(
            act("おやすみモードをオン"),
            ("notify.dnd".into(), json!({"on": true}))
        );
        assert_eq!(
            act("おやすみモードを解除して"),
            ("notify.dnd".into(), json!({"on": false}))
        );
        assert_eq!(act("Lock the screen").0, "session.lock");
        assert_eq!(act("画面をロックして").0, "session.lock");
        assert_eq!(act("log out").0, "session.logout");
        assert_eq!(act("shut down the computer").0, "session.poweroff");
        assert_eq!(act("再起動して").0, "session.reboot");
        assert_eq!(parse("close this window", d()), Some(Intent::CloseWindow));
        assert_eq!(parse("ウィンドウを閉じて", d()), Some(Intent::CloseWindow));
        assert_eq!(act("volume up").0, "audio.volume.up");
        assert_eq!(act("音量を下げて").0, "audio.volume.down");
        assert_eq!(act("next song").0, "media.next");
        assert_eq!(act("pause the music").0, "media.play_pause");
        assert_eq!(act("next wallpaper").0, "wallpaper.next");
        assert_eq!(
            act("add a task buy milk"),
            ("tasks.add".into(), json!({"text": "buy milk"}))
        );
        assert_eq!(
            act("add buy milk to my list"),
            ("tasks.add".into(), json!({"text": "buy milk"}))
        );
        assert_eq!(
            act("牛乳を買うをタスクに追加して"),
            ("tasks.add".into(), json!({"text": "牛乳を買う"}))
        );
        assert_eq!(
            act("note the wifi password is on the fridge").0,
            "tasks.notes.add"
        );
        assert_eq!(
            act("search for rust lifetimes"),
            ("launcher.open".into(), json!({"query": "rust lifetimes"}))
        );
    }

    #[test]
    fn apps_the_ai_dictation_and_answers() {
        assert_eq!(
            parse("Open Firefox.", d()),
            Some(Intent::App("firefox".into()))
        );
        assert_eq!(
            parse("launch the terminal app", d()),
            Some(Intent::App("terminal".into()))
        );
        assert_eq!(
            parse("Firefoxを開いて", d()),
            Some(Intent::App("firefox".into()))
        );
        assert_eq!(
            parse("ask what is a monad", d()),
            Some(Intent::Ask("what is a monad".into()))
        );
        assert_eq!(
            parse("type hello world", d()),
            Some(Intent::Dictate("hello world".into()))
        );
        assert_eq!(parse("Yes.", d()), Some(Intent::Yes));
        assert_eq!(parse("no", d()), Some(Intent::No));
        assert_eq!(parse("はい", d()), Some(Intent::Yes));
        assert_eq!(parse("やめて", d()), Some(Intent::No));
        assert_eq!(parse("stop talking", d()), Some(Intent::Hush));
        assert_eq!(parse("record a voice memo", d()), Some(Intent::Record));
        assert_eq!(parse("stop recording", d()), Some(Intent::RecordStop));
        assert_eq!(parse("the weather is lovely", d()), None);
    }

    #[test]
    fn calendar_entries() {
        let mon = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        assert_eq!(
            parse("add a calendar entry dentist tomorrow at 3 pm", d()),
            Some(Intent::Calendar {
                title: "dentist".into(),
                start: Some(mon.and_hms_opt(15, 0, 0).unwrap()),
                all_day: false,
            })
        );
        assert_eq!(
            parse("new event standup on monday at 9:30", d()),
            Some(Intent::Calendar {
                title: "standup".into(),
                start: Some(mon.and_hms_opt(9, 30, 0).unwrap()),
                all_day: false,
            })
        );
        assert_eq!(
            parse("明日の午後3時に歯医者をカレンダーに追加", d()),
            Some(Intent::Calendar {
                title: "歯医者".into(),
                start: Some(mon.and_hms_opt(15, 0, 0).unwrap()),
                all_day: false,
            })
        );
        match parse("calendar entry holiday on friday", d()) {
            Some(Intent::Calendar { all_day, start, .. }) => {
                assert!(all_day);
                assert_eq!(start.unwrap().date().weekday(), Weekday::Fri);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_catalogue_takes_a_clear_label_only() {
        let rows = vec![
            ("idle.lock_now".to_string(), "Lock now".to_string()),
            (
                "notify.dismiss".to_string(),
                "Dismiss notifications".to_string(),
            ),
            ("settings.open".to_string(), "Open Settings".to_string()),
            ("appearance.open".to_string(), "Open appearance".to_string()),
        ];
        assert_eq!(
            from_catalogue("please dismiss the notifications", &rows),
            Some("notify.dismiss")
        );
        assert_eq!(
            from_catalogue("open settings", &rows),
            Some("settings.open")
        );
        assert_eq!(from_catalogue("open", &rows), None);
        assert_eq!(from_catalogue("make me a sandwich", &rows), None);
    }

    #[test]
    fn whisper_spaces_in_japanese_go() {
        assert_eq!(normalize("５分の タイマー。"), "５分のタイマー");
        assert_eq!(normalize(" Set a timer, please! "), "set a timer please");
    }
}
