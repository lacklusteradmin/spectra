//! The Koios REST adapter for Cardano: balances, UTXOs, history, the tip
//! slot and raw CBOR submission.

use crate::api::error::{ApiError, OrDecode};
use crate::registry::cardano_asset::CardanoAssetId;
use serde::{Deserialize, Serialize};

use crate::api::http::{HttpClient, RetryProfile, race};

// ── Public result types

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardanoBalance {
    /// Lovelace (1 ADA = 1_000_000 lovelace).
    pub lovelace: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardanoUtxo {
    /// The address holding it.
    pub address: String,
    pub tx_hash: String,
    pub tx_index: u32,
    pub lovelace: u64,
    pub assets: Vec<CardanoAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardanoAsset {
    pub policy_id: String,
    pub asset_name: String,
    pub quantity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardanoHistoryEntry {
    pub txid: String,
    pub block: String,
    pub block_time: u64,
    pub is_incoming: bool,
    pub amount_lovelace: i64,
    pub fee_lovelace: u64,
    /// A native asset's `policy.name`; absent for ADA.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract: Option<String>,
    /// A native asset's amount at its decimals, an exact decimal; absent for
    /// ADA.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount_display: Option<String>,
}

impl CardanoHistoryEntry {
    pub(crate) fn history_entry(self) -> Option<crate::api::history_page::HistoryEntry> {
        Some(crate::api::history_page::HistoryEntry {
            txid: self.txid,
            amount: match self.amount_display {
                Some(amount) => crate::api::history_page::HistoryAmount::Decimal(amount),
                None => crate::api::history_page::HistoryAmount::signed_units(self.amount_lovelace),
            },
            contract: self.contract,
            incoming: self.is_incoming,
            outcome: crate::api::history_page::HistoryOutcome::Confirmed,
            block_height: None,
            timestamp: Some(self.block_time as f64),
            counterparty: String::new(),
        })
    }
}

/// What a transaction's fee and outputs depend on, from the current epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CardanoProtocolParams {
    /// Lovelace per byte of the signed transaction, and the fixed part.
    pub fee_per_byte: u64,
    pub fee_fixed: u64,
    /// Lovelace an output must hold per byte it takes, plus 160.
    pub coins_per_utxo_byte: u64,
    pub max_tx_size: u64,
    /// The most bytes one output's value may take.
    pub max_value_size: u64,
}

/// The most `txFeePerByte`, `txFeeFixed` and `utxoCostPerByte` may be, in
/// lovelace: the ceilings Cardano's constitution sets on them (TFPB-02,
/// TFF-02, UCPB-02), which its guardrails script holds every change of
/// parameters to. Mainnet has asked 44 and 155,381 since Shelley and 4,310
/// since Babbage. A transaction pays the fee it states, and a token's
/// recipient receives the ADA its output must hold, so one server's figure
/// above these is refused rather than signed.
const MAX_FEE_PER_BYTE: u64 = 1_000;
const MAX_FEE_FIXED: u64 = 10_000_000;
const MAX_COINS_PER_UTXO_BYTE: u64 = 6_500;

/// The parameters in an `epoch_params` row, each fee parameter refused
/// above its ceiling.
fn protocol_params(row: &serde_json::Value) -> Result<CardanoProtocolParams, ApiError> {
    // Koios writes some of these as numbers and some as strings.
    let field = |name: &str| {
        let value = &row[name];
        value
            .as_u64()
            .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
            .or_decode("Koios: missing protocol parameter")
    };
    let bounded = |name: &str, parameter: &str, ceiling: u64| {
        let value = field(name)?;
        if value > ceiling {
            return Err(ApiError::Rejected(format!(
                "Cardano asks a {parameter} of {value} lovelace, above the {ceiling} its constitution allows"
            )));
        }
        Ok(value)
    };
    Ok(CardanoProtocolParams {
        fee_per_byte: bounded("min_fee_a", "txFeePerByte", MAX_FEE_PER_BYTE)?,
        fee_fixed: bounded("min_fee_b", "txFeeFixed", MAX_FEE_FIXED)?,
        coins_per_utxo_byte: bounded(
            "coins_per_utxo_size",
            "utxoCostPerByte",
            MAX_COINS_PER_UTXO_BYTE,
        )?,
        max_tx_size: field("max_tx_size")?,
        max_value_size: field("max_val_size")?,
    })
}

// ── Koios response types (shared within the chain module)

#[derive(Debug, Deserialize)]
pub(crate) struct KoiosAddressInfo {
    pub(crate) balance: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct KoiosUtxo {
    pub(crate) address: String,
    pub(crate) tx_hash: String,
    pub(crate) tx_index: u32,
    pub(crate) value: String,
    pub(crate) asset_list: Vec<CardanoAsset>,
    #[serde(default)]
    pub(crate) is_spent: bool,
}

#[derive(Debug, Deserialize)]
pub(crate) struct KoiosTxRef {
    pub(crate) tx_hash: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct KoiosTxInfo {
    pub(crate) tx_hash: String,
    #[serde(default)]
    pub(crate) block_height: u64,
    #[serde(default)]
    pub(crate) tx_timestamp: Option<u64>,
    #[serde(default)]
    pub(crate) fee: String,
    #[serde(default)]
    pub(crate) inputs: Vec<KoiosTxIo>,
    #[serde(default)]
    pub(crate) outputs: Vec<KoiosTxIo>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct KoiosTxIo {
    pub(crate) payment_addr: KoiosPaymentAddr,
    pub(crate) value: String,
    #[serde(default)]
    pub(crate) asset_list: Vec<CardanoAsset>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct KoiosPaymentAddr {
    #[serde(default)]
    pub(crate) bech32: String,
}

/// Each transaction's net effect on `address`: what its outputs paid the
/// address less what its inputs spent from it, in ADA and in each native
/// asset, every asset its own row at its decimals. A smart wallet adds the
/// CIP-113 tokens it holds of the `registered` policies, and nothing of its
/// ADA, which no transfer Spectra builds can spend.
fn cardano_history_from_transactions(
    txs: Vec<KoiosTxInfo>,
    owned: &[String],
    smart_wallet: Option<(&str, &std::collections::BTreeSet<[u8; 28]>)>,
    decimals: &std::collections::HashMap<CardanoAssetId, u8>,
) -> Result<Vec<CardanoHistoryEntry>, ApiError> {
    let paid = |ios: &[KoiosTxIo]| -> Result<Vec<u64>, ApiError> {
        ios.iter()
            .filter(|io| owned.contains(&io.payment_addr.bech32))
            .map(|io| io.value.parse().ok().or_decode("Koios lovelace value"))
            .collect()
    };
    // Koios lists only transactions already in a block.
    let mut entries = Vec::new();
    for tx in txs {
        let net = crate::api::history_page::net_change(
            paid(&tx.outputs)?,
            paid(&tx.inputs)?,
            "Koios history",
        )?;
        let fee_lovelace: u64 = tx.fee.parse().ok().or_decode("Koios transaction fee")?;
        let mut assets: std::collections::BTreeMap<CardanoAssetId, i128> = Default::default();
        for (ios, sign) in [(&tx.outputs, 1i128), (&tx.inputs, -1)] {
            for io in ios {
                let at_smart_wallet =
                    smart_wallet.is_some_and(|(smart, _)| io.payment_addr.bech32 == smart);
                if !owned.contains(&io.payment_addr.bech32) && !at_smart_wallet {
                    continue;
                }
                for asset in &io.asset_list {
                    let id = asset.id()?;
                    if at_smart_wallet
                        && !smart_wallet
                            .is_some_and(|(_, registered)| registered.contains(&id.policy))
                    {
                        continue;
                    }
                    // A quantity fits in 64 bits, so no list overflows the total.
                    let quantity = i128::from(asset.amount()?);
                    *assets.entry(id).or_default() += sign * quantity;
                }
            }
        }
        let block_time = crate::api::time::confirmed_history_time(tx.tx_timestamp, &tx.tx_hash)?;
        let row = |amount_lovelace: i64, is_incoming: bool| CardanoHistoryEntry {
            block_time,
            txid: tx.tx_hash.clone(),
            block: tx.block_height.to_string(),
            is_incoming,
            amount_lovelace,
            fee_lovelace,
            contract: None,
            amount_display: None,
        };
        if net != 0 {
            entries.push(row(net, net > 0));
        }
        for (asset, change) in assets.into_iter().filter(|(_, change)| *change != 0) {
            entries.push(CardanoHistoryEntry {
                amount_display: Some(crate::amount::decimal::from_units(
                    change.unsigned_abs(),
                    u32::from(decimals.get(&asset).copied().unwrap_or(0)),
                )),
                contract: Some(asset.identifier()),
                ..row(0, change > 0)
            });
        }
    }
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.block_time));
    Ok(entries)
}

impl CardanoAsset {
    pub(crate) fn id(&self) -> Result<CardanoAssetId, ApiError> {
        CardanoAssetId::new(&self.policy_id, &self.asset_name)
            .map_err(|_| ApiError::decode("Koios: invalid native asset"))
    }

    pub(crate) fn amount(&self) -> Result<u64, ApiError> {
        self.quantity
            .parse()
            .map_err(|_| ApiError::decode("Koios: invalid asset quantity"))
    }
}

/// What a native asset's metadata says of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CardanoAssetInfo {
    pub decimals: u8,
    /// Its NFT standard and name, when it is an NFT.
    pub nft: Option<CardanoNft>,
}

/// A Cardano NFT: its standard, and the name its metadata gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CardanoNft {
    pub standard: crate::registry::NftStandard,
    pub name: Option<String>,
}

/// CIP-67's label 222, which begins a CIP-68 NFT's asset name.
const CIP68_NFT_LABEL: [u8; 4] = [0x00, 0x0d, 0xe1, 0x40];

/// Whether `asset_info`'s row `info` makes `id` an NFT: a CIP-68 NFT by its
/// name's label 222, named by its reference datum; else an asset of which
/// one exists, described under label 721 of its minting transaction's
/// metadata (CIP-25), keyed by its policy and by its name as text (version
/// 1) or hex (version 2). A name is trimmed, at most 100 characters.
fn cardano_nft(info: &serde_json::Value, id: &CardanoAssetId) -> Option<CardanoNft> {
    use crate::registry::NftStandard;
    let named = |name: Option<String>| {
        name.map(|name| name.trim().chars().take(100).collect::<String>())
            .filter(|name| !name.is_empty())
    };
    if id.name.starts_with(&CIP68_NFT_LABEL) {
        let name = info
            .pointer("/cip68_metadata/222/fields/0/map")
            .and_then(serde_json::Value::as_array)
            .and_then(|entries| {
                entries.iter().find(|entry| {
                    entry
                        .pointer("/k/bytes")
                        .and_then(serde_json::Value::as_str)
                        == Some("6e616d65")
                })
            })
            .and_then(|entry| entry.pointer("/v/bytes")?.as_str())
            .and_then(|bytes| String::from_utf8(hex::decode(bytes).ok()?).ok());
        return Some(CardanoNft {
            standard: NftStandard::Cip68,
            name: named(name),
        });
    }
    if info["total_supply"].as_str() != Some("1") {
        return None;
    }
    let keyed = |map: &serde_json::Value, bytes: &[u8], text: Option<&str>| {
        let hex = hex::encode(bytes);
        text.and_then(|text| map.get(text))
            .or_else(|| map.get(&hex))
            .or_else(|| map.get(format!("0x{hex}")))
            .cloned()
    };
    let policy = keyed(&info["minting_tx_metadata"]["721"], &id.policy, None)?;
    let entry = keyed(&policy, &id.name, std::str::from_utf8(&id.name).ok())?;
    // A name past 64 bytes is a list of its parts.
    let name = match &entry["name"] {
        serde_json::Value::String(name) => Some(name.clone()),
        serde_json::Value::Array(parts) => parts
            .iter()
            .map(|part| part.as_str())
            .collect::<Option<String>>(),
        _ => None,
    };
    Some(CardanoNft {
        standard: NftStandard::Cip25,
        name: named(name),
    })
}

/// A native asset's decimals: its CIP-68 fungible token datum's, else the
/// token registry's, else none.
fn asset_decimals(info: &serde_json::Value) -> Result<u8, ApiError> {
    let cip68 = info
        .pointer("/cip68_metadata/333/fields/0/map")
        .and_then(serde_json::Value::as_array)
        .and_then(|entries| {
            entries.iter().find(|entry| {
                entry
                    .pointer("/k/bytes")
                    .and_then(serde_json::Value::as_str)
                    == Some("646563696d616c73")
            })
        })
        .map(|entry| {
            entry
                .pointer("/v/int")
                .and_then(serde_json::Value::as_u64)
                .or_decode("Koios: invalid CIP-68 decimals")
        })
        .transpose()?;
    let registry = match info.pointer("/token_registry_metadata/decimals") {
        None | Some(serde_json::Value::Null) => None,
        Some(value) => Some(
            value
                .as_u64()
                .or_decode("Koios: invalid registry decimals")?,
        ),
    };
    let places = cip68.or(registry).unwrap_or(0);
    u8::try_from(places)
        .ok()
        .filter(|places| *places <= 38)
        .or_decode("Koios: asset decimals out of range")
}

/// `chain`'s CIP-113 deployment and `address`'s smart wallet under it, where
/// both exist.
pub(crate) fn cip113_smart_wallet(
    chain: crate::registry::Chain,
    address: &str,
) -> Result<Option<(&'static crate::registry::cip113::Deployment, String)>, ApiError> {
    let Some(deployment) = chain.cip113_deployment() else {
        return Ok(None);
    };
    Ok(deployment
        .smart_wallet_address(address)
        .map_err(|error| ApiError::invalid(error.to_string()))?
        .map(|smart_wallet| (deployment, smart_wallet)))
}

/// The registry nodes among `asset_utxos` rows, each checked to be what it
/// claims: an output at the registry script holding exactly one node NFT,
/// named by a requested policy, whose inline datum is that policy's node.
fn registry_nodes(
    rows: &[serde_json::Value],
    deployment: &crate::registry::cip113::Deployment,
    registry_address: &str,
    policies: &std::collections::BTreeSet<[u8; 28]>,
) -> Result<std::collections::BTreeMap<[u8; 28], crate::registry::cip113::RegistryNode>, ApiError> {
    let mut nodes = std::collections::BTreeMap::new();
    for row in rows {
        if row["address"].as_str() != Some(registry_address) {
            return Err(ApiError::decode(
                "CIP-113 registry node is not at the registry",
            ));
        }
        let assets: Vec<CardanoAsset> = serde_json::from_value(row["asset_list"].clone())
            .map_err(|_| ApiError::decode("CIP-113 registry node: invalid assets"))?;
        let mut marks = assets
            .iter()
            .filter(|asset| asset.policy_id == hex::encode(deployment.registry));
        let (Some(mark), None) = (marks.next(), marks.next()) else {
            return Err(ApiError::decode("CIP-113 registry node: not one node NFT"));
        };
        let policy = <[u8; 28]>::try_from(mark.id()?.name)
            .ok()
            .filter(|policy| policies.contains(policy) && mark.amount().ok() == Some(1))
            .or_decode("CIP-113 registry node: unexpected node NFT")?;
        let datum = row
            .pointer("/inline_datum/bytes")
            .and_then(serde_json::Value::as_str)
            .and_then(|datum| hex::decode(datum).ok())
            .or_decode("CIP-113 registry node: no inline datum")?;
        let node =
            crate::registry::cip113::RegistryNode::decode(&datum).map_err(ApiError::decode)?;
        if node.key != policy {
            return Err(ApiError::decode(
                "CIP-113 registry node names another policy",
            ));
        }
        nodes.insert(policy, node);
    }
    Ok(nodes)
}

// ── Client

pub struct KoiosClient {
    pub(crate) endpoints: std::sync::Arc<Vec<String>>,
    pub(crate) client: std::sync::Arc<HttpClient>,
}

impl KoiosClient {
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

    pub(crate) async fn post<B: Serialize, T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let path = path.to_string();
        let body_val = serde_json::to_value(body)?;
        race(&self.endpoints, |base| {
            let client = self.client.clone();
            let url = format!("{}{}", base.trim_end_matches('/'), path);
            let body_val = body_val.clone();
            async move {
                client
                    .post_json(&url, &body_val, RetryProfile::ChainRead)
                    .await
            }
        })
        .await
    }
}

impl KoiosClient {
    pub(crate) async fn fetch_transaction_status(
        &self,
        hash: &str,
    ) -> Result<crate::api::transaction_status::TransactionStatus, ApiError> {
        crate::api::transaction_status::validate_hex_hash(hash)?;
        let rows: Vec<serde_json::Value> = self
            .post(
                "/tx_info",
                &serde_json::json!({"_tx_hashes":[hash],"_scripts":true}),
            )
            .await?;
        cardano_transaction_status(&rows, hash)
    }

    /// The ADA `addresses` hold together. An address Koios does not list
    /// holds none.
    pub async fn fetch_balance(&self, addresses: &[String]) -> Result<CardanoBalance, ApiError> {
        let resp: Vec<KoiosAddressInfo> = self
            .post(
                "/address_info",
                &serde_json::json!({ "_addresses": addresses }),
            )
            .await?;
        let mut lovelace = 0u64;
        for row in resp {
            let balance: u64 = row
                .balance
                .parse()
                .ok()
                .or_decode("Koios address balance")?;
            lovelace = lovelace
                .checked_add(balance)
                .or_decode("Koios address balance overflow")?;
        }
        Ok(CardanoBalance { lovelace })
    }

    /// Every unspent output of `addresses`, with the address and assets each
    /// holds.
    pub async fn fetch_utxos(&self, addresses: &[String]) -> Result<Vec<CardanoUtxo>, ApiError> {
        let utxos: Vec<KoiosUtxo> = self
            .post(
                "/address_utxos",
                &serde_json::json!({ "_addresses": addresses, "_extended": true }),
            )
            .await?;
        utxos
            .into_iter()
            .filter(|u| !u.is_spent)
            .map(|u| {
                if !addresses.contains(&u.address) {
                    return Err(ApiError::decode(
                        "Koios: an output of an address not asked for",
                    ));
                }
                Ok(CardanoUtxo {
                    address: u.address,
                    tx_hash: u.tx_hash,
                    tx_index: u.tx_index,
                    lovelace: u.value.parse().map_err(ApiError::decode)?,
                    assets: u.asset_list,
                })
            })
            .collect::<Result<Vec<_>, ApiError>>()
    }

    /// The outputs `references` name, `hash#index` each, with whether each
    /// is spent. An output the node does not know is absent.
    pub(crate) async fn fetch_outputs(
        &self,
        references: &[String],
    ) -> Result<Vec<(CardanoUtxo, bool)>, ApiError> {
        if references.is_empty() {
            return Ok(vec![]);
        }
        let rows: Vec<KoiosUtxo> = self
            .post(
                "/utxo_info",
                &serde_json::json!({ "_utxo_refs": references, "_extended": true }),
            )
            .await?;
        rows.into_iter()
            .map(|row| {
                if !references.contains(&format!("{}#{}", row.tx_hash, row.tx_index)) {
                    return Err(ApiError::decode("Koios: an output not asked for"));
                }
                Ok((
                    CardanoUtxo {
                        address: row.address,
                        tx_hash: row.tx_hash,
                        tx_index: row.tx_index,
                        lovelace: row.value.parse().map_err(ApiError::decode)?,
                        assets: row.asset_list,
                    },
                    row.is_spent,
                ))
            })
            .collect()
    }

    /// Refuse a node whose genesis is another network's.
    pub(crate) async fn verify_network(
        &self,
        chain: crate::registry::Chain,
    ) -> Result<(), ApiError> {
        let genesis: Vec<serde_json::Value> = self.get("/genesis").await?;
        let magic = genesis
            .first()
            .and_then(|row| row.get("networkmagic"))
            .and_then(|magic| {
                magic
                    .as_u64()
                    .or_else(|| magic.as_str().and_then(|text| text.parse().ok()))
            })
            .or_decode("Koios genesis: missing network magic")?;
        if magic != chain.cardano_network_magic().map_err(ApiError::invalid)? {
            return Err(ApiError::wrong_network(
                "Koios endpoint is on the wrong network",
            ));
        }
        Ok(())
    }

    /// The latest epoch's fee, output and size parameters, refused above
    /// the ceilings [`protocol_params`] holds them to.
    pub(crate) async fn fetch_protocol_params(&self) -> Result<CardanoProtocolParams, ApiError> {
        let rows: Vec<serde_json::Value> = self
            .get("/epoch_params?order=epoch_no.desc&limit=1")
            .await?;
        protocol_params(rows.first().or_decode("Koios: no epoch parameters")?)
    }

    /// The deposit a stake key's registration pays, in lovelace, from the
    /// latest epoch's parameters.
    pub(crate) async fn fetch_stake_key_deposit(&self) -> Result<u64, ApiError> {
        let rows: Vec<serde_json::Value> = self
            .get("/epoch_params?order=epoch_no.desc&limit=1")
            .await?;
        let value = &rows.first().or_decode("Koios: no epoch parameters")?["key_deposit"];
        value
            .as_u64()
            .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
            .or_decode("Koios: missing key deposit")
    }

    /// Each asset's decimals, read in one request.
    pub(crate) async fn fetch_asset_decimals(
        &self,
        assets: &[CardanoAssetId],
    ) -> Result<std::collections::HashMap<CardanoAssetId, u8>, ApiError> {
        Ok(self
            .fetch_asset_info(assets)
            .await?
            .into_iter()
            .map(|(asset, info)| (asset, info.decimals))
            .collect())
    }

    /// Each asset's decimals, and whether it is an NFT, from its metadata,
    /// asked of Koios a hundred at a time.
    pub(crate) async fn fetch_asset_info(
        &self,
        assets: &[CardanoAssetId],
    ) -> Result<std::collections::HashMap<CardanoAssetId, CardanoAssetInfo>, ApiError> {
        let mut info = std::collections::HashMap::new();
        for chunk in assets.chunks(100) {
            let list: Vec<[String; 2]> = chunk
                .iter()
                .map(|asset| [hex::encode(asset.policy), hex::encode(&asset.name)])
                .collect();
            let rows: Vec<serde_json::Value> = self
                .post("/asset_info", &serde_json::json!({"_asset_list": list}))
                .await?;
            for row in rows {
                let id = CardanoAssetId::new(
                    row["policy_id"]
                        .as_str()
                        .or_decode("asset_info: missing policy")?,
                    row["asset_name"].as_str().unwrap_or_default(),
                )
                .map_err(|_| ApiError::decode("asset_info: invalid asset"))?;
                if !chunk.contains(&id) {
                    return Err(ApiError::decode("asset_info: an asset not asked for"));
                }
                let nft = cardano_nft(&row, &id);
                info.insert(
                    id,
                    CardanoAssetInfo {
                        decimals: asset_decimals(&row)?,
                        nft,
                    },
                );
            }
        }
        // An asset the node does not know has no metadata: no decimals, and
        // nothing says it is an NFT, unless its name's label does.
        for asset in assets {
            info.entry(asset.clone())
                .or_insert_with(|| CardanoAssetInfo {
                    decimals: 0,
                    nft: cardano_nft(&serde_json::Value::Null, asset),
                });
        }
        Ok(info)
    }

    /// What `addresses`' unspent outputs hold of each native asset.
    pub(crate) async fn fetch_held_assets(
        &self,
        addresses: &[String],
    ) -> Result<std::collections::BTreeMap<CardanoAssetId, u128>, ApiError> {
        let mut held: std::collections::BTreeMap<CardanoAssetId, u128> = Default::default();
        for utxo in self.fetch_utxos(addresses).await? {
            for asset in &utxo.assets {
                let sum = held.entry(asset.id()?).or_default();
                *sum = sum
                    .checked_add(u128::from(asset.amount()?))
                    .or_decode("Cardano asset overflow")?;
            }
        }
        Ok(held)
    }

    /// What `address`'s owner holds of CIP-113 tokens: the assets at its
    /// smart wallet whose policies the network's registry lists. An address
    /// with no Shelley payment credential, or a network with no deployment,
    /// has none.
    pub(crate) async fn fetch_cip113_holdings(
        &self,
        chain: crate::registry::Chain,
        address: &str,
    ) -> Result<std::collections::BTreeMap<CardanoAssetId, u128>, ApiError> {
        let Some((deployment, smart_wallet)) = cip113_smart_wallet(chain, address)? else {
            return Ok(Default::default());
        };
        let mut held = self.fetch_held_assets(&[smart_wallet]).await?;
        let policies = held.keys().map(|asset| asset.policy).collect();
        let nodes = self
            .fetch_registry_nodes(chain, deployment, &policies)
            .await?;
        held.retain(|asset, _| nodes.contains_key(&asset.policy));
        Ok(held)
    }

    /// The registry nodes `deployment` holds for `policies`, from one read
    /// of the outputs holding their node NFTs. A policy with no node is not
    /// programmable and is absent from the answer.
    pub(crate) async fn fetch_registry_nodes(
        &self,
        chain: crate::registry::Chain,
        deployment: &crate::registry::cip113::Deployment,
        policies: &std::collections::BTreeSet<[u8; 28]>,
    ) -> Result<std::collections::BTreeMap<[u8; 28], crate::registry::cip113::RegistryNode>, ApiError>
    {
        if policies.is_empty() {
            return Ok(Default::default());
        }
        let list: Vec<[String; 2]> = policies
            .iter()
            .map(|policy| [hex::encode(deployment.registry), hex::encode(policy)])
            .collect();
        let rows: Vec<serde_json::Value> = self
            .post(
                "/asset_utxos",
                &serde_json::json!({"_asset_list": list, "_extended": true}),
            )
            .await?;
        let registry_address = deployment
            .registry_address(!chain.is_testnet())
            .map_err(|error| ApiError::invalid(error.to_string()))?;
        registry_nodes(&rows, deployment, &registry_address, policies)
    }

    /// A page of the history of `owned`, a wallet's addresses on `chain`,
    /// with the CIP-113 tokens of the first one's smart wallet among it.
    pub async fn fetch_history_page(
        &self,
        chain: crate::registry::Chain,
        owned: &[String],
        cursor: Option<&str>,
    ) -> Result<crate::api::HistoryPage<CardanoHistoryEntry>, ApiError> {
        #[derive(Serialize)]
        struct TxReq {
            #[serde(rename = "_tx_hashes")]
            tx_hashes: Vec<String>,
            #[serde(rename = "_inputs")]
            inputs: bool,
            #[serde(rename = "_assets")]
            assets: bool,
        }

        let address = owned
            .first()
            .ok_or_else(|| ApiError::invalid("Cardano history names no address"))?;
        let smart_wallet = cip113_smart_wallet(chain, address)?;
        let mut addresses = owned.to_vec();
        addresses.extend(smart_wallet.as_ref().map(|(_, smart)| smart.clone()));
        let number = crate::api::history_page::page_number(cursor)?;
        let offset = u64::from(number - 1) * 20;
        let tx_refs: Vec<KoiosTxRef> = self
            .post(
                &format!(
                    "/address_txs?order=block_height.desc,tx_hash.desc&limit=20&offset={offset}"
                ),
                &serde_json::json!({ "_addresses": addresses }),
            )
            .await?;

        let next_cursor = (tx_refs.len() == 20).then(|| (number + 1).to_string());
        let hashes: Vec<String> = tx_refs.iter().map(|r| r.tx_hash.clone()).collect();
        if hashes.is_empty() {
            return Ok(crate::api::HistoryPage {
                items: vec![],
                next_cursor: None,
                truncated_before: None,
            });
        }

        let tx_infos: Vec<KoiosTxInfo> = self
            .post(
                "/tx_info",
                &TxReq {
                    tx_hashes: hashes,
                    inputs: true,
                    assets: true,
                },
            )
            .await?;
        let mut assets = std::collections::BTreeSet::new();
        for io in tx_infos
            .iter()
            .flat_map(|tx| tx.inputs.iter().chain(&tx.outputs))
            .filter(|io| addresses.contains(&io.payment_addr.bech32))
        {
            for asset in &io.asset_list {
                assets.insert(asset.id()?);
            }
        }
        let registered = match &smart_wallet {
            None => Default::default(),
            Some((deployment, smart)) => {
                let policies = tx_infos
                    .iter()
                    .flat_map(|tx| tx.inputs.iter().chain(&tx.outputs))
                    .filter(|io| io.payment_addr.bech32 == *smart)
                    .flat_map(|io| &io.asset_list)
                    .map(|asset| asset.id().map(|id| id.policy))
                    .collect::<Result<_, _>>()?;
                self.fetch_registry_nodes(chain, deployment, &policies)
                    .await?
                    .into_keys()
                    .collect()
            }
        };
        let decimals = self
            .fetch_asset_decimals(&assets.into_iter().collect::<Vec<_>>())
            .await?;
        Ok(crate::api::HistoryPage {
            items: cardano_history_from_transactions(
                tx_infos,
                owned,
                smart_wallet
                    .as_ref()
                    .map(|(_, smart)| (smart.as_str(), &registered)),
                &decimals,
            )?,
            next_cursor,
            truncated_before: None,
        })
    }

    /// Every address that has held funds under `stake_address`, spent out
    /// or not: whoever built it, since an address may name any stake
    /// credential.
    pub(crate) async fn fetch_account_addresses(
        &self,
        stake_address: &str,
    ) -> Result<Vec<String>, ApiError> {
        #[derive(Deserialize)]
        struct Row {
            stake_address: String,
            addresses: Vec<String>,
        }
        let rows: Vec<Row> = self
            .post(
                "/account_addresses",
                &serde_json::json!({
                    "_stake_addresses": [stake_address],
                    "_first_only": false,
                    "_empty": true,
                }),
            )
            .await?;
        let mut addresses = Vec::new();
        for row in rows {
            if row.stake_address != stake_address {
                return Err(ApiError::decode(
                    "Koios: addresses of another stake address",
                ));
            }
            addresses.extend(row.addresses);
        }
        Ok(addresses)
    }

    /// A stake address's registration, rewards and delegation, from one
    /// node verified to be on `chain`.
    pub(crate) async fn fetch_stake_account(
        &self,
        stake_address: &str,
    ) -> Result<CardanoStakeAccount, ApiError> {
        race(&self.endpoints, |endpoint| async move {
            let node = Self::new(std::sync::Arc::new(vec![endpoint]));
            let rows: Vec<serde_json::Value> = node
                .post(
                    "/account_info",
                    &serde_json::json!({"_stake_addresses": [stake_address]}),
                )
                .await?;
            cardano_stake_account(&rows, stake_address)
        })
        .await
    }

    /// Whether the pool `pool` (`pool1…`) takes a delegation: registered,
    /// with no retirement announced.
    pub(crate) async fn pool_takes_delegation(&self, pool: &str) -> Result<bool, ApiError> {
        let rows: Vec<serde_json::Value> = self
            .post(
                "/pool_info",
                &serde_json::json!({"_pool_bech32_ids": [pool]}),
            )
            .await?;
        let Some(row) = rows.first() else {
            return Ok(false);
        };
        if rows.len() != 1 || row["pool_id_bech32"].as_str() != Some(pool) {
            return Err(ApiError::decode("Koios pool: another pool"));
        }
        Ok(row["pool_status"].as_str() == Some("registered") && row["retiring_epoch"].is_null())
    }

    /// Whether the DRep `drep` (CIP-129 `drep1…` or a predefined DRep's
    /// name) is registered.
    pub(crate) async fn drep_registered(&self, drep: &str) -> Result<bool, ApiError> {
        let rows: Vec<serde_json::Value> = self
            .post("/drep_info", &serde_json::json!({"_drep_ids": [drep]}))
            .await?;
        let Some(row) = rows.first() else {
            return Ok(false);
        };
        if rows.len() != 1 || row["drep_id"].as_str() != Some(drep) {
            return Err(ApiError::decode("Koios DRep: another DRep"));
        }
        Ok(row["drep_status"].as_str() == Some("registered"))
    }

    /// Every registered stake pool, read a thousand at a time in id order.
    pub(crate) async fn fetch_pools(&self) -> Result<Vec<CardanoPool>, ApiError> {
        let mut pools = Vec::new();
        for page in 0..PAGES {
            let rows: Vec<serde_json::Value> = self
                .get(&format!(
                    "/pool_list?select=pool_id_bech32,ticker,margin,fixed_cost,active_stake,retiring_epoch\
                     &pool_status=eq.registered&order=pool_id_bech32.asc&limit={PAGE}&offset={}",
                    page * PAGE
                ))
                .await?;
            let full = rows.len() == PAGE;
            for row in rows {
                let lovelace = |field: &str| match &row[field] {
                    serde_json::Value::Null => Ok(0),
                    value => value
                        .as_str()
                        .and_then(|text| text.parse::<u64>().ok())
                        .or_decode("Koios pool: invalid amount"),
                };
                pools.push(CardanoPool {
                    id: row["pool_id_bech32"]
                        .as_str()
                        .filter(|id| id.starts_with("pool1"))
                        .or_decode("Koios pool: invalid id")?
                        .to_string(),
                    ticker: row["ticker"].as_str().map(str::to_string),
                    margin: row["margin"]
                        .as_f64()
                        .or_decode("Koios pool: invalid margin")?,
                    fixed_cost: lovelace("fixed_cost")?,
                    active_stake: lovelace("active_stake")?,
                    retiring: !row["retiring_epoch"].is_null(),
                });
            }
            if !full {
                return Ok(pools);
            }
        }
        Err(ApiError::decode("Koios: more pools than read"))
    }

    /// The registered DReps, with each one's voting power and whether it
    /// votes, and the name its metadata gives the `named` with the most
    /// power.
    pub(crate) async fn fetch_dreps(&self, named: usize) -> Result<Vec<CardanoDrepInfo>, ApiError> {
        let mut ids = Vec::new();
        for page in 0..PAGES {
            let rows: Vec<serde_json::Value> = self
                .get(&format!(
                    "/drep_list?select=drep_id&registered=eq.true&order=drep_id.asc&limit={PAGE}&offset={}",
                    page * PAGE
                ))
                .await?;
            let full = rows.len() == PAGE;
            for row in rows {
                ids.push(
                    row["drep_id"]
                        .as_str()
                        .or_decode("Koios DRep: invalid id")?
                        .to_string(),
                );
            }
            if !full {
                break;
            }
        }
        let mut dreps = Vec::new();
        for chunk in ids.chunks(500) {
            let rows: Vec<serde_json::Value> = self
                .post("/drep_info", &serde_json::json!({"_drep_ids": chunk}))
                .await?;
            for row in rows {
                let id = row["drep_id"]
                    .as_str()
                    .or_decode("Koios DRep: invalid id")?;
                if !chunk.iter().any(|asked| asked == id) {
                    return Err(ApiError::decode("Koios DRep: one not asked for"));
                }
                dreps.push(CardanoDrepInfo {
                    id: id.to_string(),
                    active: row["active"]
                        .as_bool()
                        .or_decode("Koios DRep: invalid status")?,
                    voting_power: row["amount"]
                        .as_str()
                        .and_then(|text| text.parse().ok())
                        .or_decode("Koios DRep: invalid voting power")?,
                    name: None,
                });
            }
        }
        dreps.sort_by(|a, b| {
            (b.active, b.voting_power, &a.id).cmp(&(a.active, a.voting_power, &b.id))
        });
        let top: Vec<&str> = dreps
            .iter()
            .take(named)
            .map(|drep| drep.id.as_str())
            .collect();
        if !top.is_empty() {
            let rows: Vec<serde_json::Value> = self
                .post("/drep_metadata", &serde_json::json!({"_drep_ids": top}))
                .await?;
            for row in rows {
                // CIP-119's `givenName`, a string or a JSON-LD `@value`.
                let name = &row["meta_json"]["body"]["givenName"];
                let name = name
                    .as_str()
                    .or_else(|| name["@value"].as_str())
                    .map(str::trim)
                    .filter(|name| !name.is_empty());
                if let (Some(name), Some(drep)) = (
                    name,
                    dreps
                        .iter_mut()
                        .find(|drep| row["drep_id"].as_str() == Some(drep.id.as_str())),
                ) {
                    drep.name = Some(name.chars().take(80).collect());
                }
            }
        }
        Ok(dreps)
    }

    /// Fetch current slot from the latest block.
    pub async fn fetch_latest_slot(&self) -> Result<u64, ApiError> {
        #[derive(Deserialize)]
        struct Tip {
            abs_slot: u64,
        }
        let tips: Vec<Tip> = self.get("/tip").await?;
        tips.into_iter()
            .next()
            .map(|t| t.abs_slot)
            .or_decode("tip: empty response")
    }
}

/// Rows a Koios list returns at most per request, and the most requests a
/// list read makes.
const PAGE: usize = 1000;
const PAGES: usize = 10;

/// A registered stake pool, as Koios lists it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CardanoPool {
    /// `pool1…`.
    pub id: String,
    pub ticker: Option<String>,
    /// The share of rewards it keeps, 0 to 1.
    pub margin: f64,
    /// What it keeps each epoch before the margin, in lovelace.
    pub fixed_cost: u64,
    /// What it stakes this epoch, in lovelace.
    pub active_stake: u64,
    /// Whether it has announced its retirement.
    pub retiring: bool,
}

