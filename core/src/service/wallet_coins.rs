//! The addresses and coins behind an account-discovery UTXO wallet's balance.
//!
//! A Bitcoin-family wallet's balance is spread over the receive and change
//! addresses it has handed out; this is that spread, read from the network:
//! each owned address with its branch, whether it has been used and what it
//! holds, the next receive address, and every unspent output with its
//! confirmations. On Peercoin and Qtum a staking reward still maturing is in
//! the total and in no send, and says so, as is a Qtum coinstake output
//! paying the address's key rather than its address. On Bitcoin and
//! Fractal Bitcoin an output carrying an inscription or a rune is in the
//! total and in no plain send, and says what it carries. A coin the user
//! freezes stays out of every send until thawed. Read-only but for one step
//! a refresh takes as well: a reserved receive address found used is moved
//! past.

use super::*;

pub use crate::wallet_db::AddressBranch;

/// One address the wallet owns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct OwnedAddressCoins {
    pub address: String,
    /// `None` for an address known only from a transaction.
    pub branch: Option<AddressBranch>,
    pub index: Option<u32>,
    /// Whether it has ever received.
    pub used: bool,
    /// What its unspent outputs hold, as an exact decimal.
    pub balance: String,
}

/// One unspent output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct UnspentOutput {
    pub txid: String,
    pub vout: u32,
    pub address: String,
    pub amount: String,
    /// Blocks since it was mined, counting its own; 0 while unconfirmed.
    pub confirmations: u64,
    /// Why no send spends it, whatever the user chooses; `None` for a coin
    /// a send may spend.
    pub hold: Option<CoinHold>,
    /// Whether the user holds it back from every send.
    pub frozen: bool,
}

/// Why no send spends an output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Enum)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum CoinHold {
    /// A Peercoin or Qtum staking reward still maturing, or a Qtum output
    /// its signer does not spend.
    Maturing,
    /// It carries these inscriptions (`<txid>i<index>`), which a plain
    /// send would hand to its recipient or its fee.
    Inscribed { inscriptions: Vec<String> },
    /// The Ordinals indexer lists it as carrying runes or another asset.
    Assets,
    /// The Ordinals indexer lists no more of its address's outputs, so
    /// what it carries is unknown.
    Unlisted,
}

/// The addresses and coins behind a wallet's balance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WalletCoins {
    pub chain: Chain,
    pub symbol: String,
    /// Receive addresses by index, then change, then any known only from a
    /// transaction.
    pub addresses: Vec<OwnedAddressCoins>,
    /// The receive address the wallet hands out next.
    pub next_receive_address: Option<String>,
    /// Largest first.
    pub outputs: Vec<UnspentOutput>,
    /// What the outputs still maturing hold, as an exact decimal.
    pub maturing: String,
    pub tip_height: u64,
}

