# The shell on qs-rs (W120.2)
The unchanged `frontend/`, `settings/`, `greeter/` and `mods/` on qs-rs 0.1.21 with this card's patches, 2026-12-22. Nested niri,
motion off, by `frontends/qs-rs/tools/shots.sh` (a run without `KURASHI_HOST_BIN` gives Quickshell's). The two hosts' pictures show
the same shell; how that was checked: `frontends/qs-rs/PARITY.md`. The look made for this host: `showcase/index.md`.

| File | Shows |
|---|---|
| `windows.webp`, `desktop.webp` | bar, dock, screen frame and desktop cards, with and without a window |
| `stage-clock.webp`, `quick-settings.webp`, `notification-centre.webp`, `session-menu.webp`, `appearance.webp` | the Stage's cards (the dark ground in the notification centre is the shell's own at this commit, the same on Quickshell) |
| `launcher.webp`, `sidebar.webp`, `toast.webp`, `osd.webp` | launcher (as it opens), left sidebar, a notification, the volume's display |
| `settings.webp` | Settings, its own process |
| `lock.webp` | the lock |
| `mod-*.webp` | the bundled mods' panels (`mod-webdock`: QtWebEngine in `qs-webengine`; `mod-terminal`: `qs-terminal`; health: made-up data; the process list of `mod-sysmon` made unreadable) |
| `greeter.webp`, `polkit.webp`, `desktop-edit.webp` | from the suites' own runs on this host (headless sway, fake greetd and polkit) |
