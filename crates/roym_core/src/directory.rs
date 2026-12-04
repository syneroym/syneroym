//! Shared vocabulary for the SynOrg / Directory service's two halves: the
//! server half (a SynOrg's own settings, roster, publications and search)
//! and the client half (this person's list of directories, the fan-out,
//! and the merge). Every number here is an integer, because `settings` is
//! unsigned today and might not stay that way.

use serde::{Deserialize, Serialize};

use crate::{area::Area, intent, safety::PublicationLimits};

/// New `credentials`/`revocations`/`moderation_decisions`/
/// `held_memberships` bundle sections and `SourceRow::issuer_did` /
/// `SearchHit::membership`, none of which an older bundle carries. A
/// bundle exported before that change no longer deserializes, and
/// `import`'s own version gate must say so rather than accept it and fail
/// row by row. Version 5 renames the service-location and audience values
/// inside signed offerings, so a bundle with the old values is refused the
/// same way. Version 6 is the same offering change as catalog version 4, and
/// the index column `booking_mode` is now `extension`. Version 7 stores
/// `intent_id` in publication rows and moderation scopes. Version 8 stores
/// envelopes with the intent record's kind and in-return terms, and refuses a
/// want on import. Version 9 stores the shop name next to each publication, so
/// the search index finds an offering by its owner's shop name. Version 10
/// adds the browse columns and projection to index rows and stores offering
/// thumbnails.
pub const DIRECTORY_SCHEMA_VERSION: u32 = 10;
pub const MAX_SYNORG_NAME_LEN: usize = 128;
pub const MAX_RULES_LEN: usize = 8192;
pub const MAX_CONTACT_LEN: usize = 256;
pub const MAX_DISPUTE_PATH_LEN: usize = 2048;
pub const MAX_CATEGORIES: usize = 32;
pub const MAX_CATEGORY_LEN: usize = 64;
pub const MAX_AREAS: usize = 8;
/// A search query's own free-text field. Bounded because `directory.search`
/// is reachable by an anonymous stranger, and an unbounded string turns
/// into an unbounded `LIKE` bind parameter.
pub const MAX_QUERY_TEXT_LEN: usize = 256;
pub const MIN_RETENTION_SECS: u64 = 3600;
pub const MAX_RETENTION_SECS: u64 = 5 * 365 * 24 * 3600;

/// The **merged** page cap. Distinct from `MAX_HITS_PER_SOURCE` on
/// purpose: one constant serving as both was the ambiguity that let a
/// single source fill a page.
pub const MAX_SEARCH_RESULTS: u32 = 50;
/// What any one directory may contribute to a merged page, however many
/// validly signed recent offerings it holds.
pub const MAX_HITS_PER_SOURCE: u32 = 10;
/// What one directory may return for one query, before merging.
pub const MAX_HITS_PER_QUERY: u32 = 50;
/// Refused hits are carried and capped separately, so a directory serving
/// forgeries crowds nothing out.
pub const MAX_REFUSED_RESULTS: u32 = 20;
/// Directories one person may add, and therefore the maximum number of
/// calls one `directory.find` fan-out makes.
pub const MAX_SOURCES: usize = 8;
/// Verified hits stored per source in memory before merging. Matches the
/// per-source page cap `MAX_HITS_PER_SOURCE` (10) to keep signature
/// verification instruction fuel within WASM sandbox limits.
pub const MAX_STORED_PER_SOURCE: u32 = MAX_HITS_PER_SOURCE;
/// Per-source deadline for single directory operations (probe, publish,
/// and check-standing).
pub const DEFAULT_SOURCE_TIMEOUT_MS: u32 = 2_000;
/// Per-source deadline for each parallel source call `directory.find`
/// makes via `call-all`. Derived from the guest dispatch epoch, not chosen: the
/// dispatch traps after `dispatch_epoch_timeout_secs` of wall clock -- 5s by
/// default -- and that budget is spent while waiting on the calls. The
/// `waves * (FIND_SOURCE_TIMEOUT_MS + 250) + DISPATCH_HEADROOM_MS < epoch`
/// relationship is asserted host-side, against the real `AppSandboxRole`
/// default rather than a literal copied here.
pub const FIND_SOURCE_TIMEOUT_MS: u32 = 1_700;
/// Headroom the host-side assertion reserves for verifying a full page of
/// envelopes and writing the run rows.
pub const DISPATCH_HEADROOM_MS: u32 = 3_000;
/// A search run's rows are pruned once older than this. Runs are working
/// state, not a cache.
pub const RUN_RETENTION_SECS: u64 = 3_600;

