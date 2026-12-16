//! The UTXO family's client: one set of answers over every indexer API a
//! chain speaks — Esplora, Blockbook, BlockCypher, WhatsOnChain, BCH REST,
//! Chronik and UniSat's Open API.
//!
//! Every request goes to every endpoint at once, whatever its API, and the
//! first success answers. For that to be the same answer whichever endpoint
//! wins, every adapter reports in the types below and with one meaning: a
//! balance is the confirmed balance, a UTXO list includes the mempool's
//! outputs, and history is newest first.

use crate::api::error::ApiError;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::api::endpoint::{Endpoint, EndpointApi};
use crate::api::http::{HttpClient, first_success};
use crate::api::{
    bch_rest_v2::BchRestClient, blockbook::BlockbookClient, blockcypher::BlockcypherClient,
    chronik::ChronikClient, esplora::EsploraClient, unisat_open_api::UnisatOpenApiClient,
    whatsonchain::WhatsonchainClient,
};
use crate::registry::Chain;

/// A transaction id: 32 bytes in the order explorers display them, always
/// spelled in lowercase hex. Parsing accepts either case, so two spellings of
/// one transaction are one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Txid([u8; 32]);

impl Txid {
    /// The bytes as the Bitcoin family carries them in an outpoint: reversed
    /// from display order.
    pub(crate) fn wire_bytes(&self) -> [u8; 32] {
        let mut bytes = self.0;
        bytes.reverse();
        bytes
    }

    /// The bytes in display order, as Kaspa carries them.
    pub(crate) fn display_bytes(&self) -> [u8; 32] {
        self.0
    }
}

impl std::str::FromStr for Txid {
    type Err = hex::FromHexError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        <[u8; 32] as hex::FromHex>::from_hex(text).map(Self)
    }
}

impl From<bitcoin::Txid> for Txid {
    fn from(txid: bitcoin::Txid) -> Self {
        use bitcoin::hashes::Hash;
        let mut bytes = txid.to_byte_array();
        bytes.reverse();
        Self(bytes)
    }
}

impl From<Txid> for bitcoin::Txid {
    fn from(txid: Txid) -> Self {
        use bitcoin::hashes::Hash;
        Self::from_byte_array(txid.wire_bytes())
    }
}

impl std::fmt::Display for Txid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&hex::encode(self.0))
    }
}