#[uniffi::export(async_runtime = "tokio")]
impl WalletService {
    /// The addresses and coins behind the wallet's balance, read from the
    /// network. Refuses a network whose indexer counts no confirmations.
    pub async fn wallet_coins(&self, wallet_id: String) -> Result<WalletCoins, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let wallet = this.stored_wallet(&wallet_id).await?;
            let chain = wallet.chain_id;
            if !chain.lists_account_coins() {
                return Err(SpectraBridgeError::refused(
                    "%@ wallets list no coins.",
                    [chain.chain_display_name()],
                ));
            }
            let mut places: HashMap<String, (AddressBranch, u32)> = this
                .keypool
                .read()
                .await
                .owned_on(chain)
                .iter()
                .filter(|row| row.wallet_id == wallet_id)
                .filter_map(|row| {
                    let branch = row.branch?;
                    Some((
                        row.address.clone(),
                        (branch, u32::try_from(row.branch_index?).ok()?),
                    ))
                })
                .collect();
            // The wallet's own address is the one its path ends at.
            if let (Some(address), Some(place)) = (
                wallet.address_on(chain),
                wallet.derivation_path.as_deref().and_then(path_place),
            ) {
                places.entry(address.to_string()).or_insert(place);
            }
            let addresses = this.known_utxo_addresses(wallet_id.clone(), chain).await?;
            let client = this.utxo_client(chain, &[EndpointCapability::Utxo]).await?;
            let ordinals = if chain.carries_ordinals() {
                Some(this.ordinals_client(chain).await?)
            } else {
                None
            };
            let frozen = this.frozen_outpoints(&wallet_id, chain).await?;
            let tip_height = client.fetch_tip_height().await?;
            let decimals = u32::from(chain.native_decimals());
            let verified = chain.matures_staking_rewards();
            let confirmations = |height: Option<u64>| {
                height
                    .filter(|height| *height <= tip_height)
                    .map_or(0, |height| tip_height - height + 1)
            };
            let reads = addresses.iter().map(|address| {
                let client = &client;
                let ordinals = ordinals.as_ref();
                async move {
                    let outputs: Vec<(String, u32, u64, u64, bool)> = if verified {
                        let own = crate::send::account_utxo::source_script(chain, address).ok();
                        client
                            .fetch_verified_outputs(address)
                            .await?
                            .into_iter()
                            .map(|output| {
                                let input = output.input;
                                let signed = chain.mainnet_counterpart() == Chain::Peercoin
                                    || own.as_ref() == Some(&input.script_pubkey);
                                (
                                    input.txid.to_string(),
                                    input.vout,
                                    input.value,
                                    confirmations(output.block_height),
                                    output.mature && signed,
                                )
                            })
                            .collect()
                    } else {
                        client
                            .fetch_utxos(address)
                            .await?
                            .into_iter()
                            .map(|utxo| {
                                let height =
                                    utxo.status.block_height.filter(|_| utxo.status.confirmed);
                                (
                                    utxo.txid,
                                    utxo.vout,
                                    utxo.value,
                                    confirmations(height),
                                    true,
                                )
                            })
                            .collect()
                    };
                    let used = !outputs.is_empty() || client.has_activity(address).await?;
                    let carried = match ordinals {
                        Some(ordinals) if !outputs.is_empty() => {
                            carried_assets(ordinals, address, &outputs).await?
                        }
                        _ => HashMap::new(),
                    };
                    let outputs = outputs
                        .into_iter()
                        .map(|(txid, vout, value, confirmations, mature)| {
                            let hold = if mature {
                                carried.get(&(txid.to_ascii_lowercase(), vout)).cloned()
                            } else {
                                Some(CoinHold::Maturing)
                            };
                            (txid, vout, value, confirmations, hold)
                        })
                        .collect::<Vec<_>>();
                    Ok::<_, crate::api::error::ApiError>((address.clone(), used, outputs))
                }
            });
            let read: Vec<_> = futures::future::try_join_all(reads).await?;
            let mut owned = Vec::new();
            let mut outputs = Vec::new();
            let mut maturing: u128 = 0;
            for (address, used, unspent) in read {
                let balance: u128 = unspent
                    .iter()
                    .map(|(_, _, value, _, _)| u128::from(*value))
                    .sum();
                let place = places.get(&address).copied();
                owned.push(OwnedAddressCoins {
                    address: address.clone(),
                    branch: place.map(|(branch, _)| branch),
                    index: place.map(|(_, index)| index),
                    used,
                    balance: crate::amount::decimal::from_units(balance, decimals),
                });
                for (txid, vout, value, confirmations, hold) in unspent {
                    if hold == Some(CoinHold::Maturing) {
                        maturing += u128::from(value);
                    }
                    let frozen = frozen.contains(&(txid.to_ascii_lowercase(), vout));
                    outputs.push((
                        value,
                        UnspentOutput {
                            txid,
                            vout,
                            address: address.clone(),
                            amount: crate::amount::decimal::from_units(u128::from(value), decimals),
                            confirmations,
                            hold,
                            frozen,
                        },
                    ));
                }
            }
            // The receive address handed out next must be unused: past one
            // that has received since it was reserved, as a refresh would.
            let used: std::collections::HashSet<&str> = owned
                .iter()
                .filter(|entry| entry.used)
                .map(|entry| entry.address.as_str())
                .collect();
            let mut next_receive_address = this
                .receive_address(wallet_id.clone(), chain, false)
                .await?;
            for _ in 0..100 {
                if !next_receive_address
                    .as_deref()
                    .is_some_and(|address| used.contains(address))
                {
                    break;
                }
                let Some(reserved) = this
                    .keypool_state(wallet_id.clone(), chain)
                    .await?
                    .reserved_receive_index
                else {
                    break;
                };
                if this
                    .advance_receive_index_if_current(wallet_id.clone(), chain, reserved)
                    .await?
                    .is_none()
                {
                    break;
                }
                next_receive_address = this.receive_address(wallet_id.clone(), chain, true).await?;
            }
            owned.sort_by_key(|entry| {
                (
                    entry.branch.map_or(2, |branch| branch as u8),
                    entry.index.unwrap_or(u32::MAX),
                )
            });
            outputs.sort_by_key(|output| std::cmp::Reverse(output.0));
            Ok(WalletCoins {
                chain,
                symbol: chain.coin_symbol().to_string(),
                addresses: owned,
                next_receive_address,
                outputs: outputs.into_iter().map(|(_, output)| output).collect(),
                maturing: crate::amount::decimal::from_units(maturing, decimals),
                tip_height,
            })
        })
        .await
    }

    /// Hold `txid:vout` back from every send of the wallet, or let sends
    /// spend it again. A coin chosen for a send while frozen is refused.
    pub async fn set_coin_frozen(
        &self,
        wallet_id: String,
        txid: String,
        vout: u32,
        frozen: bool,
    ) -> Result<(), SpectraBridgeError> {
        let chain = self.stored_wallet(&wallet_id).await?.chain_id;
        if !chain.lists_account_coins() {
            return Err(SpectraBridgeError::refused(
                "%@ wallets list no coins.",
                [chain.chain_display_name()],
            ));
        }
        let txid = txid
            .trim()
            .parse::<crate::api::utxo::Txid>()
            .map_err(|_| SpectraBridgeError::invalid("Invalid txid"))?
            .to_string();
        let db = self.bound_database().await?;
        tokio::task::spawn_blocking(move || {
            crate::wallet_db::frozen_coin_set(&db, &wallet_id, chain.str_id(), &txid, vout, frozen)
        })
        .await
        .map_err(SpectraBridgeError::failure)??;
        Ok(())
    }
}

