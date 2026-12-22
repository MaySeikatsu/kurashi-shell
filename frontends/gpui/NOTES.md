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
| Rest at 0 frames | the Wayland window parks its frame loop; a frame comes from a dirty view or a request | measured: 0 commits at rest, and our own threads sleep (NVIDIA's Vulkan driver does not, see "What it costs"). An inactive window is drawn at 30 fps by default and a layer surface is never active, so `inactive_frame_interval` is `None` |
| Blur | `WindowBackgroundAppearance::Blurred`: `ext-background-effect-v1` under the whole window | `src/blur.rs`: a second queue on gpui's `wl_display` sets a region of its own, so a shape inside a window is blurred and not its corners |
| Session lock | none; a surface made on another connection cannot be handed to its renderer | `vendor/gpui_platform_linux`: a window with the namespace `ext-session-lock-v1` is a lock surface of its output ([the protocol](https://wayland.app/protocols/ext-session-lock-v1)). A client that dies while it holds the lock leaves the screen locked, so `unlock` is called only on the daemon's `locked: false` |
| Polkit | none | `../shared/kurashi-polkit`: an agent over zbus, and polkit's own helper through its socket (`/run/polkit/agent-helper.socket`) or the setuid program; no toolkit in it, so the other frontends have it too |
| Weights of a variable font | cosmic-text's database knows the default instance: Noto Sans CJK came out thin | `vendor/gpui_renderer_wgpu`: the weight asked for goes to the rasteriser and the advances |
| Icon font | no font variation axes ([cosmic-text](https://github.com/pop-os/cosmic-text) takes the weight only) | `src/icons.rs`: `swash` shapes the ligature (the font has it under `rlig`), takes the outline at FILL/wght/opsz and hands gpui an SVG |
| Springs, the motion tokens | `with_animation` with an easing function; no velocity kept over a new target | `src/motion.rs` over the client's `Travel`; a frame is asked for only while a value moves |
| Text field | the input-method protocol (`EntityInputHandler`), no control | `src/field.rs` |
| Slider, switch, … | none (they are in the separate gpui-component) | `src/kit.rs` |
| System fonts | [fontdb](https://github.com/RazrFalcon/fontdb) opens every font file at start and cosmic-text every face again for a new weight: 5915 opens and 2–4 s here. It reads the folders fontconfig's file names, not a Nix profile's (Inter was missing, with one line in the log), and knows no generic family | `vendor/gpui_renderer_wgpu` asks fontconfig for a family when it is drawn first, for "monospace" and for a character without a glyph too: 28 opens. Emoji are drawn by the emoji font also where a text font has an outline of them |
| A window's own cost | two shaders and nine pipelines compiled for each window | `vendor/gpui_renderer_wgpu` makes them once for a device: a card's first frame came after 70 ms, now after 20 |
| A surface that only takes presses | a buffer as large as the surface | `vendor/gpui_platform_linux`: 24×24 pixels stretched by the viewport (`layer_shell::BLANK`), so the desktop's right click costs no memory |
| Hover when the pointer leaves the window | the next frame hovers what was under the pointer's last place | `vendor/gpui_platform_linux`: the pointer goes out of the window before it is said to have left |
| Another program's window inside a card | none, as in every toolkit | `mods::well`: an empty place in the card that tells the mod its rectangle once it rests, so `qs-terminal` and the web dock's host stand there |
| Type that moves and grows | text is rasterised for each size it is drawn at; a sprite (`paint_svg`) has a matrix of its own | `src/wall.rs`: letters are sprites, cast from their outline at twelve sizes and scaled between them; shaped once, thousands move in a frame (`showcase/README.md`) |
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
  prepaint), a crowded bar's in their full and their short form, gives way as docs/ux/bar-fit.md says, and draws only what stays. Flex could keep the middle in the middle or
  see that a side is full, not both.
- **Figures have one width only where a text is figures.** `tnum` over whole sentences spreads Inter's hyphens.
- **Tests of a locked session** go through `tools/relay.py`: it stands between this frontend and the daemon and replaces one
  document. The real daemon would ask the machine's PAM.

## What it costs

`tools/bench/measure.py` in the headless sway sandbox, the real `kurashid` (debug), release builds, NVIDIA's Vulkan. "First" is
the build before stage 6, on a busy machine; the other two ran one after the other on a quiet one, with everything in.

| | GPUI, first | GPUI, now | main shell |
| --- | --- | --- | --- |
| Memory (PSS), one output / three | 94 / 102 MiB | 80 / 78 MiB | 167 / 290 MiB |
| of it anonymous, one output | 39 | 20 | 109 |
| GPU memory | 38 MiB | 22 MiB | 77 MiB |
| A card's first frame after the action, median | 70 ms | 11 ms | 24 ms |
| A changed setting on screen | 59 ms | 8 ms | 20 ms |
| Frame time of the island opening, median / 99th | | 16.3 / 16.8 ms | 16.5 / 18.3 ms |
| Commits at rest | 0 | 0 (one when the minute changes) | 0 (24 in 0.4 s when the minute changes) |
| CPU at rest, wakeups a second | | 0.33 %, 252 | 0.03 %, 10 |
| First bar drawn after the start, the daemon being up (two runs) | | 0.5 s | 2.3–3.1 s |
| Font files opened at the start | 5915 | 28 | |
| Binary | 29.6 MB | 26.6 MB | |

The bench's own `startup_ms` says 4.6 s against 1.5 s: it counts to the first commit with a cold debug daemon, which takes
most of that before it answers. The main shell commits an empty surface before; this one opens its windows from the daemon's
layout.

- **The wakeups are the driver's.** They come from threads that NVIDIA's Vulkan starts with the device (`[vkps]`, `[vkrt]` and one
  without a name); none of ours runs. OpenGL has none, but NVIDIA's EGL cannot present these windows, so
  `KURASHI_GPUI_BACKEND=gl` helps on Mesa only. The gate of 0 frames holds; the one of 0 wakeups does not on NVIDIA.
- **`blocking` is held at 1.6.2** in `Cargo.lock`: the idle threads of 1.7.0 wake twice a second for good.
- **Which Vulkan drivers are loaded** is said before the first window (`VK_LOADER_DRIVERS_SELECT`, from the cards the kernel
  has): every driver that is asked stays in memory, Mesa's software one with LLVM.
- **Freed memory goes back** 4 s after the start and after the last card closed (`malloc_trim`).
- **Size**: one link-time pass over everything, and `opt-level = "s"` for the crates that draw nothing (D-Bus, accessibility,
  regular expressions, rare picture formats). It costs a release build of 6 to 7 minutes in the place of 2.
- What is left of the memory is mostly the driver's; ours is about 15 MB, half of it the daemon's documents as JSON.
