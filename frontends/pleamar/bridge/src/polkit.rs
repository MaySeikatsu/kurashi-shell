//! The authentication agent (`shared/kurashi-polkit`), said to the scene line by line. pleamar has a service of its own for
//! this, but one that cannot be left out while it runs, and that names one user only.

use kurashi_client::{Value, json};
use kurashi_polkit::{Agent, Event};

/// `KURASHI_POLKIT_AGENT`: "0" never registers, "1" always does. Unset, it does except in the test sandbox, so an
/// invisible shell never answers the user's own requests.
fn wanted() -> bool {
    let var = |name| std::env::var(name).unwrap_or_default();
    match var("KURASHI_POLKIT_AGENT").as_str() {
        "1" => true,
        "0" => false,
        _ => var("KURASHI_SANDBOX_NETNS_ID").is_empty(),
    }
}

/// Registers on a thread of its own: the bus may take its time.
pub fn start(tell: impl Fn(Event) + Send + Sync + 'static, started: impl FnOnce(Agent) + Send + 'static) {
    if !wanted() {
        eprintln!("kurashi-pleamar: polkit: agent off (KURASHI_POLKIT_AGENT, or the test sandbox)");
        return;
    }
    std::thread::spawn(move || {
        let locale = std::env::var("LANG").unwrap_or_else(|_| "C".into());
        let agent = match std::env::var_os("KURASHI_POLKIT_TEST_HELPER") {
            // (a stand-in for polkit's helper, in the sandbox only: elsewhere the variable means nothing)
            Some(socket) if std::env::var_os("KURASHI_SANDBOX_NETNS_ID").is_some() => {
                Agent::start_on(None, socket.into(), &locale, tell)
            }
            _ => Agent::start(&locale, tell),
        };
        match agent {
            Ok(agent) => started(agent),
            Err(error) => eprintln!("kurashi-pleamar: polkit: agent not registered ({error})"),
        }
    });
}

pub fn line(event: Event) -> Value {
    match event {
        Event::Asked(r) => {
            json!({"polkit": "asked", "action": r.action, "message": r.message, "users": r.users, "chosen": r.chosen})
        }
        Event::Prompt { text, echo } => json!({"polkit": "prompt", "text": text, "echo": echo}),
        Event::Info { text, error } => json!({"polkit": "info", "text": text, "error": error}),
        Event::Failed => json!({"polkit": "failed"}),
        Event::Over => json!({"polkit": "over"}),
    }
}
