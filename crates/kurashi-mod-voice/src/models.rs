//! The recognizer's models and the speech voices (docs/ux/voice.md "Recognizer", "Speech"): what exists, how big it
//! is, where it lives, and where it comes from. Nothing is fetched without the user's yes (`voice.fetch`).

use std::path::{Path, PathBuf};

/// A whisper.cpp model: its name (the file `ggml-<name>.bin`), its size in MB and whether it is English only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    pub id: &'static str,
    pub mb: u32,
    pub english: bool,
}

/// The models offered, small to large (sizes of Hugging Face's `ggerganov/whisper.cpp` files).
pub const MODELS: &[Model] = &[
    Model {
        id: "tiny",
        mb: 75,
        english: false,
    },
    Model {
        id: "tiny.en",
        mb: 75,
        english: true,
    },
    Model {
        id: "base",
        mb: 142,
        english: false,
    },
    Model {
        id: "base.en",
        mb: 142,
        english: true,
    },
    Model {
        id: "small",
        mb: 466,
        english: false,
    },
    Model {
        id: "small.en",
        mb: 466,
        english: true,
    },
    Model {
        id: "medium",
        mb: 1500,
        english: false,
    },
    Model {
        id: "large-v3-turbo-q5_0",
        mb: 547,
        english: false,
    },
    Model {
        id: "large-v3-turbo",
        mb: 1620,
        english: false,
    },
];

pub fn model(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.id == id)
}

pub fn model_url(id: &str) -> String {
    format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-{id}.bin")
}

/// `<data>/models/ggml-<id>.bin`.
pub fn model_file(data: &Path, id: &str) -> PathBuf {
    data.join("models").join(format!("ggml-{id}.bin"))
}

/// The model in effect: `file` (Nix's, an absolute path) when it is set and there, else the named one in the data folder.
pub fn model_path(data: &Path, id: &str, file: &str) -> PathBuf {
    let f = file.trim();
    if !f.is_empty() {
        return PathBuf::from(expand_home(f));
    }
    model_file(data, id)
}

fn expand_home(p: &str) -> String {
    match p.strip_prefix("~/") {
        Some(rest) => format!("{}/{rest}", std::env::var("HOME").unwrap_or_default()),
        None => p.to_string(),
    }
}

/// A Piper voice: `en_US-lessac-medium` lives at `rhasspy/piper-voices/en/en_US/lessac/medium/`. An absolute path (or
/// `~/…`) to an `.onnx` is taken as it is.
pub fn voice_path(data: &Path, voice: &str) -> PathBuf {
    let v = voice.trim();
    if v.starts_with('/') || v.starts_with("~/") {
        return PathBuf::from(expand_home(v));
    }
    data.join("voices").join(format!("{v}.onnx"))
}

/// The two files of a named voice (the model and its config), or `None` for a name that is not `<lang_REGION>-<name>-<quality>`.
pub fn voice_urls(voice: &str) -> Option<[String; 2]> {
    let mut parts = voice.splitn(3, '-');
    let (region, name, quality) = (parts.next()?, parts.next()?, parts.next()?);
    let lang = region.split('_').next()?;
    if region.len() < 2 || name.is_empty() || quality.is_empty() || voice.contains('/') {
        return None;
    }
    let base = format!(
        "https://huggingface.co/rhasspy/piper-voices/resolve/main/{lang}/{region}/{name}/{quality}/{voice}"
    );
    Some([format!("{base}.onnx"), format!("{base}.onnx.json")])
}

/// The sample rate a voice speaks at (its `.onnx.json`), 22050 when it does not say.
pub fn voice_rate(onnx: &Path) -> u32 {
    let mut cfg = onnx.as_os_str().to_owned();
    cfg.push(".json");
    std::fs::read_to_string(PathBuf::from(cfg))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v["audio"]["sample_rate"].as_u64())
        .and_then(|r| u32::try_from(r).ok())
        .unwrap_or(22_050)
}

/// The size of a file, 0 when it is not there.
pub fn size(p: &Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_and_urls() {
        let d = Path::new("/d");
        assert_eq!(
            model_file(d, "base"),
            PathBuf::from("/d/models/ggml-base.bin")
        );
        assert_eq!(
            model_path(d, "base", "/nix/store/x-ggml.bin"),
            PathBuf::from("/nix/store/x-ggml.bin")
        );
        assert_eq!(
            model_url("tiny.en"),
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.en.bin"
        );
        assert_eq!(
            voice_path(d, "en_US-lessac-medium"),
            PathBuf::from("/d/voices/en_US-lessac-medium.onnx")
        );
        assert_eq!(voice_path(d, "/m/v.onnx"), PathBuf::from("/m/v.onnx"));
        let [onnx, json] = voice_urls("en_US-lessac-medium").unwrap();
        assert_eq!(
            onnx,
            "https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/lessac/medium/en_US-lessac-medium.onnx"
        );
        assert!(json.ends_with(".onnx.json"));
        assert!(voice_urls("nonsense").is_none());
        assert!(model("base").is_some() && model("huge").is_none());
    }

    #[test]
    fn a_voice_says_its_rate() {
        let dir = tempfile::tempdir().unwrap();
        let onnx = dir.path().join("v.onnx");
        std::fs::write(
            dir.path().join("v.onnx.json"),
            r#"{"audio": {"sample_rate": 16000}}"#,
        )
        .unwrap();
        assert_eq!(voice_rate(&onnx), 16000);
        assert_eq!(voice_rate(&dir.path().join("none.onnx")), 22050);
    }
}
