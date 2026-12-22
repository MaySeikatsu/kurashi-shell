# Kurashi on qs-rs

[qs-rs](https://github.com/snowarch/qs-rs) is Quickshell's QML host rewritten in Rust (LGPL-3.0-only, Qt 6 underneath).
This is not a second frontend: `frontend/`, `settings/`, `greeter/` and the mods' QML run on it as they are. What is here
is the fit: the host's build, the patches it needs for our QML, a launcher, and the tools that compare it with Quickshell.

| File | What it is |
|---|---|
| `flake.nix`, `package.nix` | qs-rs from the pinned, reviewed commit (473a412, v0.1.21; docs/tasks/W120-frontends.md), fetched and built by nix |
| `host.nix` | its `bin/` as the shell looks it up: `qs`, `qs-webengine`, `qs-terminal` |
| `patches/` | what our QML uses and qs-rs lacks; each file starts with its reason |
| `launch.sh` | the shell, Settings, the greeter, a mod's host, or the daemon, on it |
| `tools/parity.py` | the Quickshell API our QML uses against qs-rs's (`PARITY.md`) |
| `tools/shots.sh` | every surface once on nested niri (`docs/media/qs-rs/`) |
| `tools/bench.sh` | both hosts through `tools/bench`, interleaved; `AB=1` its optimisations one by one, `SOAK=<min>` memory over use |
| `BENCH.md` | both hosts measured, and which of its optimisations our Quickshell should take |
| `NOTES.md` | what fitting it taught: what our QML relies on, the render loop, live window pictures |
| `showcase/` | Mizukagami, the look made for it (its own README); on only with `KURASHI_SHOWCASE` |
| `tools/qs.sh`, `tools/overlay.sh` | `qs` itself: with `KURASHI_SHOWCASE` set, the shell plus the showcase's files; unset, qs-rs as it is |
| `tools/pipewire.sh`, `tools/niri-nested/` | test tools: a PipeWire for a sandbox, and a nested niri that casts windows (`nix build .#niri-nested`) |

## Use
```sh
cd frontends/qs-rs && nix build .#host          # the host alone (a first build takes several minutes)
frontends/qs-rs/launch.sh daemon                # kurashid; what it starts (Settings, the mods' hosts) is qs-rs
frontends/qs-rs/launch.sh                       # the shell
eval "$(frontends/qs-rs/launch.sh env)"         # then: just suites dock, niri-sandbox.sh start …
```
**One variable picks the host.** `KURASHI_HOST_BIN=<dir with qs, qs-webengine, qs-terminal>` puts that directory first on the
PATH in every sandbox (`tools/bench/sandbox.sh`, `niri-sandbox.sh`, `frontend/test-lib.sh`); unset, the PATH's Quickshell
runs. An installed shell takes the package instead: `programs.kurashi.frontend.package` and
`services.kurashi.greeter.quickshellPackage`.

## Moving to a newer qs-rs
Its sources are read first (what reaches the network, starts processes or writes outside its own directories), then
`rev`, `hash` and `cargoHash` change in `package.nix`, the patches are applied again, and `tools/parity.py` and the suites
run. qs-rs uses Qt's private headers, so `flake.nix` pins the shell's own nixpkgs: the two move together.
