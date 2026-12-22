Two crates of gpui 0.3.0 as crates.io has them (Apache-2.0, see each `LICENSE-APACHE`), each with a change marked
`kurashi:` in its source. `kurashi.patch` is the whole difference, for the next version of gpui: unpack it, apply, copy.

| Crate | Change | Why |
| --- | --- | --- |
| `gpui_platform_linux` | `ext-session-lock-v1`: a layer-shell window opened with the namespace `ext-session-lock-v1` is a lock surface of its output; `session_lock::unlock()` ends the lock, `held()` says whether it is held | gpui has no session lock, and a surface of another connection cannot be given to its renderer. A layer surface with an exclusive keyboard is no lock: the compositor shows the session again when the shell dies |
| `gpui_renderer_wgpu` | A variable font is drawn at the weight asked for, and its advances are measured there | cosmic-text's font database knows such a font by its default instance: Noto Sans CJK (variable) came out thin beside Inter, whatever weight was asked for |
| `gpui_renderer_wgpu` | Fonts come from fontconfig (`src/system_fonts.rs`, opened with dlopen): the database holds the families asked for, and those a character without a glyph brings in. Without fontconfig the folders are read as before, those of `XDG_DATA_DIRS` too | fontdb opens every font file at start and cosmic-text every face again for each new weight or family (5915 opens on a machine with 4000 faces, 2 to 4 s; now 28). A text font that a symbol brought in also drew emoji as outlines: they go to the emoji font. It also misses a Nix profile's fonts: the look's own font (Inter) was not found and another took its place |
| `gpui_renderer_wgpu` | The pipelines are made once for a device, not for each window; a window's instance buffer starts at 256 KiB, not 2 MiB | two shaders and nine pipelines were compiled whenever a window opened: with the fonts above, a panel took 70 ms to its first frame and takes 19 |
| `gpui_renderer_wgpu` | Vulkan is asked alone first; OpenGL and software drawing only when it has no GPU (`KURASHI_GPUI_BACKEND=gl` asks OpenGL first) | every backend that is asked stays loaded, with Mesa and LLVM behind it |
| `gpui_renderer_wgpu` | `outline(font, glyph, em)` gives a glyph's drawing as path commands | the showcase's wall of type draws each letter from a few fixed sizes and only places and scales it; gpui rasterises a glyph for every size it is asked for, and has no way to its outline |
| `gpui_platform_linux` | Two to four worker threads, not one for each core | a shell has little for them to do, and each has a stack and a heap of its own |
| `gpui_platform_linux` | Surfaces that only take presses (`layer_shell::BLANK`, by namespace) have a buffer of 24×24 pixels, stretched by the viewport | an empty one over the whole output, for the desktop's right click, would keep two or three full-screen images |
| `gpui_platform_linux` | The pointer leaves to a place outside before the window is told that it left | the next frame hovered what had been under it |

None changes what gpui already offers. Without the lock `src/lock.rs` does not build; without the others CJK text is thin and the
shell starts and opens slowly. All are worth offering upstream.
