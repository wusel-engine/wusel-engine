// SPDX-License-Identifier: GPL-3.0-or-later

//! The signature of the list (Ed25519), so that nobody between us and the
//! player can put maps on it.

use base64::prelude::{BASE64_STANDARD, Engine as _};
use ring::signature::{ED25519, UnparsedPublicKey};

/// A public key of the project.
pub type Key = [u8; 32];

pub fn key_from_text(text: &str) -> Option<Key> {
    BASE64_STANDARD.decode(text.trim()).ok()?.try_into().ok()
}

/// `signature`: as in the file, base64. One of the keys has to fit: there are
/// two while a new one takes over.
pub fn is_signed(data: &[u8], signature: &[u8], keys: &[Key]) -> bool {
    let Some(signature) = std::str::from_utf8(signature).ok().and_then(|s| BASE64_STANDARD.decode(s.trim()).ok()) else {
        return false;
    };
    keys.iter().any(|k| UnparsedPublicKey::new(&ED25519, k).verify(data, &signature).is_ok())
}
