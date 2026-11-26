//! What several native mods share (K153: one pattern, one place). `texts`: a mod's daemon-side strings (a notification's
//! title and buttons) from its `i18n/<locale>/<file>.toml`. `notify`: a notification with buttons through the session's
//! notification server, and the server's signals back. `rng`: a small seeded generator.

pub mod notify;
pub mod rng;
pub mod texts;
