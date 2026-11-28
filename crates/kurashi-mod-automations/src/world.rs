//! What the rules see: the documents they follow, as they are now, and the moment. A document path picks values out of
//! one: `primary.name`, `timers[*].state` (any element), `devices[name=Buds].connected` (the elements whose field is
//! that), `windows[0].app_id`.

use std::collections::BTreeMap;

use chrono::{DateTime, FixedOffset};
use serde_json::Value;

/// One segment of a document path.
#[derive(Debug, Clone, PartialEq)]
enum Seg {
    Key(String),
    Index(usize),
    Any,
    Select(String, String),
}

/// A path into a document (`a.b[*].c`).
#[derive(Debug, Clone, PartialEq)]
pub struct Path(Vec<Seg>);

impl Path {
    pub fn parse(s: &str) -> Option<Path> {
        let mut segs = Vec::new();
        for part in s.split('.') {
            let (key, mut rest) = match part.find('[') {
                Some(i) => (&part[..i], &part[i..]),
                None => (part, ""),
            };
            if key.is_empty() && segs.is_empty() {
                return None;
            }
            if !key.is_empty() {
                segs.push(Seg::Key(key.into()));
            }
            while let Some(r) = rest.strip_prefix('[') {
                let end = r.find(']')?;
                let inner = &r[..end];
                segs.push(match inner {
                    "*" => Seg::Any,
                    _ => match inner.split_once('=') {
                        Some((f, v)) if !f.is_empty() => Seg::Select(f.into(), v.into()),
                        Some(_) => return None,
                        None => Seg::Index(inner.parse().ok()?),
                    },
                });
                rest = &r[end + 1..];
            }
            if !rest.is_empty() {
                return None;
            }
        }
        (!segs.is_empty()).then_some(Path(segs))
    }

    /// Every value the path reaches in `v` (several through `[*]` and `[f=v]`).
    pub fn values<'a>(&self, v: &'a Value) -> Vec<&'a Value> {
        let mut cur = vec![v];
        for seg in &self.0 {
            let mut next = Vec::new();
            for v in cur {
                match seg {
                    Seg::Key(k) => next.extend(v.get(k)),
                    Seg::Index(i) => next.extend(v.get(*i)),
                    Seg::Any => next.extend(v.as_array().into_iter().flatten()),
                    Seg::Select(f, want) => next.extend(
                        v.as_array()
                            .into_iter()
                            .flatten()
                            .filter(|e| e.get(f).is_some_and(|x| loose_eq(x, want))),
                    ),
                }
            }
            cur = next;
        }
        cur
    }
}

/// A value against the words of a selector or a fact: strings case-insensitively, numbers and bools by their text.
pub fn loose_eq(v: &Value, want: &str) -> bool {
    match v {
        Value::String(s) => s.eq_ignore_ascii_case(want),
        Value::Number(n) => want.parse::<f64>().ok() == n.as_f64(),
        Value::Bool(b) => want == if *b { "true" } else { "false" },
        _ => false,
    }
}

/// The documents and the moment the rules are judged against.
#[derive(Debug, Clone)]
pub struct World {
    pub docs: BTreeMap<String, Value>,
    pub now: DateTime<FixedOffset>,
}

impl World {
    pub fn new(now: DateTime<FixedOffset>) -> Self {
        Self {
            docs: BTreeMap::new(),
            now,
        }
    }

    /// A document that is there: followed, and not `{available: false}`. `None` is unknown (its mod is off, its
    /// service not up yet) — never read as "false".
    pub fn doc(&self, name: &str) -> Option<&Value> {
        self.docs
            .get(name)
            .filter(|d| d.get("available") != Some(&Value::Bool(false)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_path_reaches_keys_indexes_any_and_selected_elements() {
        let d = json!({"primary": {"name": "Home"},
                       "devices": [{"name": "Buds", "connected": true}, {"name": "Pad", "connected": false}]});
        let v = |p: &str| {
            Path::parse(p)
                .unwrap()
                .values(&d)
                .into_iter()
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(v("primary.name"), [json!("Home")]);
        assert_eq!(v("devices[*].connected"), [json!(true), json!(false)]);
        assert_eq!(v("devices[name=buds].connected"), [json!(true)]);
        assert_eq!(v("devices[1].name"), [json!("Pad")]);
        assert!(v("devices[name=Nope].connected").is_empty());
        for bad in ["", "[0]", "a[", "a[]b", "a[=x]", "a[x"] {
            assert!(Path::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn an_unavailable_document_is_unknown() {
        let mut w =
            World::new(chrono::DateTime::parse_from_rfc3339("2026-11-28T10:00:00+09:00").unwrap());
        w.docs
            .insert("mod.timer".into(), json!({"available": false}));
        w.docs
            .insert("svc.power".into(), json!({"available": true}));
        assert!(w.doc("mod.timer").is_none());
        assert!(w.doc("svc.power").is_some());
        assert!(w.doc("svc.none").is_none());
    }
}
