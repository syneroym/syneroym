//! Subcommands for wants: bids and closing.

use std::path::Path;

use anyhow::Result;
use clap::Args;
use serde_json::json;

use super::exchange::{RpcCtx, call_and_print};
use crate::DEFAULT_GATEWAY_URL;

#[derive(Args, Debug, Clone)]
pub struct BidsArgs {
    pub intent_id: String,
    #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
    pub gateway_url: String,
    #[arg(long)]
    pub host: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct CloseWantArgs {
    pub intent_id: String,
    #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
    pub gateway_url: String,
    #[arg(long)]
    pub host: Option<String>,
}

pub(crate) async fn handle_bids(
    args: &BidsArgs,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> Result<()> {
    let ctx = RpcCtx { run_as, ucan_path, dir };
    call_and_print(
        ctx,
        &args.gateway_url,
        args.host.as_deref(),
        "transaction.bids",
        json!({ "intent_id": args.intent_id }),
    )
    .await
}

pub(crate) async fn handle_close_want(
    args: &CloseWantArgs,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> Result<()> {
    let ctx = RpcCtx { run_as, ucan_path, dir };
    call_and_print(
        ctx,
        &args.gateway_url,
        args.host.as_deref(),
        "transaction.close-want",
        json!({ "intent_id": args.intent_id }),
    )
    .await
}
