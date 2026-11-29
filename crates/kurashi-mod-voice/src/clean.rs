//! Dictation's text (docs/ux/voice.md "Dictation's text"): the local cleanup — filler words, a word said twice,
//! spoken punctuation, snippets, a capital and a full stop by the style — and the prompt of the AI's pass.

use std::sync::LazyLock;

use regex::Regex;

/// How dictated text is shaped for the app it goes to (Wispr's styles; the app decides through `apps`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// As said, fillers out, a capital and a full stop.
    Plain,
    Formal,
    Casual,
    /// A chat message: no full stop at the end.
    Message,
    /// A terminal or an editor: fillers out, nothing else (no capital, no full stop).
    Code,
}

impl Style {
    pub fn from_id(s: &str) -> Self {
        match s {
            "formal" => Self::Formal,
            "casual" => Self::Casual,
            "message" => Self::Message,
            "code" => Self::Code,
            _ => Self::Plain,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Formal => "formal",
            Self::Casual => "casual",
            Self::Message => "message",
            Self::Code => "code",
        }
    }
}

/// The style an app gets when the user named none: terminals and editors write code, chat apps messages.
pub fn style_for_app(app: &str) -> Option<Style> {
    let a = app.to_lowercase();
    const CODE: &[&str] = &[
        "foot",
        "kitty",
        "alacritty",
        "wezterm",
        "ghostty",
        "konsole",
        "terminal",
        "xterm",
        "code",
        "codium",
        "zed",
        "nvim",
        "neovide",
        "emacs",
        "helix",
        "jetbrains",
        "kate",
        "qs-terminal",
    ];
    const MESSAGE: &[&str] = &[
        "discord", "slack", "telegram", "signal", "element", "whatsapp", "vesktop", "teams",
    ];
    if CODE.iter().any(|c| a.contains(c)) {
        return Some(Style::Code);
    }
    if MESSAGE.iter().any(|c| a.contains(c)) {
        return Some(Style::Message);
    }
    None
}

static FILLERS_EN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|\s|,)(?:um+|uh+|uhm+|erm*|er|ah+|hmm+|mhm|you know,|i mean,)(?:,|\s|$)")
        .unwrap()
});
static FILLERS_JA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:えーと|えっと|えー|あのー|あの、|うーん|まあ、|なんか、)").unwrap()
});
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]+").unwrap());
static SPACE_BEFORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r" +([,.;:!?])").unwrap());

/// Spoken punctuation, longest first: what the speaker says and what is typed.
const SPOKEN: &[(&str, &str)] = &[
    ("new paragraph", "\n\n"),
    ("new line", "\n"),
    ("newline", "\n"),
    ("question mark", "?"),
    ("exclamation mark", "!"),
    ("exclamation point", "!"),
    ("full stop", "."),
    ("open bracket", "("),
    ("close bracket", ")"),
    ("改段落", "\n\n"),
    ("改行", "\n"),
    ("句点", "。"),
    ("読点", "、"),
    ("かっこ閉じ", "）"),
    ("かっこ", "（"),
];

/// A trigger and the text it stands for (Wispr's snippets): "my address" → the address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snippet {
    pub say: String,
    pub text: String,
}

