//! One conversation with polkit's helper, which runs PAM as root: lines in, lines out.

use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    process::{Child, Command, Stdio},
};

pub const SOCKET: &str = "/run/polkit/agent-helper.socket";
const SETUID: [&str; 4] = [
    "/run/wrappers/bin/polkit-agent-helper-1",
    "/usr/lib/polkit-1/polkit-agent-helper-1",
    "/usr/libexec/polkit-agent-helper-1",
    "/usr/lib/policykit-1/polkit-agent-helper-1",
];

#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Prompt { text: String, echo: bool },
    Info { text: String, error: bool },
    Success,
    Failure,
}

pub fn parse(line: &str) -> Line {
    let line = unescape(line.trim_end_matches('\n'));
    let text = |head: &str| line.strip_prefix(head).map(str::to_owned);
    if let Some(text) = text("PAM_PROMPT_ECHO_OFF ") {
        Line::Prompt { text, echo: false }
    } else if let Some(text) = text("PAM_PROMPT_ECHO_ON ") {
        Line::Prompt { text, echo: true }
    } else if let Some(text) = text("PAM_ERROR_MSG ") {
        Line::Info { text, error: true }
    } else if let Some(text) = text("PAM_TEXT_INFO ") {
        Line::Info { text, error: false }
    } else if line.starts_with("SUCCESS") {
        Line::Success
    } else {
        // (an unknown line ends it, as libpolkit-agent does)
        Line::Failure
    }
}

/// GLib's `g_strcompress`.
fn unescape(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let mut bytes = s.bytes().peekable();
    while let Some(b) = bytes.next() {
        if b != b'\\' {
            out.push(b);
            continue;
        }
        match bytes.next() {
            Some(b'n') => out.push(b'\n'),
            Some(b't') => out.push(b'\t'),
            Some(b'r') => out.push(b'\r'),
            Some(b'b') => out.push(8),
            Some(b'f') => out.push(12),
            Some(b'v') => out.push(11),
            Some(d @ b'0'..=b'7') => {
                let mut n = u32::from(d - b'0');
                for _ in 0..2 {
                    match bytes.peek() {
                        Some(d @ b'0'..=b'7') => {
                            n = n * 8 + u32::from(d - b'0');
                            bytes.next();
                        }
                        _ => break,
                    }
                }
                out.push(n as u8);
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub struct Helper {
    pub lines: Box<dyn BufRead + Send>,
    pub answers: Answers,
}

/// The way back to the helper. Dropped, or closed, the helper gives up.
pub struct Answers {
    to: Box<dyn Write + Send>,
    socket: Option<UnixStream>,
    child: Option<Child>,
}

impl Answers {
    /// Sends an answer and wipes it here.
    pub fn send(&mut self, mut secret: String) -> io::Result<()> {
        if !secret.ends_with('\n') {
            secret.push('\n');
        }
        let mut secret = secret.into_bytes();
        let sent = self.to.write_all(&secret).and_then(|()| self.to.flush());
        secret.fill(0);
        std::hint::black_box(&secret);
        sent
    }
}

impl Drop for Answers {
    fn drop(&mut self) {
        if let Some(socket) = &self.socket {
            let _ = socket.shutdown(std::net::Shutdown::Both);
        }
        if let Some(child) = &mut self.child {
            // (setuid: a kill is refused; without its input it ends by itself)
            self.to = Box::new(io::sink());
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub fn start(socket: &Path, user: &str, cookie: &str) -> io::Result<Helper> {
    if let Ok(stream) = UnixStream::connect(socket) {
        let read = stream.try_clone()?;
        let mut answers = Answers {
            to: Box::new(stream.try_clone()?),
            socket: Some(stream),
            child: None,
        };
        answers.send(user.to_owned())?;
        answers.send(cookie.to_owned())?;
        return Ok(Helper {
            lines: reader(read),
            answers,
        });
    }
    let path = SETUID
        .into_iter()
        .find(|p| Path::new(p).exists())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no polkit-agent-helper-1"))?;
    let mut child = Command::new(path)
        .arg(user)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let (Some(to), Some(from)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(io::Error::other("the helper has no pipes"));
    };
    let mut answers = Answers {
        to: Box::new(to),
        socket: None,
        child: Some(child),
    };
    answers.send(cookie.to_owned())?;
    Ok(Helper {
        lines: reader(from),
        answers,
    })
}

fn reader(from: impl Read + Send + 'static) -> Box<dyn BufRead + Send> {
    Box::new(BufReader::new(from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_what_libpolkit_agent_reads() {
        assert_eq!(
            parse("PAM_PROMPT_ECHO_OFF Password: \n"),
            Line::Prompt {
                text: "Password: ".into(),
                echo: false
            }
        );
        assert_eq!(
            parse("PAM_PROMPT_ECHO_ON Code\\n\n"),
            Line::Prompt {
                text: "Code\n".into(),
                echo: true
            }
        );
        assert_eq!(
            parse("PAM_TEXT_INFO \\346\\214\\207\n"),
            Line::Info {
                text: "指".into(),
                error: false
            }
        );
        assert_eq!(parse("SUCCESS\n"), Line::Success);
        assert_eq!(parse("FAILURE\n"), Line::Failure);
        assert_eq!(parse("what\n"), Line::Failure);
    }

    #[test]
    fn the_socket_is_told_the_user_then_the_cookie() {
        let dir = std::env::temp_dir().join(format!("kurashi-polkit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("helper");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let far = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap())
                .lines()
                .map(Result::unwrap);
            let first = (lines.next().unwrap(), lines.next().unwrap());
            stream
                .write_all(b"PAM_PROMPT_ECHO_OFF Password: \n")
                .unwrap();
            let secret = lines.next().unwrap();
            stream.write_all(b"SUCCESS\n").unwrap();
            (first, secret)
        });
        let mut helper = start(&path, "maiko", "1-abc").unwrap();
        let mut line = String::new();
        helper.lines.read_line(&mut line).unwrap();
        assert_eq!(
            parse(&line),
            Line::Prompt {
                text: "Password: ".into(),
                echo: false
            }
        );
        helper.answers.send("open sesame".into()).unwrap();
        line.clear();
        helper.lines.read_line(&mut line).unwrap();
        assert_eq!(parse(&line), Line::Success);
        let (first, secret) = far.join().unwrap();
        assert_eq!(first, ("maiko".into(), "1-abc".into()));
        assert_eq!(secret, "open sesame");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
