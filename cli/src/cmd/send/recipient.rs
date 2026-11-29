//! Where a send would go: the address typed, what it resolves to, and what
//! the network says about it.

use clap::Args;
use colored::Colorize as _;
use serde::Serialize;
use spectra_core::registry::Chain;
use spectra_core::service::{OwnWalletRecipient, SendDestinationActivity, WalletService};
use spectra_core::store::state::WalletState;
use spectra_core::store::wallet_domain::AssetHolding;

use crate::cmd::resolve_chain;
use crate::ctx::{Ctx, WalletArg};
use crate::error::{CliError, CliResult};
use crate::out::{self, Out, Report};

#[derive(Args)]
pub struct SelfCheckArgs {
    #[command(flatten)]
    wallet: WalletArg,
    #[arg(long)]
    holding: String,
    #[arg(long)]
    to: String,
}

#[derive(Args)]
pub struct ProbeArgs {
    /// The wallet the send would come from: id, name or address.
    wallet: String,
    /// The holding being sent, by deployment id (`ethereum:erc-20:0x…`), as
    /// `wallet show` lists it. Defaults to the wallet chain's own coin.
    #[arg(long)]
    holding: Option<String>,
    /// Recipient, as the user would type it.
    #[arg(long)]
    to: String,
}

#[derive(Args)]
pub struct OwnWalletsArgs {
    /// The wallet the send would come from: id, name or address.
    wallet: String,
    /// The holding being sent, by deployment id, as `wallet show` lists it;
    /// its network is the one asked about. Defaults to the wallet chain's own
    /// coin.
    #[arg(long)]
    holding: Option<String>,
}

/// What the composer does with the destination field, on the command line.
///
/// Whether a `.eth` name is looked up is the chain's, not the caller's, so
/// this needs no flag to say "try ENS": ask any other chain and the name is
/// refused without a request leaving the machine.
#[derive(Args)]
pub struct DestinationArgs {
    /// Chain the send is on.
    #[arg(long)]
    chain: String,
    /// What the user typed: an address, or a name on a chain that resolves one.
    #[arg(long)]
    to: String,
    /// Address shown in a previous review; refuse if the destination changed.
    #[arg(long)]
    expected: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SelfCheckReport {
    own_address: bool,
}

impl Report for SelfCheckReport {
    fn render(&self) {
        println!(
            "  {}",
            if self.own_address {
                "one of your addresses"
            } else {
                "not one of your addresses"
            }
        );
    }
}

pub fn self_check(ctx: &Ctx, out: Out, args: SelfCheckArgs) -> CliResult<()> {
    let wallet = args.wallet.find(ctx)?;
    let own_address = ctx.rt.block_on(ctx.service()?.is_own_send_destination(
        wallet.id,
        args.holding,
        args.to,
    ))?;
    out.report(&SelfCheckReport { own_address })
}

/// The composer's recipient check: whether the address has been used and
/// holds anything, on the network of the asset being sent.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProbeReport {
    wallet: String,
    chain: Chain,
    destination: String,
    asset: String,
    activity: SendDestinationActivity,
    balance_is_zero: bool,
    has_history: bool,
}

impl Report for ProbeReport {
    fn render(&self) {
        println!();
        out::field("to", &self.destination);
        out::field("asset", &self.asset);
        out::field("network", &out::chain(self.chain).to_string());
        out::field(
            "balance",
            if self.balance_is_zero {
                "zero"
            } else {
                "non-zero"
            },
        );
        out::field("history", if self.has_history { "yes" } else { "none" });
    }
}

/// Core resolves the holding's contract and returns typed verdict flags;
/// the CLI supplies the wording.
pub fn probe(ctx: &Ctx, out: Out, args: ProbeArgs) -> CliResult<()> {
    let wallet = ctx.find_wallet(&args.wallet)?;
    let holding = sent_holding(&wallet, args.holding.as_deref())?;

    let risk = ctx.rt.block_on(ctx.service()?.send_destination_risk(
        wallet.id.clone(),
        holding.deployment_id(),
        args.to.clone(),
    ))?;
    out.report(&ProbeReport {
        wallet: wallet.id.clone(),
        chain: holding.chain_id,
        destination: args.to,
        asset: holding.symbol.clone(),
        activity: risk.activity,
        balance_is_zero: risk.balance_is_zero,
        has_history: risk.has_history,
    })
}

/// The holding a send from `wallet` moves: the one `key` names, by deployment
/// id, or the wallet chain's own coin.
fn sent_holding<'a>(wallet: &'a WalletState, key: Option<&str>) -> CliResult<&'a AssetHolding> {
    match key.map(str::trim) {
        Some(key) => wallet.holdings.iter().find(|h| h.deployment_id() == key),
        None => wallet
            .holdings
            .iter()
            .find(|h| h.is_native() && h.chain_id == wallet.chain_id),
    }
    .ok_or_else(|| {
        CliError::rejected(format!(
            "\"{}\" holds no {}",
            wallet.name,
            key.unwrap_or("coin of its own chain")
        ))
    })
}

/// The user's other wallets a send of the holding can go to, each at the
/// address its receive screen shows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OwnWalletsReport {
    chain: Chain,
    wallets: Vec<OwnWalletRecipient>,
}

impl Report for OwnWalletsReport {
    fn render(&self) {
        if self.wallets.is_empty() {
            println!("  {}", out::hint("no other wallet on this network"));
            return;
        }
        for wallet in &self.wallets {
            println!(
                "  {} {}",
                out::tint("●", self.chain).bold(),
                wallet.name.bold()
            );
            println!("     {}", out::info(&wallet.address));
        }
    }
}

pub fn own_wallets(ctx: &Ctx, out: Out, args: OwnWalletsArgs) -> CliResult<()> {
    let wallet = ctx.find_wallet(&args.wallet)?;
    let chain = sent_holding(&wallet, args.holding.as_deref())?.chain_id;
    let wallets = ctx
        .rt
        .block_on(ctx.service()?.own_wallet_recipients(wallet.id, chain))?;
    out.report(&OwnWalletsReport { chain, wallets })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DestinationReport {
    chain: &'static str,
    typed: String,
    address: String,
    used_ens: bool,
}

impl Report for DestinationReport {
    fn render(&self) {
        println!();
        out::field("typed", &self.typed);
        out::field("address", &self.address);
        out::field("via", if self.used_ens { "ENS" } else { "typed" });
    }
}

pub fn destination(ctx: &Ctx, out: Out, args: DestinationArgs) -> CliResult<()> {
    let chain = resolve_chain(&args.chain)?;
    // ENS needs the registry-selected EVM API; other chains validate locally.
    let service = if chain.resolves_ens_names() {
        ctx.service()?
    } else {
        WalletService::new(Vec::new())?
    };
    let resolved = ctx.rt.block_on(async {
        match args.expected {
            Some(expected) => {
                service
                    .verify_send_destination(chain, args.to.clone(), expected)
                    .await
            }
            None => {
                service
                    .resolve_send_destination(chain, args.to.clone())
                    .await
            }
        }
    })?;
    out.report(&DestinationReport {
        chain: chain.str_id(),
        typed: args.to,
        address: resolved.address,
        used_ens: resolved.used_ens,
    })
}
