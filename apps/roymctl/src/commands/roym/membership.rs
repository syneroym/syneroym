//! Membership authority subcommands for Roym: authority settings, roster,
//! credentials, revocations and status.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use clap::Subcommand;
use serde_json::{Value, json};

use super::exchange::{RpcCtx, call_and_print};
use crate::DEFAULT_GATEWAY_URL;

#[derive(Subcommand, Debug, Clone)]
pub enum MembershipCommands {
    /// Create or update this installation's own membership authority
    /// settings.
    Serve {
        #[arg(long)]
        name: String,
        #[arg(long)]
        rules_file: PathBuf,
        #[arg(long = "category")]
        categories: Vec<String>,
        #[arg(long)]
        support: String,
        #[arg(long)]
        dispute: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// The authority's own roster: add, remove, and list members.
    Member {
        #[command(subcommand)]
        command: MemberCommands,
    },
    /// Issue or list membership credentials (authority owner).
    Credential {
        #[command(subcommand)]
        command: CredentialCommands,
    },
    /// Issue or list credential revocations (authority owner).
    Revocation {
        #[command(subcommand)]
        command: RevocationCommands,
    },
    /// The exchanges that may read this authority's changes feed.
    Reader {
        #[command(subcommand)]
        command: ReaderCommands,
    },
    /// Read one member's signed status from this node's authority.
    Status {
        #[arg(long)]
        member: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum MemberCommands {
    Add {
        did: String,
        #[arg(long, default_value = "")]
        note: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    Remove {
        did: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    List {
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Suspend a member's whole membership.
    Suspend {
        #[arg(long)]
        member: String,
        #[arg(long)]
        rule: String,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        until_secs: Option<u64>,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Lift an earlier suspension.
    Lift {
        #[arg(long)]
        decision: String,
        #[arg(long)]
        reason: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// This authority's moderation decision history.
    Decisions {
        #[arg(long)]
        member: Option<String>,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
}

pub(super) async fn handle_membership(
    command: &MembershipCommands,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> Result<()> {
    let ctx = RpcCtx { run_as, ucan_path, dir };
    match command {
        MembershipCommands::Serve {
            name,
            rules_file,
            categories,
            support,
            dispute,
            gateway_url,
            host,
        } => {
            let rules = fs::read_to_string(rules_file)
                .with_context(|| format!("reading {}", rules_file.display()))?;
            let params = json!({
                "name": name,
                "rules": rules,
                "area": [],
                "categories": categories,
                "support_contact": support,
                "dispute_path": dispute,
            });
            call_and_print(ctx, gateway_url, host.as_deref(), "membership.set-settings", params)
                .await?;
        }
        MembershipCommands::Member { command } => {
            handle_member(command, dir, run_as, ucan_path).await?
        }
        MembershipCommands::Credential { command } => {
            handle_credential(command, dir, run_as, ucan_path).await?
        }
        MembershipCommands::Revocation { command } => {
            handle_revocation(command, dir, run_as, ucan_path).await?
        }
        MembershipCommands::Reader { command } => handle_reader(command, ctx).await?,
        MembershipCommands::Status { member, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "membership.status",
                json!({ "member_did": member }),
            )
            .await?;
        }
    }
    Ok(())
}

async fn handle_member(
    command: &MemberCommands,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> Result<()> {
    let ctx = RpcCtx { run_as, ucan_path, dir };
    match command {
        MemberCommands::Add { did, note, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "member.add",
                json!({ "did": did, "note": note }),
            )
            .await?;
        }
        MemberCommands::Remove { did, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "member.remove",
                json!({ "did": did }),
            )
            .await?;
        }
        MemberCommands::List { gateway_url, host } => {
            call_and_print(ctx, gateway_url, host.as_deref(), "member.list", json!({})).await?;
        }
        MemberCommands::Suspend { member, rule, reason, until_secs, gateway_url, host } => {
            let mut params = json!({
                "member_did": member,
                "rule": rule,
                "reason": reason,
            });
            if let Some(u) = until_secs {
                params["until_secs"] = json!(u);
            }
            call_and_print(ctx, gateway_url, host.as_deref(), "member.suspend", params).await?;
        }
        MemberCommands::Lift { decision, reason, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "member.lift",
                json!({ "decision_record_id": decision, "reason": reason }),
            )
            .await?;
        }
        MemberCommands::Decisions { member, gateway_url, host } => {
            let mut params = json!({});
            if let Some(m) = member {
                params["member_did"] = json!(m);
            }
            call_and_print(ctx, gateway_url, host.as_deref(), "member.decisions", params).await?;
        }
    }
    Ok(())
}

#[derive(Subcommand, Debug, Clone)]
pub enum ReaderCommands {
    /// List the exchanges on the reader list.
    List {
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Let an exchange read the changes feed. Use the exchange address that
    /// `roym exchange authorities` or the Hub shows.
    Add {
        #[arg(long)]
        address: String,
        #[arg(long, default_value = "")]
        label: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Stop an exchange reading the changes feed. It keeps its cached
    /// answers and goes blind after a day.
    Remove {
        #[arg(long)]
        address: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum CredentialCommands {
    /// Issue a signed membership credential to a member.
    Issue {
        #[arg(long)]
        member: String,
        #[arg(long = "category")]
        category: Vec<String>,
        /// A JSON array of `Area` values, e.g.
        /// `[{"kind":"named","label":"..."}]`.
        #[arg(long)]
        area_json: Option<String>,
        #[arg(long, default_value_t = 365)]
        expires_days: u64,
        #[arg(long)]
        note: Option<String>,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// List credentials this authority has issued.
    List {
        #[arg(long)]
        member: Option<String>,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum RevocationCommands {
    /// Revoke a credential this authority issued.
    Issue {
        #[arg(long)]
        credential: String,
        #[arg(long)]
        reason: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// List revocations this authority has issued.
    List {
        #[arg(long)]
        member: Option<String>,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
}

async fn handle_reader(command: &ReaderCommands, ctx: RpcCtx<'_>) -> Result<()> {
    match command {
        ReaderCommands::List { gateway_url, host } => {
            call_and_print(ctx, gateway_url, host.as_deref(), "membership.readers", json!({})).await
        }
        ReaderCommands::Add { address, label, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "membership.add-reader",
                json!({ "address": address, "label": label }),
            )
            .await
        }
        ReaderCommands::Remove { address, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "membership.remove-reader",
                json!({ "address": address }),
            )
            .await
        }
    }
}

pub(super) async fn handle_credential(
    command: &CredentialCommands,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> Result<()> {
    let ctx = RpcCtx { run_as, ucan_path, dir };
    match command {
        CredentialCommands::Issue {
            member,
            category,
            area_json,
            expires_days,
            note,
            gateway_url,
            host,
        } => {
            let area: Value = match area_json {
                Some(s) => serde_json::from_str(s)?,
                None => json!([]),
            };
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let mut params = json!({
                "member_did": member,
                "categories": category,
                "area": area,
                "expires_at_secs": now + expires_days * 24 * 3600,
            });
            if let Some(n) = note {
                params["note"] = json!(n);
            }
            call_and_print(ctx, gateway_url, host.as_deref(), "credential.issue", params).await?;
        }
        CredentialCommands::List { member, gateway_url, host } => {
            let mut params = json!({});
            if let Some(m) = member {
                params["member_did"] = json!(m);
            }
            call_and_print(ctx, gateway_url, host.as_deref(), "credential.list", params).await?;
        }
    }
    Ok(())
}

pub(super) async fn handle_revocation(
    command: &RevocationCommands,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> Result<()> {
    let ctx = RpcCtx { run_as, ucan_path, dir };
    match command {
        RevocationCommands::Issue { credential, reason, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "revocation.issue",
                json!({ "credential_record_id": credential, "reason": reason }),
            )
            .await?;
        }
        RevocationCommands::List { member, gateway_url, host } => {
            let mut params = json!({});
            if let Some(m) = member {
                params["member_did"] = json!(m);
            }
            call_and_print(ctx, gateway_url, host.as_deref(), "revocation.list", params).await?;
        }
    }
    Ok(())
}
