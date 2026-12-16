//! Send previews and fee estimates. Signing and rebroadcast live in sibling modules.
use super::*;
use crate::send::preview_types::{SendFeeTerms, SendPreview};
impl WalletService {
    /// Preview a stored asset on the wallet's actual network without exposing its secret.
    pub async fn preview_owned_evm_send(
        &self,
        wallet_id: String,
        holding_key: String,
        amount: String,
        destination: String,
        explicit_nonce: Option<i64>,
        custom_fees: Option<crate::send::ethereum::EvmCustomFeeConfiguration>,
    ) -> Result<SendPreview, SpectraBridgeError> {
        let state = self.app_state().await;
        let wallet = state
            .wallets
            .iter()
            .find(|w| w.id == wallet_id)
            .ok_or_else(|| SpectraBridgeError::InvalidInput {
                reason: "wallet does not exist".into(),
            })?;
        let holding = wallet
            .holdings
            .iter()
            .find(|h| h.deployment_id() == holding_key)
            .ok_or_else(|| SpectraBridgeError::InvalidInput {
                reason: "holding does not exist".into(),
            })?;
        let (family, token) =
            super::send_destination::destination_probe_asset(holding, &state.token_preferences)?;
        if !family.is_evm() {
            return Err(SpectraBridgeError::failure(
                "EVM preview requires an EVM asset",
            ));
        }
        let chain = super::send_execution::send_chain_for(&state, &wallet_id, family)?;
        let from = wallet
            .address_on(chain)
            .ok_or_else(|| SpectraBridgeError::failure("wallet has no address on this network"))?
            .to_owned();
        let destination = if destination.trim().is_empty() {
            from.clone()
        } else {
            self.resolve_send_destination(chain, destination)
                .await?
                .address
        };
        // The stored holding says what is sent: its token's contract on this
        // network, or the network's own coin.
        let call = crate::send::evm::transfer_call(
            chain,
            &destination,
            &amount,
            token
                .as_ref()
                .map(|t| (t.contract.as_str(), u32::from(t.decimals))),
        )?;
        let nonce = match explicit_nonce {
            Some(nonce) => nonce,
            None => i64::try_from(self.next_send_nonce(chain, &from).await?)
                .map_err(|_| SpectraBridgeError::failure("Nonce exceeds supported range"))?,
        };
        self.fetch_evm_send_preview(chain, from, call, Some(nonce), custom_fees)
            .await
    }
}

impl WalletService {
    /// A Bitcoin-format network's fee rate, in sat/vB, as its indexers
    /// estimate it.
    ///
    /// `chain` is the network to quote for: a testnet's fees are its own.
    pub(crate) async fn bitcoin_fee_rate(
        &self,
        chain: Chain,
    ) -> Result<crate::api::utxo::FeeRate, SpectraBridgeError> {
        Ok(self
            .utxo_client(chain, &[EndpointCapability::Fee])
            .await?
            .fetch_fee_rate(6)
            .await?)
    }

    /// A chain's fee quoted in its own native unit, live where the chain has
    /// an RPC that answers and static where the catalog carries the number.
    ///
    /// Testnets use the same protocol with their own endpoints and precision.
    /// Bitcoin and EVM have separate preview paths.
    pub(crate) async fn native_fee_estimate(
        &self,
        chain: Chain,
    ) -> Result<NativeFeeEstimate, SpectraBridgeError> {
        let endpoints = self
            .endpoints_for(chain, &[EndpointCapability::Fee])
            .await?;
        let native = |units: u128| NativeFeeEstimate { units };
        match chain.mainnet_counterpart() {
            // Chains with live RPC fee fetches.
            Chain::Near => {
                let client = NearClient::new(endpoints);
                Ok(native(
                    client.transfer_fee_budget("", &"0".repeat(64)).await?,
                ))
            }
            Chain::Xrp => {
                let drops = XrplClient::new(endpoints).fetch_fee().await?;
                Ok(native(drops as u128))
            }
            Chain::Stellar => {
                let stroops = HorizonClient::new(endpoints).fetch_base_fee().await?;
                Ok(native(stroops as u128))
            }
            // Every remaining supported chain gets its estimate from the registry.
            _ => match chain.static_fee_units() {
                Some(units) => Ok(native(units)),
                None => Err(SpectraBridgeError::failure(format!(
                    "fee estimation not supported for {}",
                    chain.chain_display_name()
                ))),
            },
        }
    }

