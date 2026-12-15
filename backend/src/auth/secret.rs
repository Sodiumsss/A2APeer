use rand::{Rng, distributions::Alphanumeric, rngs::OsRng};
use sha2::{Digest, Sha256};

use crate::domain::token::TokenKind;

const SECRET_LEN: usize = 40;
const DISPLAY_PREFIX_LEN: usize = 12;

/// A freshly minted bearer token.
pub struct Secret {
    pub plaintext: String,
    pub hash: String,
    /// Non-secret prefix shown in listings so people can tell tokens apart.
    pub display_prefix: String,
}

pub fn generate(kind: TokenKind) -> Secret {
    let random: String = OsRng
        .sample_iter(&Alphanumeric)
        .take(SECRET_LEN)
        .map(char::from)
        .collect();
    let plaintext = format!("{}{random}", kind.prefix());
    Secret {
        hash: hash_token(&plaintext),
        display_prefix: plaintext[..DISPLAY_PREFIX_LEN].to_string(),
        plaintext,
    }
}

/// Tokens are high-entropy random strings, so a plain SHA-256 is sufficient
/// (and lets us look them up by hash).
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_prefixed_and_hashed() {
        let s = generate(TokenKind::Agent);
        assert!(s.plaintext.starts_with("a2a_"));
        assert_eq!(s.plaintext.len(), 4 + SECRET_LEN);
        assert_eq!(s.hash, hash_token(&s.plaintext));
        assert!(s.plaintext.starts_with(&s.display_prefix));
        assert_ne!(generate(TokenKind::Agent).plaintext, s.plaintext);
    }
}
