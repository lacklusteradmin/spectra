//! The Stellar Horizon adapter: accounts, payments history, base fee and
//! envelope submission.

use crate::api::error::{ApiError, OrDecode};
use serde::{Deserialize, Serialize};

use crate::api::http::{HttpClient, RetryProfile, race};

/// SEP-29: an account that needs a memo says so in its `config.memo_required`
/// data entry, whose value is "1" (base64 `MQ==`).
fn memo_required(data: &std::collections::HashMap<String, String>) -> bool {
    data.get("config.memo_required")
        .is_some_and(|value| value == "MQ==")
}

// ── Public result types

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StellarBalance {
    /// Stroops (1 XLM = 10_000_000 stroops).
    pub stroops: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StellarHistoryEntry {
    pub txid: String,
    pub ledger: u64,
    /// Unix seconds, from Horizon's RFC 3339 `created_at`.
    pub timestamp: u64,
    pub from: String,
    pub to: String,
    pub amount_stroops: i64,
    pub fee_charged: u64,
    pub is_incoming: bool,
    /// A credit asset's `CODE:ISSUER`; absent for XLM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract: Option<String>,
    /// A credit asset's amount, an exact decimal; absent for XLM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount_display: Option<String>,
}

impl StellarHistoryEntry {
    pub(crate) fn history_entry(self) -> Option<crate::api::history_page::HistoryEntry> {
        Some(crate::api::history_page::HistoryEntry {
            txid: self.txid,
            amount: match self.amount_display {
                Some(amount) => crate::api::history_page::HistoryAmount::Decimal(amount),
                None => crate::api::history_page::HistoryAmount::signed_units(self.amount_stroops),
            },
            contract: self.contract,
            incoming: self.is_incoming,
            outcome: crate::api::history_page::HistoryOutcome::Confirmed,
            block_height: None,
            timestamp: Some(self.timestamp as f64),
            counterparty: if self.is_incoming { self.from } else { self.to },
        })
    }
}

// ── Horizon API response types

/// What merging an account depends on, from one node's latest ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StellarMergeState {
    /// `None` when the account does not exist.
    pub source: Option<StellarMergeableAccount>,
    /// Whether the destination asks for a memo (SEP-29); `None` when it
    /// does not exist.
    pub destination_memo_required: Option<bool>,
    pub ledger: u32,
    pub base_reserve: u64,
}

/// The account being merged, as the latest ledger holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StellarMergeableAccount {
    pub balance_stroops: u64,
    pub sequence: u64,
    pub subentries: u64,
    pub sponsoring: u64,
    pub sponsored: u64,
    pub auth_immutable: bool,
}

impl StellarMergeableAccount {
    /// The XLM the account must keep, in stroops, as [`minimum_balance`].
    pub fn minimum_balance(&self, base_reserve: u64) -> Result<i64, ApiError> {
        minimum_balance(
            self.subentries,
            self.sponsoring,
            self.sponsored,
            base_reserve,
        )
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct HorizonAccount {
    pub(crate) balances: Vec<HorizonBalance>,
    pub(crate) sequence: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct HorizonBalance {
    pub(crate) balance: String,
    pub(crate) asset_type: String,
    #[serde(default)]
    pub(crate) asset_code: String,
    #[serde(default)]
    pub(crate) asset_issuer: String,
    #[serde(default)]
    pub(crate) limit: String,
    #[serde(default)]
    pub(crate) buying_liabilities: String,
    #[serde(default)]
    pub(crate) selling_liabilities: String,
    #[serde(default)]
    pub(crate) is_authorized: bool,
}

/// A Stellar account's trustline to one credit asset, in stroops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StellarTrustline {
    pub asset: crate::registry::stellar_asset::StellarAsset,
    pub balance: i64,
    pub limit: i64,
    /// Committed to open offers buying the asset: room the line keeps.
    pub buying_liabilities: i64,
    /// Committed to open offers selling it: not spendable.
    pub selling_liabilities: i64,
    /// The issuer lets the account hold and move the asset.
    pub authorized: bool,
}

/// An account's balances, trustlines and reserve counts, as the latest
/// ledger holds them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StellarAccountState {
    pub native_stroops: i64,
    pub native_selling_liabilities: i64,
    pub sequence: u64,
    pub subentries: u64,
    pub sponsoring: u64,
    pub sponsored: u64,
    /// Another account sponsors the account's own entry, whose two base
    /// reserves `sponsored` then counts.
    pub account_sponsored: bool,
    pub trustlines: Vec<StellarTrustline>,
}

impl StellarAccountState {
    pub fn trustline(
        &self,
        asset: &crate::registry::stellar_asset::StellarAsset,
    ) -> Option<&StellarTrustline> {
        self.trustlines.iter().find(|line| line.asset == *asset)
    }

    /// The XLM the account must keep, in stroops, as [`minimum_balance`].
    pub fn minimum_balance(&self, base_reserve: u64) -> Result<i64, ApiError> {
        minimum_balance(
            self.subentries,
            self.sponsoring,
            self.sponsored,
            base_reserve,
        )
    }

    /// The minimum balance in base reserves, split as `(the account's own
    /// entry's, its subentries' and sponsorships' net of those sponsored for
    /// it)`: the first two, or none when its entry is sponsored. A sponsored
    /// entry whose two reserves are not among the sponsored ones, or an
    /// account with more sponsored entries than it has, is refused as
    /// undecodable.
    pub fn reserves(&self) -> Result<(u64, u64), ApiError> {
        let entry: u64 = if !self.account_sponsored {
            2
        } else if self.sponsored >= 2 {
            0
        } else {
            return Err(ApiError::decode(
                "Stellar account sponsored without its entry's reserves",
            ));
        };
        let objects = reserve_count(self.subentries, self.sponsoring, self.sponsored)?
            .checked_sub(u128::from(entry))
            .or_decode("Stellar account sponsored for more entries than it has")?;
        Ok((entry, u64::try_from(objects).map_err(ApiError::decode)?))
    }

