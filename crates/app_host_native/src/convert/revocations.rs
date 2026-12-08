use syneroym_app_host::types::revocations::{
    AnchorRevocations as GuestAnchorRevocations, RevocationReadError as GuestReadError,
    RevocationReason as GuestRevocationReason, RevokedKey as GuestRevokedKey,
};
use syneroym_wit_interfaces::signing_host::syneroym::signing::revocations::{
    AnchorRevocations as HostAnchorRevocations, ReadError as HostReadError,
    RevocationReason as HostRevocationReason, RevokedKey as HostRevokedKey,
};

pub(crate) fn anchor_revocations_guest(anchor: HostAnchorRevocations) -> GuestAnchorRevocations {
    GuestAnchorRevocations {
        entries: anchor.entries.into_iter().map(revoked_key_guest).collect(),
        signed_at_secs: anchor.signed_at_secs,
    }
}

fn revoked_key_guest(entry: HostRevokedKey) -> GuestRevokedKey {
    GuestRevokedKey {
        key: entry.key,
        revoked_at_secs: entry.revoked_at_secs,
        effective_from_secs: entry.effective_from_secs,
        reason: revocation_reason_guest(entry.reason),
    }
}

fn revocation_reason_guest(reason: HostRevocationReason) -> GuestRevocationReason {
    match reason {
        HostRevocationReason::Retired => GuestRevocationReason::Retired,
        HostRevocationReason::Compromised => GuestRevocationReason::Compromised,
    }
}

pub(crate) fn revocation_read_error_guest(error: HostReadError) -> GuestReadError {
    match error {
        HostReadError::InvalidMaster(master) => GuestReadError::InvalidMaster(master),
        HostReadError::Unreadable(message) => GuestReadError::Unreadable(message),
        HostReadError::Unavailable => GuestReadError::Unavailable,
    }
}
