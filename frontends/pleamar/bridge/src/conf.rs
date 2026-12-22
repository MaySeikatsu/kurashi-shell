//! The springs, which pleamar reads only when it loads a scene, out of the daemon's motion tokens as a library of the scene
//! language. The file is written only when one of them is another; pleamar then loads the scene again by itself.

use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use kurashi_client::{Curve, Tokens, Value};

pub fn path(dir: &Path) -> PathBuf {
    dir.join("lib/kurashi/conf.plm")
}

/// True when the file changed.
pub fn write(dir: &Path, theme: Option<Arc<Value>>) -> std::io::Result<bool> {
    // Until the theme is here the file that stands is the better guess.
    let at = path(dir);
    if at.exists() && theme.is_none() {
        return Ok(false);
    }
    let text = text(&Tokens::new(theme));
    if std::fs::read_to_string(&at).is_ok_and(|had| had == text) {
        return Ok(false);
    }
    let home = at.parent().unwrap_or(dir);
    std::fs::create_dir_all(home)?;
    std::fs::write(home.join("pleamar-lib"), "name kurashi\nversion 1.0.0\nlanguage 0.15\n")?;
    let new = at.with_extension("new");
    std::fs::write(&new, text)?;
    std::fs::rename(new, at)?;
    Ok(true)
}

/// A curve as stiffness and damping, all that pleamar's springs are made of. A timed curve becomes the critically damped
/// spring that has arrived (to 1 %) in its time; no motion, one that arrives within two frames.
fn spring(curve: &Curve) -> (f64, f64) {
    let critical = |ms: f64| {
        let w = 6.64 / (ms.max(33.0) / 1000.0);
        (w * w, 2.0 * w)
    };
    match curve {
        Curve::None => critical(0.0),
        Curve::Spring { response, bounce } => {
            let w = 2.0 * PI / (response / 1000.0).max(0.05);
            let damp = if *bounce >= 0.0 { 1.0 - bounce } else { 1.0 / (1.0 + bounce.max(-0.9)) };
            (w * w, 2.0 * w * damp)
        }
        // (its steps are 16 ms: per second they are 62.5 times as many)
        Curve::SpringQ { spring, damping } => (spring * 62.5, damping * 62.5),
        timed => critical(timed.ms()),
    }
}

fn text(tokens: &Tokens) -> String {
    let mut out = String::from("language 0.15\nlibrary Conf {\n");
    let curves = tokens.curves();
    for (name, curve) in [
        ("opening", &curves.open),
        ("closing", &curves.close),
        ("fast", &curves.fast),
        ("effects", &curves.effects),
    ] {
        let (k, c) = spring(curve);
        out.push_str(&format!("    spring {name} = {k:.1}, {c:.2}\n"));
    }
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurashi_client::json;

    #[test]
    fn a_response_and_a_bounce_are_a_stiffness_and_a_damping() {
        let (k, c) = spring(&Curve::Spring { response: 400.0, bounce: 0.0 });
        assert!((k - 246.7).abs() < 0.1 && (c - 31.4).abs() < 0.1);
        let (_, loose) = spring(&Curve::Spring { response: 400.0, bounce: 0.3 });
        assert!(loose < c);
        assert!(spring(&Curve::None).0 > 30_000.0);
    }

    #[test]
    fn it_is_written_once() {
        let dir = std::env::temp_dir().join(format!("kurashi-conf-{}", std::process::id()));
        assert!(write(&dir, None).unwrap());
        assert!(!write(&dir, None).unwrap());
        let theme = json!({"tokens": {"motion.curve.open": {"kind": "linear", "ms": 100}}});
        assert!(write(&dir, Some(Arc::new(theme))).unwrap());
        assert!(!write(&dir, None).unwrap());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
