//! Identity management subcommands
//!
//! Commands to generate node keypairs, create agreements, and inspect node
//! DIDs.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::Context;
use chrono::DateTime;
use clap::Subcommand;
use syneroym_core::dht_registry::{RegistryClient, Revocation};
use syneroym_identity::{
    DelegationCertificate, Identity,
    backup::{self, IdentityBackup},
    substrate,
};
use syneroym_sdk::deploy;
use syneroym_signed_record::RevocationReason;
use syneroym_ucan::{Ability, Capability, CapabilityToken, ResourceUri};

use super::member_identity;

#[derive(Subcommand, Debug, Clone)]
pub enum IdentityCommands {
    /// Create a new identity locally
    Create {
        #[arg(long)]
        name: String,
    },
    /// List locally stored identities
    List,
    /// Show details of a specific identity locally
    Show {
        #[arg(long)]
        name: String,
    },
    /// Issue a new DelegationCertificate
    Delegate {
        #[arg(long)]
        master: String,
        #[arg(long)]
        temp_did: String,
        #[arg(long)]
        expires_days: u64,
        #[arg(long)]
        scope: String,
    },
    /// Publish MasterAnchorPayload to the community registry, keeping any
    /// revoked keys already published
    PublishAnchor {
        #[arg(long)]
        master: String,
        #[arg(long)]
        registry_url: String,
    },
    /// Revoke a temporary key of a master: add its DID to the master
    /// anchor's revoked-key list and publish the anchor. Keys already in the
    /// list stay. Nodes refuse the key at its next stream.
    RevokeKey {
        /// Name of the local master identity that delegated the key.
        #[arg(long)]
        master: String,
        /// The `did:key` of the temporary key to revoke.
        #[arg(long)]
        key: String,
        /// Why the key is revoked. Required: a key taken out of use and a key
        /// someone else may hold behave differently in a record check.
        #[arg(long, value_enum)]
        reason: ReasonArg,
        /// When the revocation starts counting: RFC 3339
        /// (`2026-12-01T09:00:00Z`) or Unix seconds. Required for
        /// `compromised`, and defaults to now for `retired`.
        #[arg(long)]
        effective_from: Option<String>,
        #[arg(long)]
        registry_url: String,
    },
    /// Issue a UCAN `CapabilityToken` granting an ability to another DID --
    /// e.g. the substrate owner granting `orchestrator/deploy` on
    /// `substrate:<node>/app/*` to an operator. Prints the signed token as
    /// JSON; present it with the global `--ucan <path>` flag.
    IssueGrant {
        /// Name of the locally-stored identity issuing the grant (the root
        /// of trust for `--with`'s resource -- e.g. the substrate owner, or
        /// a service's own recorded owner).
        #[arg(long)]
        from: String,
        /// DID of the grantee (the token's audience).
        #[arg(long)]
        to: String,
        /// The ability to grant, e.g. `orchestrator/deploy`.
        #[arg(long)]
        can: String,
        /// The resource to grant it on, e.g. `substrate:<node_did>/app/*`.
        #[arg(long)]
        with: String,
        #[arg(long)]
        expires_days: u64,
        /// Forbid the grantee from further delegating this capability
        /// (ADR-0015 A3 `can_delegate: false`). Absent defaults to
        /// delegable.
        #[arg(long)]
        no_delegate: bool,
    },
    /// Certify the instance key a substrate would derive for a member
    /// master, so that master can be presented on the deployed service's
    /// outbound calls (ADR-0020 §1). The primitive `--master`/renewal
    /// command: queries `--substrate` for the instance key it would derive
    /// under this operator's identity for the master's own DID, then signs a
    /// `service-instance`-scoped certificate over it and prints the
    /// certificate JSON -- pass it to `svc deploy --instance-certificate` or
    /// re-deploy with `svc deploy --master` to install it.
    ///
    /// `identity delegate` cannot do this job: it requires `--temp-did`,
    /// which is exactly what the operator does not have until the substrate
    /// reports it.
    ///
    /// Queries `--substrate` over `orchestrator/resolve-instance-identity`
    /// (gated on `orchestrator/status`), so it needs an
    /// operator identity the substrate authorizes -- pass `--as <name>` (or
    /// `--ucan <token>` covering this app) once the substrate is claimed.
    /// On an unowned substrate this command is denied outright.
    CertifyInstance {
        /// Name of the local member master identity issuing the
        /// certificate. The certificate always names this identity's own
        /// resolved DID as the service_id being certified -- there is no
        /// other value it could validly hold, so it is derived rather than
        /// taken as a separate flag.
        #[arg(long)]
        master: String,
        /// DID of the substrate to query for its derived instance key.
        #[arg(long)]
        substrate: String,
        #[arg(long, default_value_t = 24, value_parser = clap::value_parser!(u64).range(1..=720))]
        expires_hours: u64,
        /// Community registry URL to publish/refresh this master's anchor at.
        /// Without it, the certificate this command mints is
        /// unusable on the wire until an anchor exists some other way
        /// (`roymctl identity publish-anchor`).
        #[arg(long)]
        registry_url: Option<String>,
    },
    /// Certify the node's record-signing key for a service owner.
    CertifySigning {
        #[arg(long)]
        master: String,
        #[arg(long)]
        substrate: String,
        #[arg(long)]
        service: String,
        #[arg(long, default_value_t = 24)]
        expires_hours: u64,
    },
    /// Write an encrypted, transportable copy of a local identity. Prints
    /// a recovery key once; without it the backup cannot be opened, and
    /// nothing on this machine or any node can recover it.
    Export {
        #[arg(long)]
        name: String,
        #[arg(long, default_value = "identity-backup.json")]
        out: PathBuf,
        /// Optional path to write the recovery key to. Store this file in a
        /// different location than the encrypted backup — keeping both in the
        /// same directory defeats the encryption if that directory is copied.
        #[arg(long, value_name = "PATH")]
        recovery_key_out: Option<PathBuf>,
    },
    /// Restore an identity from `identity export`'s output.
    Import {
        #[arg(long)]
        name: String,
        #[arg(long, value_name = "PATH")]
        r#in: PathBuf,
        /// The recovery key printed by `identity export`.
        #[arg(long)]
        recovery_key: String,
    },
}

