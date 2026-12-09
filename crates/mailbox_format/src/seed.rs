//! The exact plaintext of a sealed message, and the seed a seeded seal
//! takes its ephemeral key from.

use std::{fmt, str::FromStr};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::{MAX_SEALED_BYTES, crypto::SEAL_OVERHEAD};

/// 32 random bytes from which a seeded seal takes its HPKE ephemeral key.
/// Text form: base64url without padding. Whoever holds it, the plaintext and
/// the receiver's mailbox public key can rebuild the sealed bytes, and can
/// read that one message. It reveals nothing about the mailbox key.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct SealSeed([u8; 32]);

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SealSeedParseError {
    #[error("a seal seed is base64url text")]
    NotBase64,
    #[error("a seal seed is 32 bytes, not {0}")]
    WrongLength(usize),
}

impl SealSeed {
    /// Crate-private on purpose: one seed for two plaintexts to one key gives
    /// one AES-GCM key and nonce twice. Only `seal_seeded` draws a seed.
    pub(crate) fn random() -> Result<Self, getrandom::Error> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes)?;
        Ok(Self(bytes))
    }

    #[must_use]
    pub(crate) fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    #[cfg(test)]
    pub(crate) fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}

// The seed opens one message, so a log line must not show it.
impl fmt::Debug for SealSeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SealSeed(..)")
    }
}

impl From<SealSeed> for String {
    fn from(seed: SealSeed) -> Self {
        URL_SAFE_NO_PAD.encode(seed.0)
    }
}

impl TryFrom<String> for SealSeed {
    type Error = SealSeedParseError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let bytes = URL_SAFE_NO_PAD.decode(text).map_err(|_| SealSeedParseError::NotBase64)?;
        let seed = <[u8; 32]>::try_from(bytes.as_slice())
            .map_err(|_| SealSeedParseError::WrongLength(bytes.len()))?;
        Ok(Self(seed))
    }
}

impl FromStr for SealSeed {
    type Err = SealSeedParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::try_from(text.to_string())
    }
}

/// The HKDF `info` of the seeded random source. A new string gives
/// unrelated bytes.
const SEAL_SEED_INFO: &[u8] = b"syneroym-mailbox-seal-seed-v1";

/// A random source whose output is HKDF-SHA256 of the seed, in 32-byte
/// blocks: block i is `Expand(PRK, SEAL_SEED_INFO || i as u64 big-endian,
/// 32)`, with `PRK = Extract(salt = none, ikm = seed)`.
pub(crate) struct SeedRng {
    hkdf: Hkdf<Sha256>,
    block: [u8; 32],
    /// 32 means "the block is spent".
    used: usize,
    counter: u64,
}

impl SeedRng {
    pub(crate) fn new(seed: &SealSeed) -> Self {
        Self {
            hkdf: Hkdf::<Sha256>::new(None, seed.as_bytes()),
            block: [0u8; 32],
            used: 32,
            counter: 0,
        }
    }

    pub(crate) fn fill(&mut self, dst: &mut [u8]) {
        let mut written = 0;
        while written < dst.len() {
            if self.used == self.block.len() {
                self.block = self.expand_block(self.counter);
                self.counter = self.counter.wrapping_add(1);
                self.used = 0;
            }
            let take = (self.block.len() - self.used).min(dst.len() - written);
            dst[written..written + take].copy_from_slice(&self.block[self.used..self.used + take]);
            self.used += take;
            written += take;
        }
    }

    #[expect(
        clippy::expect_used,
        reason = "32 bytes is below HKDF-SHA256's 8160-byte output limit"
    )]
    fn expand_block(&self, counter: u64) -> [u8; 32] {
        let mut info = Vec::with_capacity(SEAL_SEED_INFO.len() + 8);
        info.extend_from_slice(SEAL_SEED_INFO);
        info.extend_from_slice(&counter.to_be_bytes());
        let mut block = [0u8; 32];
        self.hkdf.expand(&info, &mut block).expect("32 bytes is a valid HKDF-SHA256 output length");
        block
    }
}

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
    /// The plaintext just built from a message whose sealed size was already
    /// checked.
    pub(crate) fn from_built(bytes: Vec<u8>) -> Self {
        debug_assert!(bytes.len() <= MAX_PLAINTEXT_BYTES);
        Self(bytes)
    }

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
