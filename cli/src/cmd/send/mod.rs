//! Putting a transaction on a chain, and everything a send asks first.
//!
//! `stages` is the staged flow every wallet operation shares: build, review,
//! sign, broadcast. `owned` sends a stored holding through core's own
//! routing; `recipient` checks where a send would go; `offline` is the
//! composer's arithmetic and parsing, with no key, store or network.

mod offline;
mod owned;
mod recipient;
mod stages;

use clap::{Args, Subcommand};
use colored::Colorize as _;
use serde::Serialize;
use spectra_core::registry::PaymentMemoKind;
use spectra_core::send::flow::{EvmRecipientPreflightWarning, HighRiskSendWarning};
use spectra_core::send::payment_memo::PaymentMemo;
use spectra_core::send::stages::{
    FeeBound, ReviewWarning, SendArtifact, SendStage, SubmissionOutcome, WalletOperation,
};

use crate::ctx::Ctx;
use crate::error::CliResult;
use crate::out::{self, Out, Report};

/// The XRP destination tag, Stellar, Cosmos or Hedera memo or TON comment a
/// payment carries to a recipient that shares its account. Core checks it
/// against the network.
#[derive(Args, Clone)]
#[group(multiple = false)]
pub struct MemoArgs {
    /// XRP Ledger destination tag, a whole number.
    #[arg(long, value_name = "TAG")]
    destination_tag: Option<String>,
    /// Text memo: Stellar's, up to 28 bytes, a Cosmos network's, up to its
    /// own limit (256 or 512 bytes), Hedera's, up to 100 bytes, a Cardano
    /// transaction's CIP-20 message, up to 256 bytes, or a Bitcoin
    /// transaction's `OP_RETURN` text, up to 80 bytes.
    #[arg(long, value_name = "TEXT")]
    memo_text: Option<String>,
    /// Stellar ID memo, a whole number.
    #[arg(long, value_name = "ID")]
    memo_id: Option<String>,
    /// TON text comment, up to 123 bytes.
    #[arg(long, value_name = "TEXT")]
    comment: Option<String>,
}

impl MemoArgs {
    pub fn memo(self) -> Option<PaymentMemo> {
        let (kind, value) = match (
            self.destination_tag,
            self.memo_text,
            self.memo_id,
            self.comment,
        ) {
            (Some(tag), ..) => (PaymentMemoKind::DestinationTag, tag),
            (_, Some(text), ..) => (PaymentMemoKind::MemoText, text),
            (_, _, Some(id), _) => (PaymentMemoKind::MemoId, id),
            (.., Some(comment)) => (PaymentMemoKind::Comment, comment),
            _ => return None,
        };
        Some(PaymentMemo { kind, value })
    }
}