/// The on-disk path a local identity named `name` is stored at.
pub(crate) fn identity_key_path(dir: &Path, name: &str) -> PathBuf {
    dir.join("identities").join(format!("{name}.key"))
}

/// Resolves `name`'s key path, bailing with a `{what} '{name}' already
/// exists` error if it is already taken -- shared by every command that
/// creates or restores an identity under a fresh name.
fn require_key_absent(dir: &Path, name: &str, what: &str) -> anyhow::Result<PathBuf> {
    let path = identity_key_path(dir, name);
    if path.exists() {
        anyhow::bail!("{what} '{}' already exists at {}", name, path.display());
    }
    Ok(path)
}

/// Resolves `name`'s key path, bailing with a `{what} '{name}' not found`
/// error if it does not exist -- shared by every command that reads an
/// already-created identity.
pub(crate) fn require_key_present(dir: &Path, name: &str, what: &str) -> anyhow::Result<PathBuf> {
    let path = identity_key_path(dir, name);
    if !path.exists() {
        anyhow::bail!("{what} '{}' not found at {}", name, path.display());
    }
    Ok(path)
}

fn handle_create(dir: &Path, name: &str) -> anyhow::Result<()> {
    let identities_dir = dir.join("identities");
    if !identities_dir.exists() {
        fs::create_dir_all(&identities_dir)?;
    }
    let key_path = require_key_absent(dir, name, "Identity")?;

    let identity = Identity::generate()?;
    identity.save_to_path(&key_path)?;

    let did = substrate::derive_did_key(&identity.public_key());

    println!("Created new local identity: {name}");
    println!("DID: {did}");
    println!("Key stored at: {}", key_path.display());
    Ok(())
}

