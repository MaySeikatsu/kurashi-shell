# kurashi-client

What every Kurashi frontend needs from the daemon, without a toolkit (W120). It speaks IPC v1 (`docs/PROTOCOL.md`) and
depends on nothing of the shell's crates.

| Module | Gives |
|---|---|
| `client` | `Client`: the socket, the handshake, the retry (250 ms doubling to 4 s, only while not welcomed), one cell per document with its patches applied, `act` / `query` / `apply` / `intent` and their replies |
| `value` | `Look`: short reads of a document (`doc.text("a.b")`, `doc.num("volume")`, `doc.on("muted")`) |
| `theme` | `Tokens`: the theme document's tokens by type (colour, number, switch, text, list) |
| `motion` | `Curve` (`motion.curve.<role>`) and `Travel`, a value moved along one; it keeps its velocity through a new target |
| `layout` | `runtime.layout` typed: an output's bars, frame, dock, sidebars, island |
| `i18n` | `Strings`: `tr`, `fill` |

**Threads.** One thread reads the socket and blocks in `read`: a client at rest does not wake. Events reach the frontend
through the sink given to `Client::start`, called on that thread: hand them to the toolkit's own queue there.

**Events are not repeated.** A document that changed is told once; it is told again only after the frontend has read it
(`Client::doc`). A view that is not drawn does not read, so it costs nothing.

**Memory.** `Client::doc` hands out an `Arc`. Do not keep it over a frame: a patch applied while somebody holds the `Arc`
copies the document.

```sh
cargo nextest run        # fixtures (KURASHI_FIXTURES, default ../../../fixtures/ipc) and, where found, kurashi-mock
                         # (KURASHI_BIN_DIR, default the checkout's target/debug)
```
