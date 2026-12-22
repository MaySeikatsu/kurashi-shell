//! The strings, from the daemon's `i18n` document (rule 8): a key it lacks is shown as the key, never as invented text.

use std::sync::Arc;

use serde_json::Value;

use crate::value::Look;

#[derive(Debug, Clone, Default)]
pub struct Strings {
    doc: Option<Arc<Value>>,
}

impl Strings {
    pub fn new(doc: Option<Arc<Value>>) -> Self {
        Strings { doc }
    }

    pub fn locale(&self) -> &str {
        self.doc.as_deref().map_or("", |d| d.text("locale"))
    }

    pub fn has(&self, key: &str) -> bool {
        self.find(key).is_some()
    }

    fn find(&self, key: &str) -> Option<&str> {
        self.doc.as_deref()?.get("strings")?.get(key)?.as_str()
    }

    pub fn tr<'a>(&'a self, key: &'a str) -> &'a str {
        self.find(key).unwrap_or(key)
    }

    /// The string with its `{name}` places filled.
    pub fn fill(&self, key: &str, values: &[(&str, &str)]) -> String {
        let mut text = self.tr(key).to_owned();
        for (name, value) in values {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }

    /// A `{key, args}` pair as the daemon composes sentences (K180); a plain string is a key.
    pub fn sentence(&self, v: &Value) -> String {
        if let Some(key) = v.as_str() {
            return self.tr(key).to_owned();
        }
        let mut text = self.tr(v.text("key")).to_owned();
        if let Some(Value::Object(args)) = v.at("args") {
            for (name, value) in args {
                let value = match value {
                    Value::String(s) => self.tr(s).to_owned(),
                    other => other.to_string(),
                };
                text = text.replace(&format!("{{{name}}}"), &value);
            }
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fills_and_falls_back_to_the_key() {
        let s = Strings::new(Some(Arc::new(
            json!({"locale": "en", "strings": {"a.b": "{n} left of {m}"}}),
        )));
        assert_eq!(s.fill("a.b", &[("n", "2"), ("m", "5")]), "2 left of 5");
        assert_eq!(s.tr("no.such"), "no.such");
        assert_eq!(
            s.sentence(&json!({"key": "a.b", "args": {"n": 1, "m": "x"}})),
            "1 left of x"
        );
        assert_eq!(Strings::default().tr("k"), "k");
    }
}