/// Putting a transfer on a chain, and looking at one first.
///
/// `broadcast-signed` names the irreversible step on purpose: the half of
/// this tool that cannot be undone takes a word that says so.
#[derive(Subcommand)]
pub enum SendCommand {
    /// Build and persist the exact transaction for review, without signing.
    Build(stages::BuildArgs),
    /// List prepared and signed transactions that survive app restarts.
    List,
    /// Inspect a persisted prepared or signed transaction.
    Inspect { transaction_id: String },
    /// Sign exactly the reviewed transaction and persist it without broadcasting.
    Sign(stages::SignArgs),
    /// Broadcast the same saved signed payload to explicitly selected endpoints.
    BroadcastSigned(stages::BroadcastArgs),
    /// Resubmit the signed payload of a stored transaction.
    Rebroadcast {
        transaction_id: String,
        #[arg(long)]
        yes: bool,
    },
    /// Build a replacement or cancellation from a stored pending transaction; never signs.
    Replacement {
        transaction_id: String,
        #[arg(long)]
        cancel: bool,
    },
    /// Replace the wallet's own pending Bitcoin send at a higher fee rate:
    /// the same recipients, or with --cancel everything back to the wallet.
    BumpFee(stages::BumpFeeArgs),
    /// Speed up a pending Bitcoin transaction paying the wallet by spending
    /// its output back to the wallet (child pays for parent).
    Cpfp(stages::CpfpArgs),
    /// Show the actual configured endpoint table offline, in service order.
    ConfiguredEndpoints { chain: String },
    /// Check a stored holding can be sent offline; never signs.
    Review(owned::ReviewArgs),
    /// Quote a stored holding on its selected network; never signs.
    Preview(owned::PreviewArgs),
    /// Resolve an owned send request and fees, without signing or broadcasting.
    Quote(owned::OwnedSendArgs),
    /// Build a transaction for a tracked holding, persisting it with its risk review.
    BuildOwned(owned::OwnedSendArgs),
    /// Send a stored holding using core-owned routing, fees and balances.
    OwnedBroadcast(owned::OwnedBroadcastArgs),
    /// Resolve the stored sender and check its signing identity offline.
    Identity(owned::IdentityArgs),
    /// Inspect durable local Monero scan progress without contacting a node.
    MoneroStatus(crate::ctx::WalletArg),
    /// Scan Monero locally, from the restore height the wallet was imported
    /// with. No view or spend key is sent to the daemon.
    SyncMonero(owned::SyncMoneroArgs),
    /// Whether a destination is one of the user's own addresses on the holding's network.
    SelfCheck(recipient::SelfCheckArgs),
    /// Ask what a recipient address looks like before sending to it.
    Probe(recipient::ProbeArgs),
    /// Resolve what was typed into the address a send would go to.
    Destination(recipient::DestinationArgs),
    /// The user's other wallets on the holding's network, each at the address
    /// its receive screen shows, reserving it as that screen does.
    OwnWallets(recipient::OwnWalletsArgs),
    /// Read the address, amount and memo a scanned QR payload asks for, offline.
    Scan(offline::ScanArgs),
    /// The payment code a receiving address shows to ask for an amount, offline.
    Request(offline::RequestArgs),
    /// Validate custom EVM gas fees in gwei, without keys or network.
    Fees(offline::FeesArgs),
    /// Validate EVM nonce, gas, calldata and access-list overrides offline.
    Overrides(offline::OverridesArgs),
}

pub fn run(ctx: &Ctx, out: Out, command: SendCommand) -> CliResult<()> {
    match command {
        SendCommand::Build(args) => stages::build(ctx, out, args),
        SendCommand::List => stages::list(ctx, out),
        SendCommand::Inspect { transaction_id } => stages::inspect(ctx, out, transaction_id),
        SendCommand::Sign(args) => stages::sign(ctx, out, args),
        SendCommand::BroadcastSigned(args) => stages::broadcast(ctx, out, args),
        SendCommand::Rebroadcast {
            transaction_id,
            yes,
        } => stages::rebroadcast(ctx, out, transaction_id, yes),
        SendCommand::Replacement {
            transaction_id,
            cancel,
        } => stages::replacement(ctx, out, transaction_id, cancel),
        SendCommand::BumpFee(args) => stages::bump_fee(ctx, out, args),
        SendCommand::Cpfp(args) => stages::cpfp(ctx, out, args),
        SendCommand::ConfiguredEndpoints { chain } => {
            stages::configured_endpoints(ctx, out, &chain)
        }
        SendCommand::Review(args) => owned::review(ctx, out, args),
        SendCommand::Preview(args) => owned::preview(ctx, out, args),
        SendCommand::Quote(args) => owned::quote(ctx, out, args),
        SendCommand::BuildOwned(args) => owned::build(ctx, out, args),
        SendCommand::OwnedBroadcast(args) => owned::broadcast(ctx, out, args),
        SendCommand::Identity(args) => owned::identity(ctx, out, args),
        SendCommand::MoneroStatus(args) => owned::monero_status(ctx, out, args),
        SendCommand::SyncMonero(args) => owned::sync_monero(ctx, out, args),
        SendCommand::SelfCheck(args) => recipient::self_check(ctx, out, args),
        SendCommand::Probe(args) => recipient::probe(ctx, out, args),
        SendCommand::Destination(args) => recipient::destination(ctx, out, args),
        SendCommand::OwnWallets(args) => recipient::own_wallets(ctx, out, args),
        SendCommand::Scan(args) => offline::scan(out, args),
        SendCommand::Request(args) => offline::request(out, args),
        SendCommand::Fees(args) => offline::fees(out, args),
        SendCommand::Overrides(args) => offline::overrides(out, args),
    }
}

// ─── Reports ────────────────────────────────────────────────────────────────

/// A staged transaction: what `send build`, `sign` and `broadcast-signed`
/// answer, and every wallet operation and staking action that builds one.
#[derive(Serialize)]
pub struct ArtifactReport {
    pub artifact: SendArtifact,
}

impl Report for ArtifactReport {
    fn render(&self) {
        render_artifact(&self.artifact);
    }
}

