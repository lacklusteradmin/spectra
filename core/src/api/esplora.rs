//! The Esplora REST adapter. `api::utxo` decides which adapter serves a
//! request.

use crate::api::error::ApiError;
use std::sync::Arc;

use serde::Deserialize;

use crate::api::http::HttpClient;
use crate::api::utxo::{FeeRate, Txid, Utxo, UtxoBalance, UtxoHistoryEntry, UtxoTxStatus};

/// The most hex a raw transaction is read as: a whole block's 4 MB.
const RAW_TRANSACTION_HEX_LIMIT: usize = 8_000_000;

// ── Esplora API types

#[derive(Debug, Deserialize)]
pub struct EsploraAddressStats {
    pub chain_stats: EsploraChainStats,
    pub mempool_stats: EsploraChainStats,
}

#[derive(Debug, Deserialize)]
pub struct EsploraChainStats {
    pub funded_txo_sum: u64,
    pub spent_txo_sum: u64,
    pub tx_count: u64,
}

#[derive(Debug, Deserialize)]
pub struct EsploraTx {
    pub txid: String,
    pub status: EsploraTxStatus,
    pub vout: Vec<EsploraTxVout>,
    pub vin: Vec<EsploraTxVin>,
    pub fee: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct EsploraTxStatus {
    pub confirmed: bool,
    pub block_height: Option<u64>,
    pub block_time: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct EsploraTxVout {
    pub scriptpubkey_address: Option<String>,
    pub value: u64,
}

#[derive(Debug, Deserialize)]
pub struct EsploraTxVin {
    pub prevout: Option<EsploraTxVout>,
}

/// One output's entry in `GET /tx/{txid}/outspends`: whether it is spent,
/// and by which transaction.
#[derive(Debug, Deserialize)]
struct EsploraOutspend {
    spent: bool,
    txid: Option<String>,
}

/// The parts of `GET /tx/{txid}` a replacement weighs: its fee and weight,
/// its outputs' count and whether it is confirmed.
#[derive(Debug, Deserialize)]
pub(crate) struct EsploraTxFee {
    pub txid: String,
    pub weight: u64,
    pub fee: u64,
    pub vout: Vec<serde::de::IgnoredAny>,
    pub status: EsploraTxStatus,
}

#[derive(Debug, Deserialize)]
pub struct EsploraFeeEstimates {
    // Keys are confirmation-target strings ("1", "6", "144", etc.)
    #[serde(flatten)]
    pub targets: std::collections::HashMap<String, f64>,
}

/// The rates a mempool.space backend recommends, in sat/vB: what one
/// without Esplora's `/fee-estimates` (Fractal Bitcoin's) answers instead.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MempoolRecommendedFees {
    fastest_fee: f64,
    half_hour_fee: f64,
    hour_fee: f64,
    economy_fee: f64,
}

impl MempoolRecommendedFees {
    /// As Esplora's estimates: the next block, three blocks, six, and a day.
    fn estimates(self) -> EsploraFeeEstimates {
        EsploraFeeEstimates {
            targets: [
                ("1", self.fastest_fee),
                ("3", self.half_hour_fee),
                ("6", self.hour_fee),
                ("144", self.economy_fee),
            ]
            .into_iter()
            .map(|(target, rate)| (target.to_string(), rate))
            .collect(),
        }
    }
}

/// One or more Esplora base URLs.
pub struct EsploraClient {
    pub(crate) http: Arc<HttpClient>,
    pub(crate) endpoints: Arc<Vec<String>>,
}

impl EsploraClient {
    pub fn new(http: Arc<HttpClient>, endpoints: Arc<Vec<String>>) -> Self {
        Self { http, endpoints }
    }
}

use crate::api::http::{RetryProfile, race};

impl EsploraClient {
    /// Address counters include spent history and pending transactions, without tx bodies.
    pub(crate) async fn has_activity(&self, address: &str) -> Result<bool, ApiError> {
        race(&self.endpoints, |base| {
            let url = format!("{base}/address/{address}");
            async move {
                let stats: EsploraAddressStats =
                    self.http.get_json(&url, RetryProfile::ChainRead).await?;
                Ok(stats.chain_stats.tx_count > 0 || stats.mempool_stats.tx_count > 0)
            }
        })
        .await
    }

    pub async fn fetch_balance(&self, address: &str) -> Result<UtxoBalance, ApiError> {
        let addr = address.to_string();
        let http = self.http.clone();
        let endpoints = self.endpoints.clone();

        race(&endpoints, |base| {
            let addr = addr.clone();
            let http = http.clone();
            async move {
                let url = format!("{base}/address/{addr}");
                let stats: EsploraAddressStats =
                    http.get_json(&url, RetryProfile::ChainRead).await?;
                let confirmed_sats = stats
                    .chain_stats
                    .funded_txo_sum
                    .saturating_sub(stats.chain_stats.spent_txo_sum);
                let unconfirmed_sats = stats.mempool_stats.funded_txo_sum as i64
                    - stats.mempool_stats.spent_txo_sum as i64;
                Ok(UtxoBalance {
                    confirmed_sats,
                    unconfirmed_sats,
                })
            }
        })
        .await
    }

