use crate::send::error::SendError;
pub mod error;
pub mod ethereum;
mod evm_overrides;
pub mod flow;
pub mod keys;
pub mod message;

pub mod payload;
pub mod payment_memo;
pub mod prepared_fields;
pub mod preview_types;
pub mod scanned_payment;
pub mod stages;
pub mod transfer;
pub mod verification;

// Per-chain write-path: build / sign / broadcast transaction methods.
pub(crate) mod account_utxo;
pub(crate) mod accounting;
pub(crate) mod algorand;
pub mod aptos;
pub(crate) mod aptos_multikey;
mod bcs;
pub mod bitcoin;
pub(crate) mod bitcoin_dapp;
pub(crate) mod bitcoin_wire;
pub mod cardano;
pub(crate) mod cardano_dapp;
pub(crate) mod cardano_multisig;
pub(crate) mod cosmos;
pub mod decred;
pub mod evm;
pub(crate) mod filecoin;
pub(crate) mod hedera;
pub(crate) mod icp_stages;
pub(crate) mod icp_staking;
pub mod kaspa;
pub(crate) mod leb128;
pub(crate) mod legacy_p2pkh;
pub mod litecoin;
pub(crate) mod litecoin_mweb;
pub(crate) mod litecoin_quote;
pub(crate) mod monero_local;
pub(crate) mod monero_proof;
pub mod near;
pub(crate) mod p2sh_multisig;
pub mod peercoin;
pub mod polkadot;
pub mod polkadot_pools;
pub(crate) mod psbt;
pub(crate) mod reservation;
pub(crate) mod runes;
pub(crate) mod safe;
pub(crate) mod silent_payment;
pub mod solana;
pub(crate) mod solana_token;
pub(crate) mod starknet;
pub mod stellar;
pub(crate) mod stellar_issued;
pub(crate) mod stellar_multisig;
pub mod substrate;
pub(crate) mod substrate_multisig;
pub mod sui;
pub(crate) mod sui_multisig;
pub(crate) mod tezos;
pub mod ton;
pub(crate) mod ton_multisig;
pub mod tron;
pub(crate) mod tron_multisig;
pub(crate) mod vechain;
pub mod xrp;
pub(crate) mod xrp_issued;
pub(crate) mod xrp_multisig;
pub mod zcash;
pub(crate) mod zcash_shielded;
pub(crate) mod zcash_stages;

use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

pub use transfer::{SendAsset, SendAssetKind};

/// Whether a send can be made, with what core resolved to make it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SendPreflight {
    pub chain: crate::registry::Chain,
    pub symbol: String,
    pub normalized_destination_address: String,
    /// The amount as typed, trimmed: an exact decimal, never a float.
    pub amount: String,
    /// The token this send moves, or `None` for a native asset. A token core
    /// cannot identify is refused rather than sent with a guessed scale.
    pub token_contract_address: Option<String>,
    pub token_decimals: Option<u32>,
}

/// A send request: what `WalletService::build_send` prepares as an artifact.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SendExecutionRequest {
    /// Spectra chain ID string (e.g. "bitcoin", "ethereum").
    pub chain_id: crate::registry::Chain,
    /// Core-owned wallet whose stored signing identity is used.
    pub wallet_id: String,
    /// Required only for a password-sealed wallet. No seed or raw key crosses here.
    pub password: Option<String>,
    /// Destination/recipient address.
    pub to_address: String,
    /// Exact decimal input, validated and converted to integer units in core.
    pub amount_str: String,
    // ── Token-specific ──────────────────────────────────────────────────
    /// Contract/mint address for token sends (ERC-20, SPL, TRC-20, NEP-141).
    pub contract_address: Option<String>,
    /// Actual token protocol; omitted values are resolved by core before reads.
    pub token_standard: Option<crate::registry::TokenStandard>,
    /// Token decimals for raw-unit conversion.
    pub token_decimals: Option<u32>,
    // ── Chain-specific optional fields ───────────────────────────────────
    /// Fee rate as an exact decimal: sat/vB for Bitcoin, DOGE per kB for
    /// Dogecoin.
    pub fee_rate_svb: Option<String>,
    /// UTXO fee in satoshis (BCH, BSV, LTC, DOGE).
    pub fee_sat: Option<u64>,
    /// Sui gas budget in SUI, as an exact decimal.
    pub gas_budget: Option<String>,
    /// Cardano fee in ADA, as an exact decimal.
    pub fee_amount: Option<String>,
    /// EVM overrides (nonce, custom gas fees). Typed; Rust assembles the
    /// payload fragment internally — no JSON shuttle from Swift.
    pub evm_overrides: Option<crate::send::ethereum::EvmSendOverridesInput>,
    /// The XRP destination tag, Stellar memo or TON comment the payment carries.
    pub memo: Option<payment_memo::PaymentMemo>,
    /// The coins a Bitcoin send spends, all of them; empty lets the wallet
    /// choose.
    pub coins: Vec<CoinOutpoint>,
    /// The recipients a Bitcoin, Monero or Zcash send pays after
    /// `to_address`, in order.
    pub additional_payments: Vec<SendPayment>,
    /// A Monero send's fee priority; `None` for `Normal`.
    #[serde(default)]
    pub fee_priority: Option<FeePriority>,
}

