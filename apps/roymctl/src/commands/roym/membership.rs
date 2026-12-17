//! Membership authority subcommands for Roym: authority settings, roster,
//! credentials, revocations and status.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use clap::Subcommand;
use serde_json::json;

use super::{
    credential::{CredentialCommands, RevocationCommands},
    directory::{RpcCtx, call_and_print},
};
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
            super::credential::handle_credential(command, dir, run_as, ucan_path).await?
        }
        MembershipCommands::Revocation { command } => {
            super::credential::handle_revocation(command, dir, run_as, ucan_path).await?
        }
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