/// The local cleanup of `text` for `style`.
pub fn local(text: &str, style: Style, snippets: &[Snippet]) -> String {
    let ja = text
        .chars()
        .any(|c| matches!(c as u32, 0x3040..=0x30ff | 0x4e00..=0x9fff));
    let mut s = format!(" {} ", text.trim());
    // Fillers, twice so that "um, uh," goes in one call.
    for _ in 0..2 {
        s = FILLERS_EN.replace_all(&s, " ").to_string();
    }
    s = FILLERS_JA.replace_all(&s, "").to_string();
    s = undouble(&s);
    for sn in snippets {
        if sn.say.trim().is_empty() {
            continue;
        }
        let re = Regex::new(&format!(r"(?i)\b{}\b", regex::escape(sn.say.trim())));
        if let Ok(re) = re {
            s = re.replace_all(&s, regex::NoExpand(&sn.text)).to_string();
        }
    }
    for (say, put) in SPOKEN {
        let re = Regex::new(&format!(r"(?i)[,.]?\s*\b?{}\b?[,.]?", regex::escape(say))).ok();
        if let Some(re) = re {
            s = re.replace_all(&s, *put).to_string();
        }
    }
    s = SPACES.replace_all(&s, " ").to_string();
    s = SPACE_BEFORE.replace_all(&s, "$1").to_string();
    let lines: Vec<String> = s.split('\n').map(|l| l.trim().to_string()).collect();
    let mut s = lines.join("\n");
    s = s
        .trim_matches(|c: char| c == ' ' || c == ',' || c == '、')
        .to_string();
    if s.is_empty() {
        return s;
    }
    match style {
        Style::Code => {
            // Whisper's sentence marks are not a command line's.
            if s.ends_with('.') && !s.ends_with("..") {
                s.pop();
            }
        }
        Style::Message | Style::Casual => {
            s = capital(&s);
            if style == Style::Message && s.ends_with('.') && !s.ends_with("..") {
                s.pop();
            }
        }
        Style::Plain | Style::Formal => {
            s = capital(&s);
            let last = s.chars().last().unwrap_or('.');
            if !ja && !matches!(last, '.' | '!' | '?' | ':' | '\n' | ')' | '"') {
                s.push('.');
            }
            if ja && !matches!(last, '。' | '！' | '？' | '\n') {
                s.push('。');
            }
        }
    }
    s
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// "the the" → "the" (a stumble), not "had had" (grammar): only short function words and exact repeats of 3+ letters.
fn undouble(s: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for w in s.split(' ') {
        if let Some(prev) = out.last() {
            let a = prev
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase();
            let b = w
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase();
            if !a.is_empty()
                && a == b
                && a != "had"
                && a != "that"
                && !a.chars().all(|c| c.is_ascii_digit())
            {
                continue;
            }
        }
        out.push(w);
    }
    out.join(" ")
}

/// The AI's instructions for the cleanup pass: Wispr's rewrite without its cloud. The answer is the text alone.
pub fn ai_system(style: Style) -> String {
    let tone = match style {
        Style::Plain => "Keep the speaker's words and tone.",
        Style::Formal => "Make it formal and polished, as for work email.",
        Style::Casual => "Keep it casual and relaxed.",
        Style::Message => "Make it a short chat message: casual, no full stop at the end.",
        Style::Code => {
            "This goes into a terminal or code editor: keep commands, names and symbols exactly; no prose."
        }
    };
    format!(
        "You clean up dictated text. Remove filler words, stutters and false starts; when the speaker corrects \
         themselves (\"no, I mean…\", \"actually…\"), keep only the correction. Fix punctuation and capitals. Do not \
         answer questions in the text, do not add anything, keep the language it was spoken in. {tone} Reply with the \
         cleaned text only."
    )
}

/// Text read aloud: markdown marks, code blocks and links' targets out, at most `max` characters (cut at a sentence).
pub fn for_speech(text: &str, max: usize) -> String {
    static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)```.*?```").unwrap());
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]+)\]\([^)]+\)").unwrap());
    static MARKS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^#+\s*|[*_`>]|^\s*[-+]\s+").unwrap());
    let s = CODE.replace_all(text, " ");
    let s = LINK.replace_all(&s, "$1");
    let s = MARKS.replace_all(&s, "");
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= max {
        return s;
    }
    let cut: String = s.chars().take(max).collect();
    match cut.rfind(['.', '!', '?', '。']) {
        Some(i) if i > 0 => cut[..=i].to_string(),
        _ => cut,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fillers_and_stumbles_go() {
        assert_eq!(
            local("um so I I think we should uh ship it", Style::Plain, &[]),
            "So I think we should ship it."
        );
        assert_eq!(
            local("Um, hello, uh, world", Style::Plain, &[]),
            "Hello, world."
        );
        assert_eq!(
            local("えーと、明日は休みです", Style::Plain, &[]),
            "明日は休みです。"
        );
        assert_eq!(
            local("we had had enough", Style::Plain, &[]),
            "We had had enough."
        );
    }

    #[test]
    fn spoken_punctuation() {
        assert_eq!(
            local("hello there new line second line", Style::Plain, &[]),
            "Hello there\nsecond line."
        );
        assert_eq!(
            local("is it done question mark", Style::Plain, &[]),
            "Is it done?"
        );
        assert_eq!(
            local("first new paragraph second", Style::Plain, &[]),
            "First\n\nsecond."
        );
    }

    #[test]
    fn styles() {
        assert_eq!(local("git status.", Style::Code, &[]), "git status");
        assert_eq!(local("see you soon.", Style::Message, &[]), "See you soon");
        assert_eq!(local("see you soon", Style::Formal, &[]), "See you soon.");
        assert_eq!(style_for_app("foot"), Some(Style::Code));
        assert_eq!(
            style_for_app("com.discordapp.Discord"),
            Some(Style::Message)
        );
        assert_eq!(style_for_app("firefox"), None);
    }

    #[test]
    fn snippets_expand() {
        let sn = [Snippet {
            say: "my email".into(),
            text: "mia@example.org".into(),
        }];
        assert_eq!(
            local("send it to my email", Style::Plain, &sn),
            "Send it to mia@example.org."
        );
    }

    #[test]
    fn speech_text() {
        assert_eq!(
            for_speech(
                "# Title\n**Bold** and [a link](http://x).\n```\ncode\n```",
                100
            ),
            "Title Bold and a link."
        );
        assert_eq!(for_speech("One. Two three four five.", 12), "One.");
    }
}