    /// The XLM the account can send and pay fees with, in stroops: its
    /// balance less its minimum balance and what its open offers sell
    /// (stellar-core's available balance), or zero.
    pub fn spendable_native(&self, base_reserve: u64) -> Result<i64, ApiError> {
        Ok(self
            .native_stroops
            .saturating_sub(self.native_selling_liabilities)
            .saturating_sub(self.minimum_balance(base_reserve)?)
            .max(0))
    }
}

/// What a payment of lumens depends on, from one verified node's latest
/// ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StellarPaymentState {
    /// `None` when the account does not exist.
    pub sender: Option<StellarAccountState>,
    /// Whether the destination exists, when one was asked about.
    pub destination_exists: Option<bool>,
    pub base_reserve: u64,
}

/// The base reserves a Stellar account must keep (CAP-33): two, one more for
/// each subentry and each entry it sponsors, one fewer for each entry
/// sponsored for it. More entries sponsored for it than it has, which no
/// ledger holds, is refused as undecodable.
fn reserve_count(subentries: u64, sponsoring: u64, sponsored: u64) -> Result<u128, ApiError> {
    // Each count fits in 64 bits, so their `u128` total cannot overflow.
    (2 + u128::from(subentries) + u128::from(sponsoring))
        .checked_sub(u128::from(sponsored))
        .or_decode("Stellar account sponsored for more entries than it has")
}

/// The XLM a Stellar account must keep, in stroops: [`reserve_count`] base
/// reserves. A minimum beyond the `i64` a Stellar amount is, which no ledger
/// holds, is refused as undecodable.
fn minimum_balance(
    subentries: u64,
    sponsoring: u64,
    sponsored: u64,
    base_reserve: u64,
) -> Result<i64, ApiError> {
    reserve_count(subentries, sponsoring, sponsored)?
        .checked_mul(u128::from(base_reserve))
        .and_then(|stroops| i64::try_from(stroops).ok())
        .or_decode("Stellar minimum balance out of range")
}

/// A ledger's base reserve, in stroops: UInt32 in its header, so a larger one
/// is not the ledger's.
fn base_reserve_of(ledger: &serde_json::Value) -> Result<u64, ApiError> {
    ledger["base_reserve_in_stroops"]
        .as_u64()
        .filter(|reserve| *reserve <= u64::from(u32::MAX))
        .or_decode("ledgers: missing or out-of-range base_reserve_in_stroops")
}

/// What a credit-asset payment or trustline depends on, from one verified
/// node's latest ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StellarAssetState {
    /// `None` when the account does not exist.
    pub holder: Option<StellarAccountState>,
    /// The destination, when one was asked about; `None` inside when it does
    /// not exist.
    pub destination: Option<Option<StellarAccountState>>,
    pub issuer_exists: bool,
    pub base_reserve: u64,
}

#[derive(Debug, Deserialize)]
struct HorizonAccountState {
    balances: Vec<HorizonBalance>,
    sequence: String,
    // UInt32 on the ledger, as the reserve's counts are.
    subentry_count: u32,
    #[serde(default)]
    num_sponsoring: u32,
    #[serde(default)]
    num_sponsored: u32,
    /// The account sponsoring this one's entry, when one does.
    #[serde(default)]
    sponsor: Option<String>,
}