/// A registered DRep, as Koios reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CardanoDrepInfo {
    /// CIP-129 `drep1…`.
    pub id: String,
    /// Whether it has voted recently enough to count.
    pub active: bool,
    /// The stake delegated to it, in lovelace.
    pub voting_power: u64,
    /// Its metadata's name, where read.
    pub name: Option<String>,
}

/// What Koios `account_info` reports for a stake address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CardanoStakeAccount {
    /// Whether the stake key is registered: only a registered key delegates
    /// and earns.
    pub registered: bool,
    /// Rewards earned and not yet withdrawn, in lovelace.
    pub rewards_available: u64,
    /// Everything the key stakes, in lovelace: what its addresses hold and
    /// its rewards.
    pub total_balance: u64,
    /// The deposit its registration paid, which deregistering refunds.
    pub deposit: u64,
    /// The pool it delegates to, as `pool1…`.
    pub delegated_pool: Option<String>,
    /// The DRep it delegates its vote to, as `drep1…` or one of the
    /// predefined `drep_always_abstain` and `drep_always_no_confidence`.
    pub delegated_drep: Option<String>,
}

/// `account_info`'s one row for `stake_address`. A stake address the chain
/// has never seen has no row: unregistered, with nothing earned.
fn cardano_stake_account(
    rows: &[serde_json::Value],
    stake_address: &str,
) -> Result<CardanoStakeAccount, ApiError> {
    let Some(row) = rows.first() else {
        return Ok(CardanoStakeAccount {
            registered: false,
            rewards_available: 0,
            total_balance: 0,
            deposit: 0,
            delegated_pool: None,
            delegated_drep: None,
        });
    };
    if rows.len() != 1 || row["stake_address"].as_str() != Some(stake_address) {
        return Err(ApiError::decode("Koios account: stake address mismatch"));
    }
    let registered = match row["status"].as_str() {
        Some("registered") => true,
        Some("not registered") => false,
        _ => return Err(ApiError::decode("Koios account: unknown status")),
    };
    let named = |field: &str| -> Result<Option<String>, ApiError> {
        match &row[field] {
            serde_json::Value::Null => Ok(None),
            value => Ok(Some(
                value
                    .as_str()
                    .filter(|name| !name.is_empty())
                    .or_decode("Koios account: invalid delegation")?
                    .to_string(),
            )),
        }
    };
    let lovelace = |field: &str| -> Result<u64, ApiError> {
        row[field]
            .as_str()
            .and_then(|lovelace| lovelace.parse().ok())
            .or_decode("Koios account: invalid amount")
    };
    Ok(CardanoStakeAccount {
        registered,
        rewards_available: lovelace("rewards_available")?,
        total_balance: lovelace("total_balance")?,
        deposit: lovelace("deposit")?,
        delegated_pool: named("delegated_pool")?,
        delegated_drep: named("delegated_drep")?,
    })
}

