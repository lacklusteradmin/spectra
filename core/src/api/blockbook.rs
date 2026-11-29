//! The Blockbook adapter, for every network a Blockbook instance indexes:
//! balances, UTXOs, history, fee estimates, status and broadcast.
//! `api::utxo` decides which adapter serves a request.
use std::sync::Arc;

use crate::api::error::{ApiError, OrDecode};
use serde::Deserialize;

use crate::api::http::{HttpClient, RetryProfile, race};
use crate::api::utxo::{
    FeeRate, Txid, Utxo, UtxoBalance, UtxoHistoryEntry, UtxoStatus, UtxoTxStatus,
};

// ── Wire shapes ───────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct BlockbookUtxo {
    txid: String,
    vout: u32,
    value: String,
    #[serde(default)]
    confirmations: u32,
    height: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BlockbookAddress {
    balance: String,
    #[serde(default)]
    unconfirmed_balance: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BlockbookActivity {
    txs: u64,
    unconfirmed_txs: u64,
}

#[derive(Debug, Deserialize)]
struct BlockbookFeeEstimate {
    result: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BlockbookTxList {
    #[serde(default)]
    total_pages: Option<u32>,
    #[serde(default)]
    transactions: Vec<BlockbookTx>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BlockbookTx {
    txid: String,
    hex: Option<String>,
    confirmations: Option<u64>,
    block_time: Option<u64>,
    block_height: Option<u64>,
    fees: Option<String>,
    #[serde(default)]
    vin: Vec<BlockbookIo>,
    #[serde(default)]
    vout: Vec<BlockbookIo>,
}

#[derive(Debug, Deserialize)]
struct BlockbookIo {
    addresses: Option<Vec<String>>,
    /// Satoshis, as a decimal string.
    value: Option<String>,
}

/// `/api/v2` reports the backend's chain tip, and on Zcash its consensus
/// branches.
#[derive(Debug, Deserialize)]
struct BlockbookStatus {
    blockbook: Option<BlockbookIdentity>,
    backend: BlockbookBackend,
}

#[derive(Debug, Deserialize)]
struct BlockbookIdentity {
    coin: String,
    decimals: u8,
}

#[derive(Debug, Deserialize)]
struct BlockbookBackend {
    chain: Option<String>,
    blocks: u32,
    consensus: Option<BlockbookConsensus>,
}

#[derive(Debug, Deserialize)]
struct BlockbookConsensus {
    chaintip: String,
    nextblock: String,
}

// ── Result types ──────────────────────────────────────────────────────────

// ── Client ────────────────────────────────────────────────────────────────

pub struct BlockbookClient {
    pub(crate) endpoints: Arc<Vec<String>>,
    pub(crate) client: Arc<HttpClient>,
    pub(crate) chain: crate::registry::Chain,
}

impl BlockbookClient {
    /// Check a user-selected submission endpoint before trusting its network.
    pub(crate) async fn verify_peercoin_network(&self) -> Result<(), ApiError> {
        if self.chain.mainnet_counterpart() != crate::registry::Chain::Peercoin {
            return Err(ApiError::InvalidInput("Expected a Peercoin network".into()));
        }
        race(&self.endpoints, |base| {
            let client = self.client.clone();
            let chain = self.chain;
            async move { verify_peercoin_endpoint(&client, &base, chain).await }
        })
        .await
    }

    /// A Bitcoin Cash address as Blockbook writes one: a whole CashAddr,
    /// network prefix included, from the legacy form a wallet derives or a
    /// CashAddr with or without its prefix. Blockbook names every input and
    /// output that way, and zelcore's refuses a bare payload (2026-11-26).
    fn normalize_address(&self, address: &str) -> String {
        if self.chain.cashaddr_prefix().is_none() {
            return address.to_string();
        }
        crate::derivation::utxo_address::parse_utxo_address(self.chain, address)
            .and_then(|parsed| {
                crate::derivation::utxo_address::encode_cashaddr(self.chain, &parsed)
            })
            .unwrap_or_else(|_| address.to_string())
    }

    pub fn new(endpoints: Arc<Vec<String>>, chain: crate::registry::Chain) -> Self {
        Self {
            endpoints,
            client: HttpClient::shared(),
            chain,
        }
    }

    pub(crate) async fn get<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
    ) -> Result<T, ApiError> {
        if self.chain.mainnet_counterpart() != crate::registry::Chain::Peercoin {
            return self.client.get_path(&self.endpoints, path).await;
        }
        race(&self.endpoints, |base| {
            let client = self.client.clone();
            let chain = self.chain;
            let path = path.to_string();
            async move {
                verify_peercoin_endpoint(&client, &base, chain).await?;
                client
                    .get_json(
                        &format!("{}{path}", base.trim_end_matches('/')),
                        RetryProfile::ChainRead,
                    )
                    .await
            }
        })
        .await
    }

    /// Has this address ever been used on chain? Blockbook's `details=basic`
    /// answers with counts, without transaction bodies.
    /// The height of the chain's tip, as Blockbook's status reports it.
    pub(crate) async fn fetch_tip_height(&self) -> Result<u64, ApiError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Indexer {
            best_height: u64,
        }
        #[derive(Deserialize)]
        struct Status {
            blockbook: Indexer,
        }
        Ok(self.get::<Status>("/api/v2").await?.blockbook.best_height)
    }

    /// The hash of the block at `height`: `GET /api/v2/block-index/{height}`.
    pub(crate) async fn fetch_block_hash(&self, height: u64) -> Result<String, ApiError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Index {
            block_hash: String,
        }
        Ok(self
            .get::<Index>(&format!("/api/v2/block-index/{height}"))
            .await?
            .block_hash)
    }

    pub(crate) async fn has_activity(&self, address: &str) -> Result<bool, ApiError> {
        let address = self.normalize_address(address);
        let info: BlockbookActivity = self
            .get(&format!("/api/v2/address/{address}?details=basic"))
            .await?;
        Ok(info.txs > 0 || info.unconfirmed_txs > 0)
    }

    /// The confirmed balance and the mempool's net change to it.
    pub async fn fetch_balance(&self, address: &str) -> Result<UtxoBalance, ApiError> {
        let address = self.normalize_address(address);
        let info: BlockbookAddress = self
            .get(&format!("/api/v2/address/{address}?details=basic"))
            .await?;
        Ok(UtxoBalance {
            confirmed_sats: parse_units(&info.balance)?,
            unconfirmed_sats: match info.unconfirmed_balance.as_deref() {
                Some(value) => value
                    .parse()
                    .map_err(|_| ApiError::Decode(format!("invalid Blockbook amount {value:?}")))?,
                None => 0,
            },
        })
    }

    /// Unspent outputs, the mempool's included.
    pub async fn fetch_utxos(&self, address: &str) -> Result<Vec<Utxo>, ApiError> {
        let address = self.normalize_address(address);
        let utxos: Vec<BlockbookUtxo> = self.get(&format!("/api/v2/utxo/{address}")).await?;
        utxos
            .into_iter()
            .map(|u| {
                let confirmed = u.confirmations > 0;
                Ok(Utxo {
                    txid: u.txid,
                    vout: u.vout,
                    value: parse_units(&u.value)?,
                    status: UtxoStatus {
                        confirmed,
                        block_height: u.height.filter(|_| confirmed),
                    },
                })
            })
            .collect::<Result<_, ApiError>>()
    }

    /// A transaction's bytes: `GET /api/v2/tx/{txid}`, its id checked
    /// against the one asked for.
    pub(crate) async fn fetch_raw_transaction(&self, txid: Txid) -> Result<Vec<u8>, ApiError> {
        let id = txid.to_string();
        let response: BlockbookTx = self.get(&format!("/api/v2/tx/{id}")).await?;
        if response.txid != id {
            return Err(ApiError::Decode(
                "Blockbook transaction identity changed".into(),
            ));
        }
        Ok(hex::decode(
            response
                .hex
                .as_deref()
                .or_decode("Blockbook transaction has no raw bytes")?,
        )?)
    }

    /// The fee rate for a `blocks` confirmation target, in sat/vB.
    pub async fn fetch_fee_rate(&self, blocks: u32) -> Result<FeeRate, ApiError> {
        let estimate: BlockbookFeeEstimate =
            self.get(&format!("/api/v2/estimatefee/{blocks}")).await?;
        let coin_per_kb = estimate
            .result
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
            .or_decode("Blockbook has no fee estimate")?;
        Ok(FeeRate {
            sats_per_vbyte: coin_per_kb * 10_f64.powi(i32::from(self.chain.native_decimals()))
                / 1000.0,
        })
    }

    /// A page of 50 transactions touching `address`, newest first.
    /// `net_sats` is the change to the queried address; the fee is the whole
    /// transaction's.
    pub async fn fetch_history_page(
        &self,
        address: &str,
        cursor: Option<&str>,
    ) -> Result<crate::api::HistoryPage<UtxoHistoryEntry>, ApiError> {
        let number = crate::api::history_page::page_number(cursor)?;
        let normalized = self.normalize_address(address);
        let list: BlockbookTxList = self
            .get(&format!(
                "/api/v2/address/{normalized}?details=txs&page={number}&pageSize=50"
            ))
            .await?;

        let next_cursor = match list.total_pages {
            Some(total) if number < total => Some((number + 1).to_string()),
            Some(_) => None,
            None if list.transactions.len() >= 50 => {
                return Err(ApiError::Decode(
                    "Blockbook: full history page omitted totalPages".into(),
                ));
            }
            None => None,
        };
        let entries: Result<Vec<Option<UtxoHistoryEntry>>, ApiError> = list
            .transactions
            .into_iter()
            .map(|tx| {
                // The transaction's `value` is its total output — every
                // party's, change included — so the address's own inputs and
                // outputs are summed instead.
                let own = |ios: &[BlockbookIo]| -> Result<Vec<u64>, ApiError> {
                    ios.iter()
                        .filter(|io| {
                            io.addresses
                                .as_deref()
                                .unwrap_or_default()
                                .iter()
                                .any(|a| a == &normalized || a == address)
                        })
                        .filter_map(|io| io.value.as_deref())
                        .map(|value| value.parse().ok().or_decode("Blockbook history: amount"))
                        .collect()
                };
                let net_sats = crate::api::history_page::net_change(
                    own(&tx.vout)?,
                    own(&tx.vin)?,
                    "Blockbook history",
                )?;
                let block_height = tx.block_height.filter(|height| *height > 0);
                let block_time = crate::api::time::history_time(
                    block_height.is_some(),
                    tx.block_time,
                    &tx.txid,
                )?;
                Ok((net_sats != 0).then_some(UtxoHistoryEntry {
                    txid: tx.txid,
                    confirmed: block_height.is_some(),
                    block_height,
                    block_time,
                    net_sats,
                    fee_sats: tx.fees.as_deref().and_then(|s| s.parse().ok()),
                }))
            })
            .collect();
        Ok(crate::api::HistoryPage {
            items: entries?.into_iter().flatten().collect(),
            next_cursor,
            truncated_before: None,
        })
    }

    /// Fetch confirmation status for a single txid via `/api/v2/tx/{txid}`.
    pub async fn fetch_tx_status(&self, txid: &str) -> Result<UtxoTxStatus, ApiError> {
        let tx: BlockbookTx = self.get(&format!("/api/v2/tx/{txid}")).await?;
        if !tx.txid.eq_ignore_ascii_case(txid) {
            return Err(ApiError::Decode(
                "Blockbook transaction status identity does not match request".into(),
            ));
        }
        Ok(UtxoTxStatus {
            txid: tx.txid,
            confirmed: tx.block_height.is_some_and(|h| h > 0),
            block_height: tx.block_height,
            block_time: tx.block_time,
            confirmations: tx.confirmations,
        })
    }

    /// Submit a signed transaction. Blockbook answers with the txid.
    pub async fn broadcast_raw_tx(&self, hex_tx: &str) -> Result<String, ApiError> {
        let hex = hex_tx.to_string();
        race(&self.endpoints, |base| {
            let client = self.client.clone();
            let hex = hex.clone();
            let chain = self.chain;
            let url = format!("{}/api/v2/sendtx/", base.trim_end_matches('/'));
            async move {
                if chain.mainnet_counterpart() == crate::registry::Chain::Peercoin {
                    verify_peercoin_endpoint(&client, &base, chain).await?;
                }
                let response = client
                    .post_text(&url, hex, RetryProfile::ChainWrite)
                    .await?;
                let body: serde_json::Value = serde_json::from_str(&response).map_err(|e| {
                    ApiError::Decode(format!("Invalid Blockbook submission response: {e}"))
                })?;
                let txid = body["result"]
                    .as_str()
                    .or_decode("Blockbook submission response is missing result")?;
                if txid.len() != 64 || !txid.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(ApiError::Decode(
                        "Invalid Blockbook transaction hash".into(),
                    ));
                }
                Ok(txid.to_lowercase())
            }
        })
        .await
    }
}

