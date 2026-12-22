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
| Session lock | none; a surface made on another connection cannot be handed to its renderer | `vendor/gpui_platform_linux`: a window with the namespace `ext-session-lock-v1` is a lock surface of its output ([the protocol](https://wayland.app/protocols/ext-session-lock-v1)). A client that dies while it holds the lock leaves the screen locked, so `unlock` is called only on the daemon's `locked: false` |
| Polkit | none | `../shared/kurashi-polkit`: an agent over zbus, and polkit's own helper through its socket (`/run/polkit/agent-helper.socket`) or the setuid program; no toolkit in it, so the other frontends have it too |
| Weights of a variable font | cosmic-text's database knows the default instance: Noto Sans CJK came out thin | `vendor/gpui_renderer_wgpu`: the weight asked for goes to the rasteriser and the advances |
| Icon font | no font variation axes ([cosmic-text](https://github.com/pop-os/cosmic-text) takes the weight only) | `src/icons.rs`: `swash` shapes the ligature (the font has it under `rlig`), takes the outline at FILL/wght/opsz and hands gpui an SVG |
| Springs, the motion tokens | `with_animation` with an easing function; no velocity kept over a new target | `src/motion.rs` over the client's `Travel`; a frame is asked for only while a value moves |
| Text field | the input-method protocol (`EntityInputHandler`), no control | `src/field.rs` |
| Slider, switch, … | none (they are in the separate gpui-component) | `src/kit.rs` |
| Fonts of a Nix profile | fontdb reads the folders fontconfig's file names, not `XDG_DATA_DIRS`: Inter was missing and another font took its place with one line in the log | `vendor/gpui_renderer_wgpu` reads them too |
| "monospace" and other generic families | not resolved: a family is a name in the font database | `Look::mono` takes the first that is there |
| Hover when the pointer leaves the window | the next frame hovers what was under the pointer's last place | `vendor/gpui_platform_linux`: the pointer goes out of the window before it is said to have left |
| Another program's window inside a card | none, as in every toolkit | `mods::well`: an empty place in the card that tells the mod its rectangle once it rests, so `qs-terminal` and the web dock's host stand there |
| Custom shaders | none; quads, paths, shadows, gradients, images, SVG | what the decor packs draw with a shader is marked in PARITY.md |

## Choices

- **Upstream, not [gpui-ce](https://github.com/gpui-ce/gpui-ce).** The community fork has transitions, backdrop blur inside
  a window and a custom-shader surface, but speaks only KDE's blur protocol, and niri has the standard one. Neither has
  a session lock.
- **A window's root view draws everything in one `render`.** It reads documents as it goes; gpui tracks the reads and
  redraws the window when one changes, and `store::Base` holds a subscription for exactly what the last frame read. A
  module that is not drawn is not subscribed, without a list to keep.
- **The caret does not blink**: a blink is a wake twice a second.
- **Settings is a process of its own**, `kurashi-gpui settings`, as in the main shell: the shell's process does not carry
  its images and texts, and a crash there leaves the bars. It reads `KURASHI_SETTINGS_KEY` and `KURASHI_SETTINGS_PAGE`; the
  daemon starts `qs` for now (CONTRACT-CHANGE 898).
- **A mod is a row in a registry** (`src/mods.rs`): which parts it draws (widget, card, tile, face, desk card, windows of its
  own) as functions over the mod's own document. The rest of the shell asks the registry and names no mod. A mod without
  a row still has its tile and its settings from the manifest.
- **A bar is laid out by one element** (`src/fit.rs`), not by flex boxes: it measures every module (`layout_as_root` in
  prepaint), gives way as docs/ux/bar-fit.md says, and draws only what stays. Flex could keep the middle in the middle or
  see that a side is full, not both.
- **Figures have one width only where a text is figures.** `tnum` over whole sentences spreads Inter's hyphens.
- **Tests of a locked session** go through `tools/relay.py`: it stands between this frontend and the daemon and replaces one
  document. The real daemon would ask the machine's PAM.