    /// Quote an EVM send: nonce, fee, gas limit, and what is spendable.
    ///
    /// "Spendable" is a fact about the asset the amount field moves. Gas is
    /// always paid in the chain's coin, but the amount is not always
    /// denominated in it:
    ///
    /// - a native transfer spends one asset for both, so its spendable is
    ///   `balance - fee`;
    /// - an ERC-20 transfer spends two, so the whole token balance is
    ///   spendable and the fee is a separate claim on the gas coin.
    ///
    /// Which case this is comes off the calldata, not off a caller-supplied
    /// descriptor: an ERC-20 transfer *is* `transfer(address,uint256)`
    /// addressed to the token contract, so the selector names the case and
    /// the contract's own `decimals()` scales the answer.
    ///
    /// `explicit_nonce` and `custom_fees` replace what the network would
    /// answer for them.
    pub async fn fetch_evm_send_preview(
        &self,
        chain_id: crate::registry::Chain,
        from: String,
        call: crate::send::evm::TransferCall,
        explicit_nonce: Option<i64>,
        custom_fees: Option<crate::send::ethereum::EvmCustomFeeConfiguration>,
    ) -> Result<SendPreview, SpectraBridgeError> {
        let overrides = crate::send::ethereum::EvmSendOverridesInput {
            nonce: explicit_nonce,
            custom_fees: custom_fees.clone(),
            ..Default::default()
        }
        .resolve(chain_id)?;
        let chain = super::network::evm_network(chain_id)?;
        let eps = self
            .endpoints_for(chain, &[EndpointCapability::Fee])
            .await?;
        let client = EvmClient::new(eps, chain.evm_chain_id()?);

        // An ERC-20 transfer is addressed to the token contract, so the
        // destination *is* the token whose balance this send spends.
        let token_contract = (call.value == 0
            && call
                .data
                .starts_with(&crate::api::evm_json_rpc::SEL_TRANSFER))
        .then_some(call.to.as_str());

        let verification = EvmClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Verification])
                .await?,
            chain.evm_chain_id()?,
        );
        let balances = EvmClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Balance])
                .await?,
            chain.evm_chain_id()?,
        );
        let tokens = EvmClient::new(
            self.endpoints_for(chain, &[EndpointCapability::TokenBalance])
                .await?,
            chain.evm_chain_id()?,
        );
        let (nonce_res, fee_res, bal_res, token_res) = tokio::join!(
            verification.fetch_nonce(&from),
            client.fetch_fee_estimate(),
            balances.fetch_balance(&from),
            async {
                match token_contract {
                    Some(contract) => Some(tokens.fetch_erc20_balance(contract, &from).await),
                    None => None,
                }
            }
        );

        let nonce = overrides.nonce.unwrap_or(nonce_res?);
        let fee = fee_res?;
        let mut overrides = overrides;
        overrides.nonce = Some(nonce);
        overrides.max_fee_per_gas_wei = Some(
            overrides
                .max_fee_per_gas_wei
                .unwrap_or(fee.max_fee_per_gas_wei),
        );
        overrides.max_priority_fee_per_gas_wei = Some(
            overrides
                .max_priority_fee_per_gas_wei
                .unwrap_or(fee.priority_fee_wei),
        );
        let prepared = crate::send::evm::prepare_transfer(
            &client, &from, &call.to, call.value, &call.data, &overrides,
        )
        .await?;
        let native_balance_wei: u128 = bal_res?
            .balance_wei
            .parse()
            .map_err(|_| SpectraBridgeError::failure("invalid EVM balance"))?;
        // A token read that failed is not a zero holding: everything the send
        // sheet decides from this — whether the amount fits, whether it is the
        // whole balance — would be decided against a number nobody read.
        let token_balance = token_res
            .map(|token| {
                token
                    .map(|(raw, decimals)| {
                        crate::amount::decimal::from_units(raw, u32::from(decimals))
                    })
                    .map_err(SpectraBridgeError::from)
            })
            .transpose()?;
        Ok(crate::send::ethereum::evm_send_preview(
            chain,
            &prepared,
            native_balance_wei,
            token_balance,
        )?)
    }

    /// A Tron send's quote. `recipient` names the address paid and the
    /// amount sent, in the asset's base units, when they are known: a TRX or
    /// TRC-10 transfer is then priced for whether that account is on the
    /// network, and a TRC-20 transfer for that call. Without one, or with an
    /// address that does not decode, the costlier recipient is priced.
    pub(crate) async fn fetch_tron_send_preview(
        &self,
        chain: Chain,
        address: String,
        symbol: String,
        contract_address: String,
        recipient: Option<(&str, u128)>,
    ) -> Result<SendPreview, SpectraBridgeError> {
        let recipient = recipient
            .map(|(to, amount)| (to.trim(), amount))
            .filter(|(to, _)| crate::derivation::tron::tron_base58_to_evm_hex(to).is_ok());
        let trx =
            |sun: u128| crate::amount::decimal::from_units(sun, u32::from(chain.native_decimals()));
        if !contract_address.is_empty() {
            let standard =
                crate::catalog::tokens::resolve_token_standard(chain, None, &contract_address)?;
            crate::catalog::tokens::validate_protocol_identifier(
                chain,
                standard,
                &contract_address,
            )?;
            if !chain.sends_token_standard(standard) {
                return Err(SpectraBridgeError::refused(
                    "Sending %@ tokens is not supported on %@.",
                    [standard.to_string(), chain.chain_display_name().to_string()],
                ));
            }
        }
        let eps = self
            .endpoints_for(
                chain,
                if contract_address.is_empty() {
                    &[EndpointCapability::Balance]
                } else {
                    &[EndpointCapability::TokenBalance]
                },
            )
            .await?;
        let client = TronHttpClient::new(eps);

        if !contract_address.is_empty()
            && chain.token_standard_for_identifier(&contract_address)
                == Some(crate::registry::TokenStandard::Trc10)
        {
            // All bandwidth is priced as paid; the transfer may use free or
            // the issuer's. A recipient named is priced as the build prices
            // it: its bandwidth, or both activation fees where it is not yet
            // on the network. With none named, both activation fees.
            let to = recipient.map(|(to, _)| to);
            let state = client
                .fetch_trc10_transfer_state(&contract_address, &address, to, 512)
                .await?;
            if state.native_balance < state.fee_budget_sun {
                return Err(SpectraBridgeError::failure(
                    "Insufficient TRX for the TRC-10 bandwidth and account activation budget",
                ));
            }
            return Ok(SendPreview {
                estimated_network_fee: trx(u128::from(state.fee_budget_sun)),
                max_sendable: state.token.balance_display.clone(),
                spendable_balance: state.token.balance_display,
                fee_basis: Some(match to {
                    Some(_) => crate::error::LocalizableMessage::sentence(
                        "TRC-10 paid bandwidth, or activating a recipient not yet on the network",
                    ),
                    None => crate::error::LocalizableMessage::sentence(
                        "TRC-10 paid bandwidth and account activation upper bound",
                    ),
                }),
                ..Default::default()
            });
        }

        use crate::send::tron::{NEW_TOKEN_HOLDER, Transfer, measure};
        use crate::send::tron_multisig::{TRANSFER_CONTRACT, TRIGGER_SMART_CONTRACT};
        // A transfer is sized at the time it would be built, under the
        // permission the build signs it with. A key that meets none alone
        // is refused at build; it is sized here as the owner's.
        let now_ms = (crate::store::now_unix() * 1000.0) as u64;

        // The native asset, by the catalog's gas token rather than the string
        // "TRX" — the same fact the rest of the send path routes on.
        if contract_address.is_empty() {
            if symbol != Chain::Tron.coin_symbol() {
                return Err(SpectraBridgeError::failure("token identifier required"));
            }
            // TRX is the fee asset as well as the amount, so the fee comes out
            // of what is spendable. With no recipient named, the quote is for
            // the costlier one: an account the transfer would create when
            // that burns more than the bandwidth. The maximum then fits any
            // recipient, and the build prices the one named.
            let to = recipient.map(|(to, _)| to);
            let costs = client.fetch_transfer_costs(&address, to, None).await?;
            let permission = costs
                .permissions
                .alone(&address, TRANSFER_CONTRACT)
                .unwrap_or(0);
            let size = |amount| {
                measure(
                    &address,
                    Transfer::Native {
                        to: to.unwrap_or(&address),
                        amount,
                    },
                    permission,
                    now_ms,
                )
            };
            let maximum = crate::send::tron::native_maximum(&costs, size)?;
            let bytes = size(maximum.max(1))?;
            let fee = crate::send::tron::native_burn(&costs, bytes)?;
            let spendable = trx(u128::from(maximum));
            // Where free bandwidth pays, what the transfer burns once the
            // network's shared pool of it is spent, which no node reports:
            // the network then drops one whose balance does not pay that too.
            let fee_basis = match crate::send::tron::native_burn_if_pool_spent(&costs, bytes)? {
                Some(burn) => crate::error::LocalizableMessage::new(
                    "Free bandwidth pays for this transfer; if the network's shared pool of free bandwidth is spent it burns %@ %@, or is not sent where the balance does not pay that too",
                    [trx(u128::from(burn)), chain.coin_symbol().to_string()],
                ),
                None => crate::error::LocalizableMessage::sentence(
                    "Bandwidth the account lacks, or activating a recipient not yet on the network",
                ),
            };
            return Ok(SendPreview {
                estimated_network_fee: trx(u128::from(fee)),
                max_sendable: spendable.clone(),
                spendable_balance: spendable,
                fee_basis: Some(fee_basis),
                ..Default::default()
            });
        }

        // A TRC-20's decimals are the contract's. `fetch_trc20_balance` reads
        // `decimals()` alongside the balance; the fixed `1e6` that stood here
        // is TRX's own scale, and reported an 18-decimal token as 10^12 times
        // the holding it actually is. Energy is paid in TRX, so the whole
        // token balance is spendable.
        let token = client
            .fetch_trc20_balance(&contract_address, &address)
            .await
            .map_err(SpectraBridgeError::from)?;
        let raw: u128 = token
            .balance_raw
            .parse()
            .map_err(|_| SpectraBridgeError::failure("invalid TRC-20 balance"))?;
        let token_balance = crate::amount::decimal::from_units(raw, u32::from(token.decimals));

        // The call priced is the transfer to the recipient named, of the
        // amount entered up to the balance (more would revert, and is the
        // quote's to refuse). With no recipient named, it is the costlier
        // one: a transfer of one base unit (none from an empty balance) to
        // an address holding none of the token, whose balance the call
        // creates. A call that fails, or needs more energy than the
        // transfer's fee limit pays for, is refused as the build refuses it.
        let fee_limit = crate::send::tron::TRC20_FEE_LIMIT_SUN;
        let (to, amount) = match recipient {
            Some((to, amount)) => (to, amount.min(raw)),
            None => (NEW_TOKEN_HOLDER, raw.min(1)),
        };
        let costs = client
            .fetch_transfer_costs(&address, None, Some((&contract_address, to, amount)))
            .await?;
        let energy = crate::send::tron::token_energy(chain, &costs, fee_limit)?;
        let permission = costs
            .permissions
            .alone(&address, TRIGGER_SMART_CONTRACT)
            .unwrap_or(0);
        let bytes = measure(
            &address,
            Transfer::Token {
                contract: &contract_address,
                to,
                amount,
                fee_limit,
            },
            permission,
            now_ms,
        )?;
        let fee = crate::send::tron::token_burn(&costs, bytes, energy)?;
        // Where free bandwidth pays, what the bandwidth burns once the
        // network's shared pool of it is spent, which no node reports: the
        // build holds that much more (`token_funds_required`).
        let fee_basis = match (
            crate::send::tron::bandwidth_burn_if_pool_spent(&costs, bytes)?,
            recipient.is_some(),
        ) {
            (Some(burn), named) => crate::error::LocalizableMessage::new(
                if named {
                    "Energy the account lacks for this transfer; free bandwidth pays for its bandwidth, which burns %@ %@ more if the network's shared pool of free bandwidth is spent"
                } else {
                    "Energy the account lacks, for a recipient new to the token; free bandwidth pays for its bandwidth, which burns %@ %@ more if the network's shared pool of free bandwidth is spent"
                },
                [trx(u128::from(burn)), chain.coin_symbol().to_string()],
            ),
            (None, true) => crate::error::LocalizableMessage::sentence(
                "Energy and bandwidth the account lacks for this transfer",
            ),
            (None, false) => crate::error::LocalizableMessage::sentence(
                "Energy and bandwidth the account lacks, for a recipient new to the token",
            ),
        };
        Ok(SendPreview {
            estimated_network_fee: trx(u128::from(fee)),
            max_sendable: token_balance.clone(),
            spendable_balance: token_balance,
            fee_basis: Some(fee_basis),
            ..Default::default()
        })
    }

    /// The send preview of a chain on the shared path
    /// ([`Chain::has_shared_send_preview`]): its fee, its coin's balance, and
    /// the balance less the fee as the maximum.
    ///
    /// A fee or a balance that cannot be read is an error, never a zero: a
    /// zero standing in for either is a wrong maximum offered to the user.
    /// An Asset Hub asset transfer's fee, in the network's coin: the asset's
    /// own transfer quoted, not a transfer of the coin. The caller fills in
    /// the asset's balance, all of which may be sent.
    pub(crate) async fn preview_asset_hub_asset_send(
        &self,
        chain: Chain,
        address: &str,
        contract: &str,
    ) -> Result<SendPreview, SpectraBridgeError> {
        let id = super::network_tokens::asset_id(contract)?;
        let endpoints = self
            .endpoints_for(
                chain,
                &[
                    EndpointCapability::Fee,
                    EndpointCapability::TokenBalance,
                    EndpointCapability::Verification,
                ],
            )
            .await?;
        let (fee, _, bytes) = crate::api::http::race(&endpoints, |endpoint| async move {
            crate::send::polkadot::preview_asset_transfer(
                &SubstrateClient::new(Arc::new(vec![endpoint])),
                chain,
                address,
                id,
            )
            .await
        })
        .await?;
        Ok(SendPreview {
            estimated_network_fee: crate::amount::decimal::from_units(
                fee,
                u32::from(chain.native_decimals()),
            ),
            spendable_balance: String::new(),
            max_sendable: String::new(),
            fee_basis: Some(crate::error::LocalizableMessage::sentence(
                "Substrate RPC quote of the asset transfer",
            )),
            estimated_transaction_bytes: i64::try_from(bytes).ok(),
            terms: SendFeeTerms::Flat,
        })
    }

    pub(crate) async fn fetch_shared_send_preview(
        &self,
        chain: Chain,
        address: String,
    ) -> Result<SendPreview, SpectraBridgeError> {
        if !chain.has_shared_send_preview() {
            return Err(SpectraBridgeError::InvalidInput {
                reason: format!("{chain} has no shared-path send preview").into(),
            });
        }
        let decimals = u32::from(chain.native_decimals());
        let units = |amount: u128| crate::amount::decimal::from_units(amount, decimals);
        // No recipient or memo is named here: Cosmos SDK networks and
        // Filecoin quote the costliest transfer.
        if chain.is_cosmos() {
            return self.preview_cosmos_send(chain, &address, None, None).await;
        }
        match chain.mainnet_counterpart() {
            Chain::Near => return self.preview_near_send(chain, &address, "", 0, None).await,
            Chain::Algorand => return self.preview_algorand_send(chain, &address).await,
            // The account's reserve stays: only what is above it is spendable.
            Chain::Xrp => return self.preview_xrp_send(chain, &address).await,
            Chain::Stellar => return self.preview_stellar_send(chain, &address).await,
            Chain::Filecoin => return self.preview_filecoin_send(chain, &address, None).await,
            // A smallest unit of VET to the address itself prices the clause.
            Chain::Vechain => {
                return self
                    .preview_vechain_send(chain, &address, &address, None, 1)
                    .await;
            }
            Chain::Tezos => return self.preview_tezos_send(chain, &address, None).await,
            Chain::Starknet => return self.preview_starknet_send(chain, &address).await,
            Chain::Hedera => return self.preview_hedera_send(chain, &address).await,
            Chain::Solana => return self.preview_solana_send(chain, &address).await,
            Chain::Aptos => return self.preview_aptos_send(chain, &address).await,
            _ if chain.is_substrate() => {
                let endpoints = self
                    .endpoints_for(
                        chain,
                        &[
                            EndpointCapability::Fee,
                            EndpointCapability::Balance,
                            EndpointCapability::Verification,
                        ],
                    )
                    .await?;
                let (fee, balance, bytes) = crate::api::http::race(&endpoints, |endpoint| {
                    let address = &address;
                    async move {
                        crate::send::polkadot::preview_transfer(
                            &SubstrateClient::new(Arc::new(vec![endpoint])),
                            chain,
                            address,
                        )
                        .await
                    }
                })
                .await?;
                return Ok(SendPreview {
                    estimated_network_fee: units(fee),
                    spendable_balance: units(balance),
                    max_sendable: units(balance.saturating_sub(fee)),
                    fee_basis: Some(crate::error::LocalizableMessage::sentence(
                        "Substrate RPC quote; existential deposit retained",
                    )),
                    estimated_transaction_bytes: i64::try_from(bytes).ok(),
                    terms: SendFeeTerms::Flat,
                });
            }
            Chain::Cardano => {
                let utxos = self.cardano_inputs(chain, &address).await?;
                let params = KoiosClient::new(
                    self.endpoints_for(chain, &[EndpointCapability::Fee])
                        .await?,
                )
                .fetch_protocol_params()
                .await?;
                let (fee, max) = crate::send::cardano::ada_preview(&utxos, &params, &address)?;
                let total: u128 = utxos.iter().map(|utxo| u128::from(utxo.lovelace)).sum();
                return Ok(SendPreview {
                    estimated_network_fee: units(u128::from(fee)),
                    spendable_balance: units(total),
                    max_sendable: units(u128::from(max)),
                    fee_basis: Some(crate::error::LocalizableMessage::sentence(
                        "Protocol fee for this transaction's size; ADA held with tokens stays with them as change",
                    )),
                    ..Default::default()
                });
            }
            _ => {}
        }
        let (fee, balance) = tokio::try_join!(
            self.native_fee_estimate(chain),
            self.fetch_native_balance_summary(chain, address),
        )?;
        let fee_display = units(fee.units);
        let balance_display = crate::amount::decimal::canonical(&balance.amount_display)
            .ok_or_else(|| {
                SpectraBridgeError::failure(format!(
                    "{chain} balance: not a number: {:?}",
                    balance.amount_display
                ))
            })?;
        let max_sendable = crate::amount::decimal::sub_or_zero(&balance_display, &fee_display)
            .ok_or_else(|| SpectraBridgeError::failure(format!("{chain} balance unreadable")))?;
        Ok(SendPreview {
            estimated_network_fee: fee_display,
            spendable_balance: balance_display,
            max_sendable,
            ..Default::default()
        })
    }
}

