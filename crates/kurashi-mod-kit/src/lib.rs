//! What several native mods share (K153: one pattern, one place). `texts`: a mod's daemon-side strings (a notification's
//! title and buttons) from its `i18n/<locale>/<file>.toml`. `notify`: a notification with buttons through the session's
//! notification server, and the server's signals back. `rng`: a small seeded generator. `secret`: API keys
//! through libsecret. `http`: GET and POST over ureq, behind a trait. `history`: a private record by day, a month to a
//! file (health, screen time).

pub mod clock;
pub mod history;
pub mod http;
pub mod launch;
pub mod notify;
pub mod rng;
pub mod secret;
pub mod serve;
pub mod texts;
