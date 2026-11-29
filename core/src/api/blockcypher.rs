//! The BlockCypher REST adapter. A base URL names its coin and network, as in
//! `https://api.blockcypher.com/v1/doge/main`; the paths below it are the
//! same for every coin. `api::utxo` decides which adapter serves a request.

use crate::api::error::{ApiError, OrDecode};
use serde::Deserialize;

use crate::api::http::{HttpClient, RetryProfile, race};
use crate::api::utxo::{
    FeeRate, Txid, Utxo, UtxoBalance, UtxoHistoryEntry, UtxoStatus, UtxoTxStatus,
};

// ── BlockCypher response types

/// Response from GET /addrs/{address}/balance
#[derive(Debug, Deserialize)]
struct BlockcypherBalance {
    /// Confirmed balance in the coin's smallest unit.
    balance: u64,
    #[serde(default)]
    unconfirmed_balance: i64,
}

/// Response from GET /addrs/{address}?unspentOnly=true
#[derive(Debug, Deserialize)]
struct BlockcypherAddress {
    #[serde(default, rename = "hasMore")]
    has_more: Option<bool>,
    #[serde(default)]
    txrefs: Vec<BlockcypherTxref>,
    /// Refs of transactions still in the mempool: no block and no time.
    #[serde(default)]
    unconfirmed_txrefs: Vec<BlockcypherTxref>,
}

#[derive(Debug, Deserialize)]
struct BlockcypherTxref {
    tx_hash: String,
    #[serde(default)]
    tx_output_n: i32,
    #[serde(default)]
    tx_input_n: i32,
    value: i64,
    #[serde(default)]
    block_height: i64,
    #[serde(default)]
    spent: bool,
    confirmed: Option<String>,
}

/// Response from GET {base}: the chain's fee levels, per 1000 bytes.
#[derive(Debug, Deserialize)]
struct BlockcypherChain {
    high_fee_per_kb: f64,
    medium_fee_per_kb: f64,
    low_fee_per_kb: f64,
}

// ── Client

pub struct BlockcypherClient {
    pub(crate) endpoints: std::sync::Arc<Vec<String>>,
    pub(crate) client: std::sync::Arc<HttpClient>,
}

impl BlockcypherClient {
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

impl BlockcypherClient {
    pub(crate) async fn has_activity(&self, address: &str) -> Result<bool, ApiError> {
        #[derive(Deserialize)]
        struct Activity {
            n_tx: u64,
            unconfirmed_n_tx: u64,
        }
        let info: Activity = self.get(&format!("/addrs/{address}/balance")).await?;
        Ok(info.n_tx > 0 || info.unconfirmed_n_tx > 0)
    }

    /// The height of the chain's tip, from the chain's own resource.
    pub(crate) async fn fetch_tip_height(&self) -> Result<u64, ApiError> {
        #[derive(Deserialize)]
        struct Chain {
            height: u64,
        }
        Ok(self.get::<Chain>("").await?.height)
    }

    /// The hash of the block at `height`: `GET /blocks/{height}`.
    pub(crate) async fn fetch_block_hash(&self, height: u64) -> Result<String, ApiError> {
        #[derive(Deserialize)]
        struct Block {
            hash: String,
        }
        Ok(self.get::<Block>(&format!("/blocks/{height}")).await?.hash)
    }

    /// The confirmed balance and the mempool's net change to it.
    pub async fn fetch_balance(&self, address: &str) -> Result<UtxoBalance, ApiError> {
        let info: BlockcypherBalance = self.get(&format!("/addrs/{address}/balance")).await?;
        Ok(UtxoBalance {
            confirmed_sats: info.balance,
            unconfirmed_sats: info.unconfirmed_balance,
        })
    }

    /// Unspent outputs, the mempool's included.
    pub async fn fetch_utxos(&self, address: &str) -> Result<Vec<Utxo>, ApiError> {
        let info: BlockcypherAddress = self
            .get(&format!("/addrs/{address}?unspentOnly=true"))
            .await?;
        Ok(info
            .txrefs
            .into_iter()
            .chain(info.unconfirmed_txrefs)
            .filter(|r| r.tx_output_n >= 0 && !r.spent && r.value >= 0)
            .map(|r| {
                let block_height = (r.block_height > 0).then_some(r.block_height as u64);
                Utxo {
                    txid: r.tx_hash,
                    vout: r.tx_output_n as u32,
                    value: r.value as u64,
                    status: UtxoStatus {
                        confirmed: block_height.is_some(),
                        block_height,
                    },
                }
            })
            .collect())
    }

