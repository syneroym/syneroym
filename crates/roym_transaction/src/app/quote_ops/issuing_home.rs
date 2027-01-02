//! The home exchange of the deal that issued an EEP, as this node holds it.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    method::obligation::{IssuedIn, VersionHome},
    transaction::{self, PairState},
};

use crate::app::{AGREEMENTS, AgreementRow, eep_issue, get_row};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum IssuingHome {
    /// This node does not hold the deal that issued the EEP.
    NotHeld,
    /// The home exchange that deal names, if it names one.
    Held(Option<String>),
}

/// Reads the deal `issued_in` names.
///
/// Only the issuer signs `issued_in`. A version that named another deal of the
/// same two people would be compared with the wrong exchange, so the deal
/// counts only when it formed and its commitment issued an EEP of this issuer.
pub(crate) async fn read<H: AppHost>(
    host: &H,
    issued_in: Option<&IssuedIn>,
    version_home: Option<&VersionHome>,
    eep_issuer_did: &str,
) -> Result<IssuingHome, String> {
    if let Some(version_home) = version_home {
        return Ok(IssuingHome::Held(version_home.home_exchange.clone()));
    }
    let Some(issued_in) = issued_in else { return Ok(IssuingHome::NotHeld) };
    let row: Option<AgreementRow> = get_row(host, AGREEMENTS, &issued_in.agreement).await?;
    Ok(row.map_or(IssuingHome::NotHeld, |row| {
        home_of(&row, &issued_in.commitment_id, eep_issuer_did)
    }))
}

fn home_of(row: &AgreementRow, commitment_id: &str, eep_issuer_did: &str) -> IssuingHome {
    // The quote author's half alone does not make a deal.
    let formed = transaction::pair_state(row.counterparty.as_ref(), row.quote_author.as_ref())
        == PairState::Complete;
    let issued_here = row
        .terms
        .commitments
        .iter()
        .find(|c| c.commitment_id == commitment_id)
        .and_then(|c| eep_issue::issue_facts_for(row, c))
        .is_some_and(|facts| facts.issuer_did == eep_issuer_did);
    if formed && issued_here {
        IssuingHome::Held(row.terms.home_exchange.clone())
    } else {
        IssuingHome::NotHeld
    }
}
