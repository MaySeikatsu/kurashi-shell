# What GPUI gives a shell

Found while building this frontend, with where to read it. Pinned: **gpui 0.3.0** and **gpui_platform 0.3.0** from
crates.io, published 2026-12-09 from [zed-industries/gpui](https://github.com/zed-industries/gpui) (tag `v0.3.0`,
531fd5d; gpui left the Zed repository). Rust 1.100, from `flake.nix` (nixpkgs is at 1.99).

## What it offers, and what was made here

| Need | gpui 0.3.0 | Here |
| --- | --- | --- |
| Layer shell | `WindowKind::LayerShell` (namespace, layer, anchor, zone, margin, keyboard) | used as it is; layer, margin and keyboard mode are fixed at the start, so a changed place is a new window (`src/windows.rs`) |
| Input region, zone | `Window::set_input_region`, `set_exclusive_zone` | used |
| Outputs and hotplug | `App::displays`, `observe_displays`; an output's name only as a uuid v5 of it | the names in `runtime.layout` are tried against the uuid |
| Rest at 0 frames | the Wayland window parks its frame loop; a frame comes from a dirty view or a request | measured: 0 commits and 0 context switches at rest. An inactive window is drawn at 30 fps by default and a layer surface is never active, so `inactive_frame_interval` is `None` |
| Blur | `WindowBackgroundAppearance::Blurred`: `ext-background-effect-v1` under the whole window | `src/blur.rs`: a second queue on gpui's `wl_display` sets a region of its own, so a shape inside a window is blurred and not its corners |
| Session lock | none | see PARITY.md |
| Icon font | no font variation axes ([cosmic-text](https://github.com/pop-os/cosmic-text) takes the weight only) | `src/icons.rs`: `swash` shapes the ligature (the font has it under `rlig`), takes the outline at FILL/wght/opsz and hands gpui an SVG |
| Springs, the motion tokens | `with_animation` with an easing function; no velocity kept over a new target | `src/motion.rs` over the client's `Travel`; a frame is asked for only while a value moves |
| Text field | the input-method protocol (`EntityInputHandler`), no control | `src/field.rs` |
| Slider, switch, … | none (they are in the separate gpui-component) | `src/kit.rs` |
| Custom shaders | none; quads, paths, shadows, gradients, images, SVG | what the decor packs draw with a shader is marked in PARITY.md |

## Choices

- **Upstream, not [gpui-ce](https://github.com/gpui-ce/gpui-ce).** The community fork has transitions, backdrop blur inside
  a window and a custom-shader surface, but speaks only KDE's blur protocol, and niri has the standard one. Neither has
  a session lock.
- **A window's root view draws everything in one `render`.** It reads documents as it goes; gpui tracks the reads and
  redraws the window when one changes, and `store::Base` holds a subscription for exactly what the last frame read. A
  module that is not drawn is not subscribed, without a list to keep.
- **The caret does not blink**: a blink is a wake twice a second.
