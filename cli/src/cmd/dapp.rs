//! A Cardano or Bitcoin wallet's dapps: the calls a page makes (CIP-30's, or
//! those of the Bitcoin providers), handed to core as a front end's browser
//! hands them, the approvals they need and the sites the wallet is
//! connected to. Core decides every answer; this prints it.

use clap::{Args, Subcommand};
use colored::Colorize as _;
use serde::Serialize;
use spectra_core::service::{
    DappApproval, DappApprovalRequest, DappAssetAmount, DappConnection, DappReply, DappStakeAction,
    decline_dapp_request,
};

use crate::ctx::{Ctx, PasswordArgs, WalletArg};
use crate::error::{CliError, CliResult};
use crate::out::{self, Done, Out, Report};

#[derive(Subcommand)]
pub enum DappCommand {
    /// Hand core a page's call, `{"id", "method", "params"}`, made
    /// from `--origin`: print the answer for the page, or the approval it
    /// needs first, with its review and digest.
    Request(RequestArgs),
    /// Approve a call with the digest its approval printed and print the
    /// answer for the page: the connection made, or the signature. Core
    /// reviews the call again first.
    Approve(ApproveArgs),
    /// Print the answer for a call the user declined.
    Decline(DeclineArgs),
    /// The sites a wallet is connected to.
    Connections(WalletArg),
    /// Disconnect a site from a wallet.
    Disconnect(DisconnectArgs),
}

#[derive(Args)]
pub struct RequestArgs {
    #[command(flatten)]
    wallet: WalletArg,
    /// The page's origin, `https://host[:port]`.
    #[arg(long)]
    origin: String,
    /// The call, as JSON.
    #[arg(long)]
    request: String,
}

#[derive(Args)]
pub struct ApproveArgs {
    #[command(flatten)]
    wallet: WalletArg,
    /// The page's origin, `https://host[:port]`.
    #[arg(long)]
    origin: String,
    /// The call, as JSON, as it was requested.
    #[arg(long)]
    request: String,
    /// The digest its approval printed.
    #[arg(long)]
    digest: String,
    #[command(flatten)]
    password: PasswordArgs,
}

#[derive(Args)]
pub struct DeclineArgs {
    /// The call, as JSON, as it was requested.
    #[arg(long)]
    request: String,
}

#[derive(Args)]
pub struct DisconnectArgs {
    #[command(flatten)]
    wallet: WalletArg,
    /// The site's origin.
    #[arg(long)]
    origin: String,
}

pub fn run(ctx: &Ctx, out: Out, command: DappCommand) -> CliResult<()> {
    match command {
        DappCommand::Request(args) => request(ctx, out, args),
        DappCommand::Approve(args) => approve(ctx, out, args),
        DappCommand::Decline(args) => {
            out.report(&AnswerReport::of(&decline_dapp_request(args.request))?)
        }
        DappCommand::Connections(args) => {
            let wallet = args.find(ctx)?;
            let connections = ctx
                .rt
                .block_on(ctx.service()?.dapp_connections(wallet.id))?;
            out.report(&ConnectionsReport { connections })
        }
        DappCommand::Disconnect(args) => {
            let wallet = args.wallet.find(ctx)?;
            ctx.rt.block_on(
                ctx.service()?
                    .disconnect_dapp(wallet.id, args.origin.clone()),
            )?;
            out.report(&Done::new(format!("disconnected {}", args.origin)))
        }
    }
}

/// The answer to hand the page, as JSON.
#[derive(Serialize)]
struct AnswerReport {
    answer: serde_json::Value,
}

impl AnswerReport {
    fn of(json: &str) -> CliResult<Self> {
        Ok(Self {
            answer: serde_json::from_str(json)
                .map_err(|error| CliError::failure(format!("core's answer: {error}")))?,
        })
    }
}

impl Report for AnswerReport {
    fn render(&self) {
        println!();
        out::wide_field(8, "answer", &self.answer.to_string());
    }
}

#[derive(Serialize)]
struct ApprovalReport {
    approval: DappApproval,
}