impl HorizonAccountState {
    fn state(self) -> Result<StellarAccountState, ApiError> {
        let native = self
            .balances
            .iter()
            .find(|balance| balance.asset_type == "native")
            .or_decode("no native balance")?;
        let liabilities = |text: &str| {
            if text.is_empty() {
                Ok(0)
            } else {
                parse_stellar_amount(text)
            }
        };
        let mut trustlines = Vec::new();
        for balance in &self.balances {
            if !matches!(
                balance.asset_type.as_str(),
                "credit_alphanum4" | "credit_alphanum12"
            ) {
                continue;
            }
            let asset = crate::registry::stellar_asset::StellarAsset::new(
                &balance.asset_code,
                &balance.asset_issuer,
            )
            .map_err(|_| ApiError::decode("Horizon: invalid credit asset"))?;
            if asset.asset_type() != balance.asset_type {
                return Err(ApiError::decode(
                    "Horizon: asset type does not match its code",
                ));
            }
            trustlines.push(StellarTrustline {
                asset,
                balance: parse_stellar_amount(&balance.balance)?,
                limit: parse_stellar_amount(&balance.limit)?,
                buying_liabilities: liabilities(&balance.buying_liabilities)?,
                selling_liabilities: liabilities(&balance.selling_liabilities)?,
                authorized: balance.is_authorized,
            });
        }
        Ok(StellarAccountState {
            native_stroops: parse_stellar_amount(&native.balance)?,
            native_selling_liabilities: liabilities(&native.selling_liabilities)?,
            sequence: self
                .sequence
                .parse()
                .map_err(|e| ApiError::Decode(format!("sequence parse: {e}")))?,
            subentries: u64::from(self.subentry_count),
            sponsoring: u64::from(self.num_sponsoring),
            sponsored: u64::from(self.num_sponsored),
            account_sponsored: self.sponsor.is_some(),
            trustlines,
        })
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct HorizonFeeStats {
    pub(crate) fee_charged: HorizonFeeCharged,
}

#[derive(Debug, Deserialize)]
pub(crate) struct HorizonFeeCharged {
    pub(crate) mode: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct HorizonPayments {
    #[serde(rename = "_embedded")]
    pub(crate) embedded: HorizonPaymentsEmbedded,
}

#[derive(Debug, Deserialize)]
pub(crate) struct HorizonPaymentsEmbedded {
    pub(crate) records: Vec<HorizonPaymentRecord>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct HorizonPaymentRecord {
    #[serde(default)]
    pub(crate) paging_token: String,
    #[serde(rename = "type")]
    pub(crate) op_type: String,
    #[serde(default)]
    pub(crate) from: String,
    #[serde(default)]
    pub(crate) to: String,
    #[serde(default)]
    pub(crate) amount: String,
    /// `native` for XLM; a payment of an issued asset names its own.
    #[serde(default)]
    pub(crate) asset_type: String,
    #[serde(default)]
    pub(crate) asset_code: String,
    #[serde(default)]
    pub(crate) asset_issuer: String,
    /// `create_account` names its ends and amount differently.
    #[serde(default)]
    pub(crate) funder: String,
    #[serde(default)]
    pub(crate) account: String,
    #[serde(default)]
    pub(crate) starting_balance: String,
    pub(crate) created_at: String,
    pub(crate) transaction_hash: String,
}

/// The most signers an account holds beside its master key.
pub(crate) const MAX_SIGNERS: usize = 20;

/// An account's signers and thresholds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StellarSigners {
    /// `(G… key, weight)` for every ed25519 signer, the master key among
    /// them while its weight is above zero.
    pub keys: Vec<(String, u64)>,
    /// Signers that are not keys (a hash or a pre-authorized transaction),
    /// by their Horizon key, with their weights: they count, but nothing
    /// here signs as them.
    pub other: Vec<(String, u64)>,
    pub low: u64,
    pub medium: u64,
    pub high: u64,
}

impl StellarSigners {
    pub(crate) fn weight_of(&self, address: &str) -> u64 {
        self.keys
            .iter()
            .filter(|(key, _)| key == address)
            .map(|(_, weight)| *weight)
            .sum()
    }

    /// The weight a payment needs: the medium threshold, and at least one
    /// signature's.
    pub(crate) fn payment_threshold(&self) -> u64 {
        self.medium.max(1)
    }
}

/// What an account's signers read finds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StellarAccountSigners {
    pub signers: StellarSigners,
    pub sequence: i64,
}

/// Horizon's `/accounts/{id}` as signers and thresholds: ed25519 keys apart
/// from hash and pre-authorized-transaction signers.
pub(crate) fn account_signers(
    account: &serde_json::Value,
    address: &str,
) -> Result<StellarAccountSigners, ApiError> {
    use serde_json::Value;
    if account
        .get("account_id")
        .and_then(Value::as_str)
        .is_some_and(|id| id != address)
    {
        return Err(ApiError::decode("Horizon answered for another account"));
    }
    let sequence = account
        .get("sequence")
        .and_then(Value::as_str)
        .and_then(|sequence| sequence.parse::<i64>().ok())
        .filter(|sequence| *sequence >= 0)
        .or_decode("account: missing sequence")?;
    let threshold = |name: &str| -> Result<u64, ApiError> {
        match account.pointer(&format!("/thresholds/{name}")) {
            None => Ok(0),
            Some(value) => value
                .as_u64()
                .filter(|weight| *weight <= 255)
                .or_decode("account: threshold out of range"),
        }
    };
    let (mut keys, mut other) = (Vec::new(), Vec::new());
    match account.get("signers").and_then(Value::as_array) {
        None => keys.push((address.to_string(), 1)),
        Some(signers) => {
            for signer in signers {
                let key = signer
                    .get("key")
                    .and_then(Value::as_str)
                    .or_decode("account: signer key")?;
                let weight = signer
                    .get("weight")
                    .and_then(Value::as_u64)
                    .filter(|weight| *weight <= 255)
                    .or_decode("account: signer weight")?;
                if weight == 0 {
                    continue;
                }
                match signer.get("type").and_then(Value::as_str) {
                    Some("ed25519_public_key") => {
                        crate::derivation::stellar::decode_stellar_address(key)
                            .map_err(ApiError::decode)?;
                        keys.push((key.to_string(), weight));
                    }
                    _ => other.push((key.to_string(), weight)),
                }
            }
        }
    }
    if keys.len() + other.len() > MAX_SIGNERS + 1 {
        return Err(ApiError::decode(
            "account: more signers than an account holds",
        ));
    }
    Ok(StellarAccountSigners {
        signers: StellarSigners {
            keys,
            other,
            low: threshold("low_threshold")?,
            medium: threshold("med_threshold")?,
            high: threshold("high_threshold")?,
        },
        sequence,
    })
}

// ── Client

pub struct HorizonClient {
    pub(crate) endpoints: std::sync::Arc<Vec<String>>,
    pub(crate) client: std::sync::Arc<HttpClient>,
}

impl HorizonClient {
    pub fn new(endpoints: std::sync::Arc<Vec<String>>) -> Self {
        Self {
            endpoints,
            client: HttpClient::shared(),
        }
    }

    pub(crate) async fn get<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
    ) -> Result<T, ApiError> {
        self.client.get_path(&self.endpoints, path).await
    }
}
// Stellar fetch paths (Horizon): native balance, per-asset balance, sequence,
// base fee, and payments history.

impl HorizonClient {
    pub(crate) async fn verify_network(
        &self,
        chain: crate::registry::Chain,
    ) -> Result<(), ApiError> {
        let root: serde_json::Value = self.get("/").await?;
        if root
            .get("network_passphrase")
            .and_then(serde_json::Value::as_str)
            != Some(
                chain
                    .stellar_network_passphrase()
                    .map_err(ApiError::invalid)?,
            )
        {
            return Err(ApiError::wrong_network(
                "Horizon endpoint is on the wrong network",
            ));
        }
        Ok(())
    }