    /// A page of 50 transactions touching `address`, newest first.
    pub async fn fetch_history_page(
        &self,
        address: &str,
        cursor: Option<&str>,
    ) -> Result<crate::api::HistoryPage<UtxoHistoryEntry>, ApiError> {
        let before = cursor
            .map(|value| value.parse::<u64>().map_err(ApiError::invalid))
            .transpose()?;
        let continuation = before
            .map(|height| format!("&before={height}"))
            .unwrap_or_default();
        let mut info: BlockcypherAddress = self
            .get(&format!("/addrs/{address}?limit=50{continuation}"))
            .await?;
        let more = info.has_more.unwrap_or(info.txrefs.len() >= 50);
        let next_cursor = if more {
            let height = info
                .txrefs
                .iter()
                .filter(|row| row.block_height > 0)
                .map(|row| row.block_height)
                .min()
                .ok_or_else(|| {
                    ApiError::Decode("BlockCypher full history page has no block height".into())
                })?;
            // Height pagination must not split an address's transaction legs
            // within a block. Fetch that final block whole before advancing.
            let cohort: BlockcypherAddress = self
                .get(&format!(
                    "/addrs/{address}?limit=2000&before={}&after={}",
                    height + 1,
                    height - 1
                ))
                .await?;
            if cohort.has_more.unwrap_or(cohort.txrefs.len() >= 2000) {
                return Err(ApiError::Rejected(
                    "BlockCypher history block exceeds the 2000-reference limit".into(),
                ));
            }
            info.txrefs.retain(|row| row.block_height != height);
            info.txrefs.extend(cohort.txrefs);
            Some(height.to_string())
        } else {
            None
        };
        if before.is_some() {
            info.unconfirmed_txrefs.clear();
        }
        Ok(crate::api::HistoryPage {
            items: history_from_txrefs(info.unconfirmed_txrefs.into_iter().chain(info.txrefs))?,
            next_cursor,
            truncated_before: None,
        })
    }

    /// The fee rate for a `confirmation_target`, in sat/vB: BlockCypher's
    /// high level within two blocks, medium within six, low beyond.
    pub async fn fetch_fee_rate(&self, confirmation_target: u32) -> Result<FeeRate, ApiError> {
        let chain: BlockcypherChain = self.get("").await?;
        let per_kb = match confirmation_target {
            0..=2 => chain.high_fee_per_kb,
            3..=6 => chain.medium_fee_per_kb,
            _ => chain.low_fee_per_kb,
        };
        if !per_kb.is_finite() || per_kb <= 0.0 {
            return Err(ApiError::Decode("BlockCypher has no fee estimate".into()));
        }
        Ok(FeeRate {
            sats_per_vbyte: per_kb / 1000.0,
        })
    }

    pub async fn fetch_tx_status(&self, txid: &str) -> Result<UtxoTxStatus, ApiError> {
        #[derive(Deserialize)]
        struct BlockcypherTx {
            hash: String,
            block_height: Option<i64>,
            confirmations: Option<u64>,
            confirmed: Option<String>,
        }
        let tx: BlockcypherTx = self.get(&format!("/txs/{txid}")).await?;
        let confirmed = tx.block_height.map(|h| h > 0).unwrap_or(false);
        Ok(UtxoTxStatus {
            txid: tx.hash,
            confirmed,
            block_height: tx.block_height.map(|h| if h > 0 { h as u64 } else { 0 }),
            block_time: blockcypher_time(tx.confirmed.as_deref()),
            confirmations: tx.confirmations,
        })
    }

    /// A transaction's bytes: `GET /txs/{txid}?includeHex=true`, its hash
    /// checked against the one asked for.
    pub(crate) async fn fetch_raw_transaction(&self, txid: Txid) -> Result<Vec<u8>, ApiError> {
        #[derive(Deserialize)]
        struct Transaction {
            hash: String,
            hex: Option<String>,
        }
        let tx: Transaction = self
            .get(&format!("/txs/{txid}?includeHex=true&limit=1"))
            .await?;
        if !tx.hash.eq_ignore_ascii_case(&txid.to_string()) {
            return Err(ApiError::decode("BlockCypher answered another transaction"));
        }
        Ok(hex::decode(
            tx.hex
                .or_decode("BlockCypher transaction has no raw bytes")?,
        )?)
    }

