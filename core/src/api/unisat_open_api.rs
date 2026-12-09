//! UniSat's Open API indexer (`/v1/indexer/…`): the one keyless indexer
//! that lists a Fractal Bitcoin address's unspent outputs and its whole
//! history, and on Bitcoin and Fractal Bitcoin the Ordinals indexer that
//! says which outputs carry inscriptions, runes and BRC-20 balances. Every
//! answer is `{code, msg, data}`, and a `code` other than 0 is a refusal.
//!
//! Its spendable outputs are the "available" ones: UniSat leaves out every
//! output carrying an inscription, a rune or another asset, which a plain
//! transfer would hand to the recipient or the fee. It lists at most the
//! 500 largest of them; past that an address's other outputs are not
//! listed, and so not spent.
use std::sync::Arc;

use futures::{StreamExt, TryStreamExt};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::api::error::{ApiError, OrDecode};
use crate::api::http::{HttpClient, RetryProfile, race};
use crate::api::utxo::{Txid, Utxo, UtxoBalance, UtxoHistoryEntry, UtxoStatus, UtxoTxStatus};
use crate::registry::Chain;

/// History rows per page; the API serves at most 64.
const HISTORY_PAGE: usize = 20;
/// Outputs, inputs or unspent outputs asked for at once.
const LIST_PAGE: usize = 64;
/// The furthest into a list of unspent outputs the API pages.
const LIST_WINDOW: usize = 500;

#[derive(Debug, Deserialize)]
struct Answer<T> {
    code: i64,
    #[serde(default)]
    msg: String,
    data: Option<T>,
}

#[derive(Debug, Deserialize)]
struct ChainInfo {
    blocks: u64,
}

#[derive(Debug, Deserialize)]
struct BlockAtHeight {
    id: String,
    height: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Balance {
    satoshi: u64,
    #[serde(default)]
    pending_satoshi: i64,
}

#[derive(Debug, Deserialize)]
struct UtxoPage {
    #[serde(default)]
    total: usize,
    #[serde(default)]
    utxo: Vec<AvailableUtxo>,
}

/// One inscription as an output lists it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedInscription {
    inscription_id: String,
    inscription_number: i64,
    #[serde(default)]
    offset: u64,
    #[serde(default)]
    content_type: String,
}

/// An inscription an output carries, and how many sats into the output it
/// sits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OutputInscription {
    /// `<txid>i<index>`, the inscription's id.
    pub id: String,
    pub number: i64,
    pub offset: u64,
    pub content_type: String,
}

impl OutputInscription {
    fn read(listed: ListedInscription) -> Result<Self, ApiError> {
        Ok(Self {
            id: inscription_id(&listed.inscription_id)
                .ok_or_else(|| ApiError::decode("UniSat inscription id is malformed"))?,
            number: listed.inscription_number,
            offset: listed.offset,
            content_type: listed.content_type,
        })
    }
}

/// One output as the indexer knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OutputDetail {
    pub value: u64,
    pub script_pubkey: Vec<u8>,
    pub confirmed: bool,
    pub spent: bool,
    pub inscriptions: Vec<OutputInscription>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UtxoDetail {
    txid: String,
    vout: u32,
    satoshi: u64,
    script_pk: String,
    #[serde(default)]
    height: u64,
    #[serde(default)]
    is_spent: bool,
    #[serde(default)]
    inscriptions: Vec<ListedInscription>,
}

