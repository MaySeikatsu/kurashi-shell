//! What a drawing function is handed, and the small things all of them do.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex},
};

use base64::Engine as _;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, EntityId, Hsla, Image, ImageFormat, IntoElement, ObjectFit, ParentElement,
    Pixels, SharedString, Size, Styled, StyledImage, Window, canvas, div, img, px,
};
use kurashi_client::{Look as _, Value, client::Failure, json};

use crate::{icons::icon, look::Look, motion::Motion, store};

pub struct Ui<'a> {
    pub l: &'a Look,
    pub m: &'a mut Motion,
    pub window: &'a mut Window,
    pub cx: &'a mut App,
    pub view: EntityId,
    pub output: &'a str,
    /// Asked for by what shows running time; the root view draws again then.
    pub tick: Option<u64>,
}

impl Ui<'_> {
    pub fn doc(&mut self, name: &str) -> Arc<Value> {
        store::doc(name, self.cx)
    }

    pub fn tr(&mut self, key: &str) -> SharedString {
        store::tr(key, self.cx)
    }

    pub fn trf(&mut self, key: &str, values: &[(&str, &str)]) -> SharedString {
        store::trf(key, values, self.cx)
    }

    /// A setting in effect, Null when the config does not name it.
    pub fn setting(&mut self, key: &str) -> Value {
        setting_on(key, self.output, self.cx)
    }

    /// What a surface is filled with: see-through only where the compositor blurs what is behind it.
    pub fn ground(&mut self, token: &str, fallback: Hsla) -> (Hsla, bool) {
        let ground = self.l.c(token, fallback);
        let see = self.l.blur && self.l.alpha < 1.0 && crate::blur::available(self.window);
        (if see { ground.opacity(self.l.alpha) } else { ground }, see)
    }
}

/// The same for one output, which may have a value of its own.
pub fn setting_on(key: &str, output: &str, cx: &mut App) -> Value {
    let config = store::doc("config", cx);
    kurashi_client::theme::Setting::of(&config, key, Some(output)).map(|s| s.value().clone()).unwrap_or(Value::Null)
}

/// A press that is one action.
pub fn act(action: &'static str, args: Value) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_, _, cx| store::act(action, args.clone(), cx)
}

/// What the daemon said no with, in the user's language; `fallback` where it gave no sentence.
pub fn refusal(failure: &Failure, fallback: &str, cx: &mut App) -> SharedString {
    let strings = store::strings(cx);
    let known = [failure.msg.clone(), format!("settings.err.{}", failure.msg)].into_iter().find(|k| strings.has(k));
    store::tr(known.as_deref().unwrap_or(fallback), cx)
}

pub fn open_settings(page: &str, cx: &App) {
    store::act("settings.open", json!({ "page": page }), cx);
}

/// Remembers how large its parent came out, and draws the view again when that changed.
pub fn measure(size: Rc<Cell<Size<Pixels>>>) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            if size.get() != bounds.size {
                size.set(bounds.size);
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Remembers where its parent stands in the window.
pub fn placed(at: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    canvas(move |bounds, _, _| at.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full()
}

/// An application's icon file by its name in the icon themes, or by its path.
pub fn icon_path(name: &str) -> Option<Arc<Path>> {
    static FOUND: Mutex<Option<HashMap<String, Option<Arc<Path>>>>> = Mutex::new(None);
    if name.is_empty() {
        return None;
    }
    let bare = name.strip_prefix("file://").unwrap_or(name);
    if bare.starts_with('/') {
        return Path::new(bare).exists().then(|| Path::new(bare).into());
    }
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    found.get_or_insert_default().entry(name.to_owned()).or_insert_with(|| look_up(name).map(Into::into)).clone()
}

fn data_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mut dirs = vec![std::env::var_os("XDG_DATA_HOME").map_or(home.join(".local/share"), PathBuf::from)];
    dirs.push(home.join(".nix-profile/share"));
    if let Some(user) = std::env::var_os("USER") {
        dirs.push(PathBuf::from("/etc/profiles/per-user").join(user).join("share"));
    }
    let data = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    dirs.extend(data.split(':').map(PathBuf::from));
    dirs.push("/run/current-system/sw/share".into());
    dirs
}

fn look_up(name: &str) -> Option<PathBuf> {
    const SIZES: [&str; 12] = [
        "scalable", "64x64", "48x48", "96x96", "128x128", "256x256", "512x512", "64", "48", "32x32", "24x24",
        "symbolic",
    ];
    const KINDS: [&str; 5] = ["apps", "devices", "status", "categories", "places"];
    let dirs = data_dirs();
    for dir in &dirs {
        let mut themes: Vec<PathBuf> =
            std::fs::read_dir(dir.join("icons")).into_iter().flatten().flatten().map(|e| e.path()).collect();
        // The one every application installs to first; then whatever else is there, in a fixed order.
        themes.sort_by_key(|t| (!t.ends_with("hicolor"), t.clone()));
        for theme in themes {
            for size in SIZES {
                for kind in KINDS {
                    for path in [theme.join(size).join(kind), theme.join(kind).join(size)] {
                        for ext in ["svg", "png"] {
                            let path = path.join(format!("{name}.{ext}"));
                            if path.exists() {
                                return Some(path);
                            }
                        }
                    }
                }
            }
        }
        for ext in ["svg", "png"] {
            let path = dir.join("pixmaps").join(format!("{name}.{ext}"));
            if path.exists() {
                return Some(path);
            }
        }
    }
    None
}

/// An application's icon; where the themes have none, its first letter on a tile.
pub fn app_icon(name: &str, label: &str, side: f32, l: &Look) -> AnyElement {
    let lower = name.to_lowercase();
    let last = name.rsplit('.').next().unwrap_or(name).to_lowercase();
    if let Some(path) = icon_path(name).or_else(|| icon_path(&lower)).or_else(|| icon_path(&last)) {
        return img(path).size(px(side)).flex_none().object_fit(ObjectFit::Contain).into_any_element();
    }
    let letter = if label.is_empty() { &last } else { label }.chars().next();
    let tile = div()
        .size(px(side))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(l.r_sm.min(side / 3.0)))
        .bg(l.highest)
        .text_color(l.fg)
        .text_size(px(side * 0.5))
        .line_height(px(side));
    match letter {
        Some(letter) => tile.child(letter.to_uppercase().to_string()).into_any_element(),
        None => tile.child(icon("apps", side * 0.6, l.dim, false, l)).into_any_element(),
    }
}

