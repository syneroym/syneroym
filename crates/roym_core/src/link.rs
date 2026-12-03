//! The text form of a record link:
//! `roym:<owner-did>/<record-type>/<record-id>`.
//!
//! The text names no host and no address, so it stays valid when the owner
//! moves to another node. A client that resolves the link checks the answer's
//! signature, its issuer and its id, so a wrong address can only make the
//! check fail.

use std::fmt;

pub const MAX_LINK_LEN: usize = 256;
/// The record id of a person's one storefront.
pub const STOREFRONT_ID: &str = "main";
pub const LINK_TYPE_INTENT: &str = "intent";
pub const LINK_TYPE_STOREFRONT: &str = "storefront";

/// The longest a `did:key` part may be, after the `did:key:` prefix.
const MAX_DID_KEY_LEN: usize = 120;
const MAX_RECORD_TYPE_LEN: usize = 32;
const MAX_RECORD_ID_LEN: usize = 80;
const DID_PREFIX: &str = "did:key:";
const SCHEME: &str = "roym:";

/// One record link, parsed into its three parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordLink {
    pub owner_did: String,
    pub record_type: String,
    /// The stable id: an `intent_id`, or `main` for a storefront. It is not
    /// the id of one signed version (`Envelope::record_id`).
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error("a record link is at most {MAX_LINK_LEN} bytes")]
    TooLong,
    #[error("a record link starts with 'roym:'")]
    Scheme,
    #[error("a record link has three parts: a did:key, a record type and a record id")]
    Parts,
    #[error("'{0}' is not a did:key of letters and digits")]
    Did(String),
    #[error("'{0}' is not a record type of a-z, 0-9 and '-'")]
    RecordType(String),
    #[error("'{0}' is not a record id of a-z, 0-9, '-' and '_'")]
    RecordId(String),
}

impl LinkError {
    /// The word a client reads in `error.data.code`. The link grammar is one
    /// rule with one set of words in every build.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::TooLong => "too-long",
            Self::Scheme => "scheme",
            Self::Parts => "parts",
            Self::Did(_) => "did",
            Self::RecordType(_) => "record-type",
            Self::RecordId(_) => "record-id",
        }
    }
}

impl RecordLink {
    /// Parses the grammar above. The errors are checked in a fixed order, so
    /// every parser of this grammar answers the same word for one text.
    pub fn parse(text: &str) -> Result<Self, LinkError> {
        if text.len() > MAX_LINK_LEN {
            return Err(LinkError::TooLong);
        }
        let rest = text.strip_prefix(SCHEME).ok_or(LinkError::Scheme)?;
        // `rsplitn` keeps a DID with no `/` in its first part, so a plain
        // `did:key` is never mistaken for a separator.
        let parts: Vec<&str> = rest.rsplitn(3, '/').collect();
        let [id, record_type, owner_did] = parts.as_slice() else {
            return Err(LinkError::Parts);
        };
        check_did(owner_did)?;
        check_record_type(record_type)?;
        check_record_id(id)?;
        Ok(Self {
            owner_did: (*owner_did).to_string(),
            record_type: (*record_type).to_string(),
            id: (*id).to_string(),
        })
    }

    /// A link to one offering of `owner_did`.
    #[must_use]
    pub fn intent(owner_did: &str, intent_id: &str) -> Self {
        Self {
            owner_did: owner_did.to_string(),
            record_type: LINK_TYPE_INTENT.to_string(),
            id: intent_id.to_string(),
        }
    }

    /// A link to `owner_did`'s one storefront.
    #[must_use]
    pub fn storefront(owner_did: &str) -> Self {
        Self {
            owner_did: owner_did.to_string(),
            record_type: LINK_TYPE_STOREFRONT.to_string(),
            id: STOREFRONT_ID.to_string(),
        }
    }
}

fn check_did(part: &str) -> Result<(), LinkError> {
    let key = part.strip_prefix(DID_PREFIX).ok_or_else(|| LinkError::Did(part.to_string()))?;
    if key.is_empty()
        || key.len() > MAX_DID_KEY_LEN
        || !key.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Err(LinkError::Did(part.to_string()));
    }
    Ok(())
}

fn check_record_type(part: &str) -> Result<(), LinkError> {
    let shape = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    if part.is_empty() || part.len() > MAX_RECORD_TYPE_LEN || !part.bytes().all(shape) {
        return Err(LinkError::RecordType(part.to_string()));
    }
    Ok(())
}

/// Whether `id` is a record id of the link grammar: 1 to
/// [`MAX_RECORD_ID_LEN`] bytes of `a-z`, `0-9`, `-` and `_`.
#[must_use]
pub fn is_record_id(id: &str) -> bool {
    let shape = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_';
    !id.is_empty() && id.len() <= MAX_RECORD_ID_LEN && id.bytes().all(shape)
}

fn check_record_id(part: &str) -> Result<(), LinkError> {
    if !is_record_id(part) {
        return Err(LinkError::RecordId(part.to_string()));
    }
    Ok(())
}

impl fmt::Display for RecordLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{SCHEME}{}/{}/{}", self.owner_did, self.record_type, self.id)
    }
}

#[cfg(test)]
mod tests;