fn cardano_transaction_status(
    rows: &[serde_json::Value],
    hash: &str,
) -> Result<crate::api::transaction_status::TransactionStatus, ApiError> {
    use crate::api::transaction_status::TransactionStatus;
    let Some(row) = rows.first() else {
        return Ok(TransactionStatus::Pending);
    };
    if rows.len() != 1
        || !row["tx_hash"]
            .as_str()
            .is_some_and(|actual| actual.eq_ignore_ascii_case(hash))
    {
        return Err(ApiError::decode(
            "Cardano status: transaction hash mismatch",
        ));
    }
    // Koios 1.4 reports each Plutus script's phase-2 result; a transaction
    // that runs none cannot fail phase 2, so being in a block is success.
    let contracts = row["plutus_contracts"]
        .as_array()
        .or_decode("Cardano status: missing Plutus contracts")?;
    let mut succeeded = true;
    for contract in contracts {
        succeeded &= contract["valid_contract"]
            .as_bool()
            .or_decode("Cardano status: missing contract validation result")?;
    }
    Ok(TransactionStatus::Confirmed {
        succeeded,
        block: Some(
            row["block_height"]
                .as_u64()
                .or_decode("Cardano status: missing block height")?,
        ),
    })
}

impl KoiosClient {
    /// Submit a CBOR-encoded signed transaction.
    pub async fn submit_tx(&self, cbor_hex: &str) -> Result<String, ApiError> {
        let cbor_bytes = hex::decode(cbor_hex)
            .map_err(|e| ApiError::InvalidInput(format!("hex decode: {e}")))?;
        race(&self.endpoints, |base| {
            let cbor_bytes = cbor_bytes.clone();
            let url = format!("{}/submittx", base.trim_end_matches('/'));
            async move {
                // Koios submit-api accepts raw CBOR and returns a JSON transaction hash.
                let (status, body) = HttpClient::shared()
                    .post_bytes(
                        &url,
                        "application/cbor",
                        cbor_bytes,
                        RetryProfile::ChainWrite,
                    )
                    .await?;
                if status != 202 {
                    return Err(ApiError::decode(format!(
                        "Koios submission: expected HTTP 202, received {status}"
                    )));
                }
                let txid: String = serde_json::from_slice(&body)
                    .map_err(|e| ApiError::Decode(format!("Koios transaction id: {e}")))?;
                if txid.len() != 64 || !txid.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(ApiError::Decode(
                        "Koios submission returned an invalid transaction id".into(),
                    ));
                }
                Ok(txid)
            }
        })
        .await
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;