    /// Horizon's hash resource includes failed transactions, unlike payments history.
    pub(crate) async fn fetch_transaction_status(
        &self,
        hash: &str,
    ) -> Result<crate::api::transaction_status::TransactionStatus, ApiError> {
        use crate::api::transaction_status::TransactionStatus;
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ApiError::invalid("Invalid Stellar transaction hash"));
        }
        let result: serde_json::Value = match self.get(&format!("/transactions/{hash}")).await {
            Ok(result) => result,
            Err(ApiError::Status { status: 404, .. }) => return Ok(TransactionStatus::Pending),
            Err(error) => return Err(error),
        };
        let actual = result
            .get("hash")
            .and_then(serde_json::Value::as_str)
            .or_decode("Horizon transaction: missing hash")?;
        if !actual.eq_ignore_ascii_case(hash) {
            return Err(ApiError::decode("Horizon returned a different transaction"));
        }
        let ledger = result
            .get("ledger")
            .and_then(serde_json::Value::as_u64)
            .filter(|number| *number > 0)
            .or_decode("Horizon transaction: missing ledger")?;
        let succeeded = result
            .get("successful")
            .and_then(serde_json::Value::as_bool)
            .or_decode("Horizon transaction: missing execution result")?;
        Ok(TransactionStatus::Confirmed {
            succeeded,
            block: Some(ledger),
        })
    }

    pub async fn fetch_balance(&self, address: &str) -> Result<StellarBalance, ApiError> {
        let account: HorizonAccount = self.get(&format!("/accounts/{address}")).await?;
        let native = account
            .balances
            .iter()
            .find(|b| b.asset_type == "native")
            .or_decode("no native balance")?;
        // Stellar balances are decimal strings (e.g. "100.0000000")
        let stroops = parse_stellar_amount(&native.balance)?;
        Ok(StellarBalance { stroops })
    }

    pub async fn fetch_sequence(&self, address: &str) -> Result<u64, ApiError> {
        let account: HorizonAccount = self.get(&format!("/accounts/{address}")).await?;
        account
            .sequence
            .parse::<u64>()
            .map_err(|e| ApiError::Decode(format!("sequence parse: {e}")))
    }

    /// The latest ledger's base reserve, in stroops. A new account holds two
    /// of them: one for itself and one more, which is the network minimum.
    pub(crate) async fn fetch_base_reserve(&self) -> Result<u64, ApiError> {
        let page: serde_json::Value = self.get("/ledgers?order=desc&limit=1").await?;
        base_reserve_of(&page["_embedded"]["records"][0])
    }

    /// An account's signers, thresholds and sequence, from one verified
    /// node; `None` when the account is not on the network. An answer
    /// without signers is an account that never set any: its master key
    /// alone, every threshold zero.
    pub(crate) async fn fetch_account_signers(
        &self,
        address: &str,
    ) -> Result<Option<StellarAccountSigners>, ApiError> {
        crate::api::http::race(&self.endpoints, |endpoint| async move {
            let node = Self::new(std::sync::Arc::new(vec![endpoint]));
            let account: serde_json::Value = match node.get(&format!("/accounts/{address}")).await {
                Err(ApiError::Status { status: 404, .. }) => return Ok(None),
                read => read?,
            };
            account_signers(&account, address).map(Some)
        })
        .await
    }

    /// What merging `address` into `destination` depends on, from one
    /// verified node: both accounts, the latest ledger and its base reserve.
    pub(crate) async fn fetch_merge_state(
        &self,
        address: &str,
        destination: &str,
    ) -> Result<StellarMergeState, ApiError> {
        #[derive(Deserialize)]
        struct Flags {
            #[serde(default)]
            auth_immutable: bool,
        }
        #[derive(Deserialize)]
        struct Account {
            balances: Vec<HorizonBalance>,
            sequence: String,
            // UInt32 on the ledger, as the reserve's counts are.
            subentry_count: u32,
            #[serde(default)]
            num_sponsoring: u32,
            #[serde(default)]
            num_sponsored: u32,
            flags: Flags,
            #[serde(default)]
            data: std::collections::HashMap<String, String>,
        }
        crate::api::http::race(&self.endpoints, |endpoint| async move {
            let node = Self::new(std::sync::Arc::new(vec![endpoint]));
            let account = |address: String| {
                let node = &node;
                async move {
                    match node.get::<Account>(&format!("/accounts/{address}")).await {
                        Err(ApiError::Status { status: 404, .. }) => Ok(None),
                        read => read.map(Some),
                    }
                }
            };
            let ledger: serde_json::Value = node.get("/ledgers?order=desc&limit=1").await?;
            let latest = |field: &str| {
                ledger
                    .pointer(&format!("/_embedded/records/0/{field}"))
                    .and_then(serde_json::Value::as_u64)
                    .or_decode("ledgers: missing latest ledger")
            };
            let source = match account(address.to_string()).await? {
                None => None,
                Some(account) => Some(StellarMergeableAccount {
                    balance_stroops: u64::try_from(parse_stellar_amount(
                        &account
                            .balances
                            .iter()
                            .find(|balance| balance.asset_type == "native")
                            .or_decode("no native balance")?
                            .balance,
                    )?)
                    .map_err(|_| ApiError::decode("negative native balance"))?,
                    sequence: account
                        .sequence
                        .parse()
                        .map_err(|e| ApiError::Decode(format!("sequence parse: {e}")))?,
                    subentries: u64::from(account.subentry_count),
                    sponsoring: u64::from(account.num_sponsoring),
                    sponsored: u64::from(account.num_sponsored),
                    auth_immutable: account.flags.auth_immutable,
                }),
            };
            let destination_memo_required = account(destination.to_string())
                .await?
                .map(|account| memo_required(&account.data));
            Ok(StellarMergeState {
                source,
                destination_memo_required,
                ledger: u32::try_from(latest("sequence")?)
                    .map_err(|_| ApiError::decode("ledgers: sequence out of range"))?,
                base_reserve: base_reserve_of(&ledger["_embedded"]["records"][0])?,
            })
        })
        .await
    }

    /// Whether payments to `address` must carry a memo (SEP-29), from a
    /// node verified to be on `chain`. An account that does not exist asks
    /// for none.
    pub(crate) async fn fetch_memo_required(&self, address: &str) -> Result<bool, ApiError> {
        #[derive(Deserialize)]
        struct Account {
            #[serde(default)]
            data: std::collections::HashMap<String, String>,
        }
        crate::api::http::race(&self.endpoints, |endpoint| async move {
            let node = Self::new(std::sync::Arc::new(vec![endpoint]));
            match node.get::<Account>(&format!("/accounts/{address}")).await {
                Err(ApiError::Status { status: 404, .. }) => Ok(false),
                read => Ok(memo_required(&read?.data)),
            }
        })
        .await
    }

    /// An account's balances, trustlines and reserve counts, or `None` when
    /// it does not exist.
    pub(crate) async fn fetch_account_state(
        &self,
        address: &str,
    ) -> Result<Option<StellarAccountState>, ApiError> {
        match self
            .get::<HorizonAccountState>(&format!("/accounts/{address}"))
            .await
        {
            Err(ApiError::Status { status: 404, .. }) => Ok(None),
            read => read?.state().map(Some),
        }
    }

    /// What paying lumens from `sender` depends on: the sender, whether
    /// `destination` exists when one is named, and the base reserve, all
    /// from one verified node.
    pub(crate) async fn fetch_payment_state(
        &self,
        sender: &str,
        destination: Option<&str>,
    ) -> Result<StellarPaymentState, ApiError> {
        crate::api::http::race(&self.endpoints, |endpoint| async move {
            let node = Self::new(std::sync::Arc::new(vec![endpoint]));
            let base_reserve = node.fetch_base_reserve().await?;
            let destination_exists = match destination {
                None => None,
                Some(destination) => Some(node.fetch_account_state(destination).await?.is_some()),
            };
            Ok(StellarPaymentState {
                sender: node.fetch_account_state(sender).await?,
                destination_exists,
                base_reserve,
            })
        })
        .await
    }

    /// What paying `asset` from `holder`, or trusting it, depends on: the
    /// holder, the destination, whether the issuer exists, and the base
    /// reserve, all from one verified node.
    pub(crate) async fn fetch_asset_state(
        &self,
        holder: &str,
        asset: &crate::registry::stellar_asset::StellarAsset,
        destination: Option<&str>,
    ) -> Result<StellarAssetState, ApiError> {
        crate::api::http::race(&self.endpoints, |endpoint| async move {
            let node = Self::new(std::sync::Arc::new(vec![endpoint]));
            let base_reserve = node.fetch_base_reserve().await?;
            let destination = match destination {
                None => None,
                Some(destination) => Some(node.fetch_account_state(destination).await?),
            };
            Ok(StellarAssetState {
                holder: node.fetch_account_state(holder).await?,
                destination,
                issuer_exists: node.fetch_account_state(&asset.issuer).await?.is_some(),
                base_reserve,
            })
        })
        .await
    }

    /// The fee most transactions of the last ledgers were charged per
    /// operation, which a send bids, refused above
    /// [`MAX_BASE_FEE_STROOPS`] and when Horizon states none.
    pub async fn fetch_base_fee(&self) -> Result<u64, ApiError> {
        let stats: HorizonFeeStats = self.get("/fee_stats").await?;
        base_fee(&stats.fee_charged.mode)
    }

    pub async fn fetch_history_page(
        &self,
        address: &str,
        cursor: Option<&str>,
    ) -> Result<crate::api::HistoryPage<StellarHistoryEntry>, ApiError> {
        let continuation = cursor
            .map(|value| format!("&cursor={}", crate::api::history_page::query_value(value)))
            .unwrap_or_default();
        let payments: HorizonPayments = self
            .get(&format!(
                "/accounts/{address}/payments?limit=50&order=desc&include_failed=false{continuation}"
            ))
            .await?;
        let records = payments.embedded.records;
        let next_cursor = if records.len() == 50 {
            Some(
                records
                    .last()
                    .map(|row| row.paging_token.clone())
                    .filter(|token| !token.is_empty())
                    .or_decode("Horizon: full history page has no paging token")?,
            )
        } else {
            None
        };
        Ok(crate::api::HistoryPage {
            items: stellar_history_from_payments(records, address)?,
            next_cursor,
            truncated_before: None,
        })
    }
}

