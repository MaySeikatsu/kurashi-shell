//! What a mod serves, the way the session-37 mods do it (I671): its actions, each a body that gets the mod's shared
//! state, the settings in effect at the call, the mod's uses and the arguments; and its documents, published only when
//! they changed.

use std::future::Future;
use std::sync::Arc;

use kurashi_mod_api::{ActionError, ModCtx, ModError, Publish, Settings};
use serde_json::Value;

/// An action's answer.
pub type Out = Result<Option<Value>, ActionError>;

/// Registers a mod's actions on `ctx`: every body gets the shared state `S`, the settings read into `C` when the action
/// is called (`read`, the mod's `Cfg::read`), the uses `U` and the arguments.
pub struct Actions<'a, S, U, C> {
    ctx: &'a mut ModCtx,
    shared: Arc<S>,
    uses: Arc<U>,
    read: fn(&Settings) -> C,
}

impl<'a, S, U, C> Actions<'a, S, U, C>
where
    S: Send + Sync + 'static,
    U: Send + Sync + 'static,
    C: 'static,
{
    pub fn new(
        ctx: &'a mut ModCtx,
        shared: &Arc<S>,
        uses: &Arc<U>,
        read: fn(&Settings) -> C,
    ) -> Self {
        Self {
            ctx,
            shared: shared.clone(),
            uses: uses.clone(),
            read,
        }
    }

    /// Action `id` with its [`label`].
    pub fn on<F, Fut>(&mut self, id: &str, f: F) -> Result<(), ModError>
    where
        F: Fn(Arc<S>, C, Arc<U>, Value) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Out> + Send + 'static,
    {
        self.on_as(id, &label(id), f)
    }

    /// Action `id` with the label `label` (an i18n key).
    pub fn on_as<F, Fut>(&mut self, id: &str, label: &str, f: F) -> Result<(), ModError>
    where
        F: Fn(Arc<S>, C, Arc<U>, Value) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Out> + Send + 'static,
    {
        let settings = self.ctx.settings().clone();
        let (s, u, read) = (self.shared.clone(), self.uses.clone(), self.read);
        self.ctx.action(id, label, move |args| {
            f(s.clone(), read(&settings), u.clone(), args)
        })
    }
}

/// The label action `<mod>.<rest>` has by default: `mod-<mod>.action.<rest>`, the rest's dots as `_`
/// (`anki.note.save` → `mod-anki.action.note_save`).
pub fn label(id: &str) -> String {
    let (module, rest) = id.split_once('.').unwrap_or((id, ""));
    format!("mod-{module}.action.{}", rest.replace('.', "_"))
}

/// Publishes `doc` when it differs from the last one published.
pub fn publish_new(publish: &Publish, last: &mut Value, doc: Value) {
    if *last != doc {
        *last = doc;
        publish(last.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_label_is_the_mods_action_key() {
        assert_eq!(label("anki.note.save"), "mod-anki.action.note_save");
        assert_eq!(
            label("automations.clear_log"),
            "mod-automations.action.clear_log"
        );
    }

    #[test]
    fn a_document_is_published_only_when_it_changed() {
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let into = seen.clone();
        let publish: Publish = Arc::new(move |v| into.lock().unwrap().push(v));
        let mut last = Value::Null;
        for v in [1, 1, 2, 2, 1] {
            publish_new(&publish, &mut last, Value::from(v));
        }
        assert_eq!(*seen.lock().unwrap(), [1, 2, 1].map(Value::from));
    }
}