    const ME: &str = "addr1qx2kd28nq8ac5prwg32hhvudlwggpgfp8utlyqxu6wqgz62f79qsdmm5dsknt9ecr5w468r9ey0fxwkdrwh08ly3tu9sy0f4qd";
    const THEM: &str = "addr1q8zup8m9ue3p98kxlxl9q8rnyan8hw3ul282tsl9s326dfj088lvedv4zckcj24arcpasr0gua4c5gq4zw2rpcpjk2lq8cmd9l";

    /// Shape of Koios `tx_info` with `_inputs`.
    #[test]
    fn amounts_are_the_addresses_net_change() {
        let txs: Vec<KoiosTxInfo> = serde_json::from_value(serde_json::json!([{
            "tx_hash": "send", "block_height": 2, "tx_timestamp": 200, "fee": "170000",
            "inputs": [{"payment_addr": {"bech32": ME}, "value": "10000000"}],
            "outputs": [
                {"payment_addr": {"bech32": THEM}, "value": "3000000"},
                {"payment_addr": {"bech32": ME}, "value": "6830000"}
            ]
        }, {
            "tx_hash": "receive", "block_height": 1, "tx_timestamp": 100, "fee": "170000",
            "inputs": [{"payment_addr": {"bech32": THEM}, "value": "9000000"}],
            "outputs": [
                {"payment_addr": {"bech32": ME}, "value": "2000000"},
                {"payment_addr": {"bech32": THEM}, "value": "6830000"}
            ]
        }]))
        .unwrap();
        let entries =
            cardano_history_from_transactions(txs, &[ME.into()], None, &Default::default())
                .unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].txid, "send");
        assert!(!entries[0].is_incoming);
        assert_eq!(entries[0].amount_lovelace, -3_170_000, "net of the change");
        assert_eq!(entries[1].txid, "receive");
        assert!(entries[1].is_incoming);
        assert_eq!(entries[1].amount_lovelace, 2_000_000);
    }

    /// A lovelace value or fee the provider sent malformed is refused, not
    /// read as 0.
    #[test]
    fn a_malformed_value_or_fee_is_refused_rather_than_read_as_zero() {
        for (value, fee) in [("1x", "170000"), ("2000000", "")] {
            let txs: Vec<KoiosTxInfo> = serde_json::from_value(serde_json::json!([{
                "tx_hash": "bad", "block_height": 1, "tx_timestamp": 100, "fee": fee,
                "inputs": [{"payment_addr": {"bech32": THEM}, "value": "9000000"}],
                "outputs": [{"payment_addr": {"bech32": ME}, "value": value}]
            }]))
            .unwrap();
            assert!(
                matches!(
                    cardano_history_from_transactions(txs, &[ME.into()], None, &Default::default()),
                    Err(ApiError::Decode(_))
                ),
                "{value} {fee}"
            );
        }
    }

    /// Each native asset is its own row, net of what came back as change,
    /// at the asset's decimals.
    #[test]
    fn native_assets_are_their_own_rows() {
        let asset = |name: &str, quantity: &str| serde_json::json!({"policy_id": "aa".repeat(28), "asset_name": name, "quantity": quantity});
        let txs: Vec<KoiosTxInfo> = serde_json::from_value(serde_json::json!([{
            "tx_hash": "tokens", "block_height": 3, "tx_timestamp": 300, "fee": "180000",
            "inputs": [{"payment_addr": {"bech32": ME}, "value": "5000000",
                        "asset_list": [asset("0102", "100"), asset("", "7")]}],
            "outputs": [
                {"payment_addr": {"bech32": THEM}, "value": "1200000", "asset_list": [asset("0102", "40")]},
                {"payment_addr": {"bech32": ME}, "value": "3620000",
                 "asset_list": [asset("0102", "60"), asset("", "7")]}
            ]
        }]))
        .unwrap();
        let token = CardanoAssetId::new(&"aa".repeat(28), "0102").unwrap();
        let entries = cardano_history_from_transactions(
            txs,
            &[ME.into()],
            None,
            &[(token.clone(), 2)].into(),
        )
        .unwrap();
        // The ADA row, and one row for the asset that left: 0.40 at two places.
        assert_eq!(entries.len(), 2, "{entries:?}");
        assert_eq!(entries[0].amount_lovelace, -1_380_000);
        assert_eq!(
            entries[1].contract.as_deref(),
            Some(token.identifier().as_str())
        );
        assert_eq!(entries[1].amount_display.as_deref(), Some("0.4"));
        assert!(!entries[1].is_incoming);
    }

    /// A smart wallet adds rows for the registered policies it holds, and
    /// none for its ADA or for a policy the registry does not list.
    #[test]
    fn a_smart_wallet_adds_its_registered_tokens() {
        const SMART: &str = "addr1z8v36z8rs8uwl90lhvlcqj8syrtnv80d3uatlhmxcf06swq0m3uqqg7che7fluaxhhqd35ajvw7sesfyfrzqjj80hapqwk7s4u";
        let asset = |policy: &str, quantity: &str| serde_json::json!({"policy_id": policy.repeat(28), "asset_name": "01", "quantity": quantity});
        let txs: Vec<KoiosTxInfo> = serde_json::from_value(serde_json::json!([{
            "tx_hash": "programmable", "block_height": 4, "tx_timestamp": 400, "fee": "300000",
            "inputs": [{"payment_addr": {"bech32": THEM}, "value": "9000000",
                        "asset_list": [asset("bb", "10"), asset("cc", "5")]}],
            "outputs": [
                {"payment_addr": {"bech32": SMART}, "value": "1500000",
                 "asset_list": [asset("bb", "10"), asset("cc", "5")]},
                {"payment_addr": {"bech32": THEM}, "value": "7200000"}
            ]
        }]))
        .unwrap();
        let registered = std::collections::BTreeSet::from([[0xbb; 28]]);
        let entries = cardano_history_from_transactions(
            txs,
            &[ME.into()],
            Some((SMART, &registered)),
            &Default::default(),
        )
        .unwrap();
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert_eq!(
            entries[0].contract.as_deref(),
            Some(format!("{}.01", "bb".repeat(28)).as_str())
        );
        assert_eq!(entries[0].amount_display.as_deref(), Some("10"));
        assert!(entries[0].is_incoming);
        assert_eq!(entries[0].amount_lovelace, 0);
    }

    #[test]
    fn asset_decimals_prefer_cip_68_then_the_registry() {
        let cip68 = serde_json::json!({"cip68_metadata": {"333": {"fields": [{"map": [
            {"k": {"bytes": "646563696d616c73"}, "v": {"int": 6}}]}, {"int": 1}], "constructor": 0}},
            "token_registry_metadata": {"decimals": 2}});
        assert_eq!(asset_decimals(&cip68).unwrap(), 6);
        let registry =
            serde_json::json!({"cip68_metadata": null, "token_registry_metadata": {"decimals": 2}});
        assert_eq!(asset_decimals(&registry).unwrap(), 2);
        assert_eq!(
            asset_decimals(&serde_json::json!({"token_registry_metadata": null})).unwrap(),
            0
        );
        assert!(
            asset_decimals(&serde_json::json!({"token_registry_metadata": {"decimals": 99}}))
                .is_err()
        );
    }

    /// A lovelace or asset amount outside 64 bits, or totals that overflow
    /// what a row holds, are refused rather than panicking.
    #[test]
    fn amounts_that_overflow_are_refused() {
        let max = u64::MAX.to_string();
        let tx = |value: &str, quantity: &str| -> Vec<KoiosTxInfo> {
            serde_json::from_value(serde_json::json!([{
                "tx_hash": "t", "block_height": 1, "tx_timestamp": 1, "fee": "1",
                "outputs": [
                    {"payment_addr": {"bech32": ME}, "value": value, "asset_list": [
                        {"policy_id": "00".repeat(28), "asset_name": "", "quantity": quantity}
                    ]},
                    {"payment_addr": {"bech32": ME}, "value": value}
                ]
            }]))
            .unwrap()
        };
        let read =
            |txs| cardano_history_from_transactions(txs, &[ME.into()], None, &Default::default());
        assert!(read(tx("1", "1")).is_ok());
        assert!(read(tx(&max, "1")).is_err());
        assert!(read(tx("340282366920938463463374607431768211455", "1")).is_err());
        assert!(read(tx("1", "340282366920938463463374607431768211455")).is_err());
    }
}