/// One unspent output, by its transaction and index.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, uniffi::Record,
)]
pub struct CoinOutpoint {
    pub txid: String,
    pub vout: u32,
}

/// A recipient and what it is paid, as an exact decimal of the coin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SendPayment {
    pub address: String,
    pub amount: String,
    /// The text memo a Zcash shielded payment carries to this recipient;
    /// every other send refuses one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub memo: Option<String>,
}

/// Whether a coin of `chain` waiting to confirm can be sped up by a child
/// that spends it (CPFP): Bitcoin and its test networks.
#[uniffi::export]
pub fn offers_child_pays_for_parent(chain: crate::registry::Chain) -> bool {
    chain.takes_utxo_send_options()
}

/// What a send of `chain`'s own coin takes beside its recipient and amount.
#[uniffi::export]
pub fn send_options_offered(chain: crate::registry::Chain) -> crate::registry::SendOptionsOffered {
    chain.send_options_offered()
}

/// How urgently a Monero transaction pays to be mined: the daemon's fee rate
/// for wallet2's `unimportant`, `normal`, `elevated` and `priority`.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum,
)]
#[serde(rename_all = "camelCase")]
pub enum FeePriority {
    Slow,
    #[default]
    Normal,
    Fast,
    Fastest,
}

/// What a send of a network's own coin says beyond its recipient and
/// amount, each only where [`send_options_offered`] offers it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SendOptions {
    /// The fee rate in sat/vB, an exact decimal no lower than the network's
    /// floor; `None` for the network's current rate.
    pub fee_rate: Option<String>,
    /// The fee priority; `None` for `Normal`.
    #[uniffi(default = None)]
    pub fee_priority: Option<FeePriority>,
    /// The coins to spend, all of them; empty lets the wallet choose.
    pub coins: Vec<CoinOutpoint>,
    /// Further recipients, paid in the same transaction after the first.
    pub additional_payments: Vec<SendPayment>,
}

impl SendOptions {
    /// Whether these options ask for anything: a send on a network that
    /// takes none is refused when they do.
    pub(crate) fn is_empty(&self) -> bool {
        self.fee_rate.is_none()
            && self.fee_priority.is_none()
            && self.coins.is_empty()
            && self.additional_payments.is_empty()
    }

    /// Carry these options into `request`, each refused where the network
    /// or a token send does not take it. A fee rate below the network's
    /// minimum is refused when the transaction is built.
    pub(crate) fn apply(&self, request: &mut SendExecutionRequest) -> Result<(), error::SendError> {
        let offered = if request.contract_address.is_some() {
            crate::registry::SendOptionsOffered::default()
        } else {
            request.chain_id.send_options_offered()
        };
        if (self.fee_rate.is_some() && !offered.fee_rate)
            || (self.fee_priority.is_some() && !offered.fee_priority)
            || (!self.coins.is_empty() && !offered.coins)
            || (!self.additional_payments.is_empty() && !offered.further_recipients)
            || self
                .additional_payments
                .iter()
                .any(|payment| payment.memo.is_some())
        {
            return Err(error::SendError::invalid(
                "This send does not take that option",
            ));
        }
        if let Some(rate) = &self.fee_rate {
            request.fee_rate_svb = Some(
                crate::amount::decimal::canonical(rate)
                    .filter(|rate| rate != "0" && !rate.starts_with('-'))
                    .ok_or_else(|| error::SendError::invalid("Invalid fee rate"))?,
            );
        }
        request.fee_priority = self.fee_priority;
        request.coins = self.coins.clone();
        request.additional_payments = self.additional_payments.clone();
        Ok(())
    }
}

impl SendExecutionRequest {
    pub(crate) fn zeroize_sensitive_fields(&mut self) {
        if let Some(password) = &mut self.password {
            password.zeroize();
        }
    }
}

/// What a send that built, signed and broadcast in one call produced.
#[derive(Debug, Clone)]
pub struct SendExecutionResult {
    pub transaction_hash: String,
    /// EVM-specific details (nonce, raw_tx_hex, gas_limit), converted directly
    /// from the protocol result. `None` for non-EVM chains.
    pub evm: Option<crate::send::ethereum::EvmSendDetails>,
}

