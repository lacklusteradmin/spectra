//! What a wallet's account on its network holds and needs, where the network
//! keeps more than a balance: Tron's bandwidth and energy, the reserve XRP and
//! Stellar lock, a TON wallet's contract and state, what a Substrate balance
//! is made of, the storage a NEAR account pays for, and the stake address
//! where a Cardano base address's rewards and delegation live. Read from one
//! verified node each; the page that shows it is the wallet's Account.

use super::*;
use crate::api::endpoint::EndpointApi;

/// A TON account's lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum TonAccountState {
    /// The wallet contract runs; the account sends.
    Active,
    /// No contract yet: the first send deploys it with the message.
    Uninitialized,
    /// Frozen for unpaid storage until it is paid.
    Frozen,
}

/// A wallet's account on its network. Amounts are exact decimals of the
/// native coin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Enum)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum NetworkAccount {
    /// Tron's resources and what a transfer burns without them.
    Tron {
        /// Whether the account exists on the chain yet.
        activated: bool,
        bandwidth_available: u64,
        bandwidth_limit: u64,
        energy_available: u64,
        energy_limit: u64,
        /// TRX burned per bandwidth point a transaction lacks.
        bandwidth_price: String,
        /// TRX burned per energy unit a contract call lacks.
        energy_price: String,
        /// What a TRX transfer burns with no bandwidth left: its bytes at the
        /// bandwidth price.
        transfer_burn: String,
        /// What a TRC-20 transfer usually burns with no energy, and the most
        /// its signed fee limit lets it burn.
        token_transfer_burn: String,
        token_transfer_ceiling: String,
    },
    /// The reserve XRP and Stellar lock in an account.
    Reserve {
        exists: bool,
        balance: String,
        /// The reserve every account holds.
        base_reserve: String,
        /// What the account's owned objects (XRP) or subentries and
        /// sponsorships (Stellar) add.
        owned_objects: u64,
        object_reserve: String,
        /// Base plus objects: what the account must keep.
        total_reserve: String,
        /// What a send can move and pay fees with: the balance above the
        /// total reserve, less on Stellar what the account's open offers
        /// sell.
        spendable: String,
    },
    /// A TON wallet's contract and state.
    Ton {
        state: TonAccountState,
        /// The contract a node recognizes once deployed, such as `W5` or
        /// `v4R2`; `None` before.
        contract: Option<String>,
    },
    /// What a Substrate balance is made of.
    Substrate {
        free: String,
        reserved: String,
        frozen: String,
        /// The least an account may hold; below it the account is reaped.
        existential_deposit: String,
        /// What a transfer that keeps the account alive can move.
        transferable: String,
    },
    /// The storage a NEAR account's balance must cover.
    Near {
        storage_bytes: u64,
        /// NEAR per byte stored.
        storage_price: String,
        /// Stake locked in the account, which counts toward its storage.
        locked: String,
        /// What the liquid balance keeps for storage beyond that.
        storage_reserve: String,
    },
    /// The stake address a Cardano base address names, which holds its
    /// rewards and delegation apart from the address's own balance.
    Cardano {
        /// CIP-19 type 14 (`stake1…`, `stake_test1…`), or 15 for a script's
        /// stake credential.
        stake_address: String,
        /// Whether the stake key is registered: only a registered key
        /// delegates and earns.
        registered: bool,
        /// Rewards earned and not yet withdrawn; no balance counts them.
        rewards: String,
        /// The pool it delegates to, as `pool1…`.
        delegated_pool: Option<String>,
        /// The DRep it delegates its vote to, as `drep1…` or one of the
        /// predefined `drep_always_abstain` and `drep_always_no_confidence`.
        delegated_drep: Option<String>,
    },
}

/// A wallet's network account and the coin its amounts are in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WalletNetworkAccount {
    pub chain: Chain,
    pub symbol: String,
    pub account: NetworkAccount,
    /// Whether the wallet can close this account into another to recover its
    /// reserve: an XRP or Stellar account that exists, with keys to sign.
    pub closable: bool,
}

/// Whether core reads a network account for `wallet`: on a network that
/// keeps more than a balance, and on Cardano for an address that names a
/// stake credential, which a raw key's enterprise address does not.
pub(crate) fn has_network_account(wallet: &crate::store::state::WalletState) -> bool {
    let chain = wallet.chain_id;
    chain.keeps_network_account()
        && (chain.mainnet_counterpart() != Chain::Cardano
            || wallet
                .address_on(chain)
                .is_some_and(|address| matches!(cardano_stake_address(address), Ok(Some(_)))))
}

fn cardano_stake_address(address: &str) -> Result<Option<String>, SpectraBridgeError> {
    Ok(crate::derivation::cardano::cardano_stake_address(address)?)
}

