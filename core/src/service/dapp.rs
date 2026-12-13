//! A wallet connected to dApps in a front end's browser: a Cardano wallet
//! through CIP-30, here, and a Bitcoin wallet through the providers Bitcoin
//! dapps call, in [`btc`].
//!
//! The front end injects [`dapp_provider_script`] for the wallet's network
//! into each https page's main frame, posts every call the page makes to
//! [`WalletService::dapp_request`]
//! with the page's origin as the platform reports it, and hands the answer
//! back unread. Core decides everything else: whether the origin is
//! connected, what each read returns, and the review of each signature,
//! which the front end shows and the user approves with
//! [`WalletService::approve_dapp_request`] or declines with
//! [`decline_dapp_request`]. An approval names the review's digest, and
//! core reviews the request again before signing: a transaction whose
//! inputs or outputs changed since is refused.
//!
//! The connected origins are core's, per wallet. A page that is not
//! connected reads nothing; connecting asks the user once.

use super::*;
use crate::registry::cardano_asset::CardanoAssetId;
use crate::send::cardano::CardanoInput;
use crate::send::cardano_dapp::{
    Credential, DappOutput, DappPlan, DappSigner, DappTransaction, DappWallet, OutputReference,
    StakeChange, payment_credential,
};
use crate::service::wallet_actions::{WalletAction, offers};
use crate::store::state::{WalletSigning, WalletState};
use serde_json::{Value, json};
use std::collections::BTreeMap;

mod btc;
pub use btc::{DappMessageReview, DappPaymentReview, DappPsbtReview};

/// A page origin a wallet is connected to, and when it connected, as Unix
/// seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DappConnection {
    pub origin: String,
    pub connected_at: i64,
}

/// What a front end does with a page's request.
// UniFFI lowers a variant's fields by value and has no `Box`, and one reply
// is built per call, so the approval stays inline.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Enum)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum DappReply {
    /// Hand this JSON back to the page.
    Answer { json: String },
    /// Show this to the user, then answer with `approve_dapp_request` or
    /// `decline_dapp_request`.
    Approval { approval: DappApproval },
}

/// A request the user approves before core answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DappApproval {
    pub request: DappApprovalRequest,
    /// What `approve_dapp_request` takes back: the hash of the request and
    /// of this review.
    pub digest: String,
    /// Whether approving it signs, with the wallet's password where it has
    /// one.
    pub signs: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Enum)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum DappApprovalRequest {
    /// Connect the page: let it read the wallet's addresses and balance,
    /// and ask it to sign.
    Connect,
    SignTransaction {
        review: DappTransactionReview,
    },
    SignData {
        review: DappDataReview,
    },
    /// Sign a Bitcoin dapp's PSBT.
    SignPsbt {
        review: DappPsbtReview,
    },
    /// Sign a message from one of a Bitcoin wallet's addresses.
    SignMessage {
        review: DappMessageReview,
    },
}

/// A transaction as it touches the wallet. Amounts are decimal, ADA's in
/// ADA and each asset's in its own decimals; a change is negative where the
/// wallet pays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DappTransactionReview {
    pub transaction_id: String,
    /// What comes back to the wallet's addresses less what its keys give
    /// up: each input, reward withdrawal and deposit refund it signs for.
    pub ada_change: String,
    pub asset_changes: Vec<DappAssetAmount>,
    pub fee: String,
    /// Its outputs to addresses that are not the wallet's.
    pub outputs: Vec<DappOutputReview>,
    /// The ADA the collateral the wallet signs for loses if a script fails;
    /// `None` when it signs for none.
    pub collateral: Option<String>,
    /// The assets it mints, positive, or burns, negative.
    pub mint: Vec<DappAssetAmount>,
    pub stake_actions: Vec<DappStakeAction>,
    /// Its CIP-20 message.
    pub message: Option<String>,
    pub runs_scripts: bool,
    /// Whether keys other than the wallet's sign it too.
    pub others_sign: bool,
    /// The address each key the wallet signs with is for: a payment key's
    /// address, or the stake key's reward address.
    pub signs_with: Vec<String>,
}

/// Some amount of a native asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DappAssetAmount {
    pub policy_id: String,
    /// The asset name, hex.
    pub asset_name: String,
    /// The asset name as text, without a CIP-67 label, where it reads as
    /// text.
    pub name: Option<String>,
    pub amount: String,
}

/// An output to an address that is not the wallet's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DappOutputReview {
    pub address: String,
    pub ada: String,
    pub assets: Vec<DappAssetAmount>,
    /// Whether a script's credential holds it: a smart contract.
    pub is_script: bool,
}

/// What a transaction does to the wallet's stake key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Enum)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum DappStakeAction {
    /// Registers it, paying `deposit` ADA; `None` where the certificate
    /// leaves the deposit to the protocol.
    Register { deposit: Option<String> },
    /// Deregisters it, refunding `refund` ADA.
    Deregister { refund: Option<String> },
    /// Delegates its stake to the pool `pool1…`.
    DelegateStake { pool: String },
    /// Delegates its vote to the DRep `drep1…`, or a predefined DRep's name.
    DelegateVote { drep: String },
    /// Withdraws `amount` ADA of its rewards.
    Withdraw { amount: String },
}

/// Data a page asks the wallet to sign with CIP-8.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DappDataReview {
    /// The address that signs it.
    pub address: String,
    /// Whether the stake key signs it: the address is the reward address.
    pub stake_key: bool,
    /// The data as text, where it reads as text.
    pub text: Option<String>,
    pub hex: String,
}