#[cfg(test)]
mod cip113_tests {
    use super::*;
    use std::sync::Arc;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_json, method, path},
    };

    const OWNER: &str = "addr1qy8ac7qqy0vtulyl7wntmsxc6wex80gvcyjy33qffrhm7sh927ysx5sftuw0dlft05dz3c7revpf7jx0xnlcjz3g69mq4afdhv";
    const SMART: &str = "addr1z8v36z8rs8uwl90lhvlcqj8syrtnv80d3uatlhmxcf06swq0m3uqqg7che7fluaxhhqd35ajvw7sesfyfrzqjj80hapqwk7s4u";
    const POLICY: &str = "01c24df7941f8b5856762fcc8aa0bb61a8c24f0911ed6aef474034d0";

    fn deployment() -> &'static crate::registry::cip113::Deployment {
        crate::registry::Chain::Cardano.cip113_deployment().unwrap()
    }

    fn datum() -> String {
        let vectors: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/cip113.json")).unwrap();
        vectors["registry_nodes"][0]["datum"]
            .as_str()
            .unwrap()
            .to_string()
    }

    fn node_row(address: &str, nft_name: &str, datum: &str) -> serde_json::Value {
        serde_json::json!({
            "tx_hash": "8ee8f76ee5c8c119bd1ee61344eb07f813b8318f0d62cc969ed89791f23497e4", "tx_index": 2,
            "address": address, "value": "2030010",
            "asset_list": [{"policy_id": hex::encode(deployment().registry), "asset_name": nft_name, "quantity": "1"}],
            "inline_datum": {"bytes": datum}
        })
    }

    fn policies() -> std::collections::BTreeSet<[u8; 28]> {
        [hex::decode(POLICY).unwrap().try_into().unwrap()].into()
    }

    #[test]
    fn a_node_is_checked_against_the_registry_and_its_policy() {
        let registry = deployment().registry_address(true).unwrap();
        let read =
            |row: serde_json::Value| registry_nodes(&[row], deployment(), &registry, &policies());
        let nodes = read(node_row(&registry, POLICY, &datum())).unwrap();
        assert_eq!(nodes.len(), 1);
        // A node NFT anywhere but the registry script proves nothing.
        assert!(read(node_row(OWNER, POLICY, &datum())).is_err());
        // A policy nobody asked about, or a datum of another policy.
        assert!(read(node_row(&registry, &"ab".repeat(28), &datum())).is_err());
        let other = datum().replace(POLICY, &"ab".repeat(28));
        assert!(read(node_row(&registry, POLICY, &other)).is_err());
        let mut no_datum = node_row(&registry, POLICY, &datum());
        no_datum["inline_datum"] = serde_json::Value::Null;
        assert!(read(no_datum).is_err());
    }

    #[tokio::test]
    async fn holdings_are_the_smart_wallets_registered_assets() {
        let server = MockServer::start().await;
        let client = KoiosClient::new(Arc::new(vec![server.uri()]));
        let registry = deployment().registry_address(true).unwrap();
        Mock::given(method("POST"))
            .and(path("/address_utxos"))
            .and(body_json(serde_json::json!({"_addresses": [SMART], "_extended": true})))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                {"address": SMART, "tx_hash": "a", "tx_index": 0, "value": "1500000", "is_spent": false, "asset_list": [
                    {"policy_id": POLICY, "asset_name": "5257", "quantity": "995"},
                    {"policy_id": "ab".repeat(28), "asset_name": "", "quantity": "7"}
                ]}
            ])))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/asset_utxos"))
            .and(body_json(serde_json::json!({"_asset_list": [
                [hex::encode(deployment().registry), POLICY],
                [hex::encode(deployment().registry), "ab".repeat(28)]
            ], "_extended": true})))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([node_row(
                    &registry,
                    POLICY,
                    &datum()
                )])),
            )
            .mount(&server)
            .await;
        let held = client
            .fetch_cip113_holdings(crate::registry::Chain::Cardano, OWNER)
            .await
            .unwrap();
        assert_eq!(
            held.into_iter().collect::<Vec<_>>(),
            [(CardanoAssetId::new(POLICY, "5257").unwrap(), 995)]
        );
        // An address with no Shelley payment credential has no smart wallet,
        // and a network with no deployment none either.
        assert!(
            client
                .fetch_cip113_holdings(
                    crate::registry::Chain::Cardano,
                    "Ae2tdPwUPEZFRbyhz3cpfC2CumGzNkFBN2L42rcUc2yjQpEkxDbkPodpMAi"
                )
                .await
                .unwrap()
                .is_empty()
        );
    }
}

