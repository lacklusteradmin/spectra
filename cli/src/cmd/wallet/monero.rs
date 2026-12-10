//! Monero's proofs, made from a wallet and checked against the network's
//! daemon as monero-wallet-cli makes and checks them, and the key images a
//! view-only wallet imports.

use clap::Args;
use serde::Serialize;
use spectra_core::service::{
    MoneroKeyImageImport, MoneroPaymentCheck, MoneroReserve, MoneroReserveCheck,
};

use crate::cmd::resolve_chain;
use crate::ctx::{Ctx, PasswordArgs, WalletArg};
use crate::error::{CliError, CliResult};
use crate::out::{self, Out, Report};

#[derive(Args)]
pub struct ProveTransactionArgs {
    #[command(flatten)]
    wallet: WalletArg,
    /// The transaction's id.
    #[arg(long)]
    txid: String,
    /// The address it paid: one of the wallet's own for an `InProof`,
    /// anyone else's for an `OutProof` of a send this device signed.
    #[arg(long)]
    address: String,
    /// A message the proof signs, which the check must be given too.
    #[arg(long, default_value = "")]
    message: String,
}

#[derive(Args)]
pub struct ProveSpendArgs {
    #[command(flatten)]
    wallet: WalletArg,
    /// The transaction's id.
    #[arg(long)]
    txid: String,
    /// A message the proof signs, which the check must be given too.
    #[arg(long, default_value = "")]
    message: String,
    #[command(flatten)]
    password: PasswordArgs,
}

#[derive(Args)]
pub struct ProveReserveArgs {
    #[command(flatten)]
    wallet: WalletArg,
    /// Prove only that this account holds `--amount`, with the fewest of
    /// its largest outputs; without it, prove every unspent output.
    #[arg(long, requires = "amount")]
    account: Option<u32>,
    /// The least the account holds, in XMR.
    #[arg(long, requires = "account")]
    amount: Option<String>,
    /// A message the proof signs, which the check must be given too.
    #[arg(long, default_value = "")]
    message: String,
    #[command(flatten)]
    password: PasswordArgs,
}

#[derive(Args)]
pub struct CheckTransactionArgs {
    /// The Monero network.
    #[arg(long)]
    chain: String,
    #[arg(long)]
    txid: String,
    #[arg(long)]
    address: String,
    #[arg(long, default_value = "")]
    message: String,
    /// The proof: `OutProofV2…` or `InProofV2…`.
    #[arg(long)]
    signature: String,
}

#[derive(Args)]
pub struct CheckSpendArgs {
    /// The Monero network.
    #[arg(long)]
    chain: String,
    #[arg(long)]
    txid: String,
    #[arg(long, default_value = "")]
    message: String,
    /// The proof: `SpendProofV1…`.
    #[arg(long)]
    signature: String,
}

#[derive(Args)]
pub struct CheckReserveArgs {
    /// The Monero network.
    #[arg(long)]
    chain: String,
    /// The address the proof is for.
    #[arg(long)]
    address: String,
    #[arg(long, default_value = "")]
    message: String,
    /// The proof: `ReserveProofV2…`.
    #[arg(long)]
    signature: String,
}

#[derive(Args)]
pub struct ImportKeyImagesArgs {
    #[command(flatten)]
    wallet: WalletArg,
    /// The file monero-wallet-cli's `export_key_images` wrote.
    #[arg(long, value_name = "PATH")]
    file: String,
}

#[derive(Serialize)]
struct SignatureReport {
    signature: String,
}

impl Report for SignatureReport {
    fn render(&self) {
        println!("{}", self.signature);
    }
}

#[derive(Serialize)]
struct PaymentCheckReport {
    #[serde(skip)]
    symbol: &'static str,
    check: MoneroPaymentCheck,
}

impl Report for PaymentCheckReport {
    fn render(&self) {
        let check = &self.check;
        out::field("good", if check.good { "yes" } else { "no" });
        if check.good {
            out::field("received", &format!("{} {}", check.received, self.symbol));
            out::field(
                "state",
                &if check.in_pool {
                    "in the pool".to_string()
                } else {
                    format!("{} confirmations", check.confirmations)
                },
            );
        }
    }

    fn failure(&self) -> Option<String> {
        (!self.check.good).then(|| "the proof does not hold".into())
    }
}

#[derive(Serialize)]
struct SpendCheckReport {
    good: bool,
}

impl Report for SpendCheckReport {
    fn render(&self) {
        out::field("good", if self.good { "yes" } else { "no" });
    }