impl UtxoDetail {
    fn read(self) -> Result<((Txid, u32), OutputDetail), ApiError> {
        Ok((
            (
                self.txid.parse::<Txid>().ok().or_decode("UniSat txid")?,
                self.vout,
            ),
            OutputDetail {
                value: self.satoshi,
                script_pubkey: hex::decode(&self.script_pk)
                    .ok()
                    .or_decode("UniSat script")?,
                confirmed: self.height > 0,
                spent: self.is_spent,
                inscriptions: self
                    .inscriptions
                    .into_iter()
                    .map(OutputInscription::read)
                    .collect::<Result<_, _>>()?,
            },
        ))
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InscriptionInfo {
    inscription_id: String,
    inscription_number: i64,
    utxo: UtxoDetail,
}

/// Where an inscription sits now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InscriptionLocation {
    /// `<txid>i<index>`, lowercase.
    pub id: String,
    pub number: i64,
    pub txid: Txid,
    pub vout: u32,
    pub output: OutputDetail,
}

/// `text` as an inscription id, `<txid>i<index>` in lowercase, or `None`.
pub(crate) fn inscription_id(text: &str) -> Option<String> {
    let text = text.trim().to_ascii_lowercase();
    let (txid, index) = text.split_once('i')?;
    (txid.len() == 64
        && txid.parse::<Txid>().is_ok()
        && !index.is_empty()
        && index.bytes().all(|b| b.is_ascii_digit())
        && index.parse::<u32>().is_ok())
    .then_some(text)
}

/// A rune as a balance lists it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedRune {
    runeid: String,
    spaced_rune: String,
    /// None in a rune's own information.
    #[serde(default = "zero")]
    amount: String,
    divisibility: u8,
    #[serde(default)]
    symbol: String,
}

fn zero() -> String {
    "0".into()
}

/// An amount of one rune.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuneBalance {
    /// `<block>:<tx>`, where it was etched.
    pub id: String,
    /// Its name with its spacers (`UNCOMMON•GOODS`).
    pub name: String,
    /// In its smallest unit.
    pub amount: u128,
    pub divisibility: u8,
    pub symbol: String,
}

impl RuneBalance {
    fn read(listed: ListedRune) -> Result<Self, ApiError> {
        let id = crate::send::runes::RuneId::parse(&listed.runeid)
            .filter(|id| id.to_string() == listed.runeid)
            .or_decode("UniSat rune id")?;
        if listed.divisibility > 38 {
            return Err(ApiError::decode("UniSat rune divisibility"));
        }
        Ok(Self {
            id: id.to_string(),
            name: listed.spaced_rune,
            amount: listed.amount.parse().ok().or_decode("UniSat rune amount")?,
            divisibility: listed.divisibility,
            symbol: listed.symbol,
        })
    }
}

/// An output holding runes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuneOutput {
    pub txid: Txid,
    pub vout: u32,
    pub value: u64,
    pub confirmed: bool,
    pub runes: Vec<RuneBalance>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedRuneOutput {
    txid: String,
    vout: u32,
    satoshi: u64,
    script_pk: String,
    #[serde(default)]
    height: u64,
    #[serde(default)]
    runes: Vec<ListedRune>,
}

/// A BRC-20 balance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Brc20Balance {
    /// As the indexer spells it; matched without case.
    pub ticker: String,
    pub decimals: u8,
    /// Everything held, in the token's smallest unit: what can be
    /// inscribed for transfer and what already is.
    pub overall: u128,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedBrc20 {
    ticker: String,
    decimal: u8,
    overall_balance: String,
}

impl Brc20Balance {
    fn read(listed: ListedBrc20) -> Result<Self, ApiError> {
        if listed.decimal > 18 {
            return Err(ApiError::decode("UniSat BRC-20 decimals"));
        }
        Ok(Self {
            ticker: listed.ticker,
            decimals: listed.decimal,
            overall: listed
                .overall_balance
                .parse()
                .ok()
                .or_decode("UniSat BRC-20 balance")?,
        })
    }
}

#[derive(Debug, Deserialize)]
struct Brc20Info {
    ticker: String,
    decimal: u8,
}

/// `text` as one segment of a URL path: every byte but RFC 3986's
/// unreserved characters percent-encoded.
fn path_segment(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// An unspent output of an address that carries inscriptions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InscribedOutput {
    pub txid: Txid,
    pub vout: u32,
    pub value: u64,
    pub confirmed: bool,
    pub inscriptions: Vec<OutputInscription>,
}

