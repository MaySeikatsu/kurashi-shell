//! API keys: the shared key store (`kurashi_mod_kit::secret`, K153), and this mod's words for its errors.

pub use kurashi_mod_kit::secret::*;

/// The i18n key that says why a provider has no key.
pub fn reason(e: &KeyError) -> &'static str {
    match e {
        KeyError::Missing => "mod-ai.error.no_key",
        KeyError::NoSecretTool => "mod-ai.error.no_secret_tool",
        KeyError::SecretTool(_) => "mod-ai.error.secret_tool",
        KeyError::BadAttributes => "mod-ai.error.secret_attributes",
    }
}