fn no_stake_key() -> SpectraBridgeError {
    SpectraBridgeError::invalid(
        "This address names no stake key, so it has no rewards or delegation. A wallet imported from a key holds only a payment key.",
    )
}

#[uniffi::export(async_runtime = "tokio")]
impl WalletService {
    /// The wallet's account on its network, read from a verified node.
    /// Refuses a network whose account is only a balance.
    pub async fn wallet_network_account(
        &self,
        wallet_id: String,
    ) -> Result<WalletNetworkAccount, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let wallet = this.stored_wallet(&wallet_id).await?;
            let chain = wallet.chain_id;
            if !has_network_account(&wallet) {
                return Err(if chain.mainnet_counterpart() == Chain::Cardano {
                    no_stake_key()
                } else {
                    SpectraBridgeError::refused(
                        "A %@ account holds only its balance.",
                        [chain.chain_display_name()],
                    )
                });
            }
            let address = wallet
                .address_on(chain)
                .ok_or_else(|| {
                    SpectraBridgeError::failure("Wallet has no address on this network")
                })?
                .to_string();
            let decimals = u32::from(chain.native_decimals());
            let coin = |units: u128| crate::amount::decimal::from_units(units, decimals);
            let endpoints = this
                .endpoints_for(chain, &[EndpointCapability::Verification])
                .await?;
            let account = match chain.mainnet_counterpart() {
                Chain::Tron => {
                    let resources = TronHttpClient::new(endpoints)
                        .fetch_account_resources(&address)
                        .await?;
                    let bandwidth = |transfer| -> Result<u64, SpectraBridgeError> {
                        // Any block measures the same: a block id leads
                        // with its number, as Tron requires.
                        let mut id = [0; 32];
                        id[..8].copy_from_slice(&1u64.to_be_bytes());
                        let reference = crate::api::tron_http::BlockReference {
                            number: 1,
                            id,
                            timestamp_ms: 1,
                        };
                        Ok(
                            crate::send::tron::prepare_transfer(&address, transfer, reference)?
                                .bandwidth_bytes()?,
                        )
                    };
                    let transfer_bytes = bandwidth(crate::send::tron::Transfer::Native {
                        to: &address,
                        amount: 1,
                    })?;
                    let free = resources
                        .free_bandwidth_limit
                        .saturating_sub(resources.free_bandwidth_used);
                    let staked = resources
                        .staked_bandwidth_limit
                        .saturating_sub(resources.staked_bandwidth_used);
                    NetworkAccount::Tron {
                        activated: resources.activated,
                        bandwidth_available: free + staked,
                        bandwidth_limit: resources.free_bandwidth_limit
                            + resources.staked_bandwidth_limit,
                        energy_available: resources
                            .energy_limit
                            .saturating_sub(resources.energy_used),
                        energy_limit: resources.energy_limit,
                        bandwidth_price: coin(u128::from(resources.bandwidth_price_sun)),
                        energy_price: coin(u128::from(resources.energy_price_sun)),
                        transfer_burn: coin(
                            u128::from(transfer_bytes) * u128::from(resources.bandwidth_price_sun),
                        ),
                        token_transfer_burn: coin(u128::from(
                            crate::send::tron::TRC20_TYPICAL_FEE_SUN,
                        )),
                        token_transfer_ceiling: coin(u128::from(
                            crate::send::tron::TRC20_FEE_LIMIT_SUN,
                        )),
                    }
                }
                Chain::Xrp => xrp_reserve_account(
                    &XrplClient::new(endpoints)
                        .fetch_reserve_state(&address)
                        .await?,
                    decimals,
                ),
                Chain::Stellar => {
                    let state = HorizonClient::new(endpoints)
                        .fetch_payment_state(&address, None)
                        .await?;
                    stellar_reserve_account(state.sender.as_ref(), state.base_reserve, decimals)?
                }
                Chain::Ton => {
                    let (state, wallet_type) = ToncenterV2Client::new(endpoints)
                        .fetch_wallet_state(&address)
                        .await?;
                    NetworkAccount::Ton {
                        state: ton_account_state(&state).ok_or_else(|| {
                            SpectraBridgeError::failure(format!(
                                "Unknown TON account state: {state}"
                            ))
                        })?,
                        contract: wallet_type.map(ton_contract_name),
                    }
                }
                _ if chain.is_substrate() => {
                    let account = crate::derivation::polkadot::decode_ss58(chain, &address)?;
                    let client = SubstrateClient::new(endpoints);
                    let context = client.polkadot_context(chain).await?;
                    let balance = client
                        .fetch_balance_at(chain, &account, &context.block_hash)
                        .await?;
                    let deposit = context.runtime.existential_deposit;
                    NetworkAccount::Substrate {
                        free: coin(balance.free),
                        reserved: coin(balance.reserved),
                        frozen: coin(balance.frozen),
                        existential_deposit: coin(deposit),
                        transferable: coin(balance.keep_alive_spendable(deposit)),
                    }
                }
                Chain::Near => {
                    let state = NearClient::new(endpoints)
                        .fetch_storage_state(&address)
                        .await?;
                    NetworkAccount::Near {
                        storage_bytes: state.storage_usage,
                        storage_price: coin(state.cost_per_byte),
                        locked: coin(state.locked),
                        storage_reserve: coin(state.storage_reserve()?),
                    }
                }
                Chain::Cardano => {
                    let stake_address =
                        cardano_stake_address(&address)?.ok_or_else(no_stake_key)?;
                    let account = KoiosClient::new(Arc::new(
                        this.api_endpoints(
                            chain,
                            EndpointApi::Koios,
                            &[EndpointCapability::Verification],
                        )
                        .await?,
                    ))
                    .fetch_stake_account(&stake_address)
                    .await?;
                    NetworkAccount::Cardano {
                        stake_address,
                        registered: account.registered,
                        rewards: coin(u128::from(account.rewards_available)),
                        delegated_pool: account.delegated_pool,
                        delegated_drep: account.delegated_drep,
                    }
                }
                _ => unreachable!("Chain::keeps_network_account names these networks"),
            };
            Ok(WalletNetworkAccount {
                chain,
                symbol: chain.coin_symbol().to_string(),
                closable: chain.closes_accounts()
                    && !wallet.is_watch_only()
                    && matches!(account, NetworkAccount::Reserve { exists: true, .. }),
                account,
            })
        })
        .await
    }
}