    /// Submit a signed transaction; BlockCypher answers with its hash.
    pub async fn broadcast_raw_tx(&self, hex_tx: &str) -> Result<String, ApiError> {
        #[derive(Deserialize)]
        struct Pushed {
            tx: PushedTx,
        }
        #[derive(Deserialize)]
        struct PushedTx {
            hash: String,
        }
        let body = serde_json::json!({ "tx": hex_tx });
        race(&self.endpoints, |base| {
            let client = self.client.clone();
            let body = body.clone();
            let url = format!("{}/txs/push", base.trim_end_matches('/'));
            async move {
                let pushed: Pushed = client
                    .post_json(&url, &body, RetryProfile::ChainWrite)
                    .await?;
                Ok(pushed.tx.hash)
            }
        })
        .await
    }
}

/// One entry per transaction, netting its refs.
///
/// BlockCypher lists a ref per input the address funded (`tx_input_n` ≥ 0)
/// and per output paying it (`tx_input_n` = -1), so a transaction appears once
/// per leg.
fn history_from_txrefs(
    refs: impl IntoIterator<Item = BlockcypherTxref>,
) -> Result<Vec<UtxoHistoryEntry>, ApiError> {
    let mut order: Vec<String> = Vec::new();
    let mut legs: std::collections::HashMap<String, Vec<BlockcypherTxref>> =
        std::collections::HashMap::new();
    for r in refs {
        if !legs.contains_key(&r.tx_hash) {
            order.push(r.tx_hash.clone());
        }
        legs.entry(r.tx_hash.clone()).or_default().push(r);
    }
    let mut entries = Vec::new();
    for hash in order {
        let refs = &legs[&hash];
        let leg = |input: bool| {
            refs.iter()
                .filter(move |r| (r.tx_input_n >= 0) == input)
                .map(|r| r.value)
        };
        let net =
            crate::api::history_page::net_change(leg(false), leg(true), "BlockCypher history")?;
        if net == 0 {
            continue;
        }
        let block_height = refs
            .iter()
            .map(|r| r.block_height)
            .max()
            .filter(|height| *height > 0)
            .map(|height| height as u64);
        let block_time = crate::api::time::history_time(
            block_height.is_some(),
            refs.iter()
                .find_map(|r| blockcypher_time(r.confirmed.as_deref())),
            &hash,
        )?;
        entries.push(UtxoHistoryEntry {
            txid: hash,
            confirmed: block_height.is_some(),
            block_height,
            block_time,
            net_sats: net,
            fee_sats: None,
        });
    }
    // Unconfirmed first, then newest block first.
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.block_height.unwrap_or(u64::MAX)));
    Ok(entries)
}

/// A BlockCypher RFC 3339 time as Unix seconds, or `None` when there is none
/// or it does not parse. This had its own parser, which answered 0 — the
/// Unix epoch — for anything it could not read.
fn blockcypher_time(s: Option<&str>) -> Option<u64> {
    crate::api::time::parse_iso8601_timestamp(s?)
        .filter(|t| *t > 0.0)
        .map(|t| t as u64)
}

#[cfg(test)]
mod history_tests {
    use super::*;

    fn leg(
        hash: &str,
        input: i32,
        value: i64,
        height: i64,
        time: Option<&str>,
    ) -> BlockcypherTxref {
        serde_json::from_value(serde_json::json!({
            "tx_hash": hash, "tx_input_n": input, "tx_output_n": if input < 0 { 0 } else { -1 },
            "value": value, "block_height": height, "confirmed": time
        }))
        .unwrap()
    }

    /// BlockCypher `/addrs` refs: one per leg, unconfirmed ones without a time.
    #[test]
    fn a_transactions_legs_net_into_one_entry() {
        let t = Some("2026-09-22T19:10:21Z");
        let entries = history_from_txrefs([
            leg("pending", -1, 500, -1, None),
            leg("send", 0, 1_000_000_000, 6_385_234, t),
            leg("send", -1, 400_000_000, 6_385_234, t),
            leg("receive", -1, 951_727_163, 6_385_200, t),
        ])
        .unwrap();
        let got: Vec<(&str, i64, Option<u64>)> = entries
            .iter()
            .map(|e| (e.txid.as_str(), e.net_sats, e.block_time))
            .collect();
        assert_eq!(
            got,
            [
                ("pending", 500, None),
                ("send", -600_000_000, Some(1_790_104_221)),
                ("receive", 951_727_163, Some(1_790_104_221)),
            ]
        );
        assert!(history_from_txrefs([leg("bad", -1, 1, 5, None)]).is_err());
    }

    /// Legs whose values overflow their net, or a negative value, are refused
    /// rather than panicking.
    #[test]
    fn values_that_overflow_or_go_negative_are_refused() {
        assert!(
            history_from_txrefs([
                leg("a", -1, i64::MAX, 1, None),
                leg("a", -1, i64::MAX, 1, None)
            ])
            .is_err()
        );
        assert!(history_from_txrefs([leg("b", 0, i64::MIN, 1, None)]).is_err());
        assert!(history_from_txrefs([leg("c", -1, -5, 1, None)]).is_err());
    }
}
