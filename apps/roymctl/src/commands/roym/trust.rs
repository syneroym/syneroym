//! `roymctl roym trust`: the person's trusted membership authorities.

use std::path::Path;

use anyhow::Result;
use clap::Subcommand;
use serde_json::json;

use super::directory::{RpcCtx, call_and_print};
use crate::DEFAULT_GATEWAY_URL;

#[derive(Subcommand, Debug, Clone)]
pub enum TrustCommands {
    /// List the authorities this installation trusts.
    List {
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Add an authority by its address and the issuer DID the person confirmed.
    Add {
        address: String,
        #[arg(long)]
        issuer: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Remove an authority by its issuer DID.
    Remove {
        #[arg(long)]
        issuer: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
}

pub(super) async fn handle_trust(
    command: &TrustCommands,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> Result<()> {
    let ctx = RpcCtx { run_as, ucan_path, dir };
    match command {
        TrustCommands::List { gateway_url, host } => {
            call_and_print(ctx, gateway_url, host.as_deref(), "trust.list", json!({})).await?;
        }
        TrustCommands::Add { address, issuer, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "trust.add",
                json!({ "address": address, "issuer_did": issuer }),
            )
            .await?;
        }
        TrustCommands::Remove { issuer, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "trust.remove",
                json!({ "issuer_did": issuer }),
            )
            .await?;
        }
    }
    Ok(())
}