// ── The page's side: requests and CIP-30's answers

const INVALID_REQUEST: i64 = -1;
const INTERNAL_ERROR: i64 = -2;
const REFUSED: i64 = -3;
const PROOF_GENERATION: i64 = 1;
const TX_USER_DECLINED: i64 = 2;
const ADDRESS_NOT_PK: i64 = 2;
const DATA_USER_DECLINED: i64 = 3;
const SEND_FAILURE: i64 = 2;

/// The most collateral a page may ask for, as CIP-30 suggests: 5 ADA.
const COLLATERAL_LIMIT: u64 = 5_000_000;

/// One of CIP-30's errors.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PageError {
    Api(i64, String),
    TxSign(i64, String),
    DataSign(i64, String),
    TxSend(i64, String),
    /// A page past the last, with how many pages there are.
    Paginate(u64),
}

impl PageError {
    fn invalid(info: impl std::fmt::Display) -> Self {
        Self::Api(INVALID_REQUEST, info.to_string())
    }

    fn json(&self) -> Value {
        match self {
            Self::Api(code, info)
            | Self::TxSign(code, info)
            | Self::DataSign(code, info)
            | Self::TxSend(code, info) => json!({"code": code, "info": info}),
            Self::Paginate(pages) => json!({"maxSize": pages}),
        }
    }

    /// The refusal a front end shows when it hands an approval back.
    fn refusal(self) -> SpectraBridgeError {
        match self {
            Self::Api(_, info)
            | Self::TxSign(_, info)
            | Self::DataSign(_, info)
            | Self::TxSend(_, info) => SpectraBridgeError::invalid(info),
            Self::Paginate(_) => SpectraBridgeError::invalid("A page past the last"),
        }
    }
}

impl From<SpectraBridgeError> for PageError {
    fn from(error: SpectraBridgeError) -> Self {
        Self::Api(INTERNAL_ERROR, error.to_string())
    }
}

impl From<crate::api::error::ApiError> for PageError {
    fn from(error: crate::api::error::ApiError) -> Self {
        Self::Api(INTERNAL_ERROR, error.to_string())
    }
}

/// A page's call: `{id, method, params}`, as the provider script posts it.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct PageRequest {
    #[serde(skip)]
    id: Value,
    method: String,
    params: Vec<Value>,
}

impl PageRequest {
    fn parse(text: &str) -> Result<Self, (Value, PageError)> {
        let value: Value = serde_json::from_str(text)
            .map_err(|_| (Value::Null, PageError::invalid("A request is JSON")))?;
        let id = value.get("id").cloned().unwrap_or(Value::Null);
        let method = value
            .get("method")
            .and_then(Value::as_str)
            .ok_or_else(|| (id.clone(), PageError::invalid("A request names its method")))?
            .to_string();
        let params = match value.get("params") {
            None | Some(Value::Null) => vec![],
            Some(Value::Array(params)) => params.clone(),
            Some(_) => {
                return Err((id, PageError::invalid("A request's params are an array")));
            }
        };
        Ok(Self { id, method, params })
    }

    /// The parameter at `index`, where the page gave one.
    fn param(&self, index: usize) -> Option<&Value> {
        self.params.get(index).filter(|value| !value.is_null())
    }

    fn text(&self, index: usize, what: &str) -> Result<&str, PageError> {
        self.param(index)
            .and_then(Value::as_str)
            .ok_or_else(|| PageError::invalid(format!("{what} is a string")))
    }

    fn answer(&self, outcome: Result<Value, PageError>) -> String {
        answer(&self.id, outcome)
    }
}

fn answer(id: &Value, outcome: Result<Value, PageError>) -> String {
    match outcome {
        Ok(result) => json!({"id": id, "result": result}),
        Err(error) => json!({"id": id, "error": error.json()}),
    }
    .to_string()
}

/// A page's origin, `https://host` or `https://host:port`, in one
/// spelling. Only an https page connects.
fn page_origin(origin: &str) -> Result<String, SpectraBridgeError> {
    let origin = origin.trim().trim_end_matches('/').to_ascii_lowercase();
    let host = origin
        .strip_prefix("https://")
        .ok_or_else(|| SpectraBridgeError::invalid("Only an https page connects to a wallet"))?;
    if host.is_empty()
        || host.starts_with(':')
        || host
            .chars()
            .any(|c| "/?#@ \\".contains(c) || c.is_control())
    {
        return Err(SpectraBridgeError::invalid(
            "A page's origin is its scheme, host and port",
        ));
    }
    Ok(match host.strip_suffix(":443") {
        Some(host) => format!("https://{host}"),
        None => origin,
    })
}

/// The answer to a page's request the user declined: CIP-30's
/// `UserDeclined` for a signature, and `Refused` for a connection; a
/// Bitcoin page's user rejection.
#[uniffi::export]
pub fn decline_dapp_request(request: String) -> String {
    match PageRequest::parse(&request) {
        Err((id, error)) => answer(&id, Err(error)),
        Ok(request) => request.answer(Err(match request.method.as_str() {
            "connect" | "signPsbt" | "signMessage" => btc::declined(),
            "signTx" => PageError::TxSign(
                TX_USER_DECLINED,
                "The user declined to sign the transaction".into(),
            ),
            "signData" => PageError::DataSign(
                DATA_USER_DECLINED,
                "The user declined to sign the data".into(),
            ),
            _ => PageError::Api(REFUSED, "The user declined to connect".into()),
        })),
    }
}

