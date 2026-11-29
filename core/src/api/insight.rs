//! The Insight REST adapter, as dcrdata serves it for Decred. Insight reports
//! amounts as JSON numbers of DCR, read as atoms (1e-8) by
//! [`crate::api::coin_amount`], beside an atom count where it gives one.

use crate::api::error::ApiError;
use serde::{Deserialize, Serialize};

use crate::api::http::{HttpClient, RetryProfile, race};
use crate::api::utxo::{Txid, UtxoInput, VerifiedOutput};

#[derive(Debug, Deserialize)]
struct InsightAddress {
    #[serde(rename = "balanceSat")]
    balance_sat: Option<u64>,
    #[serde(
        default,
        deserialize_with = "crate::api::coin_amount::optional_satoshis"
    )]
    balance: Option<u64>,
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
    #[serde(default, deserialize_with = "crate::api::coin_amount::satoshis")]
    amount: u64,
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
    #[serde(default, deserialize_with = "crate::api::coin_amount::satoshis")]
    fees: u64,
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
    #[serde(default, deserialize_with = "crate::api::coin_amount::satoshis")]
    value: u64,
}

#[derive(Debug, Deserialize)]
struct InsightVout {
    /// DCR, a JSON number as dcrdata writes it (2026-11-26), like an
    /// input's `value` and the transaction's `fees`; read as atoms.
    #[serde(deserialize_with = "crate::api::coin_amount::satoshis")]
    value: u64,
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
            .or(info.balance)
            .ok_or_else(|| ApiError::decode("Insight: an address summary with no balance"))?;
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
                let atoms = if u.satoshis > 0 { u.satoshis } else { u.amount };
                DcrUtxo {
                    txid: u.txid,
                    vout: u.vout,
                    value_atoms: atoms,
                    confirmations: u.confirmations,
                }
            })
            .collect())
    }

    /// An address's unspent outputs, each read from its transaction
    /// (`GET /rawtx/{txid}`), whose prefix must hash to the outpoint's txid:
    /// Decred's signature hash commits no input's amount, and its mempool
    /// takes a spent output's own amount whatever a spend states, so an
    /// amount the indexer misstated would go to the fee. An output listed
    /// with another amount than its transaction pays is refused, and one
    /// whose script is not of version 0 is passed over.
    pub(crate) async fn fetch_verified_outputs(
        &self,
        address: &str,
    ) -> Result<Vec<VerifiedOutput>, ApiError> {
        #[derive(Deserialize)]
        struct RawTx {
            rawtx: String,
        }
        let mut transactions = std::collections::BTreeMap::new();
        let mut outpoints = std::collections::BTreeSet::new();
        let mut outputs = Vec::new();
        for utxo in self.fetch_utxos(address).await? {
            let txid: Txid = utxo
                .txid
                .parse()
                .map_err(|_| ApiError::decode("an invalid outpoint"))?;
            if !outpoints.insert((txid, utxo.vout)) {
                return Err(ApiError::decode("a duplicate unspent output"));
            }
            if let std::collections::btree_map::Entry::Vacant(entry) = transactions.entry(txid) {
                let raw: RawTx = self.get(&format!("/rawtx/{txid}")).await?;
                entry.insert(decred_transaction_outputs(&hex::decode(raw.rawtx)?, txid)?);
            }
            let (value, version, script) = usize::try_from(utxo.vout)
                .ok()
                .and_then(|index| transactions[&txid].get(index))
                .ok_or_else(|| ApiError::decode("an output index past its transaction"))?;
            if *value != utxo.value_atoms {
                return Err(ApiError::decode(
                    "an output amount its transaction does not pay",
                ));
            }
            if *version != 0 || *value == 0 {
                continue;
            }
            outputs.push(VerifiedOutput {
                input: UtxoInput {
                    txid,
                    vout: utxo.vout,
                    value: *value,
                    script_pubkey: script.clone(),
                },
                confirmed: utxo.confirmations > 0,
                block_height: None,
                mature: true,
            });
        }
        Ok(outputs)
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
                let owned_in = tx
                    .vin
                    .iter()
                    .filter(|v| v.addr.as_deref().map(|a| a == address).unwrap_or(false))
                    .map(|v| {
                        if v.value_sat > 0 {
                            v.value_sat
                        } else {
                            v.value
                        }
                    });
                let owned_out = tx
                    .vout
                    .iter()
                    .filter(|o| {
                        o.script_pub_key
                            .as_ref()
                            .map(|s| s.addresses.iter().any(|a| a == address))
                            .unwrap_or(false)
                    })
                    .map(|o| o.value);
                let net =
                    crate::api::history_page::net_change(owned_out, owned_in, "Insight history")?;
                let timestamp =
                    crate::api::time::history_time(tx.blockheight > 0, Some(tx.time), &tx.txid)?;
                Ok((net != 0).then_some(DcrHistoryEntry {
                    txid: tx.txid,
                    block_height: tx.blockheight,
                    timestamp,
                    amount_atoms: net,
                    fee_atoms: tx.fees,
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

/// A Decred transaction's outputs as (amount, script version, script),
/// read from its full serialization and refused unless its prefix hashes
/// to `txid`: dcrd's `TxHash`, BLAKE-256 of the prefix under serialization
/// type 1.
fn decred_transaction_outputs(
    raw: &[u8],
    txid: Txid,
) -> Result<Vec<(u64, u16, Vec<u8>)>, ApiError> {
    let mut reader = crate::derivation::primitives::ByteReader::new(raw, |what| {
        ApiError::decode(format!("a Decred transaction: {what}"))
    });
    let header = reader.u32_le()?;
    if header >> 16 != 0 {
        return Err(ApiError::decode(
            "a Decred transaction not in its full serialization",
        ));
    }
    let length = |reader: &mut crate::derivation::primitives::ByteReader<'_, ApiError>| {
        usize::try_from(reader.compact_size()?)
            .ok()
            .filter(|n| *n <= reader.rest().len())
            .ok_or_else(|| ApiError::decode("a Decred transaction: a length past the data"))
    };
    let inputs = length(&mut reader)?;
    for _ in 0..inputs {
        // Outpoint hash, index and tree; sequence.
        reader.take(32 + 4 + 1 + 4)?;
    }
    let count = length(&mut reader)?;
    let mut outputs = Vec::with_capacity(count);
    for _ in 0..count {
        let value = reader.u64_le()?;
        let version = u16::from_le_bytes(reader.array()?);
        let script_length = length(&mut reader)?;
        outputs.push((value, version, reader.take(script_length)?.to_vec()));
    }
    // Lock time and expiry.
    reader.take(8)?;
    let prefix_end = raw.len() - reader.rest().len();
    if length(&mut reader)? != inputs {
        return Err(ApiError::decode(
            "a Decred transaction whose witnesses do not match its inputs",
        ));
    }
    for _ in 0..inputs {
        // Amount, block height and block index; signature script.
        reader.take(8 + 4 + 4)?;
        let script_length = length(&mut reader)?;
        reader.take(script_length)?;
    }
    reader.finished()?;
    let mut prefix = ((1u32 << 16) | (header & 0xffff)).to_le_bytes().to_vec();
    prefix.extend_from_slice(&raw[4..prefix_end]);
    if crate::derivation::decred::blake256(&prefix) != txid.wire_bytes() {
        return Err(ApiError::decode(
            "a transaction whose bytes hash to another txid",
        ));
    }
    Ok(outputs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// An amount that is not a whole number of atoms fails the page rather
    /// than saturating or rounding into one.
    #[test]
    fn an_amount_that_is_not_whole_atoms_is_refused() {
        let tx = |value: &str| {
            serde_json::from_str::<InsightTx>(&format!(
                r#"{{"txid": "ab", "fees": 0.0000253, "vout": [{{"value": {value}}}]}}"#
            ))
            .map(|tx| tx.vout[0].value)
        };
        assert_eq!(tx("0.00356398").unwrap(), 356_398);
        for value in ["-0.5", "0.123456789", "1e20"] {
            assert!(tx(value).is_err(), "{value}");
        }
    }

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

    /// Mainnet block 100,000's second transaction, as dcrdata's Insight API
    /// served it on 2026-11-29: its id is the network's, not one core
    /// derived.
    const DECRED_TXID: &str = "12d2f0a8c4e4335884762f2df572dee613ec41fa1b64d3be813c25dd9ddd85a5";
    const DECRED_RAW: &str = "0100000001813b7429b5967482ca59e5d1558f22b7175d4c5cdb53ca8c2f5c51fbd81883a50200000000ffffffff02dc2ff7580000000000001976a914c8b000ccb87590076a4f4f45502f0f2c8ab92e8d88ac687a71060000000000001976a914da4f9741bdb6a0a284183070eac5a8752e1cc6f388ac0000000000000000018c866c5f000000009e850100000000006a47304402203fbae42e4eaec43dc9b7a16cdad8798282f0b192d2884fa7f7dc6bdb177a2d6c022067ad9560815f8f1157063981967528b9e0642f25079eaf521bb1380cb58650c3012103da2b1c13507c9b96b399520c3233f6c81eb4beed2d30be8077ad3a04854e4fec";

    /// A Decred transaction's outputs are read from its full serialization,
    /// and only when its prefix hashes to the txid it is named by.
    #[test]
    fn a_decred_transaction_is_read_only_under_its_own_id() {
        let raw = hex::decode(DECRED_RAW).unwrap();
        let outputs = decred_transaction_outputs(&raw, DECRED_TXID.parse().unwrap()).unwrap();
        let p2pkh = |hash: &str| hex::decode(format!("76a914{hash}88ac")).unwrap();
        assert_eq!(
            outputs,
            [
                (
                    1_492_594_652,
                    0,
                    p2pkh("c8b000ccb87590076a4f4f45502f0f2c8ab92e8d")
                ),
                (
                    108_100_200,
                    0,
                    p2pkh("da4f9741bdb6a0a284183070eac5a8752e1cc6f3")
                ),
            ]
        );
        let other: Txid = "ff".repeat(32).parse().unwrap();
        assert!(decred_transaction_outputs(&raw, other).is_err());
        let mut trailing = raw.clone();
        trailing.push(0);
        assert!(decred_transaction_outputs(&trailing, DECRED_TXID.parse().unwrap()).is_err());
        // The prefix alone (serialization type 1) is not a full transaction.
        let mut prefix_only = raw.clone();
        prefix_only[2] = 1;
        assert!(decred_transaction_outputs(&prefix_only, DECRED_TXID.parse().unwrap()).is_err());
    }

    /// An output's amount and script are its transaction's: an amount the
    /// indexer understates is refused, as Decred's signatures would not
    /// commit to it.
    #[tokio::test]
    async fn an_understated_decred_amount_is_refused() {
        for (listed, accepted) in [(1_492_594_652u64, true), (1_000_000, false)] {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/addr/DsHolder/utxo"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!([{
                    "txid": DECRED_TXID, "vout": 0, "satoshis": listed, "confirmations": 6,
                }])))
                .mount(&server)
                .await;
            Mock::given(method("GET"))
                .and(path(format!("/rawtx/{DECRED_TXID}")))
                .respond_with(
                    ResponseTemplate::new(200).set_body_json(json!({"rawtx": DECRED_RAW})),
                )
                .mount(&server)
                .await;
            let read = InsightClient::new(std::sync::Arc::new(vec![server.uri()]))
                .fetch_verified_outputs("DsHolder")
                .await;
            assert_eq!(read.is_ok(), accepted, "{listed}");
            if let Ok(outputs) = read {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].input.value, listed);
                assert!(outputs[0].confirmed);
            }
        }
    }

    /// Amounts that overflow what they net to, or a negative one, are
    /// refused rather than panicking: Decred's `value` is a float that
    /// converts to atoms saturating.
    #[tokio::test]
    async fn amounts_that_overflow_or_go_negative_are_refused() {
        let address = "DsYrXZYrqHsYF1SnzQYnpeJff23fTukHTV5";
        for values in [[1e300, 1e300], [0.5, -0.1]] {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/txs"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "pagesTotal": 1,
                    "txs": [{
                        "txid": "37".repeat(32), "blockheight": 1, "time": 1_764_000_000,
                        "vin": [],
                        "vout": [
                            {"value": values[0], "scriptPubKey": {"addresses": [address]}},
                            {"value": values[1], "scriptPubKey": {"addresses": [address]}},
                        ],
                    }],
                })))
                .mount(&server)
                .await;
            let page = InsightClient::new(std::sync::Arc::new(vec![server.uri()]))
                .fetch_history_page(address, None)
                .await;
            assert!(page.is_err(), "{values:?}");
        }
    }
}