impl BlockbookClient {
    /// Bind the actual backend to the selected genesis, height and known consensus schedule.
    /// No silent NU5 fallback when older Blockbook versions omit consensus information.
    pub(crate) async fn zcash_context(&self) -> Result<(u32, u32), ApiError> {
        let expected_genesis = self.chain.zcash_genesis()?;
        let genesis: serde_json::Value = self.get("/api/v2/block-index/0").await?;
        if genesis["blockHash"].as_str() != Some(expected_genesis) {
            return Err(ApiError::Decode(
                "Zcash endpoint is on the wrong network".into(),
            ));
        }
        let status: BlockbookStatus = self.get("/api/v2").await?;
        let height = status.backend.blocks;
        let consensus = status
            .backend
            .consensus
            .or_decode("Blockbook reports no Zcash consensus branch")?;
        let branch = self
            .chain
            .zcash_consensus_branch(height.checked_add(1).or_decode("Height overflow")?)?;
        let parse = |s: &str| -> Result<u32, ApiError> {
            if s.len() != 8 {
                return Err(ApiError::Decode("Invalid Zcash consensus branch".into()));
            }
            u32::from_str_radix(s, 16).map_err(ApiError::decode)
        };
        if parse(&consensus.nextblock)? != branch
            || parse(&consensus.chaintip)? != self.chain.zcash_consensus_branch(height)?
        {
            return Err(ApiError::decode(
                "Zcash consensus upgrade is unsupported or inconsistent; update before sending",
            ));
        }
        Ok((height, branch))
    }
}