impl Report for ApprovalReport {
    fn render(&self) {
        let approval = &self.approval;
        println!();
        match &approval.request {
            DappApprovalRequest::Connect => {
                out::wide_field(12, "asks", "to connect: read the wallet and ask it to sign");
            }
            DappApprovalRequest::SignTransaction { review } => {
                out::wide_field(12, "asks", "to sign a transaction");
                out::wide_field(12, "id", &review.transaction_id);
                out::wide_field(12, "ADA change", &review.ada_change.bold().to_string());
                for asset in &review.asset_changes {
                    out::wide_field(
                        12,
                        "asset change",
                        &format!("{} {}", asset.amount, asset_label(asset)),
                    );
                }
                out::wide_field(12, "fee", &format!("{} ADA", review.fee));
                for output in &review.outputs {
                    let to = if output.is_script { "contract" } else { "to" };
                    out::wide_field(12, to, &format!("{} ADA  {}", output.ada, output.address));
                    for asset in &output.assets {
                        out::wide_field(
                            12,
                            "",
                            &format!("{} {}", asset.amount, asset_label(asset)),
                        );
                    }
                }
                if let Some(collateral) = &review.collateral {
                    out::wide_field(12, "collateral", &format!("{collateral} ADA at risk"));
                }
                for asset in &review.mint {
                    out::wide_field(
                        12,
                        "mints",
                        &format!("{} {}", asset.amount, asset_label(asset)),
                    );
                }
                for action in &review.stake_actions {
                    out::wide_field(12, "stake key", &stake_action(action));
                }
                if let Some(message) = &review.message {
                    out::wide_field(12, "message", message);
                }
                if review.runs_scripts {
                    out::wide_field(12, "scripts", "runs smart contracts");
                }
                if review.others_sign {
                    out::wide_field(12, "others", "other keys sign it too");
                }
                for address in &review.signs_with {
                    out::wide_field(12, "signs with", address);
                }
            }
            DappApprovalRequest::SignData { review } => {
                out::wide_field(12, "asks", "to sign data");
                out::wide_field(12, "address", &review.address);
                out::wide_field(
                    12,
                    "data",
                    review.text.as_deref().unwrap_or(review.hex.as_str()),
                );
            }
            DappApprovalRequest::SignPsbt { review } => {
                out::wide_field(12, "asks", "to sign a PSBT");
                out::wide_field(12, "id", &review.transaction_id);
                out::wide_field(12, "BTC change", &review.coin_change.bold().to_string());
                out::wide_field(12, "fee", &format!("{} BTC", review.fee));
                for output in &review.outputs {
                    let to = match (&output.address, &output.data) {
                        (Some(address), _) => address.clone(),
                        (None, Some(data)) if output.runestone => format!("runestone {data}"),
                        (None, Some(data)) => format!("data {data}"),
                        (None, None) => "a script with no address".into(),
                    };
                    out::wide_field(12, "to", &format!("{} BTC  {to}", output.amount));
                }
                out::wide_field(
                    12,
                    "inputs",
                    &format!(
                        "signs {}, leaves {} to others",
                        review.signed_inputs, review.unsigned_inputs
                    ),
                );
                if review.anyone_can_pay {
                    out::wide_field(12, "others", "may add inputs");
                }
                if review.broadcasts {
                    out::wide_field(12, "then", "broadcasts it");
                } else if review.finalizes {
                    out::wide_field(12, "then", "finalizes its inputs");
                }
            }
            DappApprovalRequest::SignMessage { review } => {
                out::wide_field(12, "asks", "to sign a message");
                out::wide_field(12, "address", &review.address);
                out::wide_field(12, "message", &review.message);
            }
        }
        out::wide_field(12, "digest", &approval.digest.bold().to_string());
    }
}

fn asset_label(asset: &DappAssetAmount) -> String {
    asset
        .name
        .clone()
        .unwrap_or_else(|| format!("{}.{}", asset.policy_id, asset.asset_name))
}

fn stake_action(action: &DappStakeAction) -> String {
    match action {
        DappStakeAction::Register { deposit } => match deposit {
            Some(deposit) => format!("registers it, paying a {deposit} ADA deposit"),
            None => "registers it, paying the protocol's deposit".into(),
        },
        DappStakeAction::Deregister { refund } => match refund {
            Some(refund) => format!("deregisters it, refunding {refund} ADA"),
            None => "deregisters it, refunding its deposit".into(),
        },
        DappStakeAction::DelegateStake { pool } => format!("delegates its stake to {pool}"),
        DappStakeAction::DelegateVote { drep } => format!("delegates its vote to {drep}"),
        DappStakeAction::Withdraw { amount } => format!("withdraws {amount} ADA of rewards"),
    }
}

#[derive(Serialize)]
struct ConnectionsReport {
    connections: Vec<DappConnection>,
}

impl Report for ConnectionsReport {
    fn render(&self) {
        println!();
        if self.connections.is_empty() {
            println!("  {}", "no connected sites".dimmed());
        }
        for connection in &self.connections {
            println!("  {}", connection.origin);
        }
    }
}

fn request(ctx: &Ctx, out: Out, args: RequestArgs) -> CliResult<()> {
    let wallet = args.wallet.find(ctx)?;
    let reply = ctx.rt.block_on(
        ctx.service()?
            .dapp_request(wallet.id, args.origin, args.request),
    );
    match reply {
        DappReply::Answer { json } => out.report(&AnswerReport::of(&json)?),
        DappReply::Approval { approval } => out.report(&ApprovalReport { approval }),
    }
}

fn approve(ctx: &Ctx, out: Out, args: ApproveArgs) -> CliResult<()> {
    let wallet = args.wallet.find(ctx)?;
    let password = args.password.for_wallet(&wallet)?;
    let service = ctx.service()?;
    service.set_secret_store(ctx.secrets.clone());
    let answer = ctx.rt.block_on(service.approve_dapp_request(
        wallet.id,
        args.origin,
        args.request,
        args.digest,
        password,
    ))?;
    out.report(&AnswerReport::of(&answer)?)
}