/// What each payment record moved for `address`: XLM, or a credit asset
/// named by its `CODE:ISSUER`.
///
/// A `create_account` record carries its ends and amount as `funder`,
/// `account` and `starting_balance`. A payment of a credit asset is that
/// asset's row, never XLM's.
fn stellar_history_from_payments(
    records: Vec<HorizonPaymentRecord>,
    address: &str,
) -> Result<Vec<StellarHistoryEntry>, ApiError> {
    let entries: Result<Vec<Option<StellarHistoryEntry>>, ApiError> = records
        .into_iter()
        .map(|r| {
            let contract = match r.asset_type.as_str() {
                "credit_alphanum4" | "credit_alphanum12" if r.op_type == "payment" => Some(
                    crate::registry::stellar_asset::StellarAsset::new(
                        &r.asset_code,
                        &r.asset_issuer,
                    )
                    .map_err(|_| ApiError::decode("Horizon payment: invalid credit asset"))?
                    .identifier(),
                ),
                _ => None,
            };
            let (from, to, amount) = match r.op_type.as_str() {
                "payment" if r.asset_type == "native" || contract.is_some() => {
                    (r.from, r.to, r.amount)
                }
                "create_account" => (r.funder, r.account, r.starting_balance),
                _ => return Ok(None),
            };
            let amount_stroops = parse_stellar_amount(&amount)?;
            let amount_display = contract.is_some().then(|| {
                crate::amount::decimal::from_units(u128::from(amount_stroops.unsigned_abs()), 7)
            });
            // Horizon lists only operations already in a ledger.
            let timestamp = crate::api::time::confirmed_history_time(
                crate::api::time::parse_iso8601_timestamp(&r.created_at)
                    .filter(|t| *t > 0.0)
                    .map(|t| t as u64),
                &r.transaction_hash,
            )?;
            Ok(Some(StellarHistoryEntry {
                txid: r.transaction_hash,
                ledger: 0,
                timestamp,
                is_incoming: to == address,
                from,
                to,
                amount_stroops: if contract.is_some() {
                    0
                } else {
                    amount_stroops
                },
                fee_charged: 0,
                contract,
                amount_display,
            }))
        })
        .collect();
    Ok(entries?.into_iter().flatten().collect())
}

