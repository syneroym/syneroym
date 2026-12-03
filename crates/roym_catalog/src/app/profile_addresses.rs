//! The person's own addresses, read from their `profile` record through the
//! declared `catalog -> profile` dependency.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    method::{
        SiblingError, call_sibling,
        profile::{ProfileGetInput, ProfileRecord},
    },
    person::ProfilePayload,
    record::Envelope,
    services,
};

/// The addresses a new signed record copies from the profile when its input
/// names none.
pub(crate) struct ProfileAddresses {
    pub(crate) conversation: String,
    pub(crate) shop: Option<String>,
}

/// Reads the owner's profile, or `None` when no profile record exists.
pub(crate) async fn addresses_from_profile<H: AppHost>(
    host: &H,
) -> Result<Option<ProfileAddresses>, String> {
    let profile_res = call_sibling::<_, ProfileGetInput, Option<ProfileRecord>>(
        host,
        services::PROFILE,
        "profile.get",
        &ProfileGetInput::default(),
    )
    .await;
    let maybe_record = match profile_res {
        Ok(rec) => rec,
        Err(SiblingError::Refused(_)) => return Ok(None),
        Err(SiblingError::Transport(e) | SiblingError::BadReply(e)) => return Err(e),
    };
    let Some(record) = maybe_record else { return Ok(None) };
    let env = Envelope::from_json(&record.envelope).map_err(|e| e.to_string())?;
    let payload: ProfilePayload = serde_json::from_value(env.payload).map_err(|e| e.to_string())?;
    Ok(Some(ProfileAddresses {
        conversation: payload.conversation_address,
        shop: payload.shop_address,
    }))
}