/// The staged transactions that survive a restart.
#[derive(Serialize)]
pub struct ArtifactsReport {
    artifacts: Vec<SendArtifact>,
}

impl Report for ArtifactsReport {
    fn render(&self) {
        println!();
        if self.artifacts.is_empty() {
            println!("  {}", out::hint("nothing staged"));
            return;
        }
        for artifact in &self.artifacts {
            println!(
                "  {:<8}  {} {}  {}  {}",
                stage_name(&artifact.stage),
                artifact.amount.bold(),
                out::tint(&artifact.symbol, artifact.chain_id),
                out::chain(artifact.chain_id),
                out::hint(&artifact.id),
            );
        }
    }
}

fn stage_name(stage: &SendStage) -> &'static str {
    match stage {
        SendStage::Prepared => "prepared",
        SendStage::Signed => "signed",
    }
}

fn render_artifact(artifact: &SendArtifact) {
    let symbol = &artifact.symbol;
    println!();
    out::wide_field(9, "stage", stage_name(&artifact.stage));
    out::wide_field(9, "network", &out::chain(artifact.chain_id).to_string());
    out::wide_field(9, "from", &artifact.sender);
    out::wide_field(9, "to", &artifact.recipient);
    out::wide_field(9, "amount", &format!("{} {symbol}", artifact.amount.bold()));
    if let Some(memo) = &artifact.memo {
        out::wide_field(9, "memo", &memo.value);
    }
    if let Some(staking) = &artifact.staking {
        out::wide_field(9, "staking", &out::serde_name(&staking.action));
        if let Some(validator) = &staking.validator_id {
            out::wide_field(9, "validator", validator);
        }
    }
    if let Some(operation) = &artifact.operation {
        render_operation(artifact, operation);
    }
    if let Some(fee) = &artifact.review.network_fee {
        let bound = match fee.bound {
            FeeBound::Estimate => "about ",
            FeeBound::Exact => "",
            FeeBound::AtMost => "at most ",
        };
        let coin = artifact.chain_id.coin_symbol();
        out::wide_field(9, "fee", &format!("{bound}{} {coin}", fee.amount));
    }
    if let Some(total) = &artifact.review.total {
        out::wide_field(9, "total", &format!("{total} {symbol}"));
    }
    for warning in &artifact.review.warnings {
        out::wide_field(9, "warning", &review_warning_text(artifact, warning));
    }
    if let Some(hash) = &artifact.transaction_hash {
        out::wide_field(9, "hash", hash);
    }
    for attempt in &artifact.attempts {
        let outcome = match attempt.outcome {
            SubmissionOutcome::Accepted => out::up("accepted"),
            SubmissionOutcome::Rejected => out::down("rejected"),
            SubmissionOutcome::Uncertain => out::hint("uncertain"),
        };
        out::wide_field(9, "sent to", &format!("{}  {outcome}", attempt.endpoint));
    }
    out::wide_field(9, "id", &artifact.id);
    out::wide_field(9, "review", &artifact.review_digest.bold().to_string());
    if !artifact.prepared_fields.is_empty() {
        println!();
        for field in &artifact.prepared_fields {
            println!("  {}  {}", out::hint(&field.name), field.value);
        }
    }
}

/// What core's review says before signing, worded for the terminal.
fn review_warning_text(artifact: &SendArtifact, warning: &ReviewWarning) -> String {
    let symbol = &artifact.symbol;
    let coin = artifact.chain_id.coin_symbol();
    match warning {
        ReviewWarning::Risk { warning } => warning_text(warning),
        ReviewWarning::Contract { warning } => recipient_warning_text(warning),
        ReviewWarning::OwnAddress => "the destination is one of your own wallets".into(),
        ReviewWarning::TokenFee { fee, received } => {
            format!("the token takes {fee} {symbol}; the recipient receives {received} {symbol}")
        }
        ReviewWarning::CarriesNative { amount } => {
            format!("{amount} {coin} goes with the token and stays with the recipient")
        }
        ReviewWarning::RegistersRecipient { deposit } => {
            format!("registers the recipient with the token first, for {deposit} {coin}")
        }
        ReviewWarning::TransferHook { program } => {
            format!("the token runs {program} on every transfer, which can refuse it")
        }
        ReviewWarning::TexHop { amount } => format!(
            "pays the TEX address in two transactions through a one-time address of yours, where {amount} {coin} waits to be shielded back if the second is never mined"
        ),
    }
}