    /// The height of the chain's tip: `GET /blocks/tip/height`, a bare number.
    pub async fn fetch_tip_height(&self) -> Result<u64, ApiError> {
        let http = self.http.clone();
        race(&self.endpoints, |base| {
            let http = http.clone();
            async move {
                http.get_json(
                    &format!("{base}/blocks/tip/height"),
                    RetryProfile::ChainRead,
                )
                .await
            }
        })
        .await
    }

    /// The hash of the block at `height` on the indexer's chain:
    /// `GET /block-height/{height}`, the hash as text.
    pub(crate) async fn fetch_block_hash(&self, height: u64) -> Result<String, ApiError> {
        let http = self.http.clone();
        race(&self.endpoints, |base| {
            let http = http.clone();
            async move {
                let bytes = http
                    .get_bytes(&format!("{base}/block-height/{height}"), 128)
                    .await?;
                String::from_utf8(bytes).map_err(|_| ApiError::decode("block hash"))
            }
        })
        .await
    }

    pub async fn fetch_utxos(&self, address: &str) -> Result<Vec<Utxo>, ApiError> {
        let addr = address.to_string();
        let http = self.http.clone();
        let endpoints = self.endpoints.clone();

        race(&endpoints, |base| {
            let addr = addr.clone();
            let http = http.clone();
            async move {
                let url = format!("{base}/address/{addr}/utxo");
                http.get_json(&url, RetryProfile::ChainRead).await
            }
        })
        .await
    }

    pub async fn fetch_history(
        &self,
        address: &str,
        after_txid: Option<&str>,
    ) -> Result<Vec<UtxoHistoryEntry>, ApiError> {
        let addr = address.to_string();
        let cursor = after_txid.map(str::to_string);
        let http = self.http.clone();
        let endpoints = self.endpoints.clone();

        race(&endpoints, |base| {
            let addr = addr.clone();
            let cursor = cursor.clone();
            let http = http.clone();
            async move {
                let url = match &cursor {
                    Some(txid) => format!("{base}/address/{addr}/txs/chain/{txid}"),
                    None => format!("{base}/address/{addr}/txs"),
                };
                let txs: Vec<EsploraTx> = http.get_json(&url, RetryProfile::ChainRead).await?;

                txs.into_iter()
                    .map(|tx| {
                        let received = tx
                            .vout
                            .iter()
                            .filter(|o| o.scriptpubkey_address.as_deref() == Some(&addr))
                            .map(|o| o.value);
                        let spent = tx
                            .vin
                            .iter()
                            .filter_map(|i| i.prevout.as_ref())
                            .filter(|o| o.scriptpubkey_address.as_deref() == Some(&addr))
                            .map(|o| o.value);
                        let net_sats = crate::api::history_page::net_change(
                            received,
                            spent,
                            "Esplora history",
                        )?;
                        Ok(UtxoHistoryEntry {
                            txid: tx.txid,
                            confirmed: tx.status.confirmed,
                            block_height: tx.status.block_height,
                            block_time: tx.status.block_time,
                            net_sats,
                            fee_sats: tx.fee,
                        })
                    })
                    .collect()
            }
        })
        .await
    }

    /// Returns the fee rate for `confirmation_target` blocks (typically
    /// 1, 6, or 144). Falls back to a conservative 10 sat/vB if the
    /// estimate is unavailable.
    pub async fn fetch_fee_rate(&self, confirmation_target: u32) -> Result<FeeRate, ApiError> {
        let http = self.http.clone();
        let endpoints = self.endpoints.clone();

        let estimates: EsploraFeeEstimates = race(&endpoints, |base| {
            let http = http.clone();
            async move {
                let url = format!("{base}/fee-estimates");
                match http.get_json(&url, RetryProfile::ChainRead).await {
                    Ok(estimates) => Ok(estimates),
                    Err(error) => {
                        let url = format!("{base}/v1/fees/recommended");
                        http.get_json::<MempoolRecommendedFees>(&url, RetryProfile::ChainRead)
                            .await
                            .map(MempoolRecommendedFees::estimates)
                            .map_err(|_| error)
                    }
                }
            }
        })
        .await?;

        let key = confirmation_target.to_string();
        let sats_per_vbyte = estimates
            .targets
            .get(&key)
            // Fallback: take the next available target above.
            .or_else(|| {
                estimates
                    .targets
                    .iter()
                    .filter(|(k, _)| k.parse::<u32>().unwrap_or(u32::MAX) >= confirmation_target)
                    .min_by_key(|(k, _)| k.parse::<u32>().unwrap_or(u32::MAX))
                    .map(|(_, v)| v)
            })
            .copied()
            .unwrap_or(10.0);

        Ok(FeeRate { sats_per_vbyte })
    }

