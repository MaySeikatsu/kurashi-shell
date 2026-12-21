# W115 — the mobile shell: the plan

**Model:** opus · **Branch:** `exp/mobile` (experimental, merged to the main shell later) · **Row:** I695
**Status:** delivered: [docs/ux/mobile.md](../ux/mobile.md), [docs/ux/mobile-build.md](../ux/mobile-build.md); W116 builds from them
**Goal (the user, session 39):** "build a optimised version of kurashi shell for mobile devices (i'm planning to use it on an
ayn thor with linux, but other devices should work as well) … dual screen support on ayn thor would be nice, with single
screen option by default on other devices". This card plans it carefully; W116 (another agent) builds it from this plan alone.

**Deliver**
1. `docs/ux/mobile.md` — the UX brief (CLAUDE.md "UX bar"): how others do it (Phosh, Plasma Mobile, GNOME Shell mobile, Lomiri,
   SailfishOS, Android on dual-screen handhelds, iOS; launchers made for gamepads: ES-DE, Daijisho, Steam Deck's gamescope UI),
   the devices, the surfaces with ASCII layouts at their real sizes, gestures, the gamepad's and the keyboard's paths, every
   state (empty, loading, error, offline, locked), rotation, notches and rounded corners, a11y, motion, budgets (a battery
   device: idle = 0 frames, memory), the definition of done.
2. `docs/ux/mobile-build.md` — the build plan: folder and process layout, which shared files are used and how, documents and
   actions of `kurashid` each surface reads and sends, the config it needs, the order of work in stages that each stand
   on their own (stage 1 must already be a usable phone shell), the test device setups for the sandbox, the list of
   screenshots to take, what is left for later. Concrete: names of files, documents, actions, tokens; sizes in px.

**Settle with sources, not from memory:** the AYN Thor's two panels (size, resolution, refresh, density, orientation), its
controls, and the state of Linux on it; which compositor there (niri first; what niri does with touch, gestures, two outputs,
an on-screen keyboard through text-input/input-method and virtual-keyboard, output rotation); existing on-screen keyboards.

**Decided already**
- The same daemon and logic: a thin view on `kurashid` (rules 1 and 2). No fork of the backend.
- A folder of its own, `frontends/mobile/`, that could move to its own repository one day (I696): what it takes from
  `frontend/` (core, components, shaders) goes through one named place, and the plan says what would have to be split out.
- Quickshell/QML. Tokens, decor and profiles as everywhere: it looks like Kurashi in every look, no renderer branches on names.
- One screen is the default. Two screens are a layout the shell takes when the device has them, never a device name in code:
  outputs get roles from what the daemon reports or the user's config.
- Touch first (targets ≥ 44 px at the device's scale), a gamepad and a keyboard reach everything.
- Contracts are frozen: what the daemon lacks is listed as a request in the build plan, with what the view does until then.

**Owned paths:** the two documents, this card. No code. **Report:** the plan's five most important choices with the reason,
the open questions for the user (at most five, each with the default W116 takes), the requests to the daemon.
