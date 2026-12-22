//! Lines of JSON between the scene's logic (stdin, stdout) and the daemon's socket.
//!
//! In: `{watch: doc}`, `{unwatch: doc}`, `{act, args, id?}`, `{query, q, id}`, `{apply: ops, id}`, `{intent, value}`,
//! `{icon: name}`, `{undo: true}`, `{redo: true}`, `{polkit: "answer"|"choose"|"cancel", …}`. Out: `{link}`, `{doc, is}` (whole), `{doc, to}` (a merge patch), `{re, ok}` or
//! `{re, err: {kind, msg}}`, `{icon, path?, mask?}`, `{open: {page?, key?}}` (Settings), `{polkit, …}` (polkit.rs).

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use kurashi_client::client::Reply;
use kurashi_client::{Client, Event, LinkState, Look as _, Options, Value, Watch, json};

use crate::{conf, diff::diff, icons, icons::Icons, polkit};

enum Msg {
    Heard(Event),
    Said(String),
    Answer(Value, Reply),
    Asks(kurashi_polkit::Event),
    Agent(kurashi_polkit::Agent),
    End,
}

struct Doc {
    _watch: Watch,
    /// What the scene has.
    sent: Option<Arc<Value>>,
}

struct Bridge {
    client: Client,
    docs: HashMap<String, Doc>,
    icons: Icons,
    dir: PathBuf, // where the springs are written
    tx: Sender<Msg>,
    agent: Option<kurashi_polkit::Agent>,
}

pub fn run(dir: &str) -> Result<(), String> {
    let (tx, rx) = channel();
    let heard = tx.clone();
    let options = Options { name: "frontend-pleamar".into(), ..Default::default() };
    let client = Client::start(options, move |event| {
        let _ = heard.send(Msg::Heard(event));
    });
    let said = tx.clone();
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                let _ = said.send(Msg::Said(line));
            }
            let _ = said.send(Msg::End);
        })
        .map_err(|e| e.to_string())?;
    let env = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
    let settings = env("KURASHI_PLEAMAR_SCENE").is_some_and(|scene| scene == "settings");
    let mut first = Vec::new();
    if settings {
        first.push(json!({"open": {"page": env("KURASHI_SETTINGS_PAGE"), "key": env("KURASHI_SETTINGS_KEY")}}));
    } else {
        let (asks, agent) = (tx.clone(), tx.clone());
        polkit::start(
            move |event| {
                let _ = asks.send(Msg::Asks(event));
            },
            move |new| {
                let _ = agent.send(Msg::Agent(new));
            },
        );
    }
    let bridge = Bridge { client, docs: HashMap::new(), icons: Icons::new(), dir: dir.into(), tx, agent: None };
    bridge.serve(&rx, first).map_err(|e| e.to_string())
}

/// Luau has one kind of number; the daemon's arguments tell 1 from 1.0.
fn whole(v: &mut Value) {
    match v {
        Value::Number(n) => {
            if let Some(f) = n.as_f64().filter(|f| n.is_f64() && f.fract() == 0.0 && f.abs() < 1e15) {
                *v = json!(f as i64);
            }
        }
        Value::Array(list) => list.iter_mut().for_each(whole),
        Value::Object(map) => map.values_mut().for_each(whole),
        _ => {}
    }
}

impl Bridge {
    /// Sleeps until something is said or heard; what came together goes out together.
    fn serve(mut self, rx: &Receiver<Msg>, mut lines: Vec<Value>) -> std::io::Result<()> {
        let mut out = std::io::stdout().lock();
        while let Ok(first) = rx.recv() {
            let mut next = Some(first);
            while let Some(msg) = next {
                match msg {
                    Msg::End => return Ok(()),
                    Msg::Said(line) => self.said(&line, &mut lines),
                    Msg::Answer(id, reply) => lines.push(match reply {
                        Ok(v) => json!({"re": id, "ok": v}),
                        Err(f) => {
                            // A rejected edit's reason is in its first error.
                            let code = f.errors.first().map(|e| e.text("code").to_owned());
                            json!({"re": id, "err": {"kind": f.kind, "msg": code.unwrap_or(f.msg)}})
                        }
                    }),
                    Msg::Asks(event) => lines.push(polkit::line(event)),
                    Msg::Agent(agent) => self.agent = Some(agent),
                    Msg::Heard(Event::Link(link)) => lines.push(json!({"link": link == LinkState::Up})),
                    Msg::Heard(Event::Doc(name)) => self.changed(&name, &mut lines),
                }
                next = rx.try_recv().ok();
            }
            for line in lines.drain(..) {
                serde_json::to_writer(&mut out, &line)?;
                out.write_all(b"\n")?;
            }
            out.flush()?;
        }
        Ok(())
    }