    /// A transaction's bytes: `GET /tx/{txid}/hex`, as text.
    pub(crate) async fn fetch_raw_transaction(&self, txid: Txid) -> Result<Vec<u8>, ApiError> {
        let http = self.http.clone();
        race(&self.endpoints, |base| {
            let http = http.clone();
            async move {
                let text = http
                    .get_bytes(&format!("{base}/tx/{txid}/hex"), RAW_TRANSACTION_HEX_LIMIT)
                    .await?;
                Ok(hex::decode(text.trim_ascii())?)
            }
        })
        .await
    }

    /// The transaction spending each output of `txid`, in output order:
    /// `GET /tx/{txid}/outspends`, one entry per output.
    pub(crate) async fn fetch_spenders(&self, txid: Txid) -> Result<Vec<Option<Txid>>, ApiError> {
        let http = self.http.clone();
        race(&self.endpoints, |base| {
            let http = http.clone();
            async move {
                let outspends: Vec<EsploraOutspend> = http
                    .get_json(
                        &format!("{base}/tx/{txid}/outspends"),
                        RetryProfile::ChainRead,
                    )
                    .await?;
                outspends
                    .into_iter()
                    .map(|outspend| match (outspend.spent, outspend.txid) {
                        (false, _) => Ok(None),
                        (true, Some(spender)) => spender
                            .parse()
                            .map(Some)
                            .map_err(|_| ApiError::decode("an invalid spending txid")),
                        (true, None) => Err(ApiError::decode("a spent output without its spender")),
                    })
                    .collect()
            }
        })
        .await
    }

    /// A transaction's fee, weight, output count and status:
    /// `GET /tx/{txid}`, refused unless it names the transaction asked for.
    pub(crate) async fn fetch_fee(&self, txid: Txid) -> Result<EsploraTxFee, ApiError> {
        let http = self.http.clone();
        race(&self.endpoints, |base| {
            let http = http.clone();
            async move {
                let tx: EsploraTxFee = http
                    .get_json(&format!("{base}/tx/{txid}"), RetryProfile::ChainRead)
                    .await?;
                if tx.txid.parse::<Txid>().ok() != Some(txid) {
                    return Err(ApiError::decode("Esplora answered another transaction"));
                }
                Ok(tx)
            }
        })
        .await
    }

    /// Fetch the confirmation status for a single txid.
    /// Esplora `GET /tx/{txid}/status` returns `EsploraTxStatus` directly.
    pub async fn fetch_tx_status(&self, txid: &str) -> Result<UtxoTxStatus, ApiError> {
        let txid = txid.to_string();
        let http = self.http.clone();
        let endpoints = self.endpoints.clone();
        race(&endpoints, |base| {
            let txid = txid.clone();
            let http = http.clone();
            async move {
                let url = format!("{base}/tx/{txid}/status");
                let s: EsploraTxStatus = http.get_json(&url, RetryProfile::ChainRead).await?;
                Ok(UtxoTxStatus {
                    txid: txid.clone(),
                    confirmed: s.confirmed,
                    block_height: s.block_height,
                    block_time: s.block_time,
                    confirmations: None,
                })
            }
        })
        .await
    }
}

impl EsploraClient {
    pub async fn broadcast_raw_tx(&self, raw_tx_hex: &str) -> Result<String, ApiError> {
        let raw = raw_tx_hex.to_string();
        let http = self.http.clone();
        let endpoints = self.endpoints.clone();

        race(&endpoints, |base| {
            let raw = raw.clone();
            let http = http.clone();
            async move {
                let url = format!("{base}/tx");
                // Esplora broadcast: POST hex-encoded tx as plain text, returns txid.
                http.post_text(&url, raw, RetryProfile::ChainWrite).await
            }
        })
        .await
        .map(|s| s.trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};

    /// Outputs whose total overflows what they net to are refused rather
    /// than panicking.
    #[tokio::test]
    async fn amounts_that_overflow_are_refused() {
        let address = "bc1qholder";
        let out = |value: u64| serde_json::json!({"scriptpubkey_address": address, "value": value});
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([{
                    "txid": "ab".repeat(32), "status": {"confirmed": false},
                    "vin": [], "vout": [out(u64::MAX), out(u64::MAX)],
                }])),
            )
            .mount(&server)
            .await;
        let client = EsploraClient::new(HttpClient::shared(), Arc::new(vec![server.uri()]));
        assert!(client.fetch_history(address, None).await.is_err());
    }
}
