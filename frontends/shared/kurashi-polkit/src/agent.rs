//! The agent on the system bus.

use std::{
    collections::HashMap,
    path::PathBuf,
    process::Command,
    sync::{Arc, Condvar, Mutex, MutexGuard},
};

use zbus::{
    blocking::{Connection, Proxy, connection::Builder},
    fdo, interface,
    zvariant::{OwnedValue, Value},
};

use crate::{
    Event, Request,
    helper::{self, Answers, Line},
};

const PATH: &str = "/org/kurashi/PolkitAgent";
const AUTHORITY: (&str, &str, &str) = (
    "org.freedesktop.PolicyKit1",
    "/org/freedesktop/PolicyKit1/Authority",
    "org.freedesktop.PolicyKit1.Authority",
);

type Tell = Arc<dyn Fn(Event) + Send + Sync>;

/// The request that is on screen.
#[derive(Default)]
struct Now {
    cookie: String,
    users: Vec<String>,
    chosen: usize,
    answers: Option<Answers>,
    /// Counts the helpers started: a line of an older one is nobody's.
    turn: u64,
    done: Option<bool>,
}

struct Shared {
    tell: Tell,
    now: Mutex<Option<Now>>,
    over: Condvar,
    socket: PathBuf,
}

impl Shared {
    fn now(&self) -> MutexGuard<'_, Option<Now>> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Starts the helper for the chosen user, in place of one that runs.
    fn converse(self: &Arc<Self>) {
        let (user, cookie, turn) = {
            let mut now = self.now();
            let Some(now) = now.as_mut() else { return };
            now.answers = None;
            now.turn += 1;
            (now.users[now.chosen].clone(), now.cookie.clone(), now.turn)
        };
        let shared = self.clone();
        std::thread::spawn(move || {
            let helper = match helper::start(&shared.socket, &user, &cookie) {
                Ok(helper) => helper,
                Err(error) => {
                    log::warn!("polkit: {error}");
                    (shared.tell)(Event::Info {
                        text: error.to_string(),
                        error: true,
                    });
                    return;
                }
            };
            let mut lines = helper.lines;
            let mut asked = false;
            {
                let mut now = shared.now();
                match now.as_mut() {
                    Some(now) if now.turn == turn => now.answers = Some(helper.answers),
                    _ => return,
                }
            }
            loop {
                let mut line = String::new();
                let read = lines.read_line(&mut line).unwrap_or(0);
                if shared.now().as_ref().is_none_or(|now| now.turn != turn) {
                    return;
                }
                match if read == 0 {
                    Line::Failure
                } else {
                    helper::parse(&line)
                } {
                    Line::Prompt { text, echo } => {
                        asked = true;
                        (shared.tell)(Event::Prompt { text, echo });
                    }
                    Line::Info { text, error } => (shared.tell)(Event::Info { text, error }),
                    Line::Success => return shared.finish(true),
                    // It never asked: it would fail the same way again, at once.
                    Line::Failure if !asked => return shared.finish(false),
                    Line::Failure => {
                        (shared.tell)(Event::Failed);
                        // The same cookie may be tried again; PAM itself makes a guesser wait.
                        return shared.converse();
                    }
                }
            }
        });
    }

    fn finish(&self, granted: bool) {
        if let Some(now) = self.now().as_mut() {
            now.answers = None;
            now.turn += 1;
            now.done = Some(granted);
        }
        self.over.notify_all();
    }

    /// Asks the user and waits for the end of it.
    fn ask(self: &Arc<Self>, mut request: Request, cookie: String) -> bool {
        let me = std::env::var("USER").unwrap_or_default();
        request.chosen = request.users.iter().position(|u| *u == me).unwrap_or(0);
        {
            let mut now = self.now();
            while now.is_some() {
                now = self.over.wait(now).unwrap_or_else(|e| e.into_inner());
            }
            *now = Some(Now {
                cookie,
                users: request.users.clone(),
                chosen: request.chosen,
                ..Default::default()
            });
        }
        (self.tell)(Event::Asked(request));
        self.converse();
        let granted = {
            let mut now = self.now();
            loop {
                match now.as_ref().and_then(|now| now.done) {
                    Some(granted) => break granted,
                    None => now = self.over.wait(now).unwrap_or_else(|e| e.into_inner()),
                }
            }
        };
        *self.now() = None;
        self.over.notify_all();
        (self.tell)(Event::Over);
        granted
    }
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
enum Refusal {
    #[zbus(error)]
    ZBus(zbus::Error),
    Failed(String),
    Cancelled(String),
}

struct Listener(Arc<Shared>);

type Identity = (String, HashMap<String, OwnedValue>);

#[interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Listener {
    async fn begin_authentication(
        &self,
        action_id: String,
        message: String,
        icon_name: String,
        _details: HashMap<String, String>,
        cookie: String,
        identities: Vec<Identity>,
    ) -> Result<(), Refusal> {
        let users: Vec<String> = identities.iter().filter_map(user).collect();
        if users.is_empty() {
            return Err(Refusal::Failed("no identity that can answer".into()));
        }
        let request = Request {
            action: action_id,
            message,
            icon: icon_name,
            users,
            chosen: 0,
        };
        let shared = self.0.clone();
        // (the wait is the user's: a thread of its own, or the bus would stand still)
        let (tx, rx) = answer();
        std::thread::spawn(move || tx.put(shared.ask(request, cookie)));
        match rx.await {
            true => Ok(()),
            false => Err(Refusal::Cancelled("the user closed the dialog".into())),
        }
    }