/// Core's warning about a send, worded for the terminal.
pub fn warning_text(warning: &HighRiskSendWarning) -> String {
    use HighRiskSendWarning as W;
    match warning {
        W::InvalidFormat { chain } => {
            format!("not a {} address", chain.chain_display_name())
        }
        W::NewAddress => "nothing has been sent to this address before".into(),
        W::EnsResolved { name, address } => format!("{name} resolved to {address}"),
        W::LargeSend { percent, symbol } => format!("{percent}% of the {symbol} held"),
        W::EnsOffEthereum { chain } => format!(
            "an ENS name, on {}, whose names ENS does not resolve",
            chain.chain_display_name()
        ),
        W::ChainMismatch => "the address belongs to another network".into(),
    }
}

/// Core's warning about an EVM recipient, worded for the terminal.
pub fn recipient_warning_text(warning: &EvmRecipientPreflightWarning) -> String {
    use EvmRecipientPreflightWarning as W;
    match warning {
        W::RecipientIsContract { symbol, .. } => {
            format!("the recipient is a contract, which may not handle {symbol}")
        }
        W::RecipientCodeUnknown { .. } => "whether the recipient is a contract is unknown".into(),
        W::TokenContractMissing { token_symbol, .. } => {
            format!("no contract is deployed at the {token_symbol} address")
        }
        W::TokenCodeUnknown { token_symbol, .. } => {
            format!("whether the {token_symbol} contract exists is unknown")
        }
    }
}

/// What a wallet operation does, beside the transfer fields every artifact has.
fn render_operation(artifact: &SendArtifact, operation: &WalletOperation) {
    let symbol = artifact.chain_id.coin_symbol();
    let field = |label: &str, value: &str| out::wide_field(9, label, value);
    match operation {
        WalletOperation::RevokeApproval { token, spender } => {
            field("revokes", token);
            field("spender", spender);
        }
        WalletOperation::CloseAccount {
            destination,
            reserve,
            removed_objects,
        } => {
            println!(
                "  {}  closing deletes {} on the network; this cannot be undone",
                out::accent("!").bold(),
                artifact.sender
            );
            field("into", destination);
            field("reserve", &format!("{reserve} {symbol}"));
            field("objects", &removed_objects.to_string());
        }
        WalletOperation::CloseTokenAccounts { accounts, rent } => {
            for account in accounts {
                field("closes", account);
            }
            field("rent", &format!("{rent} {symbol}"));
        }
        WalletOperation::MergeCoins { coin_type, objects } => {
            field("merges", &format!("{objects} objects of {coin_type}"));
        }
        WalletOperation::TrustAsset { asset, reserve } => {
            field("trusts", asset);
            field("reserve", &format!("{reserve} {symbol}"));
        }
        WalletOperation::RemoveTrustLine { asset, reserve } => {
            field("untrusts", asset);
            field("frees", &format!("{reserve} {symbol}"));
        }
        WalletOperation::TransferNft {
            contract,
            standard,
            token_id,
            quantity,
            collection,
        } => {
            field("token", &format!("{collection} #{token_id}"));
            field("standard", standard.label());
            field("contract", contract);
            field("quantity", quantity);
        }
        WalletOperation::ShieldTransparent { amount } => {
            field("shields", &format!("{amount} {symbol}"));
        }
        WalletOperation::ShieldedPayment { memo } => {
            if let Some(memo) = memo {
                field("memo", memo);
            }
        }
        WalletOperation::DeleteAccessKey {
            public_key,
            receiver,
        } => {
            field("deletes", public_key);
            field("calls", receiver);
        }
        WalletOperation::RefundTokenStorage { contract, refund } => {
            field("leaves", contract);
            field("refund", &format!("{refund} {symbol}"));
        }
        WalletOperation::ReplaceTransaction { replaced, cancel } => {
            field(if *cancel { "cancels" } else { "speeds up" }, replaced);
        }
        WalletOperation::ChildPaysForParent {
            parent,
            vout,
            package_fee_rate,
        } => {
            field("speeds up", &format!("{parent}:{vout}"));
            field("together", &format!("{package_fee_rate} sat/vB"));
        }
    }
}

/// A transaction handed to the network, by its hash.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BroadcastReport {
    transaction_hash: String,
}

impl Report for BroadcastReport {
    fn render(&self) {
        println!("  {} broadcast {}", out::ok_mark(), self.transaction_hash);
    }
}