#[cfg(test)]
mod keyless_submission_tests {
    use super::*;
    use std::sync::Arc;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_bytes, header, method, path},
    };

    #[tokio::test]
    async fn utxos_carry_their_assets_and_require_complete_asset_lists() {
        let server = MockServer::start().await;
        let client = KoiosClient::new(Arc::new(vec![server.uri()]));
        Mock::given(method("POST"))
            .and(path("/address_utxos"))
            .and(wiremock::matchers::body_json(serde_json::json!({"_addresses":["mixed"],"_extended":true})))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                {"address":"mixed","tx_hash":"tokens","tx_index":0,"value":"10000000","is_spent":false,"asset_list":[{"policy_id":"ab".repeat(28),"asset_name":"cafe","quantity":"2"}]},
                {"address":"mixed","tx_hash":"ada","tx_index":1,"value":"5000000","is_spent":false,"asset_list":[]},
                {"address":"mixed","tx_hash":"spent","tx_index":0,"value":"1000000","is_spent":true,"asset_list":[]}
            ])))
            .mount(&server).await;
        let mixed = client.fetch_utxos(&["mixed".into()]).await.unwrap();
        assert_eq!(mixed.len(), 2, "a spent output is not one to spend");
        assert_eq!(mixed[0].assets[0].quantity, "2");
        assert!(mixed[1].assets.is_empty());
        Mock::given(method("POST"))
            .and(path("/address_utxos"))
            .and(wiremock::matchers::body_json(
                serde_json::json!({"_addresses":["incomplete"],"_extended":true}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                {"tx_hash":"unknown-assets","tx_index":0,"value":"10000000","is_spent":false}
            ])))
            .mount(&server)
            .await;
        assert!(client.fetch_utxos(&["incomplete".into()]).await.is_err());
    }

    #[tokio::test]
    async fn koios_receives_raw_cbor_without_credentials_and_requires_a_transaction_id() {
        let server = MockServer::start().await;
        let client = KoiosClient::new(Arc::new(vec![server.uri()]));
        let txid = "ab".repeat(32);
        Mock::given(method("POST"))
            .and(path("/submittx"))
            .and(header("content-type", "application/cbor"))
            .and(body_bytes(vec![0x81, 0x00]))
            .respond_with(ResponseTemplate::new(202).set_body_json(&txid))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(client.submit_tx("8100").await.unwrap(), txid);
        let requests = server.received_requests().await.unwrap();
        assert!(!requests[0].headers.contains_key("authorization"));
        assert!(!requests[0].headers.contains_key("project_id"));
        assert!(requests[0].url.query().is_none());
        server.reset().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(202).set_body_json(""))
            .mount(&server)
            .await;
        assert!(
            client
                .submit_tx("8100")
                .await
                .unwrap_err()
                .to_string()
                .contains("invalid transaction id")
        );
        server.reset().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(400).set_body_string("invalid transaction"))
            .mount(&server)
            .await;
        assert!(client.submit_tx("8100").await.is_err());
    }
}

