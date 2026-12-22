//! Short reads of a document. A field that is absent reads as its type's empty value: absence is the protocol's only
//! "none" (PROTOCOL §3).

use serde_json::Value;

/// Reads by a dotted path (`"sink.description"`, `"items.0.id"`). Keys that hold dots themselves (`theme.tokens`, the
/// config's values) are read with `Value::get`.
pub trait Look {
    fn at(&self, path: &str) -> Option<&Value>;

    fn text(&self, path: &str) -> &str {
        self.at(path).and_then(Value::as_str).unwrap_or("")
    }
    fn num(&self, path: &str) -> f64 {
        self.at(path).and_then(Value::as_f64).unwrap_or(0.0)
    }
    fn int(&self, path: &str) -> i64 {
        self.at(path)
            .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
            .unwrap_or(0)
    }
    fn on(&self, path: &str) -> bool {
        self.at(path).and_then(Value::as_bool).unwrap_or(false)
    }
    fn has(&self, path: &str) -> bool {
        self.at(path).is_some()
    }
    fn list(&self, path: &str) -> &[Value] {
        self.at(path)
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }
    /// The number at `path`, or nothing (where 0 and "not said" differ).
    fn maybe(&self, path: &str) -> Option<f64> {
        self.at(path).and_then(Value::as_f64)
    }
}

impl Look for Value {
    fn at(&self, path: &str) -> Option<&Value> {
        path.split('.').try_fold(self, |v, key| match v {
            Value::Object(o) => o.get(key),
            Value::Array(a) => key.parse::<usize>().ok().and_then(|i| a.get(i)),
            _ => None,
        })
    }
}

/// RFC 7396, as the daemon's `patch` messages carry it.
pub fn merge_patch(target: &mut Value, patch: &Value) {
    let Value::Object(ops) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Default::default());
    }
    if let Value::Object(members) = target {
        for (key, op) in ops {
            if op.is_null() {
                members.remove(key);
            } else {
                merge_patch(members.entry(key.clone()).or_insert(Value::Null), op);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_by_path_and_absence_is_empty() {
        let doc = json!({"a": {"b": "x"}, "l": [{"n": 2}], "f": 0.5, "t": true});
        assert_eq!(doc.text("a.b"), "x");
        assert_eq!(doc.int("l.0.n"), 2);
        assert_eq!(doc.num("f"), 0.5);
        assert!(doc.on("t"));
        assert_eq!(doc.text("a.c"), "");
        assert_eq!(doc.list("a").len(), 0);
        assert_eq!(doc.maybe("nope"), None);
    }

    #[test]
    fn a_patch_sets_removes_and_replaces() {
        let mut doc = json!({"a": 1, "b": {"c": 2, "d": 3}, "s": "x"});
        merge_patch(
            &mut doc,
            &json!({"a": null, "b": {"c": 5}, "e": [1], "s": {"n": 1}}),
        );
        assert_eq!(doc, json!({"b": {"c": 5, "d": 3}, "e": [1], "s": {"n": 1}}));
    }
}
