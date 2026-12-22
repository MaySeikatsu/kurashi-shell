//! The daemon's client for a Kurashi frontend (W120): everything a view needs from `kurashid` and no toolkit.
//! See README.md for the modules and the rules of use.

pub mod client;
pub mod i18n;
pub mod layout;
pub mod motion;
pub mod theme;
pub mod value;

pub use client::{Client, Event, Failure, LinkState, Options, Watch};
pub use i18n::Strings;
pub use layout::{Edge, Layout, OutputLayout};
pub use motion::{Curve, Curves, Role, Travel};
pub use serde_json::{Value, json};
pub use theme::{Rgba, Tokens};
pub use value::Look;