/// A chain's fee, quoted in that chain's own native unit.
#[derive(Debug, Clone)]
pub(crate) struct NativeFeeEstimate {
    /// Smallest units; some chains' fees do not fit u64.
    pub units: u128,
}

#[cfg(test)]
#[path = "tests/send_preview.rs"]
mod tests;

impl WalletService {
    /// A SOL transfer's quote: one signature's fee, and as the maximum what
    /// a transfer can send, which empties the account
    /// ([`crate::send::solana::native_maximum`]): the balance less the fee,
    /// or none when the fee would leave the account below an empty
    /// account's rent-exempt minimum, read from the network.
    async fn preview_solana_send(
        &self,
        chain: Chain,
        address: &str,
    ) -> Result<SendPreview, SpectraBridgeError> {
        let units = |lamports: u64| {
            crate::amount::decimal::from_units(
                u128::from(lamports),
                u32::from(chain.native_decimals()),
            )
        };
        let fee = u64::try_from(self.native_fee_estimate(chain).await?.units)
            .map_err(|_| SpectraBridgeError::failure("Invalid Solana fee"))?;
        let client = SolanaClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Balance])
                .await?,
        );
        let balance = client.fetch_balance(address).await?.lamports;
        let maximum = if balance > fee {
            crate::send::solana::native_maximum(balance, fee, client.fetch_rent_exemption(0).await?)
        } else {
            0
        };
        Ok(SendPreview {
            estimated_network_fee: units(fee),
            spendable_balance: units(balance),
            max_sendable: units(maximum),
            ..Default::default()
        })
    }
}