fn handle_list(dir: &Path) -> anyhow::Result<()> {
    let identities_dir = dir.join("identities");
    if !identities_dir.exists() {
        println!("No identities found (directory {} does not exist)", identities_dir.display());
        return Ok(());
    }

    println!("{:<20} {:<60}", "NAME", "DID");
    println!("{:-<80}", "");

    for entry in fs::read_dir(identities_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "key")
            && let Some(name) = path.file_stem().and_then(|s| s.to_str())
        {
            if let Ok(identity) = Identity::load_from_path(&path) {
                let did = substrate::derive_did_key(&identity.public_key());
                println!("{name:<20} {did:<60}");
            } else {
                println!("{:<20} {:<60}", name, "[Invalid Key File]");
            }
        }
    }
    Ok(())
}

fn handle_show(dir: &Path, name: &str) -> anyhow::Result<()> {
    let key_path = require_key_present(dir, name, "Identity")?;
    let identity = Identity::load_from_path(&key_path)?;
    let did = substrate::derive_did_key(&identity.public_key());

    println!("Identity: {name}");
    println!("DID:      {did}");
    println!("Path:     {}", key_path.display());
    Ok(())
}

fn handle_delegate(
    dir: &Path,
    master: &str,
    temp_did: &str,
    expires_days: u64,
    scope: &str,
) -> anyhow::Result<()> {
    let key_path = require_key_present(dir, master, "Master identity")?;
    let identity = Identity::load_from_path(&key_path)?;

    let temp_pubkey =
        substrate::resolve_did_key(temp_did).context("Failed to resolve temporary DID")?;

    let cert = DelegationCertificate::issue(
        &identity,
        temp_pubkey,
        expires_days * 24 * 3600,
        scope.to_string(),
    )?;
    println!("{}", cert.to_json()?);
    Ok(())
}