/// A SynOrg's own statement about itself. Unsigned app state: the spec's
/// Records table has no settings row and no roster row. `directory` does
/// mount a signing certificate, but only to sign the three `membership`
/// record types, never `settings` itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SynOrgSettings {
    pub name: String,
    pub rules: String,
    #[serde(default)]
    pub area: Vec<Area>,
    #[serde(default)]
    pub categories: Vec<String>,
    pub support_contact: String,
    pub dispute_path: String,
    pub retention_secs: u64,
    #[serde(default)]
    pub publication_limits: PublicationLimits,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SynOrgSettingsError {
    #[error("name is empty or over {MAX_SYNORG_NAME_LEN} bytes")]
    NameShape,
    #[error("rules text is over {MAX_RULES_LEN} bytes")]
    RulesTooLong,
    #[error("support_contact is over {MAX_CONTACT_LEN} bytes")]
    ContactTooLong,
    #[error("dispute_path is over {MAX_DISPUTE_PATH_LEN} bytes")]
    DisputePathTooLong,
    #[error("more than {MAX_CATEGORIES} categories")]
    TooManyCategories,
    #[error("category '{0}' is not 1..={MAX_CATEGORY_LEN} chars of [a-z0-9-]")]
    CategoryShape(String),
    #[error("more than {MAX_AREAS} areas")]
    TooManyAreas,
    #[error("area: {0}")]
    Area(#[from] crate::area::AreaError),
    #[error("retention_secs must be between {MIN_RETENTION_SECS} and {MAX_RETENTION_SECS}")]
    RetentionOutOfBounds,
    #[error("publication_limits: {0}")]
    PublicationLimits(#[from] crate::safety::LimitsError),
}

impl SynOrgSettings {
    pub fn validate(&self) -> Result<(), SynOrgSettingsError> {
        if self.name.trim().is_empty() || self.name.len() > MAX_SYNORG_NAME_LEN {
            return Err(SynOrgSettingsError::NameShape);
        }
        if self.rules.len() > MAX_RULES_LEN {
            return Err(SynOrgSettingsError::RulesTooLong);
        }
        if self.support_contact.len() > MAX_CONTACT_LEN {
            return Err(SynOrgSettingsError::ContactTooLong);
        }
        if self.dispute_path.len() > MAX_DISPUTE_PATH_LEN {
            return Err(SynOrgSettingsError::DisputePathTooLong);
        }
        if self.categories.len() > MAX_CATEGORIES {
            return Err(SynOrgSettingsError::TooManyCategories);
        }
        for c in &self.categories {
            if !intent::valid_token(c, MAX_CATEGORY_LEN) {
                return Err(SynOrgSettingsError::CategoryShape(c.clone()));
            }
        }
        if self.area.len() > MAX_AREAS {
            return Err(SynOrgSettingsError::TooManyAreas);
        }
        for a in &self.area {
            a.validate()?;
        }
        if self.retention_secs < MIN_RETENTION_SECS || self.retention_secs > MAX_RETENTION_SECS {
            return Err(SynOrgSettingsError::RetentionOutOfBounds);
        }
        self.publication_limits.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub did: String,
    #[serde(default)]
    pub note: String,
    pub added_at_secs: u64,
}

/// One query. Every field optional; an empty query returns the newest
/// active publications, which is what a person landing on a directory
/// expects to see.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub area: Option<Area>,
    #[serde(default)]
    pub open_to: Option<intent::OpenTo>,
    /// An extension id, such as `scheduling`. Offerings with no extension
    /// cannot be asked for.
    #[serde(default)]
    pub extension: Option<String>,
    #[serde(default)]
    pub limit: Option<u32>,
}

/// One result, as a *directory* answers it. Carries no verification
/// verdict at all -- a directory's own answer is never a verified answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHit {
    pub intent_id: String,
    pub record_id: String,
    /// The bytes the offering owner signed. Never a projection.
    pub envelope: String,
    pub issued_at_secs: u64,
    /// This directory's own clock, its claim, never used for age.
    pub received_at_secs: u64,
    pub area_match: AreaMatch,
    /// The issuer's own signed statements about this offering's offering owner,
    /// exactly as the directory stores them. Never a verdict.
    #[serde(default)]
    pub membership: crate::membership::MembershipEvidence,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum AreaMatch {
    NotQueried,
    Geometric { area_index: u32 },
    Named { label: String },
    NoAreaStated,
}

/// Why one source contributed nothing. `NotStarted` is the node's own
/// refusal to begin the call -- e.g. a refusal from `call-all` batch
/// admission or node concurrency limits -- and is deliberately not folded
/// into `TimedOut`: one says this installation was busy, the other says that
/// directory did not answer, and only the second is the directory's fault.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SourceError {
    NotFound,
    TimedOut,
    NotStarted,
    Refused { code: i64, message: String },
    Unreadable { reason: String },
}

/// Lowercased, `[a-z0-9-]` only, everything else dropped -- the same
/// alphabet `IntentPayload`'s own categories are constrained to, applied
/// to a query-supplied category so a wildcard character cannot reach the
/// `LIKE` pattern `category_tokens` builds from it.
#[must_use]
pub fn normalize_category(input: &str) -> String {
    input.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect()
}

/// The delimited token string `$regex: "|token|"` matches exactly.
/// Categories are already constrained to `[a-z0-9-]` by `IntentPayload`,
/// so nothing here needs escaping.
#[must_use]
pub fn category_tokens(categories: &[String]) -> String {
    if categories.is_empty() {
        return String::new();
    }
    format!("|{}|", categories.join("|"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{self, AreaError};

    fn settings() -> SynOrgSettings {
        SynOrgSettings {
            name: "Bengaluru Trades Guild".to_string(),
            rules: "Be kind. Do good work.".to_string(),
            area: vec![Area::Named { label: "Bengaluru".to_string(), code: None }],
            categories: vec!["plumbing".to_string()],
            support_contact: "support@example.org".to_string(),
            dispute_path: "Contact the owner.".to_string(),
            retention_secs: 30 * 24 * 3600,
            publication_limits: PublicationLimits::default(),
        }
    }

    #[test]
    fn a_full_settings_validates() {
        assert!(settings().validate().is_ok());
    }

    #[test]
    fn name_bounds() {
        let mut s = settings();
        s.name = String::new();
        assert_eq!(s.validate(), Err(SynOrgSettingsError::NameShape));
        s.name = "x".repeat(MAX_SYNORG_NAME_LEN + 1);
        assert_eq!(s.validate(), Err(SynOrgSettingsError::NameShape));
    }

    #[test]
    fn retention_bounds() {
        let mut s = settings();
        s.retention_secs = MIN_RETENTION_SECS - 1;
        assert_eq!(s.validate(), Err(SynOrgSettingsError::RetentionOutOfBounds));
        s.retention_secs = MAX_RETENTION_SECS + 1;
        assert_eq!(s.validate(), Err(SynOrgSettingsError::RetentionOutOfBounds));
    }

    #[test]
    fn category_code_rules() {
        let mut s = settings();
        s.categories = vec!["Home Repair".to_string()];
        assert_eq!(
            s.validate(),
            Err(SynOrgSettingsError::CategoryShape("Home Repair".to_string()))
        );
        s.categories = vec!["plumbing".to_string()];
        assert!(s.validate().is_ok());
    }

    #[test]
    fn category_and_area_caps() {
        let mut s = settings();
        s.categories = (0..MAX_CATEGORIES + 1).map(|i| format!("c{i}")).collect();
        assert_eq!(s.validate(), Err(SynOrgSettingsError::TooManyCategories));
        let mut s = settings();
        s.area = (0..MAX_AREAS + 1)
            .map(|_| Area::Named { label: "x".to_string(), code: None })
            .collect();
        assert_eq!(s.validate(), Err(SynOrgSettingsError::TooManyAreas));
        let mut s = settings();
        s.area = vec![Area::Circle { lat_e6: 0, lon_e6: 0, radius_m: area::MAX_RADIUS_M + 1 }];
        assert!(matches!(
            s.validate(),
            Err(SynOrgSettingsError::Area(AreaError::RadiusTooLarge(_)))
        ));
    }

    #[test]
    fn normalize_category_strips_wildcards() {
        assert_eq!(normalize_category("Plumbing"), "plumbing");
        assert_eq!(normalize_category("50%_off"), "50off");
    }

    #[test]
    fn category_tokens_shape() {
        assert_eq!(category_tokens(&[]), "");
        assert_eq!(
            category_tokens(&["plumbing".to_string(), "emergency".to_string()]),
            "|plumbing|emergency|"
        );
    }

    // `waves * (FIND_SOURCE_TIMEOUT_MS + 250) + DISPATCH_HEADROOM_MS < dispatch
    // epoch` is asserted in
    // `roym_web/tests/dual_build_parity/directory.rs`, which links the real
    // `AppSandboxRole` defaults. A copy of those literals here would pass
    // even after the node default moved.
}