/// The script a front end's browser injects at document start into each
/// https page's main frame for a wallet on `chain`: CIP-30's
/// `window.cardano.spectra` on Cardano, and on Bitcoin Sats Connect's
/// `request` and Babylon's `window.btcwallet`. Each posts every call to the
/// `spectraDapp` message handler or web message listener. `None` for a
/// network whose wallets connect to no dapps.
#[uniffi::export]
pub fn dapp_provider_script(chain: Chain) -> Option<String> {
    use base64::Engine;
    let script = match chain.mainnet_counterpart() {
        _ if !chain.connects_dapps() => return None,
        Chain::Bitcoin => include_str!("dapp_bitcoin_provider.js")
            .replace("__SPECTRA_NETWORK__", btc::network_name(chain)),
        _ => include_str!("dapp_provider.js").to_string(),
    };
    let icon = base64::engine::general_purpose::STANDARD
        .encode(include_str!("../../../icons/appicon/SpectraLogo-Light.svg"));
    Some(script.replace(
        "__SPECTRA_ICON__",
        &format!("data:image/svg+xml;base64,{icon}"),
    ))
}

/// Whether a front end's dapp browser may open now: not while Tor is on. A
/// web view makes its own connections, past the routing core gives its own
/// requests, and its WebRTC reaches the network over UDP, which no proxy
/// carries; no web view offers a switch for it, so a page could learn the
/// device's IP address around Tor. A front end asks again whenever Tor's
/// status changes and closes a browser that may no longer be open.
#[uniffi::export]
pub fn dapp_browser_opens() -> bool {
    !crate::api::tor::tor_wanted()
}

// ── Formatting

fn ada(lovelace: u64) -> String {
    crate::amount::decimal::from_units(u128::from(lovelace), 6)
}

fn signed(units: i128, decimals: u32) -> String {
    let magnitude = crate::amount::decimal::from_units(units.unsigned_abs(), decimals);
    if units < 0 {
        format!("-{magnitude}")
    } else {
        magnitude
    }
}

/// An asset's name as text: without a CIP-67 label, where what is left is
/// printable UTF-8.
fn asset_text(name: &[u8]) -> Option<String> {
    const LABELS: [[u8; 4]; 4] = [
        [0x00, 0x06, 0x43, 0xb0],
        [0x00, 0x0d, 0xe1, 0x40],
        [0x00, 0x14, 0xdf, 0x10],
        [0x00, 0x1b, 0xc2, 0x80],
    ];
    let name = match name.get(..4) {
        Some(prefix) if LABELS.iter().any(|label| label == prefix) => &name[4..],
        _ => name,
    };
    std::str::from_utf8(name)
        .ok()
        .filter(|text| !text.is_empty() && !text.chars().any(char::is_control))
        .map(str::to_owned)
}

fn asset_amount(
    asset: &CardanoAssetId,
    units: i128,
    decimals: &std::collections::HashMap<CardanoAssetId, u8>,
) -> DappAssetAmount {
    DappAssetAmount {
        policy_id: hex::encode(asset.policy),
        asset_name: hex::encode(&asset.name),
        name: asset_text(&asset.name),
        amount: signed(units, u32::from(decimals.get(asset).copied().unwrap_or(0))),
    }
}

/// An address's text: bech32 for a Shelley address or a reward account,
/// base58 for a Byron one.
fn address_text(address: &[u8]) -> String {
    let header = address.first().copied().unwrap_or(0);
    let mainnet = header & 0x0f == 1;
    let hrp = match header >> 4 {
        0..=7 if mainnet => "addr",
        0..=7 => "addr_test",
        14 | 15 if mainnet => "stake",
        14 | 15 => "stake_test",
        _ => return bs58::encode(address).into_string(),
    };
    bech32::encode::<bech32::Bech32>(bech32::Hrp::parse(hrp).expect("a valid hrp"), address)
        .unwrap_or_else(|_| hex::encode(address))
}

/// An address a page names, hex or bech32, as raw bytes.
fn page_address(text: &str) -> Result<Vec<u8>, PageError> {
    if let Ok(bytes) = hex::decode(text) {
        return Ok(bytes);
    }
    match bech32::decode(text) {
        Ok((hrp, bytes))
            if ["addr", "addr_test", "stake", "stake_test"].contains(&hrp.as_str()) =>
        {
            Ok(bytes)
        }
        _ => Err(PageError::invalid("An address is hex or bech32")),
    }
}

fn digest(wallet_id: &str, origin: &str, request: &PageRequest, review: &impl Serialize) -> String {
    let bytes = serde_json::to_vec(&(wallet_id, origin, request, review))
        .expect("a request and its review serialize");
    hex::encode(crate::derivation::primitives::blake2b::<32>(&[&bytes]))
}

/// The page of `items` a page asked for, or all of them.
fn paginated<T: Clone>(items: &[T], paginate: Option<&Value>) -> Result<Vec<T>, PageError> {
    let Some(paginate) = paginate else {
        return Ok(items.to_vec());
    };
    let field = |name| paginate.get(name).and_then(Value::as_u64);
    let (Some(page), Some(limit)) = (field("page"), field("limit").filter(|limit| *limit > 0))
    else {
        return Err(PageError::invalid(
            "A page is a page number and a limit above zero",
        ));
    };
    let pages = (items.len() as u64).div_ceil(limit);
    if page > 0 && page >= pages {
        return Err(PageError::Paginate(pages));
    }
    Ok(items
        .iter()
        .skip(usize::try_from(page.saturating_mul(limit)).unwrap_or(usize::MAX))
        .take(usize::try_from(limit).unwrap_or(usize::MAX))
        .cloned()
        .collect())
}