impl WalletService {
    /// The outpoints (lowercase txid, vout) `wallet_id` holds back on
    /// `chain`.
    pub(in crate::service) async fn frozen_outpoints(
        &self,
        wallet_id: &str,
        chain: Chain,
    ) -> Result<std::collections::HashSet<(String, u32)>, SpectraBridgeError> {
        let db = self.bound_database().await?;
        let wallet_id = wallet_id.to_string();
        Ok(tokio::task::spawn_blocking(move || {
            crate::wallet_db::frozen_coins(&db, &wallet_id, chain.str_id())
        })
        .await
        .map_err(SpectraBridgeError::failure)??
        .into_iter()
        .collect())
    }
}

/// What each confirmed output of `address` among `outputs` carries besides
/// the coin, by (lowercase txid, vout), as the Ordinals indexer lists it: an
/// output it lists as carrying nothing is absent. An unconfirmed output is
/// not asked about; no send spends it yet.
async fn carried_assets(
    ordinals: &crate::api::unisat_open_api::UnisatOpenApiClient,
    address: &str,
    outputs: &[(String, u32, u64, u64, bool)],
) -> Result<HashMap<(String, u32), CoinHold>, crate::api::error::ApiError> {
    let key = |txid: &crate::api::utxo::Txid, vout: u32| (txid.to_string(), vout);
    let plain = ordinals.fetch_plain_outpoints(address).await?;
    let plain_keys: std::collections::HashSet<_> = plain
        .items
        .iter()
        .map(|(txid, vout)| key(txid, *vout))
        .collect();
    let unlisted: Vec<(String, u32)> = outputs
        .iter()
        .filter(|(_, _, _, confirmations, _)| *confirmations > 0)
        .map(|(txid, vout, ..)| (txid.to_ascii_lowercase(), *vout))
        .filter(|outpoint| !plain_keys.contains(outpoint))
        .collect();
    if unlisted.is_empty() {
        return Ok(HashMap::new());
    }
    let inscribed = ordinals.fetch_inscribed_outputs(address).await?;
    let by_outpoint: HashMap<_, _> = inscribed
        .items
        .iter()
        .map(|output| (key(&output.txid, output.vout), output))
        .collect();
    Ok(unlisted
        .into_iter()
        .map(|outpoint| {
            let hold = match by_outpoint.get(&outpoint) {
                Some(output) => CoinHold::Inscribed {
                    inscriptions: output
                        .inscriptions
                        .iter()
                        .map(|inscription| inscription.id.clone())
                        .collect(),
                },
                None if plain.complete && inscribed.complete => CoinHold::Assets,
                None => CoinHold::Unlisted,
            };
            (outpoint, hold)
        })
        .collect())
}

/// The branch and index a BIP-44-shaped path ends at: `…/0/7` is receive 7,
/// `…/1/3` change 3.
fn path_place(path: &str) -> Option<(AddressBranch, u32)> {
    use bitcoin::bip32::ChildNumber::Normal;
    let path = crate::derivation::bip32::parse_path(path).ok()?;
    let [.., Normal { index: branch }, Normal { index }] = path.as_ref() else {
        return None;
    };
    let branch = match branch {
        0 => AddressBranch::Receive,
        1 => AddressBranch::Change,
        _ => return None,
    };
    Some((branch, *index))
}

#[cfg(test)]
#[path = "tests/wallet_coins.rs"]
mod tests;
