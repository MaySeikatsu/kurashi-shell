# W121 — a showcase for each frontend (I702; brief `docs/ux/showcases.md`)

Read the brief whole: concept, rules and definition of done are there. One card per frontend, done by the agent that built that frontend, on the same
branch and in the same worktree, **after** its W120 card is finished and committed. At most four agents run at once.

| Card | Branch | Owned paths | Order |
|---|---|---|---|
| W121.1 Katsuji | `exp/frontend-gpui` | `frontends/gpui/`, `docs/media/gpui/showcase/` | when a place is free |
| W121.2 Mizukagami | `exp/frontend-qs-rs` | `frontends/qs-rs/`, `docs/media/qs-rs/showcase/` | after W120.2 |
| W121.3 Shio | `exp/frontend-pleamar` | `frontends/pleamar/`, `docs/media/pleamar/showcase/` | when a place is free |
| W121.4 Suminagashi | `exp/frontend-iced` | `frontends/iced/`, `docs/media/iced/showcase/` | after W120.4 |
| W121.5 Shinbun | `exp/frontend-slint` | `frontends/slint/`, `docs/media/slint/showcase/` | after W120.5 |

**Frozen.** The protocol, the look and palette formats, the main `frontend/` (qs-rs: its showcase is QML in its own folder, laid over the shell without editing `frontend/`; if that
needs a hook in the main frontend, ask for it). What is missing goes to `docs/CONTRACT-CHANGE.md`.
**Order of work.** The signature first, as small as it can be and still be judged; two stills and its frame times; look at them with the brief beside. Then the look on every surface, then polish.
If the toolkit cannot carry the concept, say what was tried and what the evidence is, and build the nearest thing it does better than the others.
**Builds.** Through `heavy.sh`, many changes to one build; one release build and one bench at the end.
**Acceptance.** The brief's definition of done, and the numbers it asks for in the showcase's README.
**Report.** Under 25 lines: what stands, the numbers, what was given up and why, contract wishes, shots to look at first.