/// The outputs that reach `lovelace` and `assets` together, those holding
/// an asset still short first, then the largest; `None` where all of them
/// fall short.
fn covering<'a>(
    utxos: &'a [CardanoInput],
    lovelace: u64,
    assets: &BTreeMap<CardanoAssetId, u64>,
) -> Option<Vec<&'a CardanoInput>> {
    let mut short: BTreeMap<String, u64> = assets
        .iter()
        .map(|(asset, quantity)| (asset.identifier(), *quantity))
        .collect();
    short.retain(|_, quantity| *quantity > 0);
    let mut ada_short = lovelace;
    let mut sorted: Vec<&CardanoInput> = utxos.iter().collect();
    sorted.sort_by_key(|a| std::cmp::Reverse(a.lovelace));
    let mut chosen = vec![];
    let mut take =
        |input: &'a CardanoInput, short: &mut BTreeMap<String, u64>, ada_short: &mut u64| {
            *ada_short = ada_short.saturating_sub(input.lovelace);
            for held in &input.assets {
                if let Some(quantity) = short.get_mut(&held.asset) {
                    *quantity = quantity.saturating_sub(held.quantity);
                }
            }
            short.retain(|_, quantity| *quantity > 0);
            chosen.push(input);
        };
    let mut rest = vec![];
    for input in sorted {
        if input
            .assets
            .iter()
            .any(|held| short.contains_key(&held.asset))
        {
            take(input, &mut short, &mut ada_short);
        } else {
            rest.push(input);
        }
    }
    for input in rest {
        if ada_short == 0 {
            break;
        }
        take(input, &mut short, &mut ada_short);
    }
    (ada_short == 0 && short.is_empty()).then_some(chosen)
}

/// Pure-ADA outputs reaching `amount` to stand as collateral: the smallest
/// that reaches it alone, or the three largest together.
fn collateral_for(utxos: &[CardanoInput], amount: u64) -> Option<Vec<&CardanoInput>> {
    let mut pure: Vec<&CardanoInput> = utxos.iter().filter(|u| u.assets.is_empty()).collect();
    pure.sort_by_key(|u| u.lovelace);
    if let Some(one) = pure.iter().find(|u| u.lovelace >= amount).copied() {
        return Some(vec![one]);
    }
    let largest: Vec<_> = pure.into_iter().rev().take(3).collect();
    (largest.iter().map(|u| u.lovelace).sum::<u64>() >= amount).then_some(largest)
}

/// A coin as a page gives it: a number, a decimal string, or hex CBOR.
fn coin(value: &Value) -> Option<u64> {
    match value {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => match crate::send::cardano_dapp::parse_value(text) {
            Ok((lovelace, assets)) if assets.is_empty() => Some(lovelace),
            _ => text.parse().ok(),
        },
        _ => None,
    }
}

fn hex_answer(bytes: Result<Vec<u8>, crate::send::error::SendError>) -> Result<Value, PageError> {
    bytes
        .map(|bytes| Value::String(hex::encode(bytes)))
        .map_err(|error| PageError::Api(INTERNAL_ERROR, error.to_string()))
}

// ── The wallet's side

/// The connected wallet: its network, its own address and what core holds
/// for it.
struct DappContext {
    wallet: WalletState,
    chain: Chain,
    address: String,
}

impl DappContext {
    fn is_mainnet(&self) -> bool {
        !self.chain.is_testnet()
    }

    /// Its reward account, raw, where its address names a stake key.
    fn reward_account(&self) -> Option<Vec<u8>> {
        let hash = crate::derivation::cardano::cardano_stake_key_hash(&self.address).ok()??;
        Some([&[0xe0 | u8::from(self.is_mainnet())][..], &hash].concat())
    }
}

impl WalletService {
    async fn dapp_context(&self, wallet_id: &str) -> Result<DappContext, SpectraBridgeError> {
        let wallet = self.stored_wallet(wallet_id).await?;
        let address = wallet.address_on(wallet.chain_id).map(str::to_owned);
        match address {
            Some(address) if offers(&wallet, WalletAction::Dapps) => Ok(DappContext {
                chain: wallet.chain_id,
                wallet,
                address,
            }),
            _ => Err(SpectraBridgeError::invalid(
                "This wallet does not connect to dapps",
            )),
        }
    }

    async fn dapp_connected(
        &self,
        wallet_id: &str,
        origin: &str,
    ) -> Result<bool, SpectraBridgeError> {
        Ok(self
            .dapp_connections(wallet_id.to_string())
            .await?
            .iter()
            .any(|connection| connection.origin == origin))
    }

