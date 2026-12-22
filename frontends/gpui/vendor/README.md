Two crates of gpui 0.3.0 as crates.io has them (Apache-2.0, see each `LICENSE-APACHE`), each with a change marked
`kurashi:` in its source. `kurashi.patch` is the whole difference, for the next version of gpui: unpack it, apply, copy.

| Crate | Change | Why |
| --- | --- | --- |
| `gpui_platform_linux` | `ext-session-lock-v1`: a layer-shell window opened with the namespace `ext-session-lock-v1` is a lock surface of its output; `session_lock::unlock()` ends the lock, `held()` says whether it is held | gpui has no session lock, and a surface of another connection cannot be given to its renderer. A layer surface with an exclusive keyboard is no lock: the compositor shows the session again when the shell dies |
| `gpui_renderer_wgpu` | A variable font is drawn at the weight asked for, and its advances are measured there | cosmic-text's font database knows such a font by its default instance: Noto Sans CJK (variable) came out thin beside Inter, whatever weight was asked for |
| `gpui_renderer_wgpu` | The fonts of `XDG_DATA_DIRS` are loaded too, each file once | fontdb reads only the folders that fontconfig's file names; a Nix profile's fonts are found by fontconfig through `XDG_DATA_DIRS`. Without it the look's own font (Inter) was missing and another took its place unsaid |

Neither changes what gpui already offers. Without the first `src/lock.rs` does not build; without the second CJK text is thin. Both are
worth offering upstream.