/// What a list of an address's outputs held, and whether the indexer
/// listed every one: it pages no further than [`LIST_WINDOW`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed<T> {
    pub items: Vec<T>,
    pub complete: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AvailableUtxo {
    txid: String,
    vout: u32,
    satoshi: u64,
    script_pk: String,
    #[serde(default)]
    height: u64,
    #[serde(default)]
    confirmations: u64,
    #[serde(default)]
    is_spent: bool,
    #[serde(default)]
    inscriptions: Vec<ListedInscription>,
}

#[derive(Debug, Deserialize)]
struct HistoryPage {
    total: usize,
    #[serde(default)]
    detail: Vec<HistoryTx>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HistoryTx {
    txid: String,
    n_in: usize,
    n_out: usize,
    #[serde(default)]
    in_satoshi: u64,
    #[serde(default)]
    out_satoshi: u64,
    #[serde(default)]
    height: u64,
    #[serde(default)]
    timestamp: u64,
    #[serde(default)]
    confirmations: u64,
}

/// One input or output of a transaction, with the address it pays.
#[derive(Debug, Deserialize)]
struct TxIo {
    #[serde(default)]
    address: String,
    satoshi: u64,
}

#[derive(Debug, Deserialize)]
struct TxInfo {
    txid: String,
    #[serde(default)]
    height: u64,
    #[serde(default)]
    timestamp: u64,
    #[serde(default)]
    confirmations: u64,
}

pub struct UnisatOpenApiClient {
    endpoints: Arc<Vec<String>>,
    client: Arc<HttpClient>,
    chain: Chain,
}

impl UnisatOpenApiClient {
    pub fn new(endpoints: Arc<Vec<String>>, chain: Chain) -> Self {
        Self {
            endpoints,
            client: HttpClient::shared(),
            chain,
        }
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        self.get_maybe(path)
            .await?
            .or_decode("UniSat answer has no data")
    }

    /// An answer whose `data` is `null` where the indexer knows nothing.
    async fn get_maybe<T: DeserializeOwned>(&self, path: &str) -> Result<Option<T>, ApiError> {
        race(&self.endpoints, |base| {
            let client = self.client.clone();
            let url = format!("{}/v1/indexer{path}", base.trim_end_matches('/'));
            async move {
                let answer: Answer<T> = client.get_json(&url, RetryProfile::ChainRead).await?;
                if answer.code != 0 {
                    return Err(ApiError::Rejected(format!("UniSat: {}", answer.msg)));
                }
                Ok(answer.data)
            }
        })
        .await
    }

    /// Every rune `address` holds, as far as the indexer pages.
    pub(crate) async fn fetch_address_runes(
        &self,
        address: &str,
    ) -> Result<Listed<RuneBalance>, ApiError> {
        let address = self.address(address)?;
        let listed = self
            .pages::<ListedRune>(&format!("/address/{address}/runes/balance-list"), "detail")
            .await?;
        Ok(Listed {
            items: listed
                .items
                .into_iter()
                .map(RuneBalance::read)
                .collect::<Result<_, _>>()?,
            complete: listed.complete,
        })
    }

    /// The outputs of `address` that hold `rune`, each with every rune it
    /// holds and paying the address's own script, as far as the indexer
    /// pages.
    pub(crate) async fn fetch_rune_outputs(
        &self,
        address: &str,
        rune: &crate::send::runes::RuneId,
    ) -> Result<Listed<RuneOutput>, ApiError> {
        let address = self.address(address)?;
        let script = crate::derivation::utxo_address::parse_utxo_address(self.chain, address)
            .map_err(ApiError::invalid)?
            .script_pubkey();
        let listed = self
            .pages::<ListedRuneOutput>(&format!("/address/{address}/runes/{rune}/utxo"), "utxo")
            .await?;
        let mut outputs = Vec::new();
        for output in listed.items {
            if hex::decode(&output.script_pk).ok().as_ref() != Some(&script) {
                return Err(ApiError::decode("UniSat output pays another script"));
            }
            outputs.push(RuneOutput {
                txid: output.txid.parse().ok().or_decode("UniSat txid")?,
                vout: output.vout,
                value: output.satoshi,
                confirmed: output.height > 0,
                runes: output
                    .runes
                    .into_iter()
                    .map(RuneBalance::read)
                    .collect::<Result<_, _>>()?,
            });
        }
        Ok(Listed {
            items: outputs,
            complete: listed.complete,
        })
    }