impl Serialize for Txid {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Txid {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// An output to spend: its outpoint, amount and output script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct UtxoInput {
    pub txid: Txid,
    pub vout: u32,
    pub value: u64,
    pub script_pubkey: Vec<u8>,
}

#[cfg(test)]
impl UtxoInput {
    /// A fixture input, its txid in hex.
    pub(crate) fn fixture(txid: &str, vout: u32, value: u64, script_pubkey: Vec<u8>) -> Self {
        Self {
            txid: txid.parse().expect("fixture txid"),
            vout,
            value,
            script_pubkey,
        }
    }
}

// ── Answers

/// An unspent output. The field names are Esplora's, which answers in this
/// shape directly.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Utxo {
    pub txid: String,
    pub vout: u32,
    pub status: UtxoStatus,
    pub value: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UtxoStatus {
    pub confirmed: bool,
    pub block_height: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UtxoBalance {
    /// Confirmed balance in the coin's smallest unit.
    pub confirmed_sats: u64,
    /// The mempool's net change to it; negative while a spend is pending.
    pub unconfirmed_sats: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UtxoHistoryEntry {
    pub txid: String,
    pub confirmed: bool,
    pub block_height: Option<u64>,
    pub block_time: Option<u64>,
    /// Net change for the watched address (positive = received, negative =
    /// sent).
    pub net_sats: i64,
    pub fee_sats: Option<u64>,
}

impl UtxoHistoryEntry {
    /// The address's net change says which way the transaction went.
    pub(crate) fn history_entry(self) -> Option<crate::api::history_page::HistoryEntry> {
        Some(crate::api::history_page::HistoryEntry {
            txid: self.txid,
            contract: None,
            amount: crate::api::history_page::HistoryAmount::signed_units(self.net_sats),
            incoming: self.net_sats >= 0,
            outcome: if self.confirmed {
                crate::api::history_page::HistoryOutcome::Confirmed
            } else {
                crate::api::history_page::HistoryOutcome::Pending
            },
            block_height: self.block_height.and_then(|h| i64::try_from(h).ok()),
            timestamp: self.block_time.map(|t| t as f64),
            counterparty: String::new(),
        })
    }
}

/// Satoshis (or the coin's smallest unit) per virtual byte.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct FeeRate {
    pub sats_per_vbyte: f64,
}

/// An unspent output read from its transaction, whose bytes hash to the
/// outpoint's txid: its amount and script are the transaction's, whatever
/// the indexer listed.
#[derive(Debug, Clone)]
pub(crate) struct VerifiedOutput {
    pub input: UtxoInput,
    /// Whether the output is in a block; the indexer's word.
    pub confirmed: bool,
    /// The block it is in, where the indexer says.
    pub block_height: Option<u64>,
    /// Whether a minting or coinstake reward is old enough to spend; any
    /// other output always is.
    pub mature: bool,
}

/// A transaction spending an output of another, or of one of its spenders,
/// as an indexer reports it: what a replacement of the first evicts with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Descendant {
    pub txid: Txid,
    /// The fee it pays, in the network's smallest unit.
    pub fee: u64,
    /// Its weight, in weight units.
    pub weight: u64,
    /// The transactions of the walk, the first one included, whose outputs
    /// it spends.
    pub spends: std::collections::BTreeSet<Txid>,
    /// Whether it is in a block, which puts the first one there too.
    pub confirmed: bool,
}

/// A transaction's confirmation status.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UtxoTxStatus {
    pub txid: String,
    pub confirmed: bool,
    pub block_height: Option<u64>,
    pub block_time: Option<u64>,
    /// Number of confirmations, where the indexer reports it.
    pub confirmations: Option<u64>,
}

// ── Client

pub struct UtxoClient {
    chain: Chain,
    endpoints: Vec<Endpoint>,
}

/// One endpoint, behind the adapter for its API.
enum Adapter {
    Esplora(EsploraClient),
    Blockbook(BlockbookClient),
    Blockcypher(BlockcypherClient),
    Whatsonchain(WhatsonchainClient),
    BchRest(BchRestClient),
    Chronik(ChronikClient),
    Unisat(UnisatOpenApiClient),
}

impl UtxoClient {
    pub fn new(chain: Chain, endpoints: Vec<Endpoint>) -> Self {
        Self { chain, endpoints }
    }

    fn adapter(&self, endpoint: &Endpoint) -> Result<Adapter, ApiError> {
        let url = Arc::new(vec![endpoint.url.clone()]);
        Ok(match endpoint.api {
            EndpointApi::Esplora => Adapter::Esplora(EsploraClient::new(HttpClient::shared(), url)),
            EndpointApi::Blockbook => Adapter::Blockbook(BlockbookClient::new(url, self.chain)),
            EndpointApi::Blockcypher => Adapter::Blockcypher(BlockcypherClient::new(url)),
            EndpointApi::Whatsonchain => Adapter::Whatsonchain(WhatsonchainClient::new(url)),
            EndpointApi::BchRestV2 => Adapter::BchRest(BchRestClient::new(url)),
            EndpointApi::Chronik => Adapter::Chronik(ChronikClient::new(url, self.chain)),
            EndpointApi::UnisatOpenApi => {
                Adapter::Unisat(UnisatOpenApiClient::new(url, self.chain))
            }
            api => {
                return Err(ApiError::InvalidInput(format!(
                    "{} is not a UTXO indexer",
                    api.as_str()
                )));
            }
        })
    }