#[cfg(test)]
mod transaction_status_tests {
    use super::*;
    use crate::api::transaction_status::TransactionStatus;
    use serde_json::json;

    #[test]
    fn exact_transaction_contract_result_controls_confirmation() {
        assert_eq!(
            cardano_transaction_status(&[], "h").unwrap(),
            TransactionStatus::Pending
        );
        // Koios 1.4's answers: a script failing phase 2, scripts all
        // passing, and no script at all (2026-11-26).
        let row =
            |contracts| json!({"tx_hash":"h","block_height":100,"plutus_contracts":contracts});
        for (contracts, succeeded) in [
            (
                json!([{"valid_contract":true},{"valid_contract":false}]),
                false,
            ),
            (json!([{"valid_contract":true}]), true),
            (json!([]), true),
        ] {
            assert_eq!(
                cardano_transaction_status(&[row(contracts)], "h").unwrap(),
                TransactionStatus::Confirmed {
                    succeeded,
                    block: Some(100)
                }
            );
        }
        assert!(cardano_transaction_status(&[row(json!([]))], "other").is_err());
        // An answer without the contracts, or a contract without its
        // result, is not a success.
        for unsaid in [json!({"tx_hash":"h","block_height":100}), row(json!([{}]))] {
            assert!(cardano_transaction_status(&[unsaid], "h").is_err());
        }
    }
}