    /// A rune's places, symbol and spaced name.
    pub(crate) async fn fetch_rune_info(
        &self,
        rune: &crate::send::runes::RuneId,
    ) -> Result<RuneBalance, ApiError> {
        let read = RuneBalance::read(self.get(&format!("/runes/{rune}/info")).await?)?;
        if read.id != rune.to_string() {
            return Err(ApiError::decode("UniSat answered another rune"));
        }
        Ok(read)
    }

    /// Every BRC-20 token `address` holds, as far as the indexer pages.
    pub(crate) async fn fetch_address_brc20(
        &self,
        address: &str,
    ) -> Result<Listed<Brc20Balance>, ApiError> {
        let address = self.address(address)?;
        let listed = self
            .pages::<ListedBrc20>(&format!("/address/{address}/brc20/summary"), "detail")
            .await?;
        Ok(Listed {
            items: listed
                .items
                .into_iter()
                .map(Brc20Balance::read)
                .collect::<Result<_, _>>()?,
            complete: listed.complete,
        })
    }

    /// A BRC-20 ticker's places.
    pub(crate) async fn fetch_brc20_decimals(&self, ticker: &str) -> Result<u8, ApiError> {
        let info: Brc20Info = self
            .get(&format!("/brc20/{}/info", path_segment(ticker)))
            .await?;
        if !info.ticker.eq_ignore_ascii_case(ticker) || info.decimal > 18 {
            return Err(ApiError::decode("UniSat answered another BRC-20 token"));
        }
        Ok(info.decimal)
    }

    /// Every item of the list at `route` (paged by `start` and `limit`,
    /// its items under `field`), up to the window the indexer pages.
    async fn pages<T: DeserializeOwned>(
        &self,
        route: &str,
        field: &str,
    ) -> Result<Listed<T>, ApiError> {
        let mut items = Vec::new();
        let mut start = 0usize;
        loop {
            let page: serde_json::Value = self
                .get(&format!("{route}?start={start}&limit={LIST_PAGE}"))
                .await?;
            let total = page["total"].as_u64().or_decode("UniSat list total")? as usize;
            let received: Vec<T> = serde_json::from_value(page[field].clone())
                .map_err(|error| ApiError::decode(format!("UniSat list: {error}")))?;
            let count = received.len();
            items.extend(received);
            start += count;
            if count == 0 || start >= total || start >= LIST_WINDOW {
                return Ok(Listed {
                    items,
                    complete: start >= total,
                });
            }
        }
    }

    /// Where the inscription `id` (`<txid>i<index>`) sits now: its number,
    /// and the output holding it. `None` for one the indexer does not know.
    pub(crate) async fn fetch_inscription(
        &self,
        id: &str,
    ) -> Result<Option<InscriptionLocation>, ApiError> {
        let id = inscription_id(id).ok_or_else(|| ApiError::invalid("Not an inscription id"))?;
        let Some(info) = self
            .get_maybe::<InscriptionInfo>(&format!("/inscription/info/{id}"))
            .await?
        else {
            return Ok(None);
        };
        let ((txid, vout), output) = info.utxo.read()?;
        if !info.inscription_id.eq_ignore_ascii_case(&id)
            || !output.inscriptions.iter().any(|held| held.id == id)
        {
            return Err(ApiError::decode("UniSat answered another inscription"));
        }
        Ok(Some(InscriptionLocation {
            id,
            number: info.inscription_number,
            txid,
            vout,
            output,
        }))
    }

    /// The runes one output holds.
    pub(crate) async fn fetch_output_runes(
        &self,
        txid: Txid,
        vout: u32,
    ) -> Result<Vec<RuneBalance>, ApiError> {
        self.get::<Vec<ListedRune>>(&format!("/runes/utxo/{txid}/{vout}/balance"))
            .await?
            .into_iter()
            .map(RuneBalance::read)
            .collect()
    }

