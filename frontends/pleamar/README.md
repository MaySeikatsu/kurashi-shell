# kurashi-pleamar

Kurashi's shell in [pleamar](https://github.com/k4ditano/pleamar)'s scene language: a thin view over the documents of
`kurashid`. The scene (`scene/*.plm`) says what can be drawn, its logic (`scene/**/*.luau`) lays the documents out in it,
and one small program, the bridge, stands between the logic and the daemon's socket.

```sh
nix build                        # the packaged frontend with its patched pleamar and the icon font
nix build .#pleamar              # pleamar alone: the pinned commit, our patches, in the build sandbox
nix develop -c cargo nextest run --manifest-path bridge/Cargo.toml
kurashi-pleamar                  # the shell, against the daemon at $KURASHI_SOCKET
kurashi-pleamar settings [page]  # Settings, a process of its own
kurashi-pleamar check            # compiles the scenes, without a screen
KURASHI_SHOWCASE=$PWD/showcase kurashi-pleamar   # Shio, the showcase
./test.sh                        # the suite: nested niri, every surface opens, closes and rests at 0 frames
```

- `PARITY.md`: every surface, card and mod part of the main shell, and how far it is here
- `NOTES.md`: what pleamar offers a shell, what the bridge costs, and why it is patched
- `BENCH.md`: numbers against the main frontend
- `showcase/`: Shio, what only this toolkit gives: a bar of water, and cards that are drops of it
- `tools/sandbox.sh`: this frontend in the shell's invisible niri sandbox

**pleamar is outside code** (`docs/tasks/W120-frontends.md`, "The outside code, reviewed"). It is built from one pinned
commit, never with its installer; another commit is reviewed before the pin moves. The bridge gives it a home of its own
under `$XDG_STATE_HOME/kurashi/pleamar`, so nothing it writes reaches the user's files, and the build cannot write its
agent skills at all.

The folder needs three things beside it: `../shared/kurashi-client` (the daemon's client) and `../shared/kurashi-polkit` (a
polkit agent), neither with a toolkit in it, and for the suite the daemon's binaries (`KURASHI_BIN_DIR`) and the shell's
`tools/bench`.