    /// Ask every endpoint at once; the first success answers.
    async fn race<T, F, Fut>(&self, request: F) -> Result<T, ApiError>
    where
        F: Fn(Adapter) -> Fut,
        Fut: std::future::Future<Output = Result<T, ApiError>>,
    {
        let request = &request;
        first_success(self.endpoints.iter().map(|endpoint| {
            let adapter = self.adapter(endpoint);
            async move { request(adapter?).await }
        }))
        .await
    }

    /// Has this address ever been used on chain?
    pub async fn has_activity(&self, address: &str) -> Result<bool, ApiError> {
        self.race(|adapter| async move {
            match adapter {
                Adapter::Esplora(c) => c.has_activity(address).await,
                Adapter::Blockbook(c) => c.has_activity(address).await,
                Adapter::Blockcypher(c) => c.has_activity(address).await,
                Adapter::Whatsonchain(c) => c.has_activity(address).await,
                Adapter::BchRest(c) => c.has_activity(address).await,
                Adapter::Chronik(c) => c.has_activity(address).await,
                Adapter::Unisat(c) => c.has_activity(address).await,
            }
        })
        .await
    }

    pub async fn fetch_balance(&self, address: &str) -> Result<UtxoBalance, ApiError> {
        self.race(|adapter| async move {
            match adapter {
                Adapter::Esplora(c) => c.fetch_balance(address).await,
                Adapter::Blockbook(c) => c.fetch_balance(address).await,
                Adapter::Blockcypher(c) => c.fetch_balance(address).await,
                Adapter::Whatsonchain(c) => c.fetch_balance(address).await,
                Adapter::BchRest(c) => c.fetch_balance(address).await,
                Adapter::Chronik(c) => c.fetch_balance(address).await,
                Adapter::Unisat(c) => c.fetch_balance(address).await,
            }
        })
        .await
    }

    /// The height of the chain's tip, which an output's confirmations count to.
    pub async fn fetch_tip_height(&self) -> Result<u64, ApiError> {
        self.race(|adapter| async move { adapter.fetch_tip_height().await })
            .await
    }

