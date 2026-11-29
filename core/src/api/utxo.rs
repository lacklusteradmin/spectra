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
        self.race(|adapter| async move {
            match adapter {
                Adapter::Esplora(c) => c.fetch_tip_height().await,
                Adapter::Blockbook(c) => c.fetch_tip_height().await,
                Adapter::Blockcypher(c) => c.fetch_tip_height().await,
                Adapter::Whatsonchain(c) => c.fetch_tip_height().await,
                Adapter::BchRest(c) => c.fetch_tip_height().await,
                Adapter::Chronik(c) => c.fetch_tip_height().await,
                Adapter::Unisat(c) => c.fetch_tip_height().await,
            }
        })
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
    /// [`Chain::identity_block`]: the indexers a send read its inputs from
    /// are the network it signs for.
    pub(crate) async fn verify_every_endpoint(&self) -> Result<(), ApiError> {
        let (height, expected) = self.chain.identity_block()?;
        if self.endpoints.is_empty() {
            return Err(ApiError::NoEndpoint);
        }
        for endpoint in &self.endpoints {
            let single = UtxoClient::new(self.chain, vec![endpoint.clone()]);
            if single.fetch_block_hash(height).await? != expected {
                return Err(ApiError::invalid(format!(
                    "{} is not on the {} network",
                    endpoint.url,
                    self.chain.chain_display_name()
                )));
            }
        }
        Ok(())
    }

    pub async fn fetch_utxos(&self, address: &str) -> Result<Vec<Utxo>, ApiError> {
        self.race(|adapter| async move {
            match adapter {
                Adapter::Esplora(c) => c.fetch_utxos(address).await,
                Adapter::Blockbook(c) => c.fetch_utxos(address).await,
                Adapter::Blockcypher(c) => c.fetch_utxos(address).await,
                Adapter::Whatsonchain(c) => c.fetch_utxos(address).await,
                Adapter::BchRest(c) => c.fetch_utxos(address).await,
                Adapter::Chronik(c) => c.fetch_utxos(address).await,
                Adapter::Unisat(c) => c.fetch_utxos(address).await,
            }
        })
        .await
    }

    /// An address's outputs on a proof-of-stake network, each read from its
    /// hash-verified transaction: its script, and whether a reward has
    /// matured. Only Blockbook serves the transactions.
    pub(crate) async fn fetch_verified_outputs(
        &self,
        address: &str,
    ) -> Result<Vec<super::blockbook::VerifiedOutput>, ApiError> {
        self.race(|adapter| async move {
            match adapter {
                Adapter::Blockbook(client) => client.fetch_verified_outputs(address).await,
                _ => Err(ApiError::InvalidInput(
                    "Verified outputs require a Blockbook indexer".into(),
                )),
            }
        })
        .await
    }

    pub(crate) async fn fetch_peercoin_inputs(
        &self,
        address: &str,
    ) -> Result<Vec<UtxoInput>, ApiError> {
        self.race(|adapter| async move {
            match adapter {
                Adapter::Blockbook(client) => client.fetch_peercoin_inputs(address).await,
                _ => Err(ApiError::InvalidInput(
                    "Peercoin spends require a Blockbook indexer".into(),
                )),
            }
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// A txid is 32 bytes of hex in either case, spelled back in lowercase;
    /// anything else is refused rather than read as some other outpoint.
    #[test]
    fn a_txid_has_one_spelling_and_refuses_anything_else() {
        let lower = format!("{}01", "ab".repeat(31));
        let upper: Txid = lower.to_ascii_uppercase().parse().unwrap();
        assert_eq!(upper, lower.parse::<Txid>().unwrap());
        assert_eq!(upper.to_string(), lower);
        assert_eq!(
            serde_json::to_string(&upper).unwrap(),
            format!("\"{lower}\"")
        );
        assert_eq!(upper.wire_bytes()[0], 0x01);
        assert_eq!(upper.display_bytes()[31], 0x01);
        for bad in [
            String::new(),
            "not hex".into(),
            "0102".into(),
            "00".repeat(31),
            "00".repeat(33),
            format!(" {}", "00".repeat(32)),
        ] {
            assert!(bad.parse::<Txid>().is_err(), "{bad:?}");
            assert!(serde_json::from_value::<Txid>(serde_json::json!(bad)).is_err());
        }
    }

    fn endpoint(api: EndpointApi, server: &MockServer) -> Endpoint {
        Endpoint {
            api,
            url: server.uri(),
        }
    }

    /// Litecoin speaks Esplora and BlockCypher. One dead endpoint of either
    /// API costs nothing while the other answers, and both answer alike.
    #[tokio::test]
    async fn every_api_answers_a_chain_in_the_same_terms() {
        let esplora = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/address/ltc1holder"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "address": "ltc1holder",
                "chain_stats": {"funded_txo_sum": 900, "spent_txo_sum": 100, "tx_count": 2},
                "mempool_stats": {"funded_txo_sum": 0, "spent_txo_sum": 50, "tx_count": 1}
            })))
            .mount(&esplora)
            .await;
        let blockcypher = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/addrs/ltc1holder/balance"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "balance": 800, "unconfirmed_balance": -50, "n_tx": 2, "unconfirmed_n_tx": 1
            })))
            .mount(&blockcypher)
            .await;
        let dead = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&dead)
            .await;

        for (label, live) in [
            ("esplora", endpoint(EndpointApi::Esplora, &esplora)),
            (
                "blockcypher",
                endpoint(EndpointApi::Blockcypher, &blockcypher),
            ),
        ] {
            for dead_api in [EndpointApi::Esplora, EndpointApi::Blockcypher] {
                let client = UtxoClient::new(
                    Chain::Litecoin,
                    vec![endpoint(dead_api, &dead), live.clone()],
                );
                let balance = client.fetch_balance("ltc1holder").await.expect(label);
                assert_eq!(
                    (balance.confirmed_sats, balance.unconfirmed_sats),
                    (800, -50),
                    "{label} behind a dead {}",
                    dead_api.as_str()
                );
            }
        }
    }

    /// A broadcast reaches every endpoint, even after one has accepted it.
    #[tokio::test]
    async fn a_broadcast_is_submitted_everywhere() {
        let txid = "ab".repeat(32);
        let esplora = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/tx"))
            .respond_with(ResponseTemplate::new(200).set_body_string(txid.clone()))
            .expect(1)
            .mount(&esplora)
            .await;
        let blockcypher = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/txs/push"))
            .respond_with(
                ResponseTemplate::new(201)
                    .set_body_json(serde_json::json!({"tx": {"hash": txid}}))
                    .set_delay(std::time::Duration::from_millis(200)),
            )
            .expect(1)
            .mount(&blockcypher)
            .await;
        let client = UtxoClient::new(
            Chain::Bitcoin,
            vec![
                endpoint(EndpointApi::Esplora, &esplora),
                endpoint(EndpointApi::Blockcypher, &blockcypher),
            ],
        );
        assert_eq!(client.broadcast("00").await.unwrap(), txid);
    }
}
