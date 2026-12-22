//! The polkit authentication agent: see README.md.

mod agent;
mod helper;

pub use agent::Agent;

/// What the dialog shows, in the order it happens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A program asks for a right: the dialog opens. A `Prompt` follows.
    Asked(Request),
    /// The helper waits for an answer. `echo`: it is no secret and may be read while it is written.
    Prompt { text: String, echo: bool },
    /// A word of PAM's, such as "touch the reader".
    Info { text: String, error: bool },
    /// The answer was wrong; a new `Prompt` follows.
    Failed,
    /// Over: granted, cancelled here, or taken back by polkit.
    Over,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub action: String,
    pub message: String,
    pub icon: String,
    /// The users who may answer; the one who does is `users[chosen]`.
    pub users: Vec<String>,
    pub chosen: usize,
}