    /// The hash of the block at `height`, in lowercase hex as explorers
    /// write it: what a network's identity is checked by, and what MWEB
    /// anchors its light client to.
    pub(crate) async fn fetch_block_hash(&self, height: u64) -> Result<String, ApiError> {
        let hash = self
            .race(|adapter| async move {
                match adapter {
                    Adapter::Esplora(c) => c.fetch_block_hash(height).await,
                    Adapter::Blockbook(c) => c.fetch_block_hash(height).await,
                    Adapter::Blockcypher(c) => c.fetch_block_hash(height).await,
                    Adapter::Chronik(c) => c.fetch_block_hash(height).await,
                    Adapter::Unisat(c) => c.fetch_block_hash(height).await,
                    Adapter::Whatsonchain(_) | Adapter::BchRest(_) => Err(ApiError::invalid(
                        "This indexer does not name blocks by height",
                    )),
                }
            })
            .await?;
        let hash = hash.trim().to_ascii_lowercase();
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ApiError::decode("block hash"));
        }
        Ok(hash)
    }

    /// Refuse unless every endpoint names the network's
    /// [`Chain::identity_block`].
    pub(crate) async fn verify_network(&self) -> Result<(), ApiError> {
        let (height, expected) = self.chain.identity_block()?;
        if self.endpoints.is_empty() {
            return Err(ApiError::NoEndpoint);
        }
        for endpoint in &self.endpoints {
            let single = UtxoClient::new(self.chain, vec![endpoint.clone()]);
            if single.fetch_block_hash(height).await? != expected {
                return Err(ApiError::wrong_network(format!(
                    "{} is not on the {} network",
                    endpoint.url,
                    self.chain.chain_display_name()
                )));
            }
        }
        Ok(())
    }

    pub async fn fetch_utxos(&self, address: &str) -> Result<Vec<Utxo>, ApiError> {
        self.race(|adapter| async move { adapter.fetch_utxos(address).await })
            .await
    }

    /// An address's unspent outputs, each read from its transaction, whose
    /// bytes must hash to the outpoint's txid: an output the indexer lists
    /// with another amount than its transaction pays is refused, and its
    /// script is the transaction's. A minting or coinstake reward is mature
    /// once it has the network's [`Chain::generated_output_maturity`]
    /// confirmations. One endpoint answers the list and its transactions.
    pub(crate) async fn fetch_verified_outputs(
        &self,
        address: &str,
    ) -> Result<Vec<VerifiedOutput>, ApiError> {
        let chain = self.chain;
        self.race(|adapter| async move { adapter.verified_outputs(chain, address).await })
            .await
    }

    pub async fn fetch_history_page(
        &self,
        address: &str,
        cursor: Option<&str>,
    ) -> Result<crate::api::HistoryPage<UtxoHistoryEntry>, ApiError> {
        #[derive(Serialize, Deserialize)]
        struct Cursor {
            api: EndpointApi,
            endpoint: String,
            after: String,
        }
        let position: Option<Cursor> = cursor.map(serde_json::from_str).transpose()?;
        first_success(
            self.endpoints
                .iter()
                .filter(|endpoint| {
                    position.as_ref().is_none_or(|value| {
                        value.api == endpoint.api && value.endpoint == endpoint.url
                    })
                })
                .map(|endpoint| {
                    let adapter = self.adapter(endpoint);
                    let after = position.as_ref().map(|value| value.after.as_str());
                    async move {
                        let mut page = match adapter? {
                            Adapter::Esplora(client) => {
                                let items = client.fetch_history(address, after).await?;
                                // Instances page by 25 (Blockstream) or 50
                                // (mempool.space): any confirmed row may have
                                // more after it, and an empty page ends.
                                let next_cursor = items
                                    .iter()
                                    .rev()
                                    .find(|row| row.confirmed)
                                    .map(|row| row.txid.clone());
                                crate::api::HistoryPage {
                                    items,
                                    next_cursor,
                                    truncated_before: None,
                                }
                            }
                            Adapter::Blockbook(client) => {
                                client.fetch_history_page(address, after).await?
                            }
                            Adapter::Blockcypher(client) => {
                                client.fetch_history_page(address, after).await?
                            }
                            Adapter::Whatsonchain(client) => {
                                client.fetch_history_page(address, after).await?
                            }
                            Adapter::BchRest(client) => {
                                client.fetch_history_page(address, after).await?
                            }
                            Adapter::Chronik(client) => {
                                client.fetch_history_page(address, after).await?
                            }
                            Adapter::Unisat(client) => {
                                client.fetch_history_page(address, after).await?
                            }
                        };
                        page.items.sort_by_key(|row| {
                            std::cmp::Reverse(if row.confirmed {
                                row.block_height.unwrap_or(0)
                            } else {
                                u64::MAX
                            })
                        });
                        page.next_cursor = page
                            .next_cursor
                            .map(|after| {
                                serde_json::to_string(&Cursor {
                                    api: endpoint.api,
                                    endpoint: endpoint.url.clone(),
                                    after,
                                })
                            })
                            .transpose()?;
                        Ok(page)
                    }
                }),
        )
        .await
    }

    /// The fee rate for a `confirmation_target` in blocks. WhatsOnChain, BCH
    /// REST, Chronik and UniSat's indexer report none.
    pub async fn fetch_fee_rate(&self, confirmation_target: u32) -> Result<FeeRate, ApiError> {
        self.race(|adapter| async move {
            match adapter {
                Adapter::Esplora(c) => c.fetch_fee_rate(confirmation_target).await,
                Adapter::Blockbook(c) => c.fetch_fee_rate(confirmation_target).await,
                Adapter::Blockcypher(c) => c.fetch_fee_rate(confirmation_target).await,
                Adapter::Whatsonchain(_) => Err(ApiError::InvalidInput(
                    "WhatsOnChain reports no fee rate".into(),
                )),
                Adapter::BchRest(_) | Adapter::Chronik(_) | Adapter::Unisat(_) => Err(
                    ApiError::InvalidInput("This indexer reports no fee rate".into()),
                ),
            }
        })
        .await
    }

    pub async fn fetch_tx_status(&self, txid: &str) -> Result<UtxoTxStatus, ApiError> {
        self.race(|adapter| async move {
            match adapter {
                Adapter::Esplora(c) => c.fetch_tx_status(txid).await,
                Adapter::Blockbook(c) => c.fetch_tx_status(txid).await,
                Adapter::Blockcypher(c) => c.fetch_tx_status(txid).await,
                Adapter::Whatsonchain(c) => c.fetch_tx_status(txid).await,
                Adapter::BchRest(c) => c.fetch_tx_status(txid).await,
                Adapter::Chronik(c) => c.fetch_tx_status(txid).await,
                Adapter::Unisat(c) => c.fetch_tx_status(txid).await,
            }
        })
        .await
    }

    /// The transaction `txid`, read from bytes that must hash to it.
    pub(crate) async fn fetch_verified_transaction(
        &self,
        txid: Txid,
    ) -> Result<bitcoin::Transaction, ApiError> {
        let chain = self.chain;
        self.race(|adapter| async move {
            decode_transaction(chain, &adapter.fetch_raw_transaction(txid).await?, txid)
        })
        .await
    }

    /// Every transaction spending an output of `txid`, which has `outputs`
    /// outputs, and every one spending theirs in turn, each with its fee,
    /// its weight and which of them it spends. The walk stops at a confirmed
    /// spender, which it answers last, and once it has found more than
    /// `limit`. One endpoint answers the whole walk; only Esplora lists what
    /// spends an output.
    pub(crate) async fn fetch_descendants(
        &self,
        txid: Txid,
        outputs: usize,
        limit: usize,
    ) -> Result<Vec<Descendant>, ApiError> {
        self.race(|adapter| async move { adapter.descendants(txid, outputs, limit).await })
            .await
    }

    /// Submit a signed transaction to every endpoint and answer with the
    /// txid the first one accepted. Every submission runs to its end: one
    /// endpoint's acceptance does not cut another's short.
    pub async fn broadcast(&self, raw_tx_hex: &str) -> Result<String, ApiError> {
        let submissions = self.endpoints.iter().map(|endpoint| {
            let adapter = self.adapter(endpoint);
            async move {
                match adapter? {
                    Adapter::Esplora(c) => c.broadcast_raw_tx(raw_tx_hex).await,
                    Adapter::Blockbook(c) => c.broadcast_raw_tx(raw_tx_hex).await,
                    Adapter::Blockcypher(c) => c.broadcast_raw_tx(raw_tx_hex).await,
                    Adapter::Whatsonchain(c) => c.broadcast_raw_tx(raw_tx_hex).await,
                    Adapter::BchRest(c) => c.broadcast_raw_tx(raw_tx_hex).await,
                    Adapter::Chronik(c) => c.broadcast_raw_tx(raw_tx_hex).await,
                    Adapter::Unisat(c) => c.broadcast_raw_tx(raw_tx_hex).await,
                }
            }
        });
        let results = futures::future::join_all(submissions).await;
        let mut last_err = ApiError::NoEndpoint;
        for result in results {
            match result {
                Ok(txid) => return Ok(txid),
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }
}

impl Adapter {
    async fn fetch_utxos(&self, address: &str) -> Result<Vec<Utxo>, ApiError> {
        match self {
            Adapter::Esplora(c) => c.fetch_utxos(address).await,
            Adapter::Blockbook(c) => c.fetch_utxos(address).await,
            Adapter::Blockcypher(c) => c.fetch_utxos(address).await,
            Adapter::Whatsonchain(c) => c.fetch_utxos(address).await,
            Adapter::BchRest(c) => c.fetch_utxos(address).await,
            Adapter::Chronik(c) => c.fetch_utxos(address).await,
            Adapter::Unisat(c) => c.fetch_utxos(address).await,
        }
    }

    async fn fetch_tip_height(&self) -> Result<u64, ApiError> {
        match self {
            Adapter::Esplora(c) => c.fetch_tip_height().await,
            Adapter::Blockbook(c) => c.fetch_tip_height().await,
            Adapter::Blockcypher(c) => c.fetch_tip_height().await,
            Adapter::Whatsonchain(c) => c.fetch_tip_height().await,
            Adapter::BchRest(c) => c.fetch_tip_height().await,
            Adapter::Chronik(c) => c.fetch_tip_height().await,
            Adapter::Unisat(c) => c.fetch_tip_height().await,
        }
    }

    /// A transaction's bytes, as the indexer serves them. WhatsOnChain, BCH
    /// REST and Chronik index only fork-id networks, whose signatures commit
    /// every amount they spend, and are not asked.
    async fn fetch_raw_transaction(&self, txid: Txid) -> Result<Vec<u8>, ApiError> {
        match self {
            Adapter::Esplora(c) => c.fetch_raw_transaction(txid).await,
            Adapter::Blockbook(c) => c.fetch_raw_transaction(txid).await,
            Adapter::Blockcypher(c) => c.fetch_raw_transaction(txid).await,
            Adapter::Unisat(c) => c.fetch_raw_transaction(txid).await,
            Adapter::Whatsonchain(_) | Adapter::BchRest(_) | Adapter::Chronik(_) => Err(
                ApiError::invalid("This indexer does not serve raw transactions"),
            ),
        }
    }

    /// [`UtxoClient::fetch_descendants`] from this endpoint alone, breadth
    /// first. Each transaction's spenders are one per output, so a list of
    /// another length is refused rather than read as unspent. Every found
    /// transaction's spenders are listed, so each one's `spends` holds all
    /// of the walk it spends.
    async fn descendants(
        &self,
        txid: Txid,
        outputs: usize,
        limit: usize,
    ) -> Result<Vec<Descendant>, ApiError> {
        let Adapter::Esplora(client) = self else {
            return Err(ApiError::invalid(
                "This indexer does not list the transactions spending an output",
            ));
        };
        let mut found: Vec<Descendant> = Vec::new();
        let mut at: std::collections::BTreeMap<Txid, usize> = std::collections::BTreeMap::new();
        let mut queue = std::collections::VecDeque::from([(txid, outputs)]);
        while let Some((parent, outputs)) = queue.pop_front() {
            let spenders = client.fetch_spenders(parent).await?;
            if spenders.len() != outputs {
                return Err(ApiError::decode(
                    "a list of spenders of another length than the transaction's outputs",
                ));
            }
            for spender in spenders.into_iter().flatten() {
                if spender == txid {
                    return Err(ApiError::decode(
                        "a transaction spending its own descendant",
                    ));
                }
                if let Some(&index) = at.get(&spender) {
                    found[index].spends.insert(parent);
                    continue;
                }
                let tx = client.fetch_fee(spender).await?;
                at.insert(spender, found.len());
                found.push(Descendant {
                    txid: spender,
                    fee: tx.fee,
                    weight: tx.weight,
                    spends: std::collections::BTreeSet::from([parent]),
                    confirmed: tx.status.confirmed,
                });
                if tx.status.confirmed || found.len() > limit {
                    return Ok(found);
                }
                queue.push_back((spender, tx.vout.len()));
            }
        }
        Ok(found)
    }

    /// [`UtxoClient::fetch_verified_outputs`] from this endpoint alone.
    async fn verified_outputs(
        &self,
        chain: Chain,
        address: &str,
    ) -> Result<Vec<VerifiedOutput>, ApiError> {
        use futures::{StreamExt, TryStreamExt};
        let mut listed = Vec::new();
        let mut outpoints = std::collections::BTreeSet::new();
        for utxo in self.fetch_utxos(address).await? {
            let txid: Txid = utxo
                .txid
                .parse()
                .map_err(|_| ApiError::decode("an invalid outpoint"))?;
            if !outpoints.insert((txid, utxo.vout)) {
                return Err(ApiError::decode("a duplicate unspent output"));
            }
            listed.push((txid, utxo));
        }
        let ids: std::collections::BTreeSet<Txid> = listed.iter().map(|(txid, _)| *txid).collect();
        let transactions: std::collections::BTreeMap<Txid, bitcoin::Transaction> =
            futures::stream::iter(ids)
                .map(|txid| async move {
                    let raw = self.fetch_raw_transaction(txid).await?;
                    Ok::<_, ApiError>((txid, decode_transaction(chain, &raw, txid)?))
                })
                .buffer_unordered(8)
                .try_collect()
                .await?;
        let maturity = chain.generated_output_maturity().ok().map(u64::from);
        let tip = match maturity {
            Some(_) if transactions.values().any(is_generated) => {
                Some(self.fetch_tip_height().await?)
            }
            _ => None,
        };
        let mut outputs = Vec::new();
        for (txid, utxo) in listed {
            let tx = &transactions[&txid];
            let txout = usize::try_from(utxo.vout)
                .ok()
                .and_then(|index| tx.output.get(index))
                .ok_or_else(|| ApiError::decode("an output index past its transaction"))?;
            if txout.value.to_sat() != utxo.value {
                return Err(ApiError::decode(
                    "an output amount its transaction does not pay",
                ));
            }
            // Historical Peercoin blocks hold zero-valued outputs that
            // indexers still list as unspent. They fund nothing.
            if utxo.value == 0 {
                continue;
            }
            let block_height = utxo.status.block_height.filter(|_| utxo.status.confirmed);
            let mature = match (maturity, is_generated(tx)) {
                (Some(maturity), true) => matches!(
                    (tip, block_height),
                    (Some(tip), Some(height)) if height <= tip && tip - height + 1 >= maturity
                ),
                _ => true,
            };
            outputs.push(VerifiedOutput {
                input: UtxoInput {
                    txid,
                    vout: utxo.vout,
                    value: utxo.value,
                    script_pubkey: txout.script_pubkey.to_bytes(),
                },
                confirmed: utxo.status.confirmed,
                block_height,
                mature,
            });
        }
        Ok(outputs)
    }
}

/// A coinbase, or a proof-of-stake coinstake: one whose first output is
/// empty.
fn is_generated(tx: &bitcoin::Transaction) -> bool {
    tx.is_coinbase()
        || (tx.output.len() >= 2
            && tx.output[0].value.to_sat() == 0
            && tx.output[0].script_pubkey.is_empty())
}

/// A transaction on `chain`, read from its bytes and refused unless they
/// hash to `txid`. Peercoin's versions 1 and 2 carry a timestamp after the
/// version, Litecoin's MWEB flag an extension, and Dash's special
/// transactions a payload after the lock time; each is in the hash.
pub(crate) fn decode_transaction(
    chain: Chain,
    raw: &[u8],
    txid: Txid,
) -> Result<bitcoin::Transaction, ApiError> {
    use bitcoin::hashes::Hash as _;
    let (tx, id) = match chain.mainnet_counterpart() {
        Chain::Peercoin => decode_peercoin_transaction(raw)?,
        Chain::Litecoin if raw.get(4) == Some(&0) && raw.get(5).is_some_and(|f| f & 0x08 != 0) => {
            let mut reader = crate::api::litecoin_p2p::wire::wire_reader(raw);
            let tx = crate::api::litecoin_p2p::wire::ExtendedTransaction::decode(&mut reader)?;
            reader.finished()?;
            let id = tx.canonical.compute_txid();
            (tx.canonical, id)
        }
        Chain::Dash => {
            use bitcoin::consensus::Decodable;
            let mut rest = raw;
            let tx = bitcoin::Transaction::consensus_decode(&mut rest)
                .map_err(|e| ApiError::decode(format!("an invalid transaction: {e}")))?;
            // DIP-2: a version of 3 or more with a type in its high half.
            let version = tx.version.0 as u32;
            if version >> 16 != 0 && version & 0xffff >= 3 {
                let mut payload = crate::derivation::primitives::ByteReader::new(rest, |what| {
                    ApiError::decode(format!("a Dash payload: {what}"))
                });
                let length = usize::try_from(payload.compact_size()?)
                    .map_err(|_| ApiError::decode("a Dash payload: too long"))?;
                payload.take(length)?;
                payload.finished()?;
            } else if !rest.is_empty() {
                return Err(ApiError::decode("bytes after a transaction"));
            }
            if tx.input.iter().any(|input| !input.witness.is_empty()) {
                return Err(ApiError::decode("a Dash transaction with a witness"));
            }
            let id = bitcoin::Txid::from_raw_hash(bitcoin::hashes::sha256d::Hash::hash(raw));
            (tx, id)
        }
        _ => {
            let tx: bitcoin::Transaction = bitcoin::consensus::deserialize(raw)
                .map_err(|e| ApiError::decode(format!("an invalid transaction: {e}")))?;
            let id = tx.compute_txid();
            (tx, id)
        }
    };
    if id != bitcoin::Txid::from(txid) {
        return Err(ApiError::decode(
            "a transaction whose bytes hash to another txid",
        ));
    }
    Ok(tx)
}

/// A Peercoin transaction and its id. Versions 1 and 2 serialize a
/// timestamp after the version, which the id covers; version 3 is
/// Bitcoin's layout. The timestamp is set aside to decode and restored for
/// the id, which, as Bitcoin's, leaves the witnesses out.
fn decode_peercoin_transaction(
    raw: &[u8],
) -> Result<(bitcoin::Transaction, bitcoin::Txid), ApiError> {
    use bitcoin::hashes::Hash;
    let version = raw
        .get(..4)
        .ok_or_else(|| ApiError::decode("a truncated Peercoin transaction"))?;
    let version = i32::from_le_bytes(version.try_into().expect("four bytes"));
    let timestamp = if version < 3 {
        Some(
            raw.get(4..8)
                .ok_or_else(|| ApiError::decode("a truncated Peercoin timestamp"))?,
        )
    } else {
        None
    };
    if let Some(timestamp) = timestamp {
        let timestamp = u32::from_le_bytes(timestamp.try_into().expect("four bytes"));
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| ApiError::InvalidInput(e.to_string()))?
            .as_secs();
        if u64::from(timestamp) > now {
            return Err(ApiError::InvalidInput(
                "Peercoin input transaction is dated in the future".into(),
            ));
        }
    }
    let mut normalized = raw.to_vec();
    if timestamp.is_some() {
        normalized.drain(4..8);
    }
    let tx: bitcoin::Transaction = bitcoin::consensus::deserialize(&normalized)
        .map_err(|e| ApiError::decode(format!("an invalid Peercoin transaction: {e}")))?;
    let mut stripped = tx.clone();
    for input in &mut stripped.input {
        input.witness = bitcoin::Witness::new();
    }
    let mut hash_bytes = bitcoin::consensus::serialize(&stripped);
    if let Some(timestamp) = timestamp {
        hash_bytes.splice(4..4, timestamp.iter().copied());
    }
    let id = bitcoin::Txid::from_raw_hash(bitcoin::hashes::sha256d::Hash::hash(&hash_bytes));
    Ok((tx, id))
}

#[cfg(test)]
#[path = "tests/utxo.rs"]
mod tests;
