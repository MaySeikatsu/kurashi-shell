//! What changed between two states of a document, as a merge patch: only that crosses to the scene.

use serde_json::{Map, Value};

/// Stands for "taken away": the scene's JSON reads a null as nothing said.
pub const GONE: &str = "\u{1}";

/// The merge patch that makes `new` of `old`; nothing where they say the same.
pub fn diff(old: &Value, new: &Value) -> Option<Value> {
    let (Value::Object(a), Value::Object(b)) = (old, new) else {
        return (old != new).then(|| new.clone());
    };
    let mut out = Map::new();
    for (key, value) in b {
        match a.get(key) {
            Some(had) => {
                if let Some(d) = diff(had, value) {
                    out.insert(key.clone(), d);
                }
            }
            None if value.is_null() => {}
            None => {
                out.insert(key.clone(), value.clone());
            }
        }
    }
    for key in a.keys().filter(|k| !b.contains_key(*k)) {
        out.insert(key.clone(), GONE.into());
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_what_changed_is_in_it() {
        let a = json!({"a": 1, "b": {"c": [1, 2], "d": "x"}, "gone": true});
        let b = json!({"a": 1, "b": {"c": [1, 3], "d": "x"}, "new": {"e": 1}});
        assert_eq!(diff(&a, &b), Some(json!({"b": {"c": [1, 3]}, "new": {"e": 1}, "gone": GONE})));
        assert_eq!(diff(&a, &a), None);
        assert_eq!(diff(&json!({"a": 1}), &json!({"a": 1, "b": null})), None);
        assert_eq!(diff(&json!({"a": {"b": 1}}), &json!({"a": 2})), Some(json!({"a": 2})));
    }
}