    async fn cancel_authentication(&self, cookie: String) {
        let ours = self
            .0
            .now()
            .as_ref()
            .is_some_and(|now| now.cookie == cookie);
        if ours {
            self.0.finish(false);
        }
    }
}

/// A user who may answer. (libpolkit-agent answers for no other kind of identity either.)
fn user((kind, details): &Identity) -> Option<String> {
    if kind != "unix-user" {
        return None;
    }
    let uid = u32::try_from(details.get("uid")?).ok()?;
    let line = |text: &str| {
        text.lines()
            .find(|l| l.split(':').nth(2) == Some(&uid.to_string()))
            .and_then(|l| l.split(':').next())
            .map(str::to_owned)
    };
    line(&std::fs::read_to_string("/etc/passwd").unwrap_or_default()).or_else(|| {
        let found = Command::new("getent")
            .args(["passwd", &uid.to_string()])
            .output()
            .ok()?;
        line(&String::from_utf8_lossy(&found.stdout))
    })
}

struct Slot {
    value: Mutex<(Option<bool>, Option<std::task::Waker>)>,
}
struct Put(Arc<Slot>);
struct Wait(Arc<Slot>);

fn answer() -> (Put, Wait) {
    let slot = Arc::new(Slot {
        value: Mutex::default(),
    });
    (Put(slot.clone()), Wait(slot))
}

impl Put {
    fn put(self, value: bool) {
        let mut slot = self.0.value.lock().unwrap_or_else(|e| e.into_inner());
        slot.0 = Some(value);
        if let Some(waker) = slot.1.take() {
            waker.wake();
        }
    }
}

impl Future for Wait {
    type Output = bool;

    fn poll(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context) -> std::task::Poll<bool> {
        let mut slot = self.0.value.lock().unwrap_or_else(|e| e.into_inner());
        match slot.0 {
            Some(value) => std::task::Poll::Ready(value),
            None => {
                slot.1 = Some(cx.waker().clone());
                std::task::Poll::Pending
            }
        }
    }
}

/// Registered for as long as it lives.
pub struct Agent {
    shared: Arc<Shared>,
    _bus: Connection,
}

impl Agent {
    /// Registers with polkitd for this login session. Blocks while the bus answers; fails where another agent holds the
    /// session or there is no polkitd. `tell` is called on the agent's own threads.
    pub fn start(
        locale: &str,
        tell: impl Fn(Event) + Send + Sync + 'static,
    ) -> zbus::Result<Agent> {
        Self::start_on(None, helper::SOCKET.into(), locale, tell)
    }

    /// For tests: another bus (None: the system's) and another helper.
    pub fn start_on(
        bus: Option<&str>,
        socket: PathBuf,
        locale: &str,
        tell: impl Fn(Event) + Send + Sync + 'static,
    ) -> zbus::Result<Agent> {
        let bus = bus.map_or_else(Builder::system, Builder::address)?;
        let shared = Arc::new(Shared {
            tell: Arc::new(tell),
            now: Mutex::new(None),
            over: Condvar::new(),
            socket,
        });
        let bus = bus.serve_at(PATH, Listener(shared.clone()))?.build()?;
        let session = match std::env::var("XDG_SESSION_ID") {
            Ok(id) if !id.is_empty() => id,
            _ => session(&bus)?,
        };
        let subject = (
            "unix-session",
            HashMap::from([("session-id", Value::from(session))]),
        );
        let authority = Proxy::new(&bus, AUTHORITY.0, AUTHORITY.1, AUTHORITY.2)?;
        authority.call_method("RegisterAuthenticationAgent", &(subject, locale, PATH))?;
        Ok(Agent { shared, _bus: bus })
    }

    /// The answer to the last `Prompt`.
    pub fn answer(&self, secret: String) {
        let failed = match self
            .shared
            .now()
            .as_mut()
            .and_then(|now| now.answers.as_mut())
        {
            Some(answers) => answers.send(secret).err(),
            None => None,
        };
        if let Some(error) = failed {
            log::warn!("polkit: the helper does not listen: {error}");
        }
    }

    /// Lets another of the request's users answer.
    pub fn choose(&self, user: usize) {
        let new = self.shared.now().as_mut().is_some_and(|now| {
            let new = user < now.users.len() && user != now.chosen;
            if new {
                now.chosen = user;
            }
            new
        });
        if new {
            self.shared.converse();
        }
    }

    pub fn cancel(&self) {
        self.shared.finish(false);
    }
}

/// The session logind shows this user on, for a process outside of one (a systemd user service).
fn session(bus: &Connection) -> zbus::Result<String> {
    let user = Proxy::new(
        bus,
        "org.freedesktop.login1",
        "/org/freedesktop/login1/user/self",
        "org.freedesktop.login1.User",
    )?;
    let (id, _): (String, zbus::zvariant::OwnedObjectPath) = user.get_property("Display")?;
    if id.is_empty() {
        return Err(fdo::Error::Failed("no graphical session".into()).into());
    }
    Ok(id)
}
