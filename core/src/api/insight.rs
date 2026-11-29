//! The Insight REST adapter, as dcrdata serves it for Decred. Insight reports
//! amounts as decimal coin strings (`"1.23456789"`); they are converted to
//! atoms (1e-8).

use crate::api::error::ApiError;
use serde::{Deserialize, Serialize};

use crate::api::http::{HttpClient, RetryProfile, race};

#[derive(Debug, Deserialize)]
struct InsightAddress {
    #[serde(rename = "balanceSat")]
    balance_sat: Option<u64>,
    #[serde(default)]
    balance: f64,
}

/// What an address's summary says about its use: Insight's own spelling of
/// "appearances", confirmed and in the mempool.
#[derive(Debug, Deserialize)]
struct InsightAddressActivity {
    #[serde(rename = "txApperances")]
    transactions: u64,
    #[serde(rename = "unconfirmedTxApperances")]
    unconfirmed_transactions: u64,
}

#[derive(Debug, Deserialize)]
struct InsightUtxo {
    txid: String,
    vout: u32,
    #[serde(default)]
    satoshis: u64,
    #[serde(default)]
    amount: f64,
    #[serde(default)]
    confirmations: u32,
}

#[derive(Debug, Deserialize)]
struct InsightTxList {
    #[serde(default, rename = "pagesTotal")]
    pages_total: Option<u32>,
    #[serde(default)]
    txs: Vec<InsightTx>,
}

#[derive(Debug, Deserialize)]
struct InsightTx {
    txid: String,
    #[serde(default)]
    blockheight: i64,
    #[serde(default)]
    time: u64,
    #[serde(default)]
    fees: f64,
    #[serde(default)]
    vin: Vec<InsightVin>,
    #[serde(default)]
    vout: Vec<InsightVout>,
}

#[derive(Debug, Deserialize)]
struct InsightVin {
    addr: Option<String>,
    #[serde(default, rename = "valueSat")]
    value_sat: u64,
    #[serde(default)]
    value: f64,
}

#[derive(Debug, Deserialize)]
struct InsightVout {
    /// DCR, a JSON number as dcrdata writes it (2026-11-26), like an
    /// input's `value` and the transaction's `fees`.
    value: f64,
    #[serde(rename = "scriptPubKey")]
    script_pub_key: Option<InsightScriptPubKey>,
}