/// A picture the daemon names by path or `file://` URL.
pub fn picture(url: &str, side: f32, radius: f32) -> Option<AnyElement> {
    let path = icon_path(url).filter(|_| url.starts_with('/') || url.starts_with("file://"))?;
    Some(img(path).size(px(side)).flex_none().rounded(px(radius)).object_fit(ObjectFit::Cover).into_any_element())
}

/// A PNG that came inside a document. Decoded once per picture.
pub fn png(data: &str, side: f32) -> Option<AnyElement> {
    thread_local! {
        static KEPT: RefCell<HashMap<u64, Arc<Image>>> = RefCell::default();
    }
    let key = crate::motion::key(data);
    let image = KEPT.with_borrow_mut(|kept| {
        if let Some(image) = kept.get(&key) {
            return Some(image.clone());
        }
        let bytes = base64::engine::general_purpose::STANDARD.decode(data).ok()?;
        // (tray icons change; what is not on screen need not stay)
        if kept.len() > 64 {
            kept.clear();
        }
        let image = Arc::new(Image::from_bytes(ImageFormat::Png, bytes));
        kept.insert(key, image.clone());
        Some(image)
    })?;
    Some(img(image).size(px(side)).flex_none().object_fit(ObjectFit::Contain).into_any_element())
}

pub fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// Local time of day of an epoch in ms.
pub fn hhmm(ms: f64) -> String {
    jiff::Timestamp::from_millisecond(ms as i64)
        .map(|t| t.to_zoned(jiff::tz::TimeZone::system()).strftime("%H:%M").to_string())
        .unwrap_or_default()
}

/// `m:ss`, or `h:mm:ss`
pub fn span(seconds: f64) -> String {
    let s = seconds.max(0.0) as i64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// A notification's body without the markup its sender may put in it.
pub fn plain(markup: &str) -> String {
    let mut out = String::with_capacity(markup.len());
    let mut rest = markup;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let tag = tail[1..].starts_with(|c: char| c == '/' || c.is_ascii_alphabetic());
        match tail.find('>').filter(|_| tag) {
            Some(end) => rest = &tail[end + 1..],
            None => {
                out.push('<');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&amp;", "&")]
        .iter()
        .fold(out, |s, (from, to)| s.replace(from, to))
}

/// Text of an array of strings, or a field of a list's first entry that says `flag`.
pub fn first<'a>(list: &'a [Value], flag: &str) -> Option<&'a Value> {
    list.iter().find(|v| v.on(flag))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_has_hours_only_when_it_needs_them() {
        assert_eq!(span(83.4), "1:23");
        assert_eq!(span(3723.0), "1:02:03");
    }

    #[test]
    fn markup_goes_and_a_lone_bracket_stays() {
        assert_eq!(plain("<b>a</b> &amp; 1 < 2 <a href=\"x\">c</a>"), "a & 1 < 2 c");
    }
}
