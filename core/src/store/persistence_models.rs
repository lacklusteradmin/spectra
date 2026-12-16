// Core-owned transaction payload stored in SQLite.

use serde::{Deserialize, Serialize};

use crate::store::wallet_domain::{TransactionKind, TransactionStatus};

/// Why a transaction is failed, or why its submission is in doubt. Stored as
/// the reason; a front end words it in the reader's language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum TransactionFailure {
    /// The chain confirmed that execution failed.
    ExecutionFailed,
    /// A broadcast began and its outcome was not recorded.
    SubmissionOutcomeUnknown,
    /// A rebroadcast began and its outcome was not recorded.
    RebroadcastOutcomeUnknown,
    /// What a node or provider said, verbatim.
    Reported { message: String },
    /// The wallet replaced the transaction with another paying a higher fee,
    /// so it will not confirm.
    Replaced { transaction_hash: String },
    /// The transaction spent an output of one the wallet replaced, directly
    /// or through another, so the replacement, `transaction_hash`, evicted
    /// it too and it will not confirm.
    AncestorReplaced { transaction_hash: String },
}

impl TransactionFailure {
    /// English, for logs and core-worded notices.
    pub fn english(&self) -> String {
        match self {
            Self::ExecutionFailed => "The transaction failed during on-chain execution.".into(),
            Self::SubmissionOutcomeUnknown => {
                "Submission outcome unknown; check network status before sending again.".into()
            }
            Self::RebroadcastOutcomeUnknown => {
                "Rebroadcast outcome unknown; check network status before retrying.".into()
            }
            Self::Reported { message } => message.clone(),
            Self::Replaced { transaction_hash } => {
                format!("Replaced by transaction {transaction_hash}, which pays a higher fee.")
            }
            Self::AncestorReplaced { transaction_hash } => format!(
                "Evicted by transaction {transaction_hash}, which replaced a transaction this one depends on."
            ),
        }
    }
}

/// Where a history read found a transaction.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum HistorySource {
    /// Spectra's own reader of the network's endpoints: not a third party
    /// to name.
    Internal,
    /// A third-party indexer, by its proper name.
    Indexer { name: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct TransactionRecord {
    /// Read-time projection; never persisted or trusted on writes.
    #[serde(skip)]
    pub actions: crate::service::TransactionActions,
    /// Which way the amount moved. Read-time, like `actions`.
    #[serde(skip)]
    pub direction: crate::store::wallet_domain::TransactionDirection,
    /// Whether the wallet submitted it: every kind but a receive. Read-time,
    /// like `actions`.
    #[serde(skip)]
    pub submitted: bool,
    /// Known for local sends; provider history may omit protocol identity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deployment_id: Option<String>,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallet_id: Option<String>,
    /// What the transaction did; stored in camelCase (`"send"`, `"claimRewards"`).
    pub kind: TransactionKind,
    /// Whether the transaction is pending, confirmed or failed. Not optional,
    /// so every reader gets the same answer.
    pub status: TransactionStatus,
    pub wallet_name: String,
    pub asset_display_name: String,
    pub symbol: String,
    pub chain_id: crate::registry::Chain,
    /// Exact decimal in the asset's units.
    pub amount: String,
    pub address: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transaction_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nonce: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receipt_block_number: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receipt_gas_used: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Exact decimal gwei.
    pub receipt_effective_gas_price_gwei: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Exact decimal in the gas asset.
    pub receipt_network_fee: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmation_count: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Exact decimal in the gas asset.
    pub confirmed_network_fee: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used_change_output: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_derivation_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change_derivation_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_reason: Option<TransactionFailure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history_source: Option<HistorySource>,
    /// The text memo the transaction carries to the wallet or from it: a
    /// Zcash shielded payment's, read from the note it decrypts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub memo: Option<String>,
    /// Unix seconds (1970-01-01T00:00:00Z), including fractional seconds.
    pub created_at_unix: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transaction_record_roundtrip_omits_none_fields() {
        // Minimal encoded shape for a received record: no null fields, and
        // createdAtUnix as seconds since 1970-01-01 UTC. `status` is required.
        let json = r#"{"id":"A1B2C3D4-E5F6-7890-ABCD-EF1234567890","kind":"receive","status":"pending","walletName":"Main","assetDisplayName":"Bitcoin","symbol":"BTC","chainId":"bitcoin","amount":"0.5","address":"bc1qreceive","createdAtUnix":745200000.0}"#;
        let decoded: TransactionRecord = serde_json::from_str(json).unwrap();
        assert_eq!(decoded.kind, TransactionKind::Receive);
        assert_eq!(decoded.status, TransactionStatus::Pending);
        assert_eq!(decoded.created_at_unix, 745200000.0);
        let reencoded = serde_json::to_string(&decoded).unwrap();
        assert_eq!(reencoded, json);
    }

    /// Minimal record for tests: an unconfirmed receive with no receipt or
    /// chain-specific extras. Tests start from this and mutate the specific
    /// fields they exercise so the assertion focus is on what changed,
    /// not a wall of `None`s.
    fn minimal_record() -> TransactionRecord {
        TransactionRecord {
            actions: Default::default(),
            direction: Default::default(),
            submitted: false,
            deployment_id: None,
            id: "11111111-2222-3333-4444-555555555555".to_string(),
            wallet_id: None,
            kind: TransactionKind::Receive,
            status: TransactionStatus::Pending,
            wallet_name: "Main".to_string(),
            asset_display_name: "Bitcoin".to_string(),
            symbol: "BTC".to_string(),
            chain_id: crate::registry::Chain::Bitcoin,
            amount: "0".into(),
            address: "".to_string(),
            transaction_hash: None,
            nonce: None,
            receipt_block_number: None,
            receipt_gas_used: None,
            receipt_effective_gas_price_gwei: None,
            receipt_network_fee: None,
            confirmation_count: None,
            confirmed_network_fee: None,
            used_change_output: None,
            source_derivation_path: None,
            change_derivation_path: None,
            source_address: None,
            change_address: None,
            failure_reason: None,
            history_source: None,
            created_at_unix: 0.0,
            memo: None,
        }
    }

    #[test]
    fn transaction_record_roundtrip_with_receipt_fields() {
        let original = TransactionRecord {
            wallet_id: Some("wallet-1".to_string()),
            kind: TransactionKind::Send,
            status: TransactionStatus::Confirmed,
            asset_display_name: "Ethereum".to_string(),
            symbol: "ETH".to_string(),
            chain_id: crate::registry::Chain::Ethereum,
            amount: "1.25".into(),
            address: "0xrecipient".to_string(),
            transaction_hash: Some("0xhash".to_string()),
            nonce: Some(7),
            receipt_block_number: Some(20_000_000),
            receipt_gas_used: Some("21000".to_string()),
            receipt_effective_gas_price_gwei: Some("25.5".into()),
            receipt_network_fee: Some("0.000535".into()),
            confirmation_count: Some(12),
            used_change_output: Some(true),
            history_source: Some(HistorySource::Internal),
            created_at_unix: 750000000.5,
            ..minimal_record()
        };
        let json = serde_json::to_string(&original).unwrap();
        // None-valued optional fields must be omitted, not serialized as null.
        assert!(!json.contains("null"), "unexpected null in {json}");
        let decoded: TransactionRecord = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, original);
    }
}
