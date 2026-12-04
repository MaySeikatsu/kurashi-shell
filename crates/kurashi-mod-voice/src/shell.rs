//! The shell as the voice mod reaches it: the documents and actions its manifest `uses` (the AI's, the terminal's,
//! the launcher's, the window list, the microphone's state) through `ModCtx::follow` / `ModCtx::calls`, and every
//! other action a spoken command names through the reach (K175: `automate`; the daemon refuses the `never` class, the
//! mod asks before the `ask` class). Behind a trait, so the behaviour tests answer for the shell.

use std::collections::BTreeMap;

use kurashi_mod_api::{ActionError, BoxFuture, Call, Follow, Reach, ReachClass, Reachable};
use serde_json::Value;
use tokio::sync::watch;

pub trait Shell: Send + Sync + 'static {
    fn follow(&self, doc: &str) -> watch::Receiver<Value>;
    fn call(&self, action: &str, args: Value) -> BoxFuture<Result<Option<Value>, ActionError>>;
    fn catalogue(&self) -> Vec<Reachable>;
}

/// What a fixed use of the manifest answers, else the reach.
pub struct CtxShell {
    pub follows: BTreeMap<String, Follow>,
    pub calls: BTreeMap<String, Call>,
    pub reach: Reach,
}

impl Shell for CtxShell {
    fn follow(&self, doc: &str) -> watch::Receiver<Value> {
        match self.follows.get(doc) {
            Some(f) => f.watch(),
            None => self.reach.follow(doc),
        }
    }

    fn call(&self, action: &str, args: Value) -> BoxFuture<Result<Option<Value>, ActionError>> {
        match self.calls.get(action) {
            Some(c) => {
                let c = c.clone();
                Box::pin(async move { c.call(args).await })
            }
            None => {
                let (r, a) = (self.reach.clone(), action.to_string());
                Box::pin(async move { r.call(&a, args).await })
            }
        }
    }

    fn catalogue(&self) -> Vec<Reachable> {
        self.reach.catalogue()
    }
}

/// The class of `action` now, or `None` while it is not registered (its mod is off).
pub fn class_of(catalogue: &[Reachable], action: &str) -> Option<ReachClass> {
    catalogue.iter().find(|r| r.id == action).map(|r| r.class)
}