#[derive(Debug, Deserialize)]
struct InsightScriptPubKey {
    #[serde(default)]
    addresses: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DcrBalance {
    pub balance_atoms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DcrUtxo {
    pub txid: String,
    pub vout: u32,
    pub value_atoms: u64,
    pub confirmations: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DcrHistoryEntry {
    pub txid: String,
    pub block_height: i64,
    /// `None` while the transaction is unconfirmed.
    pub timestamp: Option<u64>,
    pub amount_atoms: i64,
    pub fee_atoms: u64,
    pub is_incoming: bool,
}

impl DcrHistoryEntry {
    /// Insight reports height 0 (or below) until the transaction is mined.
    pub(crate) fn history_entry(self) -> Option<crate::api::history_page::HistoryEntry> {
        Some(crate::api::history_page::HistoryEntry {
            txid: self.txid,
            contract: None,
            amount: crate::api::history_page::HistoryAmount::signed_units(self.amount_atoms),
            incoming: self.is_incoming,
            outcome: if self.block_height > 0 {
                crate::api::history_page::HistoryOutcome::Confirmed
            } else {
                crate::api::history_page::HistoryOutcome::Pending
            },
            block_height: Some(self.block_height),
            timestamp: self.timestamp.map(|t| t as f64),
            counterparty: String::new(),
        })
    }
}

#[derive(Debug, Deserialize)]
struct InsightBroadcastResponse {
    txid: String,
}

pub struct InsightClient {
    pub(crate) endpoints: std::sync::Arc<Vec<String>>,
    pub(crate) client: std::sync::Arc<HttpClient>,
}

impl InsightClient {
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

    pub async fn fetch_balance(&self, address: &str) -> Result<DcrBalance, ApiError> {
        let info: InsightAddress = self.get(&format!("/addr/{address}?noTxList=1")).await?;
        let atoms = info
            .balance_sat
            .unwrap_or_else(|| (info.balance * 1e8).round() as u64);
        Ok(DcrBalance {
            balance_atoms: atoms,
        })
    }

    /// Has this address ever been in a transaction, confirmed or not?
    pub async fn has_activity(&self, address: &str) -> Result<bool, ApiError> {
        let info: InsightAddressActivity = self.get(&format!("/addr/{address}?noTxList=1")).await?;
        Ok(info.transactions > 0 || info.unconfirmed_transactions > 0)
    }

    pub async fn fetch_utxos(&self, address: &str) -> Result<Vec<DcrUtxo>, ApiError> {
        let utxos: Vec<InsightUtxo> = self.get(&format!("/addr/{address}/utxo")).await?;
        Ok(utxos
            .into_iter()
            .map(|u| {
                let atoms = if u.satoshis > 0 {
                    u.satoshis
                } else {
                    (u.amount * 1e8).round() as u64
                };
                DcrUtxo {
                    txid: u.txid,
                    vout: u.vout,
                    value_atoms: atoms,
                    confirmations: u.confirmations,
                }
            })
            .collect())
    }

    pub async fn fetch_history_page(
        &self,
        address: &str,
        cursor: Option<&str>,
    ) -> Result<crate::api::HistoryPage<DcrHistoryEntry>, ApiError> {
        let number = crate::api::history_page::page_number(cursor)?;
        let list: InsightTxList = self
            .get(&format!("/txs?address={address}&pageNum={}", number - 1))
            .await?;
        let next_cursor = match list.pages_total {
            Some(total) if number < total => Some((number + 1).to_string()),
            Some(_) => None,
            None if list.txs.len() >= 10 => {
                return Err(ApiError::Decode(
                    "Insight: history page omitted pagesTotal".into(),
                ));
            }
            None => None,
        };
        let entries: Result<Vec<Option<DcrHistoryEntry>>, ApiError> = list
            .txs
            .into_iter()
            .map(|tx| {
                let owned_in: i64 = tx
                    .vin
                    .iter()
                    .filter(|v| v.addr.as_deref().map(|a| a == address).unwrap_or(false))
                    .map(|v| {
                        if v.value_sat > 0 {
                            v.value_sat as i64
                        } else {
                            (v.value * 1e8).round() as i64
                        }
                    })
                    .sum();
                let owned_out: i64 = tx
                    .vout
                    .iter()
                    .filter(|o| {
                        o.script_pub_key
                            .as_ref()
                            .map(|s| s.addresses.iter().any(|a| a == address))
                            .unwrap_or(false)
                    })
                    .map(|o| (o.value * 1e8).round() as i64)
                    .sum();
                let net = owned_out - owned_in;
                let fee_atoms = (tx.fees * 1e8).round() as u64;
                let timestamp =
                    crate::api::time::history_time(tx.blockheight > 0, Some(tx.time), &tx.txid)?;
                Ok((net != 0).then_some(DcrHistoryEntry {
                    txid: tx.txid,
                    block_height: tx.blockheight,
                    timestamp,
                    amount_atoms: net,
                    fee_atoms,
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
                let url = format!("{base}/tx/{txid}");
                let tx: InsightTx = client.get_json(&url, RetryProfile::ChainRead).await?;
                let height = if tx.blockheight > 0 {
                    Some(tx.blockheight as u64)
                } else {
                    None
                };
                Ok(crate::api::utxo::UtxoTxStatus {
                    txid: tx.txid,
                    confirmed: height.is_some(),
                    block_height: height,
                    block_time: if tx.time > 0 { Some(tx.time) } else { None },
                    confirmations: None,
                })
            }
        })
        .await
    }

    pub async fn broadcast_raw_tx(&self, raw_tx_hex: &str) -> Result<String, ApiError> {
        let raw_hex = raw_tx_hex.to_string();
        race(&self.endpoints, |base| {
            let client = self.client.clone();
            let raw_hex = raw_hex.clone();
            let url = format!("{}/tx/send", base.trim_end_matches('/'));
            async move {
                let body = serde_json::json!({ "rawtx": raw_hex.clone() });
                let resp: InsightBroadcastResponse = client
                    .post_json(&url, &body, RetryProfile::ChainWrite)
                    .await?;
                Ok(resp.txid)
            }
        })
        .await
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;
    use serde_json::json;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// A page as dcrdata answers it (2026-11-26): amounts are JSON numbers of
    /// DCR, outputs' too. The address received one output and spent nothing.
    #[tokio::test]
    async fn a_dcrdata_page_reads_numeric_output_values() {
        let address = "DsYrXZYrqHsYF1SnzQYnpeJff23fTukHTV5";
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/txs"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "pagesTotal": 1,
                "txs": [{
                    "txid": "37".repeat(32), "blockheight": 1_135_937, "time": 1_764_000_000,
                    "fees": 0.0000253,
                    "vin": [{"addr": "DsOther", "value": 0.0076072, "valueSat": 760_720}],
                    "vout": [
                        {"value": 0.00356398, "scriptPubKey": {"addresses": [address]}},
                        {"value": 0.00401767, "scriptPubKey": {"addresses": ["DsOther"]}},
                    ],
                }],
            })))
            .mount(&server)
            .await;
        let page = InsightClient::new(std::sync::Arc::new(vec![server.uri()]))
            .fetch_history_page(address, None)
            .await
            .unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].amount_atoms, 356_398);
        assert!(page.items[0].is_incoming);
        assert_eq!(page.next_cursor, None);
    }
}