    fn failure(&self) -> Option<String> {
        (!self.good).then(|| "the proof does not hold".into())
    }
}

#[derive(Serialize)]
struct ReserveCheckReport {
    #[serde(skip)]
    symbol: &'static str,
    check: MoneroReserveCheck,
}

impl Report for ReserveCheckReport {
    fn render(&self) {
        let check = &self.check;
        out::field("good", if check.good { "yes" } else { "no" });
        if check.good {
            out::field("total", &format!("{} {}", check.total, self.symbol));
            out::field("spent", &format!("{} {}", check.spent, self.symbol));
        }
    }

    fn failure(&self) -> Option<String> {
        (!self.check.good).then(|| "the proof does not hold".into())
    }
}

#[derive(Serialize)]
struct KeyImageReport {
    import: MoneroKeyImageImport,
}

impl Report for KeyImageReport {
    fn render(&self) {
        out::field(
            "matched",
            &format!("{} of {}", self.import.matched, self.import.in_file),
        );
        println!(
            "  {}",
            out::hint("sync the wallet to see what its outputs spent")
        );
    }
}

fn monero_chain(chain: &str) -> CliResult<spectra_core::registry::Chain> {
    let chain = resolve_chain(chain)?;
    if chain.mainnet_counterpart() != spectra_core::registry::Chain::Monero {
        return Err(CliError::usage("this checks a Monero proof"));
    }
    Ok(chain)
}

pub fn prove_transaction(ctx: &Ctx, out: Out, args: ProveTransactionArgs) -> CliResult<()> {
    let wallet = args.wallet.find(ctx)?;
    let signature = ctx.rt.block_on(ctx.service()?.monero_transaction_proof(
        wallet.id,
        args.txid,
        args.address,
        args.message,
    ))?;
    out.report(&SignatureReport { signature })
}

pub fn prove_spend(ctx: &Ctx, out: Out, args: ProveSpendArgs) -> CliResult<()> {
    let wallet = args.wallet.find(ctx)?;
    let password = args.password.for_wallet(&wallet)?;
    let signature = ctx.rt.block_on(ctx.service()?.monero_spend_proof(
        wallet.id,
        args.txid,
        args.message,
        password,
    ))?;
    out.report(&SignatureReport { signature })
}

pub fn prove_reserve(ctx: &Ctx, out: Out, args: ProveReserveArgs) -> CliResult<()> {
    let wallet = args.wallet.find(ctx)?;
    let password = args.password.for_wallet(&wallet)?;
    let reserve = args
        .account
        .zip(args.amount)
        .map(|(account, amount)| MoneroReserve { account, amount });
    let signature = ctx.rt.block_on(ctx.service()?.monero_reserve_proof(
        wallet.id,
        reserve,
        args.message,
        password,
    ))?;
    out.report(&SignatureReport { signature })
}

pub fn check_transaction(ctx: &Ctx, out: Out, args: CheckTransactionArgs) -> CliResult<()> {
    let chain = monero_chain(&args.chain)?;
    let check = ctx
        .rt
        .block_on(ctx.service()?.check_monero_transaction_proof(
            chain,
            args.txid,
            args.address,
            args.message,
            args.signature,
        ))?;
    out.report(&PaymentCheckReport {
        symbol: chain.coin_symbol(),
        check,
    })
}

pub fn check_spend(ctx: &Ctx, out: Out, args: CheckSpendArgs) -> CliResult<()> {
    let chain = monero_chain(&args.chain)?;
    let good = ctx.rt.block_on(ctx.service()?.check_monero_spend_proof(
        chain,
        args.txid,
        args.message,
        args.signature,
    ))?;
    out.report(&SpendCheckReport { good })
}

pub fn check_reserve(ctx: &Ctx, out: Out, args: CheckReserveArgs) -> CliResult<()> {
    let chain = monero_chain(&args.chain)?;
    let check = ctx.rt.block_on(ctx.service()?.check_monero_reserve_proof(
        chain,
        args.address,
        args.message,
        args.signature,
    ))?;
    out.report(&ReserveCheckReport {
        symbol: chain.coin_symbol(),
        check,
    })
}

pub fn import_key_images(ctx: &Ctx, out: Out, args: ImportKeyImagesArgs) -> CliResult<()> {
    let wallet = args.wallet.find(ctx)?;
    let file = std::fs::read(&args.file)
        .map_err(|error| CliError::usage(format!("cannot read {}: {error}", args.file)))?;
    let import = ctx
        .rt
        .block_on(ctx.service()?.import_monero_key_images(wallet.id, file))?;
    out.report(&KeyImageReport { import })
}