/// Why a send cannot land, once the fee is counted.
///
/// The preflight already refuses `amount > available_balance`.
/// That is half the question: the fee comes out of the chain's gas asset,
/// which for a token send is a different balance entirely, and the half that
/// knew about it lived in Swift.
#[derive(Debug, Clone, PartialEq)]
pub enum SendAffordability {
    Unavailable,
    /// Amount and fee both fit.
    Affordable,
    /// A send of the asset fees are paid in: amount plus fee is more than
    /// the wallet holds.
    AmountPlusFeeExceedsBalance {
        symbol: String,
        required: String,
    },
    /// A send of another asset: the amount alone is more than its balance.
    AmountExceedsBalance {
        symbol: String,
    },
    /// A send of another asset whose amount fits, with too little gas asset
    /// for the fee.
    FeeExceedsGasBalance {
        gas_symbol: String,
        fee: String,
        chain_id: crate::registry::Chain,
    },
}

/// What the caller knows. Everything else — what the gas asset is called,
/// how many decimals a fee is quoted to — is read from the registry here.
#[derive(Debug, Clone)]
pub struct SendAffordabilityInput {
    /// The asset sent is the one the network's fees are paid in
    /// (`Chain::pays_own_fee`): the network's coin, or VeChainThor's VTHO.
    pub pays_own_fee: bool,
    pub chain_id: crate::registry::Chain,
    /// The asset being sent.
    pub symbol: String,
    /// Exact decimals, all of them: this decides whether funds leave.
    pub amount: String,
    pub network_fee: String,
    /// What the wallet holds of the asset being sent.
    pub holding_balance: String,
    /// What it holds of the chain's gas asset. Ignored when that is the
    /// asset sent, whose balance is `holding_balance`.
    pub gas_balance: Option<String>,
}

/// Can this send land?
///
/// Naming the chain is enough: which asset pays its fees, and what that is
/// called, are registry facts.
///
/// The verdict is an enum, not a sentence: the wording is localized in the
/// front end's own bundle.
pub fn send_affordability(input: SendAffordabilityInput) -> SendAffordability {
    if !input.pays_own_fee && input.gas_balance.is_none() {
        return SendAffordability::Unavailable;
    }
    let gas_symbol = input.chain_id.fee_holding_template().symbol;
    use crate::amount::decimal::{add, compare};
    use std::cmp::Ordering::Greater;
    // An amount that is not a decimal cannot be judged, and is not sent.
    let exceeds = |a: &str, b: &str| compare(a, b).is_none_or(|o| o == Greater);

    if input.pays_own_fee {
        let Some(total) = add(&input.amount, &input.network_fee) else {
            return SendAffordability::Unavailable;
        };
        if exceeds(&total, &input.holding_balance) {
            return SendAffordability::AmountPlusFeeExceedsBalance {
                symbol: input.symbol,
                required: total,
            };
        }
        return SendAffordability::Affordable;
    }

    if exceeds(&input.amount, &input.holding_balance) {
        return SendAffordability::AmountExceedsBalance {
            symbol: input.symbol,
        };
    }
    match input.gas_balance {
        Some(gas_balance) if exceeds(&input.network_fee, &gas_balance) => {
            SendAffordability::FeeExceedsGasBalance {
                gas_symbol,
                fee: crate::amount::decimal::canonical(&input.network_fee)
                    .unwrap_or(input.network_fee),
                chain_id: input.chain_id,
            }
        }
        _ => SendAffordability::Affordable,
    }
}

/// Can this send be made? `asset` is `None` when the holding is missing or on
/// a chain core does not know.
pub fn validate_send_preflight(
    wallet_found: bool,
    asset: Option<&SendAsset>,
    available_balance: &str,
    destination_address: &str,
    amount_input: &str,
) -> Result<SendPreflight, SendError> {
    if !wallet_found {
        return Err(SendError::Invalid("Select a wallet".into()));
    }
    let asset = asset.ok_or_else(|| SendError::Invalid("Select an asset".into()))?;
    if !asset.is_sendable() {
        return Err(SendError::refused(
            "%@ transfers are not enabled yet.",
            [&asset.symbol],
        ));
    }

    let normalized_destination_address = destination_address.trim().to_string();
    if normalized_destination_address.is_empty() {
        return Err(SendError::Invalid("Enter a destination address".into()));
    }

    let amount_input = amount_input.trim();
    let exact = crate::amount::decimal::canonical(amount_input)
        .ok_or_else(|| SendError::Invalid("Enter a valid amount".into()))?;
    if !asset.allows_zero_amount() && crate::amount::decimal::is_zero(&exact) {
        return Err(SendError::Invalid("Enter a valid amount".into()));
    }
    if crate::amount::decimal::compare(&exact, available_balance)
        .is_none_or(|o| o == std::cmp::Ordering::Greater)
    {
        return Err(SendError::Invalid(
            "Amount exceeds the available balance".into(),
        ));
    }

    let token = asset.token();
    Ok(SendPreflight {
        chain: asset.chain,
        symbol: asset.symbol.clone(),
        normalized_destination_address,
        amount: amount_input.to_string(),
        token_contract_address: token.map(|token| token.contract.clone()),
        token_decimals: token.map(|token| token.decimals),
    })
}

// ── FFI surface ─────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests;
