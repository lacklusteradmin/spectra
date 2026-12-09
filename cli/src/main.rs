//! `spectra`: the front end for `spectra_core` that needs no platform.
//!
//! Every subcommand is non-interactive and scriptable, and `tests/acceptance`
//! drives the built binary end to end.

mod cmd;
mod ctx;
mod error;
mod out;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use ctx::Ctx;
use error::CliError;
use out::Out;

#[derive(Parser)]
#[command(
    name = "spectra",
    about = "Multi-chain self-custody wallet",
    version,
    disable_help_subcommand = true
)]
struct Cli {
    /// Emit machine-readable JSON instead of formatted text.
    #[arg(long, global = true)]
    json: bool,

    /// Wallet data directory (default: $SPECTRA_DATA_DIR, else ~/.spectra).
    #[arg(long, global = true, value_name = "DIR")]
    data_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Start the configured transport, await readiness and report its status.
    Tor {
        #[arg(long)]
        reconnect: bool,
    },
    /// Create, import and inspect wallets.
    #[command(subcommand)]
    Wallet(cmd::wallet::WalletCommand),
    /// Validate addresses and manage saved recipients.
    #[command(subcommand)]
    Address(cmd::address::AddressCommand),
    /// Chains this build supports.
    Chains(cmd::chain::ChainsArgs),
    /// Probe, list and manage the endpoints each network uses.
    #[command(subcommand)]
    Endpoints(cmd::chain::EndpointsCommand),
    /// Transaction explorer pages, one per network.
    Explorers(cmd::chain::ExplorersArgs),
    /// Donation addresses, one per network.
    Donations,
    /// Fetch a wallet's on-chain balance.
    Balance(ctx::WalletArg),
    /// Fetch a wallet's on-chain transaction history.
    History(cmd::chain::HistoryArgs),
    /// Transactions recorded in the local store.
    #[command(subcommand)]
    Txs(cmd::txs::TxsCommand),
    /// Build, review, sign and broadcast transfers.
    #[command(subcommand)]
    Send(cmd::send::SendCommand),
    /// Fetch native asset prices or read and refresh stored quotes.
    #[command(subcommand)]
    Price(cmd::market::PriceCommand),
    /// Value portfolio holdings and manage dashboard pins.
    #[command(subcommand)]
    Portfolio(cmd::market::PortfolioCommand),
    /// Read or set the display currency.
    #[command(subcommand)]
    Currency(cmd::market::CurrencyCommand),
    /// Read, change or reset stored application settings.
    #[command(subcommand)]
    Settings(cmd::settings::SettingsCommand),
    /// Owned staking positions, transaction preparation and recovery.
    #[command(subcommand)]
    Staking(cmd::staking::StakingCommand),
    /// Browse the token catalog and manage stored token preferences.
    #[command(subcommand)]
    Token(cmd::token::TokenCommand),
    /// Core's self-tests and diagnostics documents.
    #[command(subcommand)]
    Diagnostics(cmd::diagnostics::DiagnosticsCommand),
    /// Run one balance-refresh sweep through core's engine.
    Refresh(cmd::refresh::RefreshArgs),
    /// Search a seed's derivation paths for funded addresses.
    Rescan(cmd::rescan::RescanArgs),
    /// A wallet's receive/change index pool.
    #[command(subcommand)]
    Pool(cmd::address_pool::PoolCommand),
    /// A multisig account's signers and the spends they sign.
    #[command(subcommand)]
    Multisig(cmd::multisig::MultisigCommand),
    /// Price alerts.
    #[command(subcommand)]
    Alert(cmd::alert::AlertCommand),
    /// A Cardano or Bitcoin wallet's dapps: the calls a page makes, approving
    /// them, and the sites the wallet is connected to.
    #[command(subcommand)]
    Dapp(cmd::dapp::DappCommand),
}

fn main() {
    // Core's warnings go to stderr, quiet unless `RUST_LOG` asks: stdout
    // carries every `--json` document.
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .without_time()
        .with_ansi(false)
        .init();
    let cli = Cli::parse();
    let out = Out::new(cli.json);

    let result = Ctx::new(cli.data_dir).and_then(|ctx| dispatch(&ctx, out, cli.command));

    // Under `SPECTRA_LOOPBACK_ONLY`, a refusal core could not journal fails
    // the command, whatever it answered: the refused request's error may
    // have read as the offline answer a check expected.
    if spectra_core::api::http::loopback_refusal_unjournaled() {
        std::process::exit(70);
    }
    if let Err(error) = result {
        out.fail(&error);
        std::process::exit(error.code);
    }
}

fn dispatch(ctx: &Ctx, out: Out, command: Command) -> Result<(), CliError> {
    match command {
        Command::Tor { reconnect } => cmd::settings::tor(ctx, out, reconnect),
        Command::Wallet(command) => cmd::wallet::run(ctx, out, command),
        Command::Address(command) => cmd::address::run(ctx, out, command),
        Command::Chains(args) => cmd::chain::chains(out, args),
        Command::Endpoints(command) => cmd::chain::endpoints(ctx, out, command),
        Command::Explorers(args) => cmd::chain::explorers(out, args),
        Command::Donations => cmd::chain::donations(out),
        Command::Balance(args) => cmd::chain::balance(ctx, out, args),
        Command::History(args) => cmd::chain::history(ctx, out, args),
        Command::Txs(command) => cmd::txs::txs(ctx, out, command),
        Command::Send(command) => cmd::send::run(ctx, out, command),
        Command::Price(command) => cmd::market::price(ctx, out, command),
        Command::Portfolio(command) => cmd::market::portfolio(ctx, out, command),
        Command::Currency(command) => cmd::market::currency(ctx, out, command),
        Command::Settings(command) => cmd::settings::run(ctx, out, command),
        Command::Staking(command) => cmd::staking::run(ctx, out, command),
        Command::Token(command) => cmd::token::run(ctx, out, command),
        Command::Diagnostics(command) => cmd::diagnostics::run(ctx, out, command),
        Command::Refresh(args) => cmd::refresh::refresh(ctx, out, args),
        Command::Rescan(args) => cmd::rescan::rescan(ctx, out, args),
        Command::Pool(command) => cmd::address_pool::run(ctx, out, command),
        Command::Multisig(command) => cmd::multisig::run(ctx, out, command),
        Command::Alert(command) => cmd::alert::run(ctx, out, command),
        Command::Dapp(command) => cmd::dapp::run(ctx, out, command),
    }
}

#[cfg(test)]
mod tests {
    /// Clap checks a subcommand's definition only when that subcommand is
    /// parsed; this checks them all, flattened argument groups included.
    #[test]
    fn command_definitions_are_consistent() {
        use clap::CommandFactory;
        super::Cli::command().debug_assert();
    }
}
