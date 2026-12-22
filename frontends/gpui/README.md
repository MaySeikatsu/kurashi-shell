# kurashi-gpui

Kurashi's shell in [GPUI](https://github.com/zed-industries/gpui): a thin view over the documents of `kurashid`. It holds
no state of its own; what it draws comes over the socket, what is pressed goes back as an action.

```sh
nix develop                      # Rust 1.100 and the libraries
cargo run                        # against the daemon at $KURASHI_SOCKET
cargo run -- --kit               # every control on one surface
cargo nextest run
nix build                        # the packaged binary
./test.sh                        # the suite: nested niri, every surface opens, closes and rests at 0 frames
```

`KURASHI_SHOWCASE=<folder>/showcase` turns the showcase on, *Katsuji*: the shell as set type, with the launcher as a wall of it.
Unset, nothing of it runs. `KURASHI_GPUI_SHOWCASE=1` does the same in the sandbox and the suite.

- `PARITY.md`: every surface, card and mod part of the main shell, and how far it is here
- `NOTES.md`: what gpui offers a shell and what had to be made
- `showcase/README.md`: what the showcase is, how the wall works, its numbers, and why only here
- `tools/sandbox.sh`: this frontend in the shell's invisible niri sandbox

The folder needs three things beside it: `../shared/kurashi-client` (the daemon's client) and `../shared/kurashi-polkit` (a
polkit agent), neither with a toolkit in it, and for the suite the daemon's binaries (`KURASHI_BIN_DIR`) and the shell's
`tools/bench`.