    /// `address` as the indexer is asked for it: one of the network's own.
    fn address<'a>(&self, address: &'a str) -> Result<&'a str, ApiError> {
        crate::derivation::utxo_address::parse_utxo_address(self.chain, address)
            .map_err(ApiError::invalid)?;
        Ok(address.trim())
    }

    pub(crate) async fn fetch_tip_height(&self) -> Result<u64, ApiError> {
        Ok(self.get::<ChainInfo>("/blockchain/info").await?.blocks)
    }

    pub(crate) async fn fetch_block_hash(&self, height: u64) -> Result<String, ApiError> {
        let block: BlockAtHeight = self.get(&format!("/height/{height}/block")).await?;
        if block.height != height {
            return Err(ApiError::decode("UniSat answered another block"));
        }
        Ok(block.id)
    }

    pub(crate) async fn has_activity(&self, address: &str) -> Result<bool, ApiError> {
        let address = self.address(address)?;
        let page: HistoryPage = self
            .get(&format!("/address/{address}/history?cursor=0&size=1"))
            .await?;
        Ok(page.total > 0)
    }

    pub(crate) async fn fetch_balance(&self, address: &str) -> Result<UtxoBalance, ApiError> {
        let address = self.address(address)?;
        let balance: Balance = self.get(&format!("/address/{address}/balance")).await?;
        Ok(UtxoBalance {
            confirmed_sats: balance.satoshi,
            unconfirmed_sats: balance.pending_satoshi,
        })
    }

    /// Every unspent output of `address` in the list at `route`
    /// (`available-utxo-data` or `inscription-utxo-data`), each paying the
    /// address's own script, as far as the indexer pages.
    async fn outputs(&self, address: &str, route: &str) -> Result<Listed<AvailableUtxo>, ApiError> {
        let address = self.address(address)?;
        let script = hex::encode(
            crate::derivation::utxo_address::parse_utxo_address(self.chain, address)
                .map_err(ApiError::invalid)?
                .script_pubkey(),
        );
        let mut outputs = Vec::new();
        let mut cursor = 0usize;
        let mut total = None;
        loop {
            // A page reaching past the end of the list is refused.
            let size = total.map_or(LIST_PAGE, |total: usize| {
                LIST_PAGE.min(total.saturating_sub(cursor))
            });
            let page: UtxoPage = self
                .get(&format!(
                    "/address/{address}/{route}?cursor={cursor}&size={size}"
                ))
                .await?;
            total = Some(page.total);
            let received = page.utxo.len();
            for utxo in page.utxo {
                if !utxo.script_pk.eq_ignore_ascii_case(&script) {
                    return Err(ApiError::decode("UniSat output pays another script"));
                }
                if !utxo.is_spent {
                    outputs.push(utxo);
                }
            }
            cursor += received;
            if received == 0 || cursor >= page.total || cursor >= LIST_WINDOW {
                return Ok(Listed {
                    items: outputs,
                    complete: cursor >= page.total,
                });
            }
        }
    }

    /// The outputs a plain transfer can spend, each paying the address's own
    /// script and carrying no inscription.
    pub(crate) async fn fetch_utxos(&self, address: &str) -> Result<Vec<Utxo>, ApiError> {
        Ok(self
            .outputs(address, "available-utxo-data")
            .await?
            .items
            .into_iter()
            .filter(|utxo| utxo.inscriptions.is_empty())
            .map(|utxo| {
                let confirmed = utxo.confirmations > 0;
                Utxo {
                    txid: utxo.txid,
                    vout: utxo.vout,
                    value: utxo.satoshi,
                    status: UtxoStatus {
                        confirmed,
                        block_height: confirmed.then_some(utxo.height),
                    },
                }
            })
            .collect())
    }

    /// The outputs of `address` that carry nothing but the coin, as far as
    /// the indexer lists them: no inscription, rune or other asset.
    pub(crate) async fn fetch_plain_outpoints(
        &self,
        address: &str,
    ) -> Result<Listed<(Txid, u32)>, ApiError> {
        let listed = self.outputs(address, "available-utxo-data").await?;
        Ok(Listed {
            items: listed
                .items
                .into_iter()
                .filter(|utxo| utxo.inscriptions.is_empty())
                .map(|utxo| {
                    Ok((
                        utxo.txid.parse::<Txid>().ok().or_decode("UniSat txid")?,
                        utxo.vout,
                    ))
                })
                .collect::<Result<_, ApiError>>()?,
            complete: listed.complete,
        })
    }

    /// The outputs of `address` that carry inscriptions, each with its
    /// inscriptions where they sit.
    pub(crate) async fn fetch_inscribed_outputs(
        &self,
        address: &str,
    ) -> Result<Listed<InscribedOutput>, ApiError> {
        let listed = self.outputs(address, "inscription-utxo-data").await?;
        Ok(Listed {
            items: listed
                .items
                .into_iter()
                .filter(|utxo| !utxo.inscriptions.is_empty())
                .map(|utxo| {
                    Ok(InscribedOutput {
                        txid: utxo.txid.parse::<Txid>().ok().or_decode("UniSat txid")?,
                        vout: utxo.vout,
                        value: utxo.satoshi,
                        confirmed: utxo.confirmations > 0 || utxo.height > 0,
                        inscriptions: utxo
                            .inscriptions
                            .into_iter()
                            .map(OutputInscription::read)
                            .collect::<Result<_, _>>()?,
                    })
                })
                .collect::<Result<_, ApiError>>()?,
            complete: listed.complete,
        })
    }

    /// Every input or output of `txid` (`side` is `ins` or `outs`), of
    /// which there are `count`.
    async fn tx_side(&self, txid: &str, side: &str, count: usize) -> Result<Vec<TxIo>, ApiError> {
        let mut all = Vec::with_capacity(count);
        while all.len() < count {
            let page: Vec<TxIo> = self
                .get(&format!(
                    "/tx/{txid}/{side}?cursor={}&size={}",
                    all.len(),
                    LIST_PAGE.min(count - all.len())
                ))
                .await?;
            if page.is_empty() {
                return Err(ApiError::decode(
                    "UniSat transaction is shorter than it says",
                ));
            }
            all.extend(page);
        }
        Ok(all)
    }

    /// A page of 20 transactions touching `address`, newest first, each
    /// with the address's net change, read from its inputs and outputs.
    pub(crate) async fn fetch_history_page(
        &self,
        address: &str,
        cursor: Option<&str>,
    ) -> Result<crate::api::HistoryPage<UtxoHistoryEntry>, ApiError> {
        let number = crate::api::history_page::page_number(cursor)?;
        let address = self.address(address)?;
        let start = (number as usize - 1)
            .checked_mul(HISTORY_PAGE)
            .ok_or_else(|| ApiError::invalid("invalid history page cursor"))?;
        let page: HistoryPage = self
            .get(&format!(
                "/address/{address}/history?cursor={start}&size={HISTORY_PAGE}"
            ))
            .await?;
        let next_cursor = (start + page.detail.len() < page.total && !page.detail.is_empty())
            .then(|| (number + 1).to_string());
        let items: Vec<Option<UtxoHistoryEntry>> = futures::stream::iter(page.detail)
            .map(|tx| self.history_entry(address, tx))
            .buffered(4)
            .try_collect()
            .await?;
        Ok(crate::api::HistoryPage {
            items: items.into_iter().flatten().collect(),
            next_cursor,
            truncated_before: None,
        })
    }

    /// `tx` as a history row of `address`: its net change there, read from
    /// the transaction's inputs and outputs. `None` where it nets nothing.
    async fn history_entry(
        &self,
        address: &str,
        tx: HistoryTx,
    ) -> Result<Option<UtxoHistoryEntry>, ApiError> {
        let (inputs, outputs) = futures::try_join!(
            self.tx_side(&tx.txid, "ins", tx.n_in),
            self.tx_side(&tx.txid, "outs", tx.n_out),
        )?;
        let own = |ios: &[TxIo]| -> Result<i64, ApiError> {
            ios.iter()
                .filter(|io| io.address == address)
                .try_fold(0i64, |sum, io| {
                    i64::try_from(io.satoshi)
                        .ok()
                        .and_then(|value| sum.checked_add(value))
                })
                .or_decode("UniSat amount overflow")
        };
        let net = own(&outputs)?
            .checked_sub(own(&inputs)?)
            .or_decode("UniSat amount overflow")?;
        if net == 0 {
            return Ok(None);
        }
        let confirmed = tx.confirmations > 0;
        Ok(Some(UtxoHistoryEntry {
            block_time: crate::api::time::history_time(confirmed, Some(tx.timestamp), &tx.txid)?,
            confirmed,
            block_height: confirmed.then_some(tx.height),
            net_sats: net,
            fee_sats: (tx.in_satoshi > 0)
                .then(|| tx.in_satoshi.checked_sub(tx.out_satoshi))
                .flatten(),
            txid: tx.txid,
        }))
    }

    pub(crate) async fn fetch_tx_status(&self, txid: &str) -> Result<UtxoTxStatus, ApiError> {
        let tx: TxInfo = self.get(&format!("/tx/{txid}")).await?;
        if !tx.txid.eq_ignore_ascii_case(txid) {
            return Err(ApiError::decode("UniSat answered another transaction"));
        }
        let confirmed = tx.confirmations > 0;
        Ok(UtxoTxStatus {
            txid: tx.txid,
            confirmed,
            block_height: confirmed.then_some(tx.height),
            block_time: confirmed.then_some(tx.timestamp),
            confirmations: Some(tx.confirmations),
        })
    }

    /// Submit a signed transaction: `POST /v1/indexer/local_pushtx`, which
    /// answers with its txid.
    /// A transaction's bytes: `GET /rawtx/{txid}`, as hex.
    pub(crate) async fn fetch_raw_transaction(&self, txid: Txid) -> Result<Vec<u8>, ApiError> {
        Ok(hex::decode(
            self.get::<String>(&format!("/rawtx/{txid}")).await?,
        )?)
    }

    pub(crate) async fn broadcast_raw_tx(&self, raw_tx_hex: &str) -> Result<String, ApiError> {
        let body = serde_json::json!({ "txHex": raw_tx_hex });
        race(&self.endpoints, |base| {
            let client = self.client.clone();
            let body = body.clone();
            let url = format!("{}/v1/indexer/local_pushtx", base.trim_end_matches('/'));
            async move {
                let answer: Answer<String> = client
                    .post_json(&url, &body, RetryProfile::ChainWrite)
                    .await?;
                if answer.code != 0 {
                    return Err(ApiError::Rejected(format!("UniSat: {}", answer.msg)));
                }
                let txid = answer
                    .data
                    .or_decode("UniSat broadcast answer has no txid")?;
                if txid.len() != 64 || !txid.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(ApiError::decode("UniSat broadcast answered no txid"));
                }
                Ok(txid.to_ascii_lowercase())
            }
        })
        .await
    }
}

/// UniSat's answer listing `outputs` (txid, vout, value) of `address`, each
/// confirmed and carrying nothing: as `available-utxo-data` lists them.
#[cfg(test)]
pub(crate) fn available_answer(
    chain: Chain,
    address: &str,
    outputs: &[(String, u32, u64)],
) -> serde_json::Value {
    let script = hex::encode(
        crate::derivation::utxo_address::parse_utxo_address(chain, address)
            .unwrap()
            .script_pubkey(),
    );
    serde_json::json!({"code": 0, "msg": "ok", "data": {
        "cursor": 0,
        "total": outputs.len(),
        "utxo": outputs.iter().map(|(txid, vout, value)| serde_json::json!({
            "txid": txid, "vout": vout, "satoshi": value, "scriptPk": script,
            "height": 1, "confirmations": 6, "isSpent": false, "inscriptions": [],
        })).collect::<Vec<_>>(),
    }})
}

#[cfg(test)]
#[path = "tests/unisat_open_api.rs"]
mod tests;
