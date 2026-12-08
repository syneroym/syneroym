//! The exact plaintext of a sealed message, and the seed a seeded seal
//! takes its ephemeral key from.

use std::{fmt, str::FromStr};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};

use crate::{MAX_SEALED_BYTES, crypto::SEAL_OVERHEAD};

/// The exact plaintext of a sealed message (the sender's signed JSON).
/// Text form: base64url without padding. At most
/// [`MAX_SEALED_BYTES`] minus the HPKE overhead bytes; a longer text is
/// refused before it is decoded.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Plaintext(Vec<u8>);

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PlaintextParseError {
    #[error("a plaintext is base64url text")]
    NotBase64,
    #[error("the plaintext is {bytes} bytes, over the {max}-byte maximum")]
    TooLarge { bytes: usize, max: usize },
}

/// The largest plaintext a sealed message can carry.
pub(crate) const MAX_PLAINTEXT_BYTES: usize = MAX_SEALED_BYTES - SEAL_OVERHEAD;

impl Plaintext {
    /// The bytes, checked against the largest a sealed message can carry.
    pub(crate) fn from_bytes(bytes: Vec<u8>) -> Result<Self, PlaintextParseError> {
        if bytes.len() > MAX_PLAINTEXT_BYTES {
            return Err(PlaintextParseError::TooLarge {
                bytes: bytes.len(),
                max: MAX_PLAINTEXT_BYTES,
            });
        }
        Ok(Self(bytes))
    }

    #[must_use]
    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

// The plaintext may carry a secret message, but a log line with it helps
// nobody.
impl fmt::Debug for Plaintext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Plaintext({} bytes)", self.0.len())
    }
}

impl From<Plaintext> for String {
    fn from(plaintext: Plaintext) -> Self {
        URL_SAFE_NO_PAD.encode(plaintext.0)
    }
}

impl TryFrom<String> for Plaintext {
    type Error = PlaintextParseError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        // Base64url text is about 4/3 of the bytes it holds. Refusing a long
        // text first means a huge body is never decoded.
        let max_text = MAX_PLAINTEXT_BYTES.div_ceil(3) * 4;
        if text.len() > max_text {
            return Err(PlaintextParseError::TooLarge {
                bytes: text.len() / 4 * 3,
                max: MAX_PLAINTEXT_BYTES,
            });
        }
        let bytes = URL_SAFE_NO_PAD.decode(text).map_err(|_| PlaintextParseError::NotBase64)?;
        Self::from_bytes(bytes)
    }
}

impl FromStr for Plaintext {
    type Err = PlaintextParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::try_from(text.to_string())
    }
}

#[cfg(test)]
mod tests;