#[cfg(test)]
mod stake_account_tests {
    use super::*;
    use serde_json::json;

    const STAKE: &str = "stake1u8j40zgr2gy4788kl54h6x3gu0pukq5lfr8nflufpg5dzaskqlx2l";

    #[test]
    fn account_info_reports_registration_rewards_and_delegation() {
        let row = json!({"stake_address": STAKE, "status": "registered",
            "delegated_pool": "pool1pu5jlj4q9w9jlxeu370a3c9myx47md5j5m2str0naunn2q3lkdy",
            "delegated_drep": "drep_always_abstain", "total_balance": "9000000",
            "rewards": "1500000", "withdrawals": "500000", "rewards_available": "1000000",
            "deposit": "2000000"});
        assert_eq!(
            cardano_stake_account(std::slice::from_ref(&row), STAKE).unwrap(),
            CardanoStakeAccount {
                registered: true,
                rewards_available: 1_000_000,
                total_balance: 9_000_000,
                deposit: 2_000_000,
                delegated_pool: Some(
                    "pool1pu5jlj4q9w9jlxeu370a3c9myx47md5j5m2str0naunn2q3lkdy".into()
                ),
                delegated_drep: Some("drep_always_abstain".into()),
            }
        );
        // Never seen on chain: no row.
        assert_eq!(
            cardano_stake_account(&[], STAKE).unwrap(),
            CardanoStakeAccount {
                registered: false,
                rewards_available: 0,
                total_balance: 0,
                deposit: 0,
                delegated_pool: None,
                delegated_drep: None,
            }
        );
        let deregistered = json!({"stake_address": STAKE, "status": "not registered",
            "delegated_pool": null, "delegated_drep": null, "rewards_available": "0",
            "total_balance": "0", "deposit": "0"});
        assert!(
            !cardano_stake_account(&[deregistered], STAKE)
                .unwrap()
                .registered
        );
        // Another address's row, two rows, or a field that is not what
        // Koios writes are refused rather than shown.
        let mut other = row.clone();
        other["stake_address"] = json!("stake1other");
        assert!(cardano_stake_account(&[other], STAKE).is_err());
        assert!(cardano_stake_account(&[row.clone(), row.clone()], STAKE).is_err());
        for (field, value) in [
            ("status", json!("retired")),
            ("rewards_available", json!(1000000)),
            ("delegated_pool", json!(7)),
        ] {
            let mut bad = row.clone();
            bad[field] = value;
            assert!(cardano_stake_account(&[bad], STAKE).is_err(), "{field}");
        }
    }
}

#[cfg(test)]
mod nft_tests {
    use super::*;
    use crate::registry::NftStandard;
    use serde_json::json;

    const POLICY: &str = "d5e6bf0500378d4f0da4e8dde6becec7621cd8cbf5cbb9b87013d4cc";

    fn nft(info: serde_json::Value, name: &str) -> Option<CardanoNft> {
        cardano_nft(&info, &CardanoAssetId::new(POLICY, name).unwrap())
    }

    fn named(standard: NftStandard, name: Option<&str>) -> Option<CardanoNft> {
        Some(CardanoNft {
            standard,
            name: name.map(str::to_string),
        })
    }

    /// CIP-25: one minted, described under label 721 by policy and by name,
    /// as text (version 1) or hex (version 2, also written `0x…`); a name
    /// past 64 bytes is the list of its parts.
    #[test]
    fn a_cip25_nft_is_one_of_a_kind_described_under_label_721() {
        // "SpaceBud0", as Koios answered for it (2026-12-02).
        let name = "537061636542756430";
        let described = |key: &str, entry: serde_json::Value| json!({"total_supply": "1", "minting_tx_metadata": {"721": {POLICY: {key: entry}}}});
        let spacebud = Some("SpaceBud #0");
        for key in ["SpaceBud0", name, &format!("0x{name}")] {
            assert_eq!(
                nft(described(key, json!({"name": "SpaceBud #0"})), name),
                named(NftStandard::Cip25, spacebud),
                "{key}"
            );
        }
        assert_eq!(
            nft(
                described("SpaceBud0", json!({"name": ["Space", "Bud #0"]})),
                name
            ),
            named(NftStandard::Cip25, spacebud)
        );
        // A name of only spaces, or none, is no name; a long one is cut at
        // a hundred characters.
        for unnamed in [json!({"name": "  "}), json!({"image": "ipfs://x"})] {
            assert_eq!(
                nft(described("SpaceBud0", unnamed), name),
                named(NftStandard::Cip25, None)
            );
        }
        let long = "x".repeat(150);
        assert_eq!(
            nft(described("SpaceBud0", json!({"name": long})), name),
            named(NftStandard::Cip25, Some(&long[..100]))
        );
        // More than one minted, or no entry for this asset or its policy,
        // is not an NFT.
        let mut many = described("SpaceBud0", json!({"name": "SpaceBud #0"}));
        many["total_supply"] = json!("2");
        assert_eq!(nft(many, name), None);
        assert_eq!(
            nft(described("SpaceBud1", json!({"name": "SpaceBud #1"})), name),
            None
        );
        assert_eq!(
            nft(
                json!({"total_supply": "1", "minting_tx_metadata": {"721": {}}}),
                name
            ),
            None
        );
        assert_eq!(nft(json!({"total_supply": "1"}), name), None);
    }

    /// CIP-68: an asset named under label 222 is an NFT, named by its
    /// reference datum's `name`; without a datum it is one still, unnamed.
    #[test]
    fn a_cip68_nft_is_named_under_label_222_by_its_reference_datum() {
        // The handle "$--0--", as Koios answered for it (2026-12-02).
        let handle = "000de1402d2d302d2d";
        let datum = json!({"cip68_metadata": {"222": {"constructor": 0, "fields": [{"map": [
            {"k": {"bytes": "696d616765"}, "v": {"bytes": "697066733a2f2f78"}},
            {"k": {"bytes": "6e616d65"}, "v": {"bytes": "242d2d302d2d"}}]}, {"int": 1}]}}});
        assert_eq!(
            nft(datum, handle),
            named(NftStandard::Cip68, Some("$--0--"))
        );
        assert_eq!(
            nft(serde_json::Value::Null, handle),
            named(NftStandard::Cip68, None)
        );
        // Label 333 is a fungible CIP-68 token, and label 100 the reference
        // NFT a script holds.
        assert_eq!(nft(json!({"total_supply": "1000"}), "0014df102d2d"), None);
        assert_eq!(nft(serde_json::Value::Null, "000643b02d2d"), None);
    }
}

#[cfg(test)]
mod protocol_params_tests {
    use super::*;
    use serde_json::json;

    /// Mainnet's row for epoch 674, read from api.koios.rest.
    fn mainnet() -> serde_json::Value {
        json!({"epoch_no": 674, "min_fee_a": 44, "min_fee_b": 155381,
            "coins_per_utxo_size": "4310", "max_tx_size": 16384, "max_val_size": 5000})
    }

    /// A fee parameter one server states is paid as written: each is read up
    /// to the constitution's ceiling and refused past it, where any number
    /// was signed.
    #[test]
    fn a_fee_parameter_above_the_constitution_is_refused() {
        assert_eq!(
            protocol_params(&mainnet()).unwrap(),
            CardanoProtocolParams {
                fee_per_byte: 44,
                fee_fixed: 155_381,
                coins_per_utxo_byte: 4_310,
                max_tx_size: 16_384,
                max_value_size: 5_000,
            }
        );
        for (name, ceiling) in [
            ("min_fee_a", MAX_FEE_PER_BYTE),
            ("min_fee_b", MAX_FEE_FIXED),
            ("coins_per_utxo_size", MAX_COINS_PER_UTXO_BYTE),
        ] {
            let mut row = mainnet();
            row[name] = json!(ceiling);
            protocol_params(&row).unwrap();
            for above in [
                json!(ceiling + 1),
                json!((ceiling + 1).to_string()),
                json!(u64::MAX),
            ] {
                row[name] = above;
                assert!(
                    matches!(protocol_params(&row), Err(ApiError::Rejected(_))),
                    "{name}"
                );
            }
        }
    }
}
