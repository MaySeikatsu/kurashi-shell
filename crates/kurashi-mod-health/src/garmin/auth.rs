//! The Personal API's access token (K168; Garmin's FAQ and its Python client `auth.py`): `POST` the key as
//! `Authorization: ApiKey <key>` with no body, and the answer is the token itself, a JWT whose `exp` says when it runs
//! out (24 h, or the key's own end if sooner). There is no refresh token: the exchange is repeated. The token stays in
//! memory, never on disk; it is reused while more than an hour is left, as Garmin's client does.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use kurashi_mod_kit::secret::ApiKey;

/// The exchange's path, under the API's base URL.
pub const TOKEN_PATH: &str = "/personalapitoken-service/personal-api/personal-api-key/token";

/// A token is exchanged again when less than this is left (ms).
pub const REFRESH_WINDOW_MS: i64 = 60 * 60 * 1000;

#[derive(Clone, Debug)]
pub struct Token {
    pub bearer: ApiKey,
    /// When the token runs out (epoch ms).
    pub expires_ms: i64,
}

impl Token {
    /// From the exchange's answer: the JWT, trimmed. `None` when it is not a JWT with an `exp` (the answer changed).
    pub fn parse(body: &str) -> Option<Self> {
        let jwt = body.trim().trim_matches('"');
        let exp = exp_of(jwt)?;
        Some(Self {
            bearer: ApiKey::new(jwt.to_string()),
            expires_ms: (exp * 1000.0) as i64,
        })
    }

    pub fn fresh(&self, now_ms: i64) -> bool {
        self.expires_ms - now_ms > REFRESH_WINDOW_MS
    }
}

/// The `exp` claim (epoch seconds) of a JWT, read without checking its signature: the shell only needs to know when to
/// ask again, and Garmin checks the token.
fn exp_of(jwt: &str) -> Option<f64> {
    let mut parts = jwt.split('.');
    let (_head, payload, _sig) = (parts.next()?, parts.next()?, parts.next()?);
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    let claims: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    claims.get("exp")?.as_f64()
}

#[cfg(test)]
pub(crate) fn test_jwt(exp_s: i64) -> String {
    let enc = |v: &str| URL_SAFE_NO_PAD.encode(v.as_bytes());
    format!(
        "{}.{}.c2lnbmF0dXJl",
        enc(r#"{"alg":"RS256","typ":"JWT"}"#),
        enc(&format!(r#"{{"sub":"test","exp":{exp_s}}}"#))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_a_jwt_whose_exp_says_when() {
        let t = Token::parse(&format!("{}\n", test_jwt(1_800_000_000))).unwrap();
        assert_eq!(t.expires_ms, 1_800_000_000_000);
        assert!(t.fresh(1_800_000_000_000 - REFRESH_WINDOW_MS - 1));
        assert!(!t.fresh(1_800_000_000_000 - REFRESH_WINDOW_MS + 1));
        assert!(Token::parse("not a token").is_none());
        assert!(Token::parse("a.b.c").is_none());
        assert_eq!(format!("{:?}", t.bearer), "ApiKey(***)");
    }
}
