//! The Kaspa REST adapter (`api.kaspa.org`): balances, UTXOs, history,
//! transaction status and submission, in sompi (1e-8 KAS).

use crate::api::error::{ApiError, OrDecode};
use serde::{Deserialize, Serialize};

use crate::api::http::{HttpClient, RetryProfile, race};

#[derive(Debug, Deserialize)]
struct ApiBalance {
    #[serde(default)]
    balance: u64,
}

#[derive(Debug, Deserialize)]
struct ApiUtxo {
    address: String,
    outpoint: ApiOutpoint,
    #[serde(rename = "utxoEntry")]
    utxo_entry: ApiUtxoEntry,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiOutpoint {
    transaction_id: String,
    index: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiUtxoEntry {
    amount: String,
    script_public_key: ApiScriptPublicKey,
    is_coinbase: Option<bool>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ApiScriptPublicKey {
    /// api.kaspa.org leaves version 0 out, as protobuf's JSON leaves out a
    /// default (2026-11-26); any other version is written.
    #[serde(default)]
    version: u32,
    script_public_key: String,
}

/// api.kaspa.org answers in snake_case. These were read as camelCase, so
/// every field fell to its default: no transaction id, no block, and no
/// address on any input or output.
#[derive(Debug, Deserialize, Default)]
struct ApiTxEntry {
    #[serde(default)]
    transaction_id: String,
    /// Unix milliseconds.
    #[serde(default)]
    block_time: u64,
    #[serde(default)]
    accepting_block_blue_score: Option<u64>,
    #[serde(default)]
    inputs: Vec<ApiTxInput>,
    #[serde(default)]
    outputs: Vec<ApiTxOutput>,
}

#[derive(Debug, Deserialize, Default)]
struct ApiTxInput {
    #[serde(default)]
    previous_outpoint_address: Option<String>,
    #[serde(default)]
    previous_outpoint_amount: Option<u64>,
}

#[derive(Debug, Deserialize, Default)]
struct ApiTxOutput {
    #[serde(default)]
    amount: u64,
    #[serde(default)]
    script_public_key_address: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KasBalance {
    pub balance_sompi: u64,
}

#[derive(Debug, Clone)]
pub struct KasUtxo {
    pub txid: String,
    pub vout: u32,
    pub value_sompi: u64,
    pub script_version: u32,
    pub script_pubkey_hex: String,
    pub is_coinbase: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KasHistoryEntry {
    pub txid: String,
    pub block_daa_score: u64,
    pub timestamp: u64,
    pub amount_sompi: i64,
    pub is_incoming: bool,
}

impl KasHistoryEntry {
    pub(crate) fn history_entry(self) -> Option<crate::api::history_page::HistoryEntry> {
        Some(crate::api::history_page::HistoryEntry {
            txid: self.txid,
            contract: None,
            amount: crate::api::history_page::HistoryAmount::signed_units(self.amount_sompi),
            incoming: self.is_incoming,
            outcome: crate::api::history_page::HistoryOutcome::Confirmed,
            block_height: None,
            // Milliseconds.
            timestamp: Some(self.timestamp as f64 / 1e3),
            counterparty: String::new(),
        })
    }
}

/// A signed native-subnetwork Kaspa transaction (no gas, no payload).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct KaspaTransaction {
    pub version: u16,
    pub inputs: Vec<KaspaTransactionInput>,
    pub outputs: Vec<KaspaTransactionOutput>,
    pub lock_time: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct KaspaTransactionInput {
    pub txid: String,
    pub index: u32,
    pub signature_script: Vec<u8>,
    pub sequence: u64,
    pub sig_op_count: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct KaspaTransactionOutput {
    pub amount: u64,
    pub script_version: u16,
    pub script_public_key: Vec<u8>,
}

impl KaspaTransaction {
    /// The body kaspa-rest's `POST /transactions` takes.
    pub(crate) fn request_body(&self) -> serde_json::Value {
        serde_json::json!({"transaction": {
            "version": self.version,
            "inputs": self.inputs.iter().map(|input| serde_json::json!({
                "previousOutpoint": {"transactionId": input.txid, "index": input.index},
                "signatureScript": hex::encode(&input.signature_script),
                "sequence": input.sequence.to_string(),
                "sigOpCount": input.sig_op_count,
            })).collect::<Vec<_>>(),
            "outputs": self.outputs.iter().map(|output| serde_json::json!({
                "value": output.amount.to_string(),
                "scriptPublicKey": {
                    "version": output.script_version,
                    "scriptPublicKey": hex::encode(&output.script_public_key),
                },
            })).collect::<Vec<_>>(),
            "lockTime": self.lock_time.to_string(),
            "subnetworkId": "0000000000000000000000000000000000000000",
            "gas": "0",
            "payload": "",
        }})
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiBroadcastResponse {
    #[serde(default)]
    transaction_id: String,
    #[serde(default)]
    error: Option<String>,
}

pub struct KaspaClient {
    pub(crate) endpoints: std::sync::Arc<Vec<String>>,
    pub(crate) client: std::sync::Arc<HttpClient>,
}

impl KaspaClient {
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

    pub async fn fetch_balance(&self, address: &str) -> Result<KasBalance, ApiError> {
        let info: ApiBalance = self.get(&format!("/addresses/{address}/balance")).await?;
        Ok(KasBalance {
            balance_sompi: info.balance,
        })
    }

    /// Has this address ever been in a transaction? The indexer counts the
    /// transactions it has for the address.
    pub async fn has_activity(&self, address: &str) -> Result<bool, ApiError> {
        #[derive(Deserialize)]
        struct Count {
            total: u64,
        }
        let count: Count = self
            .get(&format!("/addresses/{address}/transactions-count"))
            .await?;
        Ok(count.total > 0)
    }

    pub async fn fetch_utxos(&self, address: &str) -> Result<Vec<KasUtxo>, ApiError> {
        let utxos: Vec<ApiUtxo> = self.get(&format!("/addresses/{address}/utxos")).await?;
        utxos
            .into_iter()
            .filter(|u| u.address == address)
            .map(|u| {
                let amount = u
                    .utxo_entry
                    .amount
                    .parse::<u64>()
                    .ok()
                    .or_decode("Kaspa UTXO amount")?;
                Ok(KasUtxo {
                    txid: u.outpoint.transaction_id,
                    vout: u.outpoint.index,
                    value_sompi: amount,
                    script_version: u.utxo_entry.script_public_key.version,
                    script_pubkey_hex: u.utxo_entry.script_public_key.script_public_key,
                    is_coinbase: u.utxo_entry.is_coinbase.unwrap_or(false),
                })
            })
            .collect()
    }

    pub async fn fetch_history_page(
        &self,
        address: &str,
        cursor: Option<&str>,
    ) -> Result<crate::api::HistoryPage<KasHistoryEntry>, ApiError> {
        let before = cursor
            .map(|value| value.parse::<u64>().map_err(ApiError::invalid))
            .transpose()?;
        let continuation = before
            .map(|value| format!("&before={value}"))
            .unwrap_or_default();
        let (txs, headers): (Vec<ApiTxEntry>, _) = race(&self.endpoints, |base| {
            let continuation = &continuation;
            async move {
                self.client.get_json_with_response_headers(&format!("{}/addresses/{address}/full-transactions-page?limit=50&resolve_previous_outpoints=light{continuation}", base.trim_end_matches('/')), RetryProfile::ChainRead).await
            }
        }).await?;
        let next_cursor = headers
            .get("x-next-page-before")
            .map(|value| value.to_str().map(str::to_string).map_err(ApiError::decode))
            .transpose()?;
        if next_cursor.as_deref() == cursor {
            return Err(ApiError::Decode("Kaspa repeated a history cursor".into()));
        }
        // The backend expands equal-time cohorts, so page length alone cannot
        // infer continuation. A full page without its contract header is refused.
        if txs.len() >= 50 && next_cursor.is_none() {
            return Err(ApiError::Decode(
                "Kaspa history: full page omitted continuation header".into(),
            ));
        }
        // Every listed transaction is in a block, so each has a time.
        let entries: Result<Vec<Option<KasHistoryEntry>>, ApiError> = txs
            .into_iter()
            .map(|tx| {
                let owned_in = tx
                    .inputs
                    .iter()
                    .filter(|i| {
                        i.previous_outpoint_address
                            .as_deref()
                            .map(|a| a == address)
                            .unwrap_or(false)
                    })
                    .map(|i| i.previous_outpoint_amount.unwrap_or(0));
                let owned_out = tx
                    .outputs
                    .iter()
                    .filter(|o| {
                        o.script_public_key_address
                            .as_deref()
                            .map(|a| a == address)
                            .unwrap_or(false)
                    })
                    .map(|o| o.amount);
                let net =
                    crate::api::history_page::net_change(owned_out, owned_in, "Kaspa history")?;
                let timestamp = crate::api::time::confirmed_history_time(
                    Some(tx.block_time),
                    &tx.transaction_id,
                )?;
                Ok((net != 0).then_some(KasHistoryEntry {
                    txid: tx.transaction_id,
                    block_daa_score: tx.accepting_block_blue_score.unwrap_or(0),
                    timestamp,
                    amount_sompi: net,
                    is_incoming: net > 0,
                }))
            })
            .collect();
        Ok(crate::api::HistoryPage {
            items: entries?.into_iter().flatten().collect(),
            next_cursor,
            truncated_before: None,
        })
    }

    pub async fn fetch_tx_status(
        &self,
        txid: &str,
    ) -> Result<crate::api::utxo::UtxoTxStatus, ApiError> {
        let txid = txid.to_string();
        race(&self.endpoints, |base| {
            let txid = txid.clone();
            let client = self.client.clone();
            async move {
                let url = format!("{base}/transactions/{txid}");
                let tx: ApiTxEntry = client.get_json(&url, RetryProfile::ChainRead).await?;
                let confirmed = tx.accepting_block_blue_score.is_some();
                Ok(crate::api::utxo::UtxoTxStatus {
                    txid: tx.transaction_id,
                    confirmed,
                    block_height: tx.accepting_block_blue_score,
                    block_time: (tx.block_time > 0).then_some(tx.block_time / 1000),
                    confirmations: None,
                })
            }
        })
        .await
    }

    /// Submit a signed transaction to `/transactions`; returns its id.
    pub(crate) async fn broadcast(
        &self,
        transaction: &KaspaTransaction,
    ) -> Result<String, ApiError> {
        let body = transaction.request_body();
        race(&self.endpoints, |base| {
            let client = self.client.clone();
            let body = body.clone();
            let url = format!("{}/transactions", base.trim_end_matches('/'));
            async move {
                let resp: ApiBroadcastResponse = client
                    .post_json(&url, &body, RetryProfile::ChainWrite)
                    .await?;
                if let Some(err) = resp.error {
                    return Err(ApiError::Rejected(format!(
                        "kaspa broadcast rejected: {err}"
                    )));
                }
                Ok(resp.transaction_id)
            }
        })
        .await
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;

    /// The snake_case shape api.kaspa.org's `full-transactions-page` returns
    /// with `resolve_previous_outpoints=light`.
    #[test]
    fn transactions_decode_from_the_apis_own_field_names() {
        let tx: ApiTxEntry = serde_json::from_value(serde_json::json!({
            "transaction_id": "2de3", "block_time": 1_772_543_921_441u64,
            "accepting_block_blue_score": 369_401_244u64,
            "inputs": [{"previous_outpoint_address": "kaspa:me", "previous_outpoint_amount": 50_960_108_648u64}],
            "outputs": [
                {"amount": 39_800_000_000u64, "script_public_key_address": "kaspa:them"},
                {"amount": 11_160_106_612u64, "script_public_key_address": "kaspa:me"}
            ]
        }))
        .unwrap();
        assert_eq!(tx.transaction_id, "2de3");
        assert_eq!(tx.accepting_block_blue_score, Some(369_401_244));
        assert_eq!(
            tx.inputs[0].previous_outpoint_address.as_deref(),
            Some("kaspa:me")
        );
        assert_eq!(
            tx.outputs[1].script_public_key_address.as_deref(),
            Some("kaspa:me")
        );
    }

    /// A page whose amounts overflow what they net to is refused, not a
    /// panic that ended the refresh loop.
    #[tokio::test]
    async fn amounts_that_overflow_are_refused() {
        use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([{
                    "transaction_id": "2de3", "block_time": 1_772_543_921_441u64,
                    "inputs": [],
                    "outputs": [
                        {"amount": u64::MAX, "script_public_key_address": "kaspa:me"},
                        {"amount": u64::MAX, "script_public_key_address": "kaspa:me"}
                    ]
                }])),
            )
            .mount(&server)
            .await;
        let client = KaspaClient::new(std::sync::Arc::new(vec![server.uri()]));
        assert!(client.fetch_history_page("kaspa:me", None).await.is_err());
    }
}
