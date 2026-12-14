use syneroym_app_host::types::deposit_proofs::{
    CheckedDeposit as GuestCheckedDeposit, CheckedFinal as GuestCheckedFinal,
    FinalOutcome as GuestFinalOutcome, KeyStatus as GuestKeyStatus,
};
use syneroym_wit_interfaces::signing_host::syneroym::signing::deposit_proofs::{
    CheckedDeposit as HostCheckedDeposit, CheckedFinal as HostCheckedFinal,
    FinalOutcome as HostFinalOutcome, KeyStatus as HostKeyStatus,
};

pub(crate) fn checked_deposit_guest(checked: HostCheckedDeposit) -> GuestCheckedDeposit {
    GuestCheckedDeposit {
        destination: checked.destination,
        sender: checked.sender,
        mailbox: checked.mailbox,
        stored_at_secs: checked.stored_at_secs,
        sent_at_secs: checked.sent_at_secs,
        request: checked.request,
        sender_key_status: key_status_guest(checked.sender_key_status),
        final_receipt: checked.final_receipt.map(checked_final_guest),
    }
}

fn checked_final_guest(final_receipt: HostCheckedFinal) -> GuestCheckedFinal {
    GuestCheckedFinal {
        outcome: match final_receipt.outcome {
            HostFinalOutcome::Delivered => GuestFinalOutcome::Delivered,
            HostFinalOutcome::Rejected(code) => GuestFinalOutcome::Rejected(code),
        },
        at_secs: final_receipt.at_secs,
        key_status: key_status_guest(final_receipt.key_status),
    }
}

fn key_status_guest(status: HostKeyStatus) -> GuestKeyStatus {
    match status {
        HostKeyStatus::Good => GuestKeyStatus::Good,
        HostKeyStatus::Unknown => GuestKeyStatus::Unknown,
    }
}