    async fn dapp_client(&self, chain: Chain) -> Result<KoiosClient, SpectraBridgeError> {
        Ok(KoiosClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Utxo])
                .await?,
        ))
    }

    /// The wallet as a transaction or a signature is weighed against it.
    async fn dapp_wallet(
        &self,
        context: &DappContext,
        client: &KoiosClient,
    ) -> Result<DappWallet, SpectraBridgeError> {
        let owned = self
            .cardano_owned_addresses(client, context.chain, &context.address)
            .await?;
        Ok(DappWallet {
            addresses: owned
                .into_iter()
                .map(|owned| {
                    Ok((
                        crate::derivation::cardano::decode_cardano_addr_bytes(&owned.address)?,
                        owned.path,
                    ))
                })
                .collect::<Result<_, crate::derivation::error::DerivationError>>()?,
            stake_key_hash: crate::derivation::cardano::cardano_stake_key_hash(&context.address)?,
            signs_stake: context.wallet.xpub.is_some()
                && matches!(context.wallet.signing, WalletSigning::SeedPhrase { .. }),
            is_mainnet: context.is_mainnet(),
        })
    }

    /// Everything a request reads or asks; an approval for what needs one.
    async fn dapp_answer(
        &self,
        wallet_id: &str,
        origin: &str,
        context: &DappContext,
        request: &PageRequest,
    ) -> Result<Result<Value, DappApproval>, PageError> {
        let connected = self.dapp_connected(wallet_id, origin).await?;
        let method = request.method.as_str();
        match method {
            "isEnabled" => return Ok(Ok(Value::Bool(connected))),
            "enable" if connected => return Ok(Ok(Value::Bool(true))),
            "enable" => {
                return Ok(Err(self.dapp_approval(
                    wallet_id,
                    origin,
                    request,
                    DappApprovalRequest::Connect,
                )));
            }
            _ if !connected => {
                return Err(PageError::Api(
                    REFUSED,
                    "This page is not connected to the wallet".into(),
                ));
            }
            _ => {}
        }
        let client = self.dapp_client(context.chain).await?;
        let utxos = || self.cardano_inputs(context.chain, &context.address);
        let encoded = |inputs: Vec<&CardanoInput>| -> Result<Value, PageError> {
            inputs
                .into_iter()
                .map(|input| hex_answer(crate::send::cardano::encode_unspent_output(input)))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::Array)
        };
        Ok(Ok(match method {
            "getExtensions" => json!([]),
            "getNetworkId" => json!(u8::from(context.is_mainnet())),
            "getUtxos" => {
                let utxos = utxos().await?;
                let chosen = match request.param(0) {
                    None => utxos.iter().collect(),
                    Some(amount) => {
                        let amount = amount
                            .as_str()
                            .ok_or_else(|| PageError::invalid("An amount is a value's hex CBOR"))?;
                        let (lovelace, assets) = crate::send::cardano_dapp::parse_value(amount)
                            .map_err(PageError::invalid)?;
                        match covering(&utxos, lovelace, &assets) {
                            Some(chosen) => chosen,
                            None => return Ok(Ok(Value::Null)),
                        }
                    }
                };
                encoded(paginated(&chosen, request.param(1))?)?
            }
            "getCollateral" => {
                let amount = match request.param(0).and_then(|params| params.get("amount")) {
                    None => COLLATERAL_LIMIT,
                    Some(amount) => coin(amount)
                        .ok_or_else(|| PageError::invalid("A collateral amount is a coin"))?,
                };
                if amount > COLLATERAL_LIMIT {
                    return Err(PageError::invalid("Collateral is at most 5 ADA"));
                }
                match collateral_for(&utxos().await?, amount) {
                    Some(chosen) => encoded(chosen)?,
                    None => Value::Null,
                }
            }
            "getBalance" => hex_answer(crate::send::cardano::encode_balance(&utxos().await?))?,
            "getUsedAddresses" => {
                let wallet = self.dapp_wallet(context, &client).await?;
                let addresses: Vec<Value> = wallet
                    .addresses
                    .iter()
                    .map(|(address, _)| Value::String(hex::encode(address)))
                    .collect();
                Value::Array(paginated(&addresses, request.param(0))?)
            }
            "getUnusedAddresses" => json!([]),
            "getChangeAddress" => Value::String(hex::encode(
                crate::derivation::cardano::decode_cardano_addr_bytes(&context.address)
                    .map_err(|error| PageError::Api(INTERNAL_ERROR, error.to_string()))?,
            )),
            "getRewardAddresses" => json!(
                context
                    .reward_account()
                    .map(hex::encode)
                    .into_iter()
                    .collect::<Vec<_>>()
            ),
            "signTx" => {
                let (review, ..) = self.dapp_transaction(context, &client, request).await?;
                return Ok(Err(self.dapp_approval(
                    wallet_id,
                    origin,
                    request,
                    DappApprovalRequest::SignTransaction { review },
                )));
            }
            "signData" => {
                let (review, ..) = self.dapp_data(context, &client, request).await?;
                return Ok(Err(self.dapp_approval(
                    wallet_id,
                    origin,
                    request,
                    DappApprovalRequest::SignData { review },
                )));
            }
            "submitTx" => {
                let transaction = request.text(0, "A transaction")?;
                DappTransaction::parse(transaction).map_err(PageError::invalid)?;
                let sender = KoiosClient::new(
                    self.endpoints_for(context.chain, &[EndpointCapability::Broadcast])
                        .await?,
                );
                Value::String(
                    sender
                        .submit_tx(transaction)
                        .await
                        .map_err(|error| PageError::TxSend(SEND_FAILURE, error.to_string()))?,
                )
            }
            _ => return Err(PageError::invalid(format!("No method {method}"))),
        }))
    }

    /// Keep `origin` connected to `wallet_id`.
    async fn save_dapp_connection(
        &self,
        wallet_id: &str,
        origin: &str,
    ) -> Result<(), SpectraBridgeError> {
        let db = self.bound_database().await?;
        let (id, page) = (wallet_id.to_string(), origin.to_string());
        tokio::task::spawn_blocking(move || {
            crate::wallet_db::dapp_connection_save(&db, &id, &page)
        })
        .await
        .map_err(SpectraBridgeError::failure)??;
        Ok(())
    }

    fn dapp_approval(
        &self,
        wallet_id: &str,
        origin: &str,
        request: &PageRequest,
        approval: DappApprovalRequest,
    ) -> DappApproval {
        DappApproval {
            digest: digest(wallet_id, origin, request, &approval),
            signs: !matches!(approval, DappApprovalRequest::Connect),
            request: approval,
        }
    }

    /// A `signTx` request's transaction, what it does to the wallet and its
    /// review. Refuses one the wallet cannot sign as asked.
    async fn dapp_transaction(
        &self,
        context: &DappContext,
        client: &KoiosClient,
        request: &PageRequest,
    ) -> Result<(DappTransactionReview, DappTransaction, DappPlan, DappWallet), PageError> {
        let transaction = DappTransaction::parse(request.text(0, "A transaction")?)
            .map_err(PageError::invalid)?;
        let partial = match request.param(1) {
            None => false,
            Some(partial) => partial
                .as_bool()
                .ok_or_else(|| PageError::invalid("partialSign is true or false"))?,
        };
        let references: Vec<OutputReference> = transaction
            .inputs
            .iter()
            .chain(&transaction.collateral)
            .copied()
            .collect();
        let mut resolved = BTreeMap::new();
        let names: Vec<String> = references.iter().map(OutputReference::koios).collect();
        for (output, spent) in client.fetch_outputs(&names).await? {
            if spent {
                return Err(PageError::invalid(
                    "An input of the transaction is already spent",
                ));
            }
            let reference = OutputReference {
                tx_hash: hex::decode(&output.tx_hash)
                    .ok()
                    .and_then(|hash| hash.try_into().ok())
                    .ok_or_else(|| PageError::invalid("Koios named an output by a bad hash"))?,
                index: output.tx_index,
            };
            resolved.insert(
                reference,
                DappOutput {
                    address: crate::derivation::cardano::decode_cardano_addr_bytes(&output.address)
                        .map_err(|error| PageError::Api(INTERNAL_ERROR, error.to_string()))?,
                    lovelace: output.lovelace,
                    assets: output
                        .assets
                        .iter()
                        .map(|asset| Ok((asset.id()?, asset.amount()?)))
                        .collect::<Result<_, crate::api::error::ApiError>>()?,
                },
            );
        }
        let wallet = self.dapp_wallet(context, client).await?;
        let plan = transaction
            .plan(&wallet, &resolved)
            .map_err(PageError::invalid)?;
        if plan.signers.is_empty() {
            return Err(PageError::TxSign(
                PROOF_GENERATION,
                "Nothing in this transaction is this wallet's to sign".into(),
            ));
        }
        if plan.others_sign && !partial {
            return Err(PageError::TxSign(
                PROOF_GENERATION,
                "The transaction needs other keys' signatures too".into(),
            ));
        }
        let mut assets: Vec<CardanoAssetId> = plan
            .asset_changes
            .keys()
            .chain(transaction.mint.keys())
            .chain(plan.outputs.iter().flat_map(|output| output.assets.keys()))
            .cloned()
            .collect();
        assets.sort();
        assets.dedup();
        let decimals = if assets.is_empty() {
            Default::default()
        } else {
            client.fetch_asset_decimals(&assets).await?
        };
        let pool_id = |pool: &[u8; 28]| {
            bech32::encode::<bech32::Bech32>(bech32::Hrp::parse("pool").expect("a valid hrp"), pool)
                .unwrap_or_else(|_| hex::encode(pool))
        };
        let mut stake_actions: Vec<DappStakeAction> = plan
            .stake_changes
            .iter()
            .map(|change| {
                Ok(match change {
                    StakeChange::Register { deposit } => DappStakeAction::Register {
                        deposit: deposit.map(ada),
                    },
                    StakeChange::Deregister { refund } => DappStakeAction::Deregister {
                        refund: refund.map(ada),
                    },
                    StakeChange::DelegateStake { pool } => DappStakeAction::DelegateStake {
                        pool: pool_id(pool),
                    },
                    StakeChange::DelegateVote { drep } => DappStakeAction::DelegateVote {
                        drep: drep.id().map_err(PageError::invalid)?,
                    },
                })
            })
            .collect::<Result<_, PageError>>()?;
        if plan.withdrawal > 0 {
            stake_actions.push(DappStakeAction::Withdraw {
                amount: ada(plan.withdrawal),
            });
        }
        let review = DappTransactionReview {
            transaction_id: hex::encode(transaction.id),
            ada_change: signed(plan.ada_change, 6),
            asset_changes: plan
                .asset_changes
                .iter()
                .map(|(asset, change)| asset_amount(asset, *change, &decimals))
                .collect(),
            fee: ada(transaction.fee),
            outputs: plan
                .outputs
                .iter()
                .map(|output| DappOutputReview {
                    address: address_text(&output.address),
                    ada: ada(output.lovelace),
                    assets: output
                        .assets
                        .iter()
                        .map(|(asset, quantity)| {
                            asset_amount(asset, i128::from(*quantity), &decimals)
                        })
                        .collect(),
                    is_script: matches!(
                        payment_credential(&output.address),
                        Some(Credential::Script(_))
                    ),
                })
                .collect(),
            collateral: plan.collateral.map(ada),
            mint: transaction
                .mint
                .iter()
                .map(|(asset, quantity)| asset_amount(asset, *quantity, &decimals))
                .collect(),
            stake_actions,
            message: transaction.message.clone(),
            runs_scripts: transaction.runs_scripts,
            others_sign: plan.others_sign,
            signs_with: plan
                .signers
                .iter()
                .map(|signer| match signer {
                    DappSigner::Payment { address, .. } => address_text(address),
                    DappSigner::Stake => context
                        .reward_account()
                        .map(|account| address_text(&account))
                        .unwrap_or_default(),
                })
                .collect(),
        };
        Ok((review, transaction, plan, wallet))
    }

    /// A `signData` request's address, the key that signs for it, and its
    /// review.
    async fn dapp_data(
        &self,
        context: &DappContext,
        client: &KoiosClient,
        request: &PageRequest,
    ) -> Result<(DappDataReview, Vec<u8>, DappSigner, Vec<u8>), PageError> {
        let address = page_address(request.text(0, "An address")?)?;
        let payload = hex::decode(request.text(1, "A payload")?)
            .map_err(|_| PageError::invalid("A payload is hex"))?;
        if matches!(payment_credential(&address), Some(Credential::Script(_))) {
            return Err(PageError::DataSign(
                ADDRESS_NOT_PK,
                "A script's address has no key to sign with".into(),
            ));
        }
        let wallet = self.dapp_wallet(context, client).await?;
        let signer = if let Some((_, path)) = wallet.addresses.iter().find(|(a, _)| *a == address) {
            DappSigner::Payment {
                address: address.clone(),
                path: *path,
            }
        } else if Some(&address) == context.reward_account().as_ref() && wallet.signs_stake {
            DappSigner::Stake
        } else {
            return Err(PageError::DataSign(
                PROOF_GENERATION,
                "This wallet does not hold the address's key".into(),
            ));
        };
        let text = String::from_utf8(payload.clone()).ok().filter(|text| {
            !text
                .chars()
                .any(|c| c.is_control() && !"\n\r\t".contains(c))
        });
        let review = DappDataReview {
            address: address_text(&address),
            stake_key: signer == DappSigner::Stake,
            text,
            hex: hex::encode(&payload),
        };
        Ok((review, address, signer, payload))
    }

    /// The signing key of `signer` from the wallet's secret, checked
    /// against the key hash it signs for.
    fn dapp_key(
        &self,
        identity: &crate::service::send_identity::ResolvedSendIdentity,
        signer: &DappSigner,
        stake_key_hash: Option<[u8; 28]>,
    ) -> Result<(zeroize::Zeroizing<[u8; 64]>, [u8; 32]), SpectraBridgeError> {
        let account = || {
            identity.cardano_account.as_ref().ok_or_else(|| {
                SpectraBridgeError::invalid("Only a phrase wallet signs for its account's keys")
            })
        };
        let (key, public, expected) = match signer {
            DappSigner::Payment { address, path } => {
                let (key, public) = match path {
                    None => {
                        let key = identity.private_key_array::<64>()?;
                        let public = crate::derivation::ed25519_extended::public_key(&key)?;
                        (key, public)
                    }
                    Some(path) => {
                        crate::derivation::cardano::payment_signing_key(account()?, *path)?
                    }
                };
                (key, public, payment_credential(address))
            }
            DappSigner::Stake => {
                let (key, public) = crate::derivation::cardano::stake_signing_key(account()?)?;
                (key, public, stake_key_hash.map(Credential::Key))
            }
        };
        if expected
            != Some(Credential::Key(
                crate::derivation::cardano::verification_key_hash(&public),
            ))
        {
            return Err(SpectraBridgeError::failure(
                "A Cardano key is not the one its address names",
            ));
        }
        Ok((key, public))
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl WalletService {
    /// A page's CIP-30 call, `{id, method, params}`, from `origin`, the
    /// page's origin as the browser reports it: the answer to hand back, or
    /// what the user approves first. Every call is answered: a page that may
    /// not reach the wallet, such as an http page, or a wallet that does not
    /// connect to dapps, is answered with CIP-30's `Refused`.
    pub async fn dapp_request(
        &self,
        wallet_id: String,
        origin: String,
        request: String,
    ) -> DappReply {
        let request = match PageRequest::parse(&request) {
            Ok(request) => request,
            Err((id, error)) => {
                return DappReply::Answer {
                    json: answer(&id, Err(error)),
                };
            }
        };
        let refused = |error: SpectraBridgeError| PageError::Api(REFUSED, error.to_string());
        let bitcoin = self
            .stored_wallet(&wallet_id)
            .await
            .is_ok_and(|wallet| wallet.chain_id.mainnet_counterpart() == Chain::Bitcoin);
        let outcome = async {
            let origin = page_origin(&origin).map_err(refused)?;
            let context = self.dapp_context(&wallet_id).await.map_err(refused)?;
            if bitcoin {
                self.bitcoin_dapp_answer(&wallet_id, &origin, &context, &request)
                    .await
            } else {
                self.dapp_answer(&wallet_id, &origin, &context, &request)
                    .await
            }
        }
        .await;
        match outcome {
            Ok(Err(approval)) => DappReply::Approval { approval },
            Ok(Ok(result)) => DappReply::Answer {
                json: request.answer(Ok(result)),
            },
            Err(error) => DappReply::Answer {
                json: request.answer(Err(if bitcoin {
                    btc::rpc_error(error)
                } else {
                    error
                })),
            },
        }
    }

    /// The answer to a request the user approved, `digest` its approval's:
    /// the connection made, or the signature. The request is reviewed again
    /// first, and refused where the review is no longer the one approved.
    pub async fn approve_dapp_request(
        &self,
        wallet_id: String,
        origin: String,
        request: String,
        digest: String,
        password: Option<String>,
    ) -> Result<String, SpectraBridgeError> {
        let origin = page_origin(&origin)?;
        let context = self.dapp_context(&wallet_id).await?;
        let request = PageRequest::parse(&request).map_err(|(_, error)| error.refusal())?;
        let changed = || {
            SpectraBridgeError::invalid(
                "The request changed since it was reviewed; review it again",
            )
        };
        let connects = if context.chain.mainnet_counterpart() == Chain::Bitcoin {
            "connect"
        } else {
            "enable"
        };
        if request.method != connects && !self.dapp_connected(&wallet_id, &origin).await? {
            return Err(SpectraBridgeError::invalid(
                "This page is not connected to the wallet",
            ));
        }
        let password = password.map(zeroize::Zeroizing::new);
        if connects == "connect" {
            let result = self
                .approve_bitcoin_dapp_request(
                    &wallet_id,
                    &origin,
                    &context,
                    &request,
                    &digest,
                    password.as_deref().map(String::as_str),
                )
                .await?;
            return Ok(request.answer(Ok(result)));
        }
        let identity = || {
            self.resolve_send_identity(
                context.chain,
                &wallet_id,
                password.as_deref().map(String::as_str),
            )
        };
        let result = match request.method.as_str() {
            "enable" => {
                if self
                    .dapp_approval(&wallet_id, &origin, &request, DappApprovalRequest::Connect)
                    .digest
                    != digest
                {
                    return Err(changed());
                }
                self.save_dapp_connection(&wallet_id, &origin).await?;
                Value::Bool(true)
            }
            "signTx" => {
                let client = self.dapp_client(context.chain).await?;
                let (review, transaction, plan, wallet) = self
                    .dapp_transaction(&context, &client, &request)
                    .await
                    .map_err(PageError::refusal)?;
                let approval = DappApprovalRequest::SignTransaction { review };
                if self
                    .dapp_approval(&wallet_id, &origin, &request, approval)
                    .digest
                    != digest
                {
                    return Err(changed());
                }
                let identity = identity().await?;
                let mut witnesses = Vec::with_capacity(plan.signers.len());
                for signer in &plan.signers {
                    let (key, public) = self.dapp_key(&identity, signer, wallet.stake_key_hash)?;
                    let signature =
                        crate::derivation::ed25519_extended::sign(&key, &public, &transaction.id)?;
                    witnesses.push((public, signature));
                }
                Value::String(hex::encode(crate::send::cardano_dapp::witness_set(
                    &witnesses,
                )))
            }
            "signData" => {
                let client = self.dapp_client(context.chain).await?;
                let (review, address, signer, payload) = self
                    .dapp_data(&context, &client, &request)
                    .await
                    .map_err(PageError::refusal)?;
                let approval = DappApprovalRequest::SignData { review };
                if self
                    .dapp_approval(&wallet_id, &origin, &request, approval)
                    .digest
                    != digest
                {
                    return Err(changed());
                }
                let identity = identity().await?;
                let stake_key_hash =
                    crate::derivation::cardano::cardano_stake_key_hash(&context.address)?;
                let (key, _) = self.dapp_key(&identity, &signer, stake_key_hash)?;
                let (signature, key) =
                    crate::send::message::cardano::sign_data(&key, &address, &payload)?;
                json!({"signature": signature, "key": key})
            }
            _ => {
                return Err(SpectraBridgeError::invalid(
                    "Nothing in this request needs approval",
                ));
            }
        };
        Ok(request.answer(Ok(result)))
    }

    /// The page origins `wallet_id` is connected to, the latest first.
    pub async fn dapp_connections(
        &self,
        wallet_id: String,
    ) -> Result<Vec<DappConnection>, SpectraBridgeError> {
        let db = self.bound_database().await?;
        Ok(tokio::task::spawn_blocking(move || {
            crate::wallet_db::dapp_connections_for_wallet(&db, &wallet_id)
        })
        .await
        .map_err(SpectraBridgeError::failure)??
        .into_iter()
        .map(|(origin, connected_at)| DappConnection {
            origin,
            connected_at,
        })
        .collect())
    }

    /// Disconnect `origin` from `wallet_id`: it reads nothing more until the
    /// user connects it again.
    pub async fn disconnect_dapp(
        &self,
        wallet_id: String,
        origin: String,
    ) -> Result<(), SpectraBridgeError> {
        let origin = page_origin(&origin)?;
        let db = self.bound_database().await?;
        tokio::task::spawn_blocking(move || {
            crate::wallet_db::dapp_connection_delete(&db, &wallet_id, &origin)
        })
        .await
        .map_err(SpectraBridgeError::failure)??;
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/dapp.rs"]
mod tests;
