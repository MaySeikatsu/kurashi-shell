# kurashi-polkit

The polkit authentication agent for frontends whose toolkit brings none (Quickshell has `PolkitAgent`; gpui, iced and Slint
have nothing). It registers with polkitd for the login session, runs polkit's own helper, which asks PAM, and hands the
frontend what to show. It draws nothing and knows no toolkit:

```rust
let agent = Agent::start(locale, move |event| tx.send(event))?;   // called on the agent's threads
agent.answer(secret);  agent.choose(1);  agent.cancel();
```

- The helper is polkit's: the socket `/run/polkit/agent-helper.socket` (polkit 127), else the setuid
  `polkit-agent-helper-1`. The protocol is that of `polkitagentsession.c`
  (<https://github.com/polkit-org/polkit/blob/main/src/polkitagent/polkitagentsession.c>).
- Requests are answered one after the other. A wrong password asks again with the same cookie.
- `KURASHI_POLKIT_AGENT` is the frontend's business, as it is in the main shell: in a test sandbox no agent is registered.
- CONTRACT-CHANGE #899 proposes that kurashid holds the agent instead; then this crate goes.

`cargo nextest run` tests the helper's protocol against a socket of its own, and the whole agent against a stand-in for
polkitd on a private bus where `dbus-daemon` is there.