/// Horizon's seven-place amount ("100.0000000") in stroops, exactly. Every
/// amount read from it — a balance, a limit, liabilities, a payment, a
/// starting balance — is never negative on the ledger, so a negative one is
/// refused, as is a value with more places, outside an `i64`, or not a
/// decimal.
pub(crate) fn parse_stellar_amount(s: &str) -> Result<i64, ApiError> {
    crate::amount::decimal::to_units(s, 7)
        .and_then(|stroops| i64::try_from(stroops).ok())
        .ok_or_else(|| ApiError::Decode(format!("amount parse: {s:?}")))
}

impl HorizonClient {
    /// Submit a signed XDR envelope; the hash Horizon names it by.
    /// Submit a signed envelope as Horizon takes one: `tx`, form-encoded.
    /// Horizon refuses a JSON body (HTTP 415), as every built-in Horizon did
    /// on 2026-11-26.
    pub async fn submit_envelope_b64(&self, tx_b64: &str) -> Result<String, ApiError> {
        // Base64's own `+`, `/` and `=` are the characters a form escapes.
        let form = format!(
            "tx={}",
            tx_b64
                .replace('+', "%2B")
                .replace('/', "%2F")
                .replace('=', "%3D")
        );
        race(&self.endpoints, |base| {
            let client = self.client.clone();
            let form = form.clone();
            let url = format!("{}/transactions", base.trim_end_matches('/'));
            async move {
                let (_, body) = client
                    .post_bytes(
                        &url,
                        "application/x-www-form-urlencoded",
                        form.into_bytes(),
                        RetryProfile::ChainWrite,
                    )
                    .await?;
                let resp: serde_json::Value = serde_json::from_slice(&body)?;
                let hash = resp
                    .get("hash")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                Ok(hash)
            }
        })
        .await
    }
}

/// The most a send bids per operation: 1 XLM, against the network's
/// minimum of 100 stroops. Horizon's figure is one server's answer.
pub(crate) const MAX_BASE_FEE_STROOPS: u64 = 10_000_000;

fn base_fee(mode: &str) -> Result<u64, ApiError> {
    let stroops: u64 = mode
        .parse()
        .ok()
        .filter(|stroops| *stroops > 0)
        .or_decode("fee_stats: fee_charged.mode is not a fee")?;
    if stroops > MAX_BASE_FEE_STROOPS {
        return Err(ApiError::Rejected(format!(
            "Stellar asks a fee of {stroops} stroops an operation, above the {MAX_BASE_FEE_STROOPS} Spectra bids at most"
        )));
    }
    Ok(stroops)
}

#[cfg(test)]
mod base_fee_tests {
    use super::*;

    /// The fee Horizon states is read or refused: none, zero or text is no
    /// fee (it was read as the minimum), and one above the ceiling is not
    /// bid, where any number a server gave was signed.
    #[test]
    fn a_fee_that_is_none_or_above_the_ceiling_is_refused() {
        assert_eq!(base_fee("100").unwrap(), 100);
        assert_eq!(base_fee("10000000").unwrap(), MAX_BASE_FEE_STROOPS);
        for mode in ["", "0", "-1", "1e3", "abc"] {
            assert!(matches!(base_fee(mode), Err(ApiError::Decode(_))), "{mode}");
        }
        for mode in ["10000001", "4294967296", "18446744073709551615"] {
            assert!(
                matches!(base_fee(mode), Err(ApiError::Rejected(_))),
                "{mode}"
            );
        }
    }
}

#[cfg(test)]
mod reserve_tests {
    use super::*;

    const BASE: u64 = 5_000_000;