async fn handle_publish_anchor(dir: &Path, master: &str, registry_url: &str) -> anyhow::Result<()> {
    let key_path = require_key_present(dir, master, "Master identity")?;
    let identity = Identity::load_from_path(&key_path)?;

    let client = RegistryClient::new(true, Some(registry_url.to_string()));
    client.republish_master_anchor(&identity, true).await?;
    println!("Successfully published MasterAnchorPayload to {registry_url}");
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ReasonArg {
    Retired,
    Compromised,
}

impl From<ReasonArg> for RevocationReason {
    fn from(reason: ReasonArg) -> Self {
        match reason {
            ReasonArg::Retired => Self::Retired,
            ReasonArg::Compromised => Self::Compromised,
        }
    }
}

/// Parses `--reason` and `--effective-from` before any key file or network
/// is touched, so a missing time for a compromised key stops the command
/// with a usage error.
pub fn revocation_from_args(
    reason: ReasonArg,
    effective_from: Option<&str>,
) -> anyhow::Result<Revocation> {
    let effective_from_secs = match effective_from {
        Some(raw) => Some(parse_effective_from(raw)?),
        None => None,
    };
    if reason == ReasonArg::Compromised && effective_from_secs.is_none() {
        anyhow::bail!(
            "--reason compromised needs --effective-from: the earliest time the key may have been \
             misused"
        );
    }
    Ok(Revocation { reason: reason.into(), effective_from_secs })
}

fn parse_effective_from(raw: &str) -> anyhow::Result<u64> {
    if let Ok(parsed) = DateTime::parse_from_rfc3339(raw) {
        return u64::try_from(parsed.timestamp())
            .map_err(|_| anyhow::anyhow!("--effective-from must not be before the Unix epoch"));
    }
    if let Ok(secs) = raw.parse::<u64>() {
        return Ok(secs);
    }
    anyhow::bail!(
        "--effective-from must be an RFC 3339 time (2026-12-01T09:00:00Z) or Unix seconds, got \
         '{raw}'"
    )
}

/// What `identity revoke-key` runs: the HTTP registry plus the DHT, and
/// waits for the DHT copy because the process exits right after.
async fn handle_revoke_key(
    dir: &Path,
    master: &str,
    key: &str,
    revocation: &Revocation,
    registry_url: &str,
) -> anyhow::Result<()> {
    let client = RegistryClient::new(true, Some(registry_url.to_string()));
    revoke_key(&client, dir, master, key, revocation, true).await
}

/// Public so a substrate test can call it with a DHT-less client, like
/// `roymctl::commands::coordinator::leases`.
///
/// Single-writer note: there is one writer per master. If two operators revoke
/// concurrently for the same master, the second read-modify-write overwrites
/// the first's list on the registry; true concurrency would need
/// compare-and-set, which the registry does not offer. A single operator or
/// sequential CLI invocations do not race.
pub async fn revoke_key(
    client: &RegistryClient,
    dir: &Path,
    master: &str,
    key: &str,
    revocation: &Revocation,
    sync_dht: bool,
) -> anyhow::Result<()> {
    let key_path = require_key_present(dir, master, "Master identity")?;
    let master_identity = Identity::load_from_path(&key_path)?;
    let master_did = substrate::derive_did_key(&master_identity.public_key());
    substrate::resolve_did_key(key).map_err(|e| anyhow::anyhow!("--key must be a did:key: {e}"))?;
    if key == master_did {
        anyhow::bail!("--key names the master itself; revoke a delegated key");
    }
    client.revoke_key(&master_identity, key, revocation, sync_dht).await?;
    println!("Revoked {key} for {master_did}");
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn handle_issue_grant(
    dir: &Path,
    from: &str,
    to: &str,
    can: &str,
    with: &str,
    expires_days: u64,
    no_delegate: bool,
) -> anyhow::Result<()> {
    let key_path = require_key_present(dir, from, "Identity")?;
    let issuer = Identity::load_from_path(&key_path)?;

    let caveats = no_delegate.then(|| serde_json::json!({"can_delegate": false}));
    let capability =
        Capability { with: ResourceUri(with.to_string()), can: Ability(can.to_string()), caveats };

    let token = CapabilityToken::issue(
        &issuer,
        to,
        vec![capability],
        serde_json::Map::new(),
        expires_days * 24 * 3600,
        vec![],
    )?;
    println!("{}", serde_json::to_string_pretty(&token)?);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn handle_certify_instance(
    api_url: &str,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
    master: &str,
    substrate_did: &str,
    expires_hours: u64,
    registry_url: Option<&str>,
) -> anyhow::Result<()> {
    let master_identity = member_identity::resolve_member_master(dir, master)?;
    let service_id = substrate::derive_did_key(&master_identity.public_key());

    let mut client = super::client_for(substrate_did.to_string(), api_url, dir, run_as, ucan_path)?;
    client.wait_for_ready(Duration::from_secs(30)).await?;

    let cert =
        deploy::certify_instance(&client, &master_identity, &service_id, expires_hours).await?;
    member_identity::refresh_anchor_or_warn(registry_url, &master_identity).await?;
    println!("{}", cert.to_json()?);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn handle_certify_signing(
    api_url: &str,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
    master: &str,
    substrate_did: &str,
    service: &str,
    expires_hours: u64,
) -> anyhow::Result<()> {
    let master_identity = member_identity::resolve_member_master(dir, master)?;

    let mut client = super::client_for(substrate_did.to_string(), api_url, dir, run_as, ucan_path)?;
    client.wait_for_ready(Duration::from_secs(30)).await?;

    let cert =
        deploy::certify_record_signing(&client, &master_identity, service, expires_hours).await?;
    println!("{}", cert.to_json()?);
    Ok(())
}

fn handle_export(
    dir: &Path,
    name: &str,
    out: &Path,
    recovery_key_out: Option<&Path>,
) -> anyhow::Result<()> {
    let key_path = require_key_present(dir, name, "Identity")?;
    let identity = Identity::load_from_path(&key_path)?;
    let recovery_key = backup::generate_recovery_key()?;
    let exported = backup::export(&identity, &recovery_key)?;
    let json_str = serde_json::to_string_pretty(&exported)?;
    super::write_secret_file(out, json_str.as_bytes(), "identity backup")?;

    let encoded = backup::encode_recovery_key(&recovery_key);
    if let Some(rk_out) = recovery_key_out {
        super::write_secret_file(rk_out, encoded.as_bytes(), "recovery key file")?;
    }
    println!("Identity '{}' exported to {}", name, out.display());
    println!("Recovery key (save this now; it is shown once and cannot be recovered):");
    println!("{encoded}");
    Ok(())
}

fn handle_import(dir: &Path, name: &str, in_path: &Path, recovery_key: &str) -> anyhow::Result<()> {
    let key_path = require_key_absent(dir, name, "Identity")?;
    let json_str = fs::read_to_string(in_path)?;
    let imported: IdentityBackup = serde_json::from_str(&json_str)?;
    let key_bytes = backup::decode_recovery_key(recovery_key)?;
    let identity = backup::import(&imported, &key_bytes)?;

    let identities_dir = dir.join("identities");
    if !identities_dir.exists() {
        fs::create_dir_all(&identities_dir)?;
    }
    identity.save_to_path(&key_path)?;
    let did = substrate::derive_did_key(&identity.public_key());
    println!("Restored identity '{name}' with DID: {did}");
    Ok(())
}

/// Handle local identity subcommands
pub async fn handle(
    command: &IdentityCommands,
    api_url: &str,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> anyhow::Result<()> {
    match command {
        IdentityCommands::Create { name } => handle_create(dir, name)?,
        IdentityCommands::List => handle_list(dir)?,
        IdentityCommands::Show { name } => handle_show(dir, name)?,
        IdentityCommands::Delegate { master, temp_did, expires_days, scope } => {
            handle_delegate(dir, master, temp_did, *expires_days, scope)?;
        }
        IdentityCommands::PublishAnchor { master, registry_url } => {
            handle_publish_anchor(dir, master, registry_url).await?;
        }
        IdentityCommands::RevokeKey { master, key, reason, effective_from, registry_url } => {
            let revocation = revocation_from_args(*reason, effective_from.as_deref())?;
            handle_revoke_key(dir, master, key, &revocation, registry_url).await?;
        }
        IdentityCommands::IssueGrant { from, to, can, with, expires_days, no_delegate } => {
            handle_issue_grant(dir, from, to, can, with, *expires_days, *no_delegate)?;
        }
        IdentityCommands::CertifyInstance {
            master,
            substrate: substrate_did,
            expires_hours,
            registry_url,
        } => {
            handle_certify_instance(
                api_url,
                dir,
                run_as,
                ucan_path,
                master,
                substrate_did,
                *expires_hours,
                registry_url.as_deref(),
            )
            .await?;
        }
        IdentityCommands::CertifySigning {
            master,
            substrate: substrate_did,
            service,
            expires_hours,
        } => {
            handle_certify_signing(
                api_url,
                dir,
                run_as,
                ucan_path,
                master,
                substrate_did,
                service,
                *expires_hours,
            )
            .await?;
        }
        IdentityCommands::Export { name, out, recovery_key_out } => {
            handle_export(dir, name, out, recovery_key_out.as_deref())?;
        }
        IdentityCommands::Import { name, r#in: in_path, recovery_key } => {
            handle_import(dir, name, in_path, recovery_key)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