    fn changed(&mut self, name: &str, lines: &mut Vec<Value>) {
        let now = self.client.doc(name);
        if name == "theme" {
            // (written only when a spring in it is another: pleamar loads the scene again then)
            if let Err(e) = conf::write(&self.dir, self.client.doc("theme")) {
                eprintln!("kurashi-pleamar: {}: {e}", self.dir.display());
            }
        }
        let Some(doc) = self.docs.get_mut(name) else { return };
        match (&doc.sent, &now) {
            (Some(old), Some(new)) => {
                if let Some(to) = diff(old, new) {
                    lines.push(json!({"doc": name, "to": to}));
                }
            }
            _ => lines.push(json!({"doc": name, "is": now.as_deref()})),
        }
        doc.sent = now;
    }

    fn said(&mut self, line: &str, lines: &mut Vec<Value>) {
        let Ok(mut msg) = serde_json::from_str::<Value>(line) else {
            // (not said which: it may hold a password)
            eprintln!("kurashi-pleamar: a line from the scene is no message");
            return;
        };
        whole(&mut msg);
        let text = |key| msg.get(key).and_then(Value::as_str);
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        let tx = self.tx.clone();
        let answer = {
            let id = id.clone();
            move |reply: Reply| {
                let _ = tx.send(Msg::Answer(id, reply));
            }
        };
        if let Some(doc) = text("watch") {
            if !self.docs.contains_key(doc) {
                let entry = Doc { _watch: self.client.watch(doc), sent: None };
                self.docs.insert(doc.to_owned(), entry);
                // (it may be here already: another use of it, or an absent one)
                if self.client.doc(doc).is_some() {
                    self.changed(doc, lines);
                }
            }
        } else if let Some(doc) = text("unwatch") {
            self.docs.remove(doc);
        } else if let Some(action) = text("act") {
            let args = msg.get("args").cloned().unwrap_or(Value::Null);
            // (an empty Luau table is an empty list to JSON)
            let args = if args.as_array().is_some_and(Vec::is_empty) { json!({}) } else { args };
            if id.is_null() {
                self.client.act(action, args);
            } else {
                self.client.act_then(action, args, answer);
            }
        } else if let Some(kind) = text("query") {
            self.client.query(kind, text("q").unwrap_or(""), answer);
        } else if let Some(ops) = msg.get("apply") {
            self.client.apply(ops.clone(), answer);
        } else if let Some(key) = text("intent") {
            self.client.intent(key, msg.get("value").cloned().unwrap_or(Value::Null));
        } else if let Some(name) = text("icon") {
            let path = self.icons.find(name);
            let mask = path.as_deref().and_then(icons::drawing);
            lines.push(json!({"icon": name, "path": path, "mask": mask}));
        } else if msg.get("undo").is_some() {
            self.client.undo(answer);
        } else if msg.get("redo").is_some() {
            self.client.redo(answer);
        } else if let (Some(what), Some(agent)) = (text("polkit"), &self.agent) {
            match what {
                "answer" => agent.answer(text("secret").unwrap_or("").to_owned()),
                "choose" => agent.choose(msg.get("user").and_then(Value::as_u64).unwrap_or(0) as usize),
                _ => agent.cancel(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_number_is_an_integer_again() {
        let mut v = json!({"id": 3.0, "v": 0.5, "l": [2.0]});
        whole(&mut v);
        assert_eq!(v.to_string(), r#"{"id":3,"l":[2],"v":0.5}"#);
    }
}
