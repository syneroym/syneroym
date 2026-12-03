//! The intent's kind, and the fields each kind may hold.

use serde::{Deserialize, Serialize};

use crate::intent::{
    IntentError, IntentPayload,
    as_listed::{Acceptance, DEFAULT_INSTANT_CAP},
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IntentKind {
    #[default]
    Offer,
    Want,
}

/// The first field this kind does not allow. A field a kind allows has no
/// entry, so a field added later must state its kinds here.
pub(crate) fn field_not_for_kind(payload: &IntentPayload) -> Option<&'static str> {
    match payload.kind {
        IntentKind::Offer => payload.want.is_some().then_some("want"),
        IntentKind::Want => {
            let fields = [
                ("shop_address", payload.shop_address.is_some()),
                ("images", !payload.images.is_empty()),
                ("attributes", !payload.attributes.is_empty()),
                ("variants", !payload.variants.is_empty()),
                ("links", !payload.links.is_empty()),
                ("price", payload.price.is_some()),
                ("accepts", !payload.accepts.is_empty()),
                ("extension", payload.extension.is_some()),
                ("booking", payload.booking.is_some()),
                ("product", payload.product.is_some()),
                ("service", payload.service.is_some()),
                ("location", payload.location.is_some()),
                ("relationship", payload.relationship.is_some()),
                ("service_record", payload.service_record.is_some()),
                ("acceptance", payload.acceptance != Acceptance::default()),
                ("not_limited", payload.not_limited),
                ("instant_cap", payload.instant_cap != DEFAULT_INSTANT_CAP),
                ("deal_terms", payload.deal_terms.is_some()),
            ];
            fields.into_iter().find_map(|(name, present)| present.then_some(name))
        }
    }
}

impl IntentPayload {
    /// A want states its block, and no field of either kind may be one the
    /// other kind holds.
    pub(crate) fn validate_kind(&self) -> Result<(), IntentError> {
        if self.kind == IntentKind::Want && self.want.is_none() {
            return Err(IntentError::WantRequired);
        }
        if let Some(field) = field_not_for_kind(self) {
            return Err(IntentError::FieldNotForKind(field));
        }
        Ok(())
    }
}
