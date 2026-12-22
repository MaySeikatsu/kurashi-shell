//! The layer between Kurashi's views and iced. iced brings the event loop on Wayland (iced_exwlshell), windows, renderer and
//! text shaping; here is what a shell's views want on top of it: values that live as entities and tell who reads them,
//! boxes that are laid out with flexbox and styled by chained calls, and frames that are drawn only when something changed.
//! One iced widget per window ([`host`]) stands between the two.

mod access;
mod app;
pub mod catch;
mod element;
mod fonts;
mod geometry;
mod host;
pub mod ink;
mod input;
mod picture;
mod style;
mod task;
mod text;
mod window;

pub use app::*;
pub use element::*;
pub use geometry::*;
pub use host::{Anchor, Application, KeyboardInteractivity, Layer, LayerOptions, WindowOptions, application};
pub use input::*;
pub use picture::{Image, ImageFormat, ImageSource};
pub use style::{
    BoxShadow, CursorStyle, FluentBuilder, Font, FontStyle, FontWeight, ObjectFit, SharedString, Style,
    StyleRefinement, Styled, TextAlign, TextStyle,
};
pub mod layer_shell {
    pub use crate::host::{Anchor, KeyboardInteractivity, Layer};
}
pub mod prelude {
    pub use crate::style::FluentBuilder;
}
pub use taffy::AvailableSpace;
pub use task::{BackgroundExecutor, Task};
pub use text::{FontFallbacks, FontFeatures, HighlightStyle, Shaped, line as shape_line};
pub use window::{
    ContentMask, FocusHandle, Hitbox, LayoutId, PaintQuad, Path, PathBuilder, TextInput, Window, fill,
};