impl WalletService {
    pub(super) async fn preview_litecoin_owned_send(
        &self,
        chain: Chain,
        wallet_id: &str,
        amount: &str,
        destination: &str,
    ) -> Result<Option<SendPreview>, SpectraBridgeError> {
        self.litecoin_preview_at_rate(chain, wallet_id, amount, destination, 0)
            .await
    }

    async fn litecoin_preview_at_rate(
        &self,
        chain: Chain,
        wallet_id: &str,
        amount: &str,
        destination: &str,
        fee_rate: u64,
    ) -> Result<Option<SendPreview>, SpectraBridgeError> {
        let amount = u64::try_from(crate::amount::input::parse_raw_amount(amount, 8)?)
            .map_err(|_| SpectraBridgeError::invalid("Amount exceeds protocol range"))?;
        if amount > chain.litecoin_max_money()? {
            return Err(SpectraBridgeError::invalid(
                "Amount exceeds Litecoin MAX_MONEY",
            ));
        }
        if !destination.trim().is_empty() {
            let recipient = crate::send::litecoin_mweb::prepared::CanonicalRecipient::parse(
                chain,
                destination,
            )?;
            if amount > 0 && amount < recipient.minimum_amount(chain)? {
                return Err(SpectraBridgeError::invalid(
                    "Litecoin recipient amount is below the dust threshold",
                ));
            }
        }
        let sources = self.account_utxo_send_sources(wallet_id, chain).await?;
        let sender = self
            .wallet_state
            .read()
            .await
            .wallets
            .iter()
            .find(|wallet| wallet.id == wallet_id)
            .and_then(|wallet| wallet.address_on(chain))
            .map(str::to_string)
            .ok_or_else(|| SpectraBridgeError::invalid("wallet has no Litecoin address"))?;
        let change = sources
            .iter()
            .find(|source| source.address == sender)
            .ok_or_else(|| SpectraBridgeError::invalid("Litecoin change address is not owned"))?;
        let inputs = self.collect_litecoin_inputs(chain, wallet_id).await?;
        let rate = if fee_rate > 0 {
            fee_rate
        } else {
            self.utxo_client(chain, &[EndpointCapability::Fee])
                .await?
                .fetch_fee_rate(3)
                .await
                .map(|rate| rate.sats_per_vbyte.ceil().max(1.0) as u64)
                .unwrap_or(1)
        };
        if rate > super::send_stage::utxo::MAX_FEE_RATE {
            return Err(SpectraBridgeError::invalid("Invalid fee rate"));
        }
        Ok(crate::send::litecoin_quote::quote_inputs(
            chain,
            &inputs,
            &change.script_pubkey,
            destination,
            amount,
            rate,
        )?)
    }
}
