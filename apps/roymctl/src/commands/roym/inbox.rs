//! The `roymctl roym inbox` subcommands.

use std::path::Path;

use anyhow::Result;
use clap::Subcommand;
use serde_json::{Value, json};

use super::exchange::{RpcCtx, call_and_print};
use crate::DEFAULT_GATEWAY_URL;

#[derive(Subcommand, Debug, Clone)]
pub enum InboxCommands {
    /// List stored match notifications, newest first.
    List {
        /// Cursor: next_after from the previous answer.
        #[arg(long)]
        after: Option<String>,
        #[arg(long)]
        limit: Option<u32>,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Stop match notifications for one of your intents.
    Mute {
        intent_id: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Turn match notifications back on for one of your intents.
    Unmute {
        intent_id: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// List the intent ids whose match notifications are muted.
    Mutes {
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Mark stored notifications seen by id.
    MarkSeen {
        #[arg(required = true)]
        ids: Vec<String>,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
}

/// The RPC method and params one inbox subcommand calls.
pub(crate) fn inbox_call(command: &InboxCommands) -> (&'static str, Value) {
    match command {
        InboxCommands::List { after, limit, .. } => {
            let mut params = json!({});
            if let Some(after) = after {
                params["after"] = json!(after);
            }
            if let Some(limit) = limit {
                params["limit"] = json!(limit);
            }
            ("inbox.list", params)
        }
        InboxCommands::Mute { intent_id, .. } => ("inbox.mute", json!({ "intent_id": intent_id })),
        InboxCommands::Unmute { intent_id, .. } => {
            ("inbox.unmute", json!({ "intent_id": intent_id }))
        }
        InboxCommands::Mutes { .. } => ("inbox.mutes", json!({})),
        InboxCommands::MarkSeen { ids, .. } => ("inbox.mark-seen", json!({ "ids": ids })),
    }
}

pub(crate) async fn handle_inbox(
    command: &InboxCommands,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> Result<()> {
    let ctx = RpcCtx { run_as, ucan_path, dir };
    let (method, params) = inbox_call(command);
    let (gateway_url, host) = match command {
        InboxCommands::List { gateway_url, host, .. }
        | InboxCommands::Mute { gateway_url, host, .. }
        | InboxCommands::Unmute { gateway_url, host, .. }
        | InboxCommands::Mutes { gateway_url, host }
        | InboxCommands::MarkSeen { gateway_url, host, .. } => (gateway_url, host),
    };
    call_and_print(ctx, gateway_url, host.as_deref(), method, params).await
}

#[cfg(test)]
mod tests;
