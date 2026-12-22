# kurashi-slint

Kurashi's shell in [Slint](https://github.com/slint-ui/slint): a thin view over the documents of `kurashid`. It holds no
state of its own; what it draws comes over the socket, what is pressed goes back as an action.

```sh
nix develop                      # Rust and the libraries
cargo run                        # against the daemon at $KURASHI_SOCKET
cargo run -- --kit               # every control on one surface
cargo nextest run
nix build                        # the packaged binary
./test.sh                        # the suite: nested niri, every surface opens, closes and rests at 0 frames
```

- `PARITY.md`: every surface, card and mod part of the main shell, and how far it is here
- `NOTES.md`: what Slint offers a shell and what had to be made
- `tree/`: the `.slint` files and the levels of the view tree they become; a crate of its own, so that a change to a view
  does not compile them again
- `showcase/`: Shinbun, the shell as a newspaper on electronic paper, on with `KURASHI_SHOWCASE=<that folder>`; its README says
  what only this toolkit gives it
- `tools/sandbox.sh`: this frontend in the shell's invisible niri sandbox

The folder needs three things beside it: `../shared/kurashi-client` (the daemon's client) and `../shared/kurashi-polkit` (a
polkit agent), neither with a toolkit in it, and for the suite the daemon's binaries (`KURASHI_BIN_DIR`) and the shell's
`tools/bench`.

The sources are GPL-3.0-or-later. Slint is taken under its GPL-3.0-only option, so the binary is GPL-3.0-only.
