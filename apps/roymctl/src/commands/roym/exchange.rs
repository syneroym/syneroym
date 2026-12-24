//! Exchange subcommands for Roym.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use clap::Subcommand;
use serde_json::{Value, json};
use syneroym_roym_core::exchange::MAX_HOPS;

use super::{
    find::{self, FindArgs},
    find_filters::FindFilters,
};
use crate::{
    DEFAULT_GATEWAY_URL,
    commands::{self, session},
};

#[derive(Subcommand, Debug, Clone)]
pub enum ExchangeCommands {
    /// List the directories this installation has been given.
    Sources {
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Add an exchange by its exchange service DID.
    Add {
        did: String,
        #[arg(long)]
        label: Option<String>,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Remove an exchange.
    Remove {
        did: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Search every added exchange, in parallel, and merge the answers.
    /// Prints the verified hits, the refused evidence, and any source
    /// errors as their own blocks -- a CLI that prints only the good news
    /// hides exactly what the Hub is required to show.
    Find {
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        category: Option<String>,
        /// `lat,lon,radius_m` in decimal degrees and metres; converted to
        /// integer micro-degrees at this boundary, never signed as a
        /// decimal.
        #[arg(long)]
        near: Option<String>,
        /// What to search for: `offer` (the default) or `want`.
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        size: Option<u32>,
        /// Order: newest, relevance, price-asc or price-desc.
        #[arg(long)]
        sort: Option<String>,
        /// What the searcher can give or accepts. Repeat for more entries:
        /// `eep`, `currency[:METHODS]`, `goods-or-service:CAT[,CAT]`.
        #[arg(long = "in-return", value_name = "ENTRY")]
        in_return: Vec<String>,
        /// Let offerings with no price pass the price filter.
        #[arg(long)]
        include_unpriced: bool,
        /// Let remote offerings pass the area filter.
        #[arg(long)]
        include_remote: bool,
        /// `CUR[:MIN][:MAX]` in major units, e.g. `INR:10:250`.
        #[arg(long, value_name = "CUR[:MIN][:MAX]")]
        price: Option<String>,
        /// Steps a search may take to friend exchanges: 0 asks no friend.
        #[arg(long, value_name = "0|1", value_parser = clap::value_parser!(u8).range(0..=1))]
        hops: Option<u8>,
        /// Run a find for one of this installation's own wants, by intent id.
        #[arg(long, value_name = "INTENT_ID", conflicts_with_all = [
            "text", "category", "near", "kind", "size", "sort", "in_return",
            "include_unpriced", "include_remote", "price",
        ])]
        for_want: Option<String>,
        /// Limit a `--for-want` find to exchanges this want was published to.
        #[arg(long, requires = "for_want")]
        published_only: bool,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Publish one of this installation's own offerings to a chosen
    /// exchange.
    Publish {
        intent_id: String,
        #[arg(long)]
        to: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Read an exchange's own public statement about itself.
    Info {
        did: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Create or update this installation's own SynOrg settings.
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
        #[arg(long, default_value_t = 30)]
        retention_days: u64,
        /// Publish to anyone, with no membership authority in the policy.
        #[arg(long)]
        open: bool,
        /// A membership authority on another node, as
        /// `<address>=<issuer_did>`. Repeat it for more than one. This
        /// node's own authority, when it has one, stays first.
        #[arg(long = "authority", value_parser = parse_authority)]
        authorities: Vec<RemoteAuthority>,
        /// A friend exchange that searches are passed on to, as
        /// `<address>[=<label>]`. Repeat it for more than one. The list
        /// given replaces the stored one.
        #[arg(long = "friend", value_name = "ADDRESS[=LABEL]", value_parser = parse_friend)]
        friends: Vec<Friend>,
        /// Keep no friend exchanges.
        #[arg(long, conflicts_with = "friends")]
        no_friends: bool,
        /// Steps a search may take to friend exchanges: 0 passes nothing on.
        #[arg(long, value_name = "0|1", value_parser = clap::value_parser!(u8).range(0..=1))]
        max_hops: Option<u8>,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Show each listed authority: when it was last read, whether it is
    /// stale, and the last problem.
    Authorities {
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Hide one listing with a signed moderation decision.
    Hide {
        #[arg(long)]
        intent_id: String,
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
    /// Lift an earlier listing hide.
    Unhide {
        #[arg(long)]
        decision: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// Fetch a member's status from a trusted authority and check it on this
    /// node.
    Status {
        #[arg(long)]
        issuer: String,
        #[arg(long)]
        member: String,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// List the offerings this exchange currently publishes.
    Publications {
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
    /// The membership checks this node holds, re-evaluated now.
    Memberships {
        #[arg(long)]
        member: Option<String>,
        #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
        gateway_url: String,
        #[arg(long)]
        host: Option<String>,
    },
}

/// A membership authority on another node, as given to `serve --authority`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteAuthority {
    pub address: String,
    pub issuer_did: String,
}

/// Reads `<address>=<issuer_did>`. Both parts must be present.
fn parse_authority(raw: &str) -> Result<RemoteAuthority, String> {
    match raw.split_once('=') {
        Some((address, issuer_did))
            if !address.trim().is_empty() && !issuer_did.trim().is_empty() =>
        {
            Ok(RemoteAuthority {
                address: address.trim().to_owned(),
                issuer_did: issuer_did.trim().to_owned(),
            })
        }
        _ => Err(format!("`{raw}` must look like <address>=<issuer_did>")),
    }
}

/// A friend exchange, as given to `serve --friend`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Friend {
    pub address: String,
    pub label: String,
}

/// Reads `<address>[=<label>]`. The address must be present.
fn parse_friend(raw: &str) -> Result<Friend, String> {
    let (address, label) = raw.split_once('=').unwrap_or((raw, ""));
    if address.trim().is_empty() {
        return Err(format!("`{raw}` must look like <address>[=<label>]"));
    }
    Ok(Friend { address: address.trim().to_owned(), label: label.trim().to_owned() })
}

/// The `friends` and `max_hops` that `serve` sends. What the command line
/// does not name stays as `stored`, the settings read before, has it.
pub(super) fn friend_settings(
    stored: &Value,
    friends: &[Friend],
    no_friends: bool,
    max_hops: Option<u8>,
) -> (Value, Value) {
    let friends = if no_friends {
        json!([])
    } else if friends.is_empty() {
        stored.get("friends").cloned().unwrap_or_else(|| json!([]))
    } else {
        friends.iter().map(|f| json!({ "address": f.address, "label": f.label })).collect()
    };
    let max_hops = match max_hops {
        Some(hops) => json!(hops),
        None => stored.get("max_hops").cloned().unwrap_or_else(|| json!(MAX_HOPS)),
    };
    (friends, max_hops)
}

/// The identity/gateway parameters shared by every subcommand call within
/// one `handle_exchange`/`handle_transaction` invocation
/// -- bundled so a call site names only what actually varies (the URL,
/// method, and params) instead of repeating all three on every line. Plain
/// `Copy` references, so passing it by value never fights the borrow
/// checker across an `.await`.
#[derive(Clone, Copy)]
pub(super) struct RpcCtx<'a> {
    pub(super) run_as: Option<&'a str>,
    pub(super) ucan_path: Option<&'a Path>,
    pub(super) dir: &'a Path,
}

/// Call `method` over the client gateway with `params`, and pretty-print
/// the JSON result -- the shape most `exchange`/`member`/`transaction`
/// subcommands follow, `find` (which streams its own summary) and
/// `thread`/`quote` (which build a non-trivial params object or report
/// beyond one pretty-printed blob) aside.
pub(super) async fn call_and_print(
    ctx: RpcCtx<'_>,
    gateway_url: &str,
    host: Option<&str>,
    method: &str,
    params: Value,
) -> Result<()> {
    let v =
        session::rpc_call(gateway_url, host, ctx.run_as, ctx.ucan_path, ctx.dir, method, params)
            .await?;
    commands::print_json_result(&v)
}

pub(super) async fn handle_exchange(
    command: &ExchangeCommands,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> Result<()> {
    let ctx = RpcCtx { run_as, ucan_path, dir };
    match command {
        ExchangeCommands::Sources { gateway_url, host } => {
            call_and_print(ctx, gateway_url, host.as_deref(), "exchange.sources", json!({}))
                .await?;
        }
        ExchangeCommands::Add { did, label, gateway_url, host } => {
            let mut params = json!({ "did": did });
            if let Some(l) = label {
                params["label"] = json!(l);
            }
            call_and_print(ctx, gateway_url, host.as_deref(), "exchange.add-source", params)
                .await?;
        }
        ExchangeCommands::Remove { did, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "exchange.remove-source",
                json!({ "did": did }),
            )
            .await?;
        }
        ExchangeCommands::Publish { intent_id, to, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "exchange.publish-to-source",
                json!({ "intent_id": intent_id, "source": to }),
            )
            .await?;
        }
        ExchangeCommands::Info { did, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "exchange.probe-info",
                json!({ "did": did }),
            )
            .await?;
        }
        ExchangeCommands::Serve { .. } => serve_exchange(command, ctx).await?,
        ExchangeCommands::Authorities { gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "exchange.authority-states",
                json!({}),
            )
            .await?;
        }
        ExchangeCommands::Hide { .. } | ExchangeCommands::Unhide { .. } => {
            handle_exchange_moderation(command, dir, run_as, ucan_path).await?
        }
        ExchangeCommands::Status { .. } | ExchangeCommands::Memberships { .. } => {
            handle_exchange_trust(command, dir, run_as, ucan_path).await?
        }
        ExchangeCommands::Publications { gateway_url, host } => {
            call_and_print(ctx, gateway_url, host.as_deref(), "exchange.publications", json!({}))
                .await?;
        }
        ExchangeCommands::Find { .. } => handle_exchange_find(command, ctx).await?,
    }
    Ok(())
}

async fn handle_exchange_find(command: &ExchangeCommands, ctx: RpcCtx<'_>) -> Result<()> {
    let ExchangeCommands::Find {
        text,
        category,
        near,
        kind,
        size,
        sort,
        in_return,
        include_unpriced,
        include_remote,
        price,
        hops,
        for_want,
        published_only,
        gateway_url,
        host,
    } = command
    else {
        unreachable!("handle_exchange_find handles Find only");
    };
    let filters = FindFilters {
        sort: sort.as_deref(),
        in_return,
        include_unpriced: *include_unpriced,
        include_remote: *include_remote,
        price: price.as_deref(),
    };
    let args = FindArgs {
        text: text.as_deref(),
        category: category.as_deref(),
        near: near.as_deref(),
        kind: kind.as_deref(),
        size: *size,
        filters,
        for_want: for_want.as_deref(),
        published_only: *published_only,
        hops: *hops,
    };
    find::find(args, gateway_url, host.as_deref(), ctx).await?;
    Ok(())
}

/// Writes this installation's exchange settings from the `serve` arguments.
async fn serve_exchange(command: &ExchangeCommands, ctx: RpcCtx<'_>) -> Result<()> {
    let ExchangeCommands::Serve {
        name,
        rules_file,
        categories,
        support,
        dispute,
        retention_days,
        open,
        authorities,
        friends,
        no_friends,
        max_hops,
        gateway_url,
        host,
    } = command
    else {
        unreachable!("serve_exchange handles Serve only");
    };
    let rules = fs::read_to_string(rules_file)
        .with_context(|| format!("reading {}", rules_file.display()))?;
    let policy =
        exchange_policy(ctx, gateway_url, host.as_deref(), *open, name, authorities).await?;
    let stored = session::rpc_call(
        gateway_url,
        host.as_deref(),
        ctx.run_as,
        ctx.ucan_path,
        ctx.dir,
        "exchange.settings",
        json!({}),
    )
    .await
    .context("reading the stored exchange settings")?;
    let (friends, max_hops) = friend_settings(&stored, friends, *no_friends, *max_hops);
    let params = json!({
        "name": name,
        "rules": rules,
        "area": [],
        "categories": categories,
        "support_contact": support,
        "dispute_path": dispute,
        "retention_secs": retention_days * 24 * 3600,
        "publication_limits": { "window_secs": 24 * 3600, "max_per_window": 20 },
        "policy": policy,
        "status_cache_secs": 900,
        "friends": friends,
        "max_hops": max_hops,
    });
    call_and_print(ctx, gateway_url, host.as_deref(), "exchange.set-settings", params).await
}

async fn exchange_policy(
    ctx: RpcCtx<'_>,
    gateway_url: &str,
    host: Option<&str>,
    open: bool,
    name: &str,
    remote: &[RemoteAuthority],
) -> Result<Value> {
    if open {
        return Ok(policy_with(OPEN, Vec::new(), remote));
    }
    let info = session::rpc_call(
        gateway_url,
        host,
        ctx.run_as,
        ctx.ucan_path,
        ctx.dir,
        "membership.info",
        json!({}),
    )
    .await
    .context("reading this node's membership authority")?;
    exchange_policy_for_info(&info, name, remote)
}

const OPEN: &str = "open";
const MEMBERS: &str = "members";

/// Builds the policy from the node's `membership.info` answer and the
/// authorities named on the command line. The own authority comes first. A
/// node with no authority settings needs at least one `--authority`, unless
/// `--open` was passed.
pub(super) fn exchange_policy_for_info(
    info: &Value,
    name: &str,
    remote: &[RemoteAuthority],
) -> Result<Value> {
    let address = info.get("address").and_then(Value::as_str).unwrap_or_default();
    let issuer_did = info.get("issuer_did").and_then(Value::as_str).unwrap_or_default();
    if address.is_empty() || issuer_did.is_empty() {
        if remote.is_empty() {
            anyhow::bail!(
                "this node has no membership authority settings; run `roymctl roym membership \
                 serve ...` first, pass --authority <address>=<issuer_did> or pass --open"
            );
        }
        return Ok(policy_with(MEMBERS, Vec::new(), remote));
    }
    let label = info.get("name").and_then(Value::as_str).unwrap_or(name);
    let own = json!({ "address": address, "issuer_did": issuer_did, "label": label });
    Ok(policy_with(MEMBERS, vec![own], remote))
}

/// `own` first, then each authority from the command line. Its label is its
/// address, because the command line has no name for it.
fn policy_with(mode: &str, mut authorities: Vec<Value>, remote: &[RemoteAuthority]) -> Value {
    authorities.extend(
        remote.iter().map(
            |a| json!({ "address": a.address, "issuer_did": a.issuer_did, "label": a.address }),
        ),
    );
    json!({ "mode": mode, "authorities": authorities })
}

async fn handle_exchange_moderation(
    command: &ExchangeCommands,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> Result<()> {
    let ctx = RpcCtx { run_as, ucan_path, dir };
    match command {
        ExchangeCommands::Hide { intent_id, rule, reason, until_secs, gateway_url, host } => {
            let mut params = json!({ "intent_id": intent_id, "rule": rule, "reason": reason });
            if let Some(u) = until_secs {
                params["until_secs"] = json!(u);
            }
            call_and_print(ctx, gateway_url, host.as_deref(), "exchange.hide", params).await
        }
        ExchangeCommands::Unhide { decision, gateway_url, host } => {
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "exchange.unhide",
                json!({ "decision_record_id": decision }),
            )
            .await
        }
        _ => unreachable!("handle_exchange_moderation handles Hide and Unhide only"),
    }
}

/// The cross-installation trust commands, kept apart from the general
/// exchange commands in `handle_exchange`.
async fn handle_exchange_trust(
    command: &ExchangeCommands,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> Result<()> {
    match command {
        ExchangeCommands::Status { issuer, member, gateway_url, host } => {
            let ctx = RpcCtx { run_as, ucan_path, dir };
            call_and_print(
                ctx,
                gateway_url,
                host.as_deref(),
                "exchange.check-status",
                json!({ "issuer_did": issuer, "member_did": member }),
            )
            .await
        }
        ExchangeCommands::Memberships { member, gateway_url, host } => {
            let ctx = RpcCtx { run_as, ucan_path, dir };
            let mut params = json!({});
            if let Some(m) = member {
                params["member_did"] = json!(m);
            }
            call_and_print(ctx, gateway_url, host.as_deref(), "exchange.memberships", params).await
        }
        _ => unreachable!("handle_exchange_trust is only called for its own variants"),
    }
}