async fn verify_peercoin_endpoint(
    client: &HttpClient,
    base: &str,
    chain: crate::registry::Chain,
) -> Result<(), ApiError> {
    let status: BlockbookStatus = client
        .get_json(
            &format!("{}/api/v2", base.trim_end_matches('/')),
            RetryProfile::ChainRead,
        )
        .await?;
    let identity = status
        .blockbook
        .or_decode("Blockbook coin identity is missing")?;
    let (coin, network) = if chain.is_testnet() {
        ("Peercoin Testnet", "testnet")
    } else {
        ("Peercoin", "livenet")
    };
    if identity.coin != coin
        || identity.decimals != chain.native_decimals()
        || status.backend.chain.as_deref() != Some(network)
    {
        return Err(ApiError::wrong_network(
            "Blockbook endpoint does not serve the selected Peercoin network",
        ));
    }
    Ok(())
}

fn parse_units(value: &str) -> Result<u64, ApiError> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ApiError::Decode(
            "Blockbook amount must be unsigned integer digits".into(),
        ));
    }
    value
        .parse()
        .map_err(|_| ApiError::Decode("Blockbook amount exceeds u64".into()))
}

/// A transaction in Bitcoin's layout, refused unless it hashes to
/// `expected_id`.
#[cfg(test)]
#[path = "tests/blockbook.rs"]
mod tests;
