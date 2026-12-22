//! A polkitd and a helper of our own, on a private bus: no test ever talks to the machine's.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixListener,
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
};

use zbus::{
    blocking::{Connection, Proxy, connection::Builder},
    interface,
    message::Header,
    zvariant::{OwnedValue, Value},
};

pub struct Bus(Child, pub String);

impl Bus {
    /// None without a `dbus-daemon`.
    pub fn start(socket: &Path) -> Option<Bus> {
        let mut child = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .arg(format!("--address=unix:path={}", socket.display()))
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let mut address = String::new();
        BufReader::new(child.stdout.take()?)
            .read_line(&mut address)
            .ok()?;
        Some(Bus(child, address.trim().to_owned()))
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Asks for a password on `socket` as polkit's helper does; "right" is the right one.
pub fn helper(socket: &Path) {
    let listener = UnixListener::bind(socket).unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let _user = lines.next();
            assert_eq!(lines.next().unwrap().unwrap(), "cookie-1");
            stream
                .write_all(b"PAM_PROMPT_ECHO_OFF Password: \n")
                .unwrap();
            let right = matches!(lines.next(), Some(Ok(secret)) if secret == "right");
            let _ = stream.write_all(if right { b"SUCCESS\n" } else { b"FAILURE\n" });
        }
    });
}

struct Authority(mpsc::Sender<(String, String)>);

#[interface(name = "org.freedesktop.PolicyKit1.Authority")]
impl Authority {
    fn register_authentication_agent(
        &self,
        subject: (String, HashMap<String, OwnedValue>),
        _locale: String,
        path: String,
        #[zbus(header)] header: Header<'_>,
    ) {
        assert_eq!(subject.0, "unix-session");
        self.0
            .send((header.sender().unwrap().to_string(), path))
            .unwrap();
    }
}

/// polkitd on that bus, and the agents that register with it.
pub fn polkitd(bus: &Bus) -> (Connection, mpsc::Receiver<(String, String)>) {
    let (registered, agents) = mpsc::channel();
    let polkitd = Builder::address(bus.1.as_str())
        .unwrap()
        .name("org.freedesktop.PolicyKit1")
        .unwrap()
        .serve_at(
            "/org/freedesktop/PolicyKit1/Authority",
            Authority(registered),
        )
        .unwrap()
        .build()
        .unwrap();
    (polkitd, agents)
}

/// Asks the agent as polkitd does for `pkexec`; answers once the dialog is over.
pub fn ask(
    polkitd: &Connection,
    agent: &(String, String),
    message: &str,
    uids: &[u32],
) -> zbus::Result<()> {
    let proxy = Proxy::new(
        polkitd,
        agent.0.as_str(),
        agent.1.as_str(),
        "org.freedesktop.PolicyKit1.AuthenticationAgent",
    )?;
    let details: HashMap<&str, &str> = HashMap::new();
    let user = |uid: &u32| ("unix-user", HashMap::from([("uid", Value::from(*uid))]));
    let identities: Vec<_> = uids.iter().map(user).collect();
    let args = ("org.test.do", message, "", details, "cookie-1", identities);
    proxy.call_method("BeginAuthentication", &args).map(drop)
}
