//! What build.rs makes of `ui/`: the window (`Surface`), its `Kit` and the nodes of every level.

#![allow(clippy::all)]

slint::include_modules!();

include!(concat!(env!("OUT_DIR"), "/levels.rs"));