    fn account(
        subentries: u64,
        sponsoring: u64,
        sponsored: u64,
        account_sponsored: bool,
    ) -> StellarAccountState {
        StellarAccountState {
            native_stroops: 0,
            native_selling_liabilities: 0,
            sequence: 1,
            subentries,
            sponsoring,
            sponsored,
            account_sponsored,
            trustlines: Vec::new(),
        }
    }

    /// Every account state's minimum balance, from one count.
    fn minimums(subentries: u64, sponsoring: u64, sponsored: u64) -> [Result<i64, ApiError>; 2] {
        let mergeable = StellarMergeableAccount {
            balance_stroops: 0,
            sequence: 1,
            subentries,
            sponsoring,
            sponsored,
            auth_immutable: false,
        };
        [
            account(subentries, sponsoring, sponsored, false).minimum_balance(BASE),
            mergeable.minimum_balance(BASE),
        ]
    }

    /// CAP-33's minimum, down to zero for an account whose every entry is
    /// sponsored, for a payment, the account page and a merge alike; a node
    /// claiming more sponsored entries than the account has is not believed
    /// to have freed its reserve.
    #[test]
    fn sponsorship_lowers_the_minimum_balance_no_further_than_zero() {
        for (counts, stroops) in [
            ((0, 0, 0), 10_000_000),
            ((3, 1, 2), 20_000_000),
            ((1, 0, 3), 0),
        ] {
            for minimum in minimums(counts.0, counts.1, counts.2) {
                assert_eq!(minimum.unwrap(), stroops, "{counts:?}");
            }
        }
        for (subentries, sponsoring, sponsored) in [(0, 0, 3), (1, 1, 5), (0, 0, u64::MAX)] {
            for minimum in minimums(subentries, sponsoring, sponsored) {
                assert!(
                    matches!(minimum, Err(ApiError::Decode(_))),
                    "{subentries} {sponsoring} {sponsored}"
                );
            }
        }
    }

    /// The account's own entry holds two base reserves unless it is
    /// sponsored, and the split always adds up to the minimum balance.
    #[test]
    fn a_sponsored_entry_holds_no_base_reserve_of_its_own() {
        for (state, split) in [
            // Two trust lines, sponsoring one entry, one sponsored for it.
            (account(2, 1, 1, false), (2, 2)),
            // A sponsored account, nothing else.
            (account(0, 0, 2, true), (0, 0)),
            // A sponsored account paying for its own two trust lines.
            (account(2, 0, 2, true), (0, 2)),
            // A sponsored account whose trust line is sponsored too.
            (account(1, 0, 3, true), (0, 0)),
        ] {
            let (entry, objects) = state.reserves().unwrap();
            assert_eq!((entry, objects), split, "{state:?}");
            assert_eq!(
                i64::try_from((entry + objects) * BASE).unwrap(),
                state.minimum_balance(BASE).unwrap()
            );
        }
        // An entry sponsored without its two reserves counted, and more
        // sponsored entries than the account has.
        for state in [
            account(0, 0, 1, true),
            account(0, 0, 1, false),
            account(0, 0, 3, false),
        ] {
            assert!(
                matches!(state.reserves(), Err(ApiError::Decode(_))),
                "{state:?}"
            );
        }
    }

