# kurashi-iced

Kurashi's shell on [iced](https://github.com/iced-rs/iced): a thin view over the documents of `kurashid`. It holds no
state of its own; what it draws comes over the socket, what is pressed goes back as an action.

```sh
nix develop                      # Rust 1.100 and the libraries
cargo run                        # against the daemon at $KURASHI_SOCKET
cargo run -- --kit               # every control on one surface
cargo nextest run --workspace
nix build                        # the packaged binary
./test.sh                        # the suite: nested niri, every surface opens, closes and rests at 0 frames
```

Two crates:

- `el/` — boxes over iced: entities, elements with a style, layout by [taffy](https://github.com/DioxusLabs/taffy), focus, input,
  layer windows and the session lock. One widget of its own fills an iced window and draws the whole tree through iced's
  renderer. It knows nothing of Kurashi. iced's own widgets and its layout are not used; `NOTES.md` says why.
- `src/` — the shell on top of it. Its views are the GPUI frontend's (`../gpui`), because `el` has the same grammar.

On a machine where memory counts more than smooth motion, `ICED_BACKEND=tiny-skia` draws without the graphics card
(`NOTES.md` has the numbers of both).

Beside them:

- `PARITY.md`: every surface, card and mod part of the main shell, and how far it is here
- `NOTES.md`: what iced offers a shell, what had to be made, what it costs
- `vendor/`: two crates with one change each, and why
- `tools/sandbox.sh`: this frontend in the shell's invisible niri sandbox

The folder needs three things beside it: `../shared/kurashi-client` (the daemon's client) and `../shared/kurashi-polkit` (a
polkit agent), neither with a toolkit in it, and for the suite the daemon's binaries (`KURASHI_BIN_DIR`) and the shell's
`tools/bench`.

## The showcase

`KURASHI_SHOWCASE=<the folder showcase/>` turns on Suminagashi, ink that floats on every sheet (`showcase/README.md`);
`bash tools/preview.sh iced showcase` opens it in a window. Without it the frontend is as described here.