/// An XRP or Stellar account's reserve: the base every account holds, and
/// what each object the account owns adds, with what the account can spend.
/// Amounts in the coin's smallest unit.
fn reserve_account(
    exists: bool,
    balance: u64,
    base_reserve: u128,
    owned_objects: u64,
    per_object: u64,
    spendable: u128,
    decimals: u32,
) -> NetworkAccount {
    let coin = |units: u128| crate::amount::decimal::from_units(units, decimals);
    let object_reserve = u128::from(owned_objects) * u128::from(per_object);
    NetworkAccount::Reserve {
        exists,
        balance: coin(u128::from(balance)),
        base_reserve: coin(base_reserve),
        owned_objects,
        object_reserve: coin(object_reserve),
        total_reserve: coin(base_reserve + object_reserve),
        spendable: coin(spendable),
    }
}

/// An XRP account's reserve: the base reserve and an owner reserve per
/// object; what is above both is spendable.
fn xrp_reserve_account(
    state: &crate::api::xrpl_json_rpc::XrpReserveState,
    decimals: u32,
) -> NetworkAccount {
    reserve_account(
        state.exists,
        state.balance_drops,
        u128::from(state.reserve_base),
        state.owner_count,
        state.reserve_increment,
        state.spendable(),
        decimals,
    )
}

/// A Stellar account's reserve (CAP-33): its own entry's two base reserves,
/// or none when another account sponsors it, then one per subentry and per
/// sponsoring, less one per other entry sponsored for it. What it can spend
/// is its available balance, which also keeps what its open offers sell.
/// `None`, an account not on the network, holds nothing and would keep two
/// base reserves.
fn stellar_reserve_account(
    account: Option<&crate::api::horizon::StellarAccountState>,
    base_reserve: u64,
    decimals: u32,
) -> Result<NetworkAccount, crate::api::error::ApiError> {
    let Some(account) = account else {
        return Ok(reserve_account(
            false,
            0,
            2 * u128::from(base_reserve),
            0,
            base_reserve,
            0,
            decimals,
        ));
    };
    let (entry, objects) = account.reserves()?;
    Ok(reserve_account(
        true,
        account.native_stroops.unsigned_abs(),
        u128::from(entry) * u128::from(base_reserve),
        objects,
        base_reserve,
        account
            .spendable_native(base_reserve)?
            .unsigned_abs()
            .into(),
        decimals,
    ))
}

/// A toncenter `getWalletInformation` account state.
fn ton_account_state(state: &str) -> Option<TonAccountState> {
    match state {
        "active" => Some(TonAccountState::Active),
        "uninitialized" | "uninit" | "nonexist" => Some(TonAccountState::Uninitialized),
        "frozen" => Some(TonAccountState::Frozen),
        _ => None,
    }
}

/// A toncenter wallet type in the names wallets show.
fn ton_contract_name(kind: String) -> String {
    match kind.as_str() {
        "wallet v5 r1" => "W5".to_string(),
        "wallet v4 r2" => "v4R2".to_string(),
        _ => kind,
    }
}

#[cfg(test)]
#[path = "tests/wallet_network_account.rs"]
mod tests;