    /// Horizon's account as every Stellar balance check reads it: what its
    /// offers sell from the native balance, and whether another account
    /// sponsors its entry (before, only the account page's own read took
    /// the sponsor, and it took no offers).
    #[test]
    fn an_account_reads_its_offers_and_its_entry_sponsor() {
        let read = |sponsor: Option<&str>| {
            let mut account = serde_json::json!({
                "sequence": "7", "subentry_count": 1, "num_sponsored": 2,
                "balances": [{"balance": "10.0000000", "asset_type": "native",
                    "buying_liabilities": "0.0000000", "selling_liabilities": "4.0000000"}],
            });
            if let Some(sponsor) = sponsor {
                account["sponsor"] = serde_json::json!(sponsor);
            }
            serde_json::from_value::<HorizonAccountState>(account)
                .unwrap()
                .state()
                .unwrap()
        };
        let sponsored = read(Some(
            "GBUXQE5RNV267EEVS6COJSHRKIE52GFVVA66TMM7UNAYLAOZP36PZ7YX",
        ));
        assert!(sponsored.account_sponsored);
        assert_eq!(sponsored.native_selling_liabilities, 40_000_000);
        // Its entry sponsored, one subentry of its own: 0.5 XLM kept, and
        // 4 XLM sold by its offers.
        assert_eq!(sponsored.reserves().unwrap(), (0, 1));
        assert_eq!(sponsored.spendable_native(BASE).unwrap(), 55_000_000);
        assert!(!read(None).account_sponsored);
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;

    #[test]
    fn amounts_are_exact_stroops_or_refused() {
        assert_eq!(parse_stellar_amount("100.0000000").unwrap(), 1_000_000_000);
        assert_eq!(parse_stellar_amount("0.0000001").unwrap(), 1);
        assert_eq!(
            parse_stellar_amount("922337203685.4775807").unwrap(),
            i64::MAX
        );
        for bad in [
            "",
            "1.00000001",
            "922337203685.4775808",
            "1e5",
            "abc",
            "--1",
            "-1.5",
            "-0.0000001",
        ] {
            assert!(parse_stellar_amount(bad).is_err(), "{bad}");
        }
    }

    const ME: &str = "GA5XIGA5C7QTPTWXQHY6MCJRMTRZDOSHR6EFIBNDQTCQHG262N4GGKTM";
    const THEM: &str = "GBUXQE5RNV267EEVS6COJSHRKIE52GFVVA66TMM7UNAYLAOZP36PZ7YX";
    const CIRCLE: &str = "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN";

    /// Record shapes as Horizon's `/accounts/{id}/payments` returns them.
    #[test]
    fn create_account_and_issued_assets_are_read_by_their_own_fields() {
        let records: HorizonPaymentsEmbedded = serde_json::from_value(serde_json::json!({
            "records": [
                {"type": "create_account", "created_at": "2025-08-06T02:05:01Z",
                 "transaction_hash": "created", "starting_balance": "241.5703630",
                 "funder": THEM, "account": ME},
                {"type": "payment", "created_at": "2025-08-06T01:17:03Z",
                 "transaction_hash": "xlm", "asset_type": "native",
                 "from": ME, "to": THEM, "amount": "82.1781600"},
                {"type": "payment", "created_at": "2025-08-06T01:18:03Z",
                 "transaction_hash": "usdc", "asset_type": "credit_alphanum4",
                 "asset_code": "USDC", "asset_issuer": CIRCLE,
                 "from": THEM, "to": ME, "amount": "5000.0000000"}
            ]
        }))
        .unwrap();
        let entries = stellar_history_from_payments(records.records, ME).unwrap();
        assert_eq!(entries[0].timestamp, 1_754_445_901, "2025-08-06T02:05:01Z");
        assert_eq!(entries.len(), 3);
        // A credit asset is its own row, named by code and issuer.
        assert_eq!(entries[2].txid, "usdc");
        assert!(entries[2].is_incoming);
        assert_eq!(
            entries[2].contract.as_deref(),
            Some(format!("USDC:{CIRCLE}").as_str())
        );
        assert_eq!(entries[2].amount_display.as_deref(), Some("5000"));
        assert_eq!(entries[2].amount_stroops, 0);
        assert_eq!(entries[0].txid, "created");
        assert!(entries[0].is_incoming);
        assert_eq!(entries[0].from, THEM);
        assert_eq!(entries[0].amount_stroops, 2_415_703_630);
        assert_eq!(entries[1].txid, "xlm");
        assert!(!entries[1].is_incoming);
        assert_eq!(entries[1].amount_stroops, 821_781_600);
    }
}

#[cfg(test)]
mod transaction_status_tests {
    use super::*;
    use crate::{api::transaction_status::TransactionStatus, registry::Chain};
    use serde_json::json;
    use std::sync::Arc;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path},
    };

    #[tokio::test]
    async fn hash_resource_closes_success_and_failed_transactions_without_payment_history() {
        let hash = "ab".repeat(32);
        for succeeded in [true, false] {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path(format!("/transactions/{hash}")))
                .respond_with(
                    ResponseTemplate::new(200)
                        .set_body_json(json!({"hash":hash,"ledger":450,"successful":succeeded})),
                )
                .expect(1)
                .mount(&server)
                .await;
            assert_eq!(
                HorizonClient::new(Arc::new(vec![server.uri()]))
                    .fetch_transaction_status(&hash)
                    .await
                    .unwrap(),
                TransactionStatus::Confirmed {
                    succeeded,
                    block: Some(450)
                }
            );
        }
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(format!("/transactions/{hash}")))
            .respond_with(ResponseTemplate::new(404))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(
            HorizonClient::new(Arc::new(vec![server.uri()]))
                .fetch_transaction_status(&hash)
                .await
                .unwrap(),
            TransactionStatus::Pending
        );
        for bad in [
            json!({"hash":hash,"successful":true}),
            json!({"hash":hash,"ledger":450}),
            json!({"hash":"cd".repeat(32),"ledger":450,"successful":true}),
        ] {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .respond_with(ResponseTemplate::new(200).set_body_json(bad))
                .mount(&server)
                .await;
            assert!(
                HorizonClient::new(Arc::new(vec![server.uri()]))
                    .fetch_transaction_status(&hash)
                    .await
                    .is_err()
            );
        }
    }

    #[tokio::test]
    async fn horizon_identity_matches_the_signing_network_passphrase() {
        for selected in [Chain::Stellar, Chain::StellarTestnet] {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/"))
                .respond_with(ResponseTemplate::new(200).set_body_json(
                    json!({"network_passphrase":selected.stellar_network_passphrase().unwrap()}),
                ))
                .mount(&server)
                .await;
            let client = HorizonClient::new(Arc::new(vec![server.uri()]));
            client.verify_network(selected).await.unwrap();
            assert!(
                client
                    .verify_network(if selected == Chain::Stellar {
                        Chain::StellarTestnet
                    } else {
                        Chain::Stellar
                    })
                    .await
                    .is_err()
            );
        }
    }
}

#[cfg(test)]
mod submission_tests {
    use super::*;
    use serde_json::json;
    use wiremock::matchers::{body_string, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// An envelope goes as Horizon takes it, `tx` form-encoded with base64's
    /// `+`, `/` and `=` escaped; Horizon answers a JSON body with 415, as
    /// stellar.org's did on 2026-11-26.
    #[tokio::test]
    async fn an_envelope_is_submitted_form_encoded() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/transactions"))
            .and(header("Content-Type", "application/x-www-form-urlencoded"))
            .and(body_string("tx=AA%2B%2F%3D"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"hash": "ab".repeat(32)})),
            )
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(415))
            .mount(&server)
            .await;
        let hash = HorizonClient::new(std::sync::Arc::new(vec![server.uri()]))
            .submit_envelope_b64("AA+/=")
            .await
            .unwrap();
        assert_eq!(hash, "ab".repeat(32));
    }
}
