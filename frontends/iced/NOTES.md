# What iced gives a shell

Found while building this frontend, with where to read it. Pinned with `=`: **iced's crates 0.14.0** (published 2025-12-07,
[iced-rs/iced](https://github.com/iced-rs/iced); wgpu 27, cosmic-text 0.15) and **iced_exwlshell 0.21.4** (2026-11-06,
[waycrate/exwlshelleventloop](https://github.com/waycrate/exwlshelleventloop)). Rust 1.100, from `flake.nix`.

## Which crate brings the layer shell and the lock

iced itself opens windows through winit only. Compared on 2026-12-22:

| | Layer shell | Session lock | Blur (`ext-background-effect-v1`) | iced it stands on | Verdict |
| --- | --- | --- | --- | --- | --- |
| [iced_exwlshell](https://crates.io/crates/iced_exwlshell) 0.21.4 | yes, many windows, place changed live | yes, in the same process and event loop | yes, regions per surface | 0.14.0 from crates.io | **taken** |
| [iced_layershell](https://crates.io/crates/iced_layershell) + [iced_sessionlock](https://crates.io/crates/iced_sessionlock) 0.19.1 | yes | a loop of its own: a second process, or the shell's windows go | yes, layer shell only | 0.14.0 | the same authors' older pair; the lock would need a second program |
| [pop-os/iced](https://github.com/pop-os/iced), the fork under [libcosmic](https://github.com/pop-os/libcosmic), at 0fd022e | yes, with popups and subsurfaces | yes | yes, rectangles per surface | itself, a fork of 0.14 on forks of winit, the clipboard and cosmic-text 0.19 | the richest (it has AccessKit and a shortcut inhibitor too), but no release: a commit of four forks to pin and to follow. The one to take if exwlshell stops |

BAKEOFF's part one marked iced down for four things. Today: blur is there; the lock is in the same process; the wakeups at
rest were the driver's threads and a timer in the probe, and with the software renderer there are none (below); screencopy
is still missing.

## What it offers, and what was made here

| Need | iced 0.14 | Here |
| --- | --- | --- |
| Layer shell, zone, margin, keyboard, input region | iced_exwlshell's actions | used; a changed place moves the window it has (GPUI needs a new one) |
| Outputs and hotplug | `ShellEvent`, outputs by name | used; one window per surface and output (`src/windows.rs`) |
| Rest at 0 frames | a window is drawn when a message asks for it; every message redraws every window | `redraw_scope(None)`: only a window whose view read a changed value draws. Measured: 0 commits at rest, 1 when the minute changes |
| Blur | a region of rectangles per surface | `src/blur.rs`: a rounded shape as rows of rectangles |
| A surface that only takes presses | an iced window: two or three images as large as the output | `el/src/catch.rs`: a surface of our own on a second connection, one see-through pixel stretched by the compositor. The desktop's right click costs no memory |
| Session lock | iced_exwlshell | used; unlocked only on the daemon's `locked: false` |
| Layout | row, column, container | `el` lays out with [taffy](https://github.com/DioxusLabs/taffy) 0.16 (flexbox), see Choices |
| State | one `update`, one `view`, the whole tree new each time | `el`: values as entities; a window that read one is drawn again when it changes |
| Springs, motion tokens | an easing `Animation` in iced_core | `src/motion.rs` over the client's `Travel`; a frame is asked for only while a value moves |
| Icon font with a fill axis | cosmic-text takes the weight only | `src/icons.rs`: `swash` shapes the ligature and gives an SVG |
| System fonts | [fontdb](https://github.com/RazrFalcon/fontdb) opens every font file at the start | `el/src/fonts.rs`: iced's font system starts empty, fontconfig is asked for a family when it is drawn first |
| Borders with alpha | the border is drawn over the ground and mixes with it | the ground is taken in by the border |
| Pictures | full size to the atlas, a coarse filter; an atlas of 2048×2048 for every window | scaled on the CPU to the size they are shown at (`el/src/picture.rs`); `vendor/iced_wgpu` starts the atlas at 512×512 |
| Pointer that comes into a window | `CursorEntered` without a place; a press before the first move went nowhere | the place is taken from the frame's cursor |
| Caps lock | not said | the key itself and the case of the letters that come tell it; the lock screen can warn only after one of them |
| Accessibility | none in 0.14 | `el/src/access.rs`: [AccessKit](https://accesskit.dev) per window. Nothing is gathered until something on the bus asks. Read, and a button pressed, over a private AT-SPI bus |
| Input method | `InputMethod` events | used by `src/field.rs` |
| Shortcut inhibitor, screencopy | none (the COSMIC fork has the first) | missing |
| Custom shaders | `iced_wgpu::primitive`: a pipeline of one's own gets the device and the queue before each frame, so compute passes work too, and draws in the window's pass | `el/src/ink.rs` uses it for the showcase (`showcase/README.md`); what the decor packs draw with a shader is marked in PARITY.md |
| Alpha in the software renderer | [softbuffer](https://github.com/rust-windowing/softbuffer) 0.4.8 gives the compositor pixels without alpha: every window is an opaque block | `vendor/softbuffer`: `Argb8888` in the place of `Xrgb8888`, the pixels were right already |

## Choices

- **iced's widgets and layout are not used.** A shell of nearly 60 files of views needs per-window redraws, focus across nested
  parts and styles from tokens, which each iced widget takes in its own way. One widget (`el`'s `Host`) fills a window and draws
  a tree of boxes. What stays iced's: the event loop, windows, renderer, text shaping, images, the clipboard, input methods.
- **`el` speaks GPUI's grammar** (`div().flex().bg(…)`), so the GPUI frontend's 25 000 lines of views came over with about 700
  lines changed. It is 6 400 lines and knows nothing of Kurashi. With it the views could be one crate for both.
- **The caret does not blink**: a blink is a wake twice a second.
- **Settings is a process of its own**, `kurashi-iced settings`, as in the main shell.
- **A mod is a row in a registry** (`src/mods.rs`), and a bar is laid out by one element (`src/fit.rs`): both as in GPUI's notes.
- **Tests of a locked session** go through `tools/relay.py`, which replaces one document between daemon and frontend. The real
  daemon would ask the machine's PAM.
- **`blocking` is held at 1.6.2** in `Cargo.lock`: the idle threads of 1.7.0 wake twice a second for good.
