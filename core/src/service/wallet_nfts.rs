//! The NFTs a wallet holds, and sending one: an EVM wallet's ERC-721 and
//! ERC-1155 tokens, a Cardano wallet's CIP-25 and CIP-68 native assets, and
//! a Bitcoin wallet's Ordinals inscriptions (`send_stage::inscription`).
//!
//! An EVM NFT is a collection's contract and a token id; an ERC-1155 holding
//! is a quantity of one. Neither is a balance with decimals or a holding in
//! the portfolio. Which NFTs an address holds is an indexer question,
//! answered by a Blockscout instance's inventory. Sending one is the
//! collection's `safeTransferFrom`, built only after the standard is read
//! from the contract (ERC-165) and the wallet's ownership or quantity is read
//! live. Ownership is read again before signing.
//!
//! A Cardano NFT is a native asset, its policy the contract and its name the
//! token id, held across the wallet's account; its metadata says it is one.
//! Sending one is a native-asset transfer from the outputs holding it, which
//! are checked unspent again before signing.
//!
//! Either is signed and broadcast through the ordinary send stages under
//! [`WalletOperation::TransferNft`].

use super::*;
use crate::api::endpoint::EndpointApi;
use crate::registry::NftStandard;
use crate::send::stages::{
    PreparedPayload, SendArtifact, SendArtifactReview, StoredSend, WalletOperation,
};

const NFT_REFUSAL: &str = "Only an EVM, Cardano or Bitcoin wallet holds NFTs.";
const ZERO_ADDRESS: &str = "0x0000000000000000000000000000000000000000";

/// One NFT a wallet holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WalletNft {
    pub standard: NftStandard,
    /// The collection's contract, lowercase.
    pub contract: String,
    /// The token's id: a whole number in decimal, of any size.
    pub token_id: String,
    /// How many the wallet holds, a whole number: one for an ERC-721 token.
    pub quantity: String,
    /// The collection's name, or empty.
    pub collection: String,
    /// The collection's symbol, or `NFT`.
    pub symbol: String,
    /// The token's own name from its metadata, where it has one.
    pub name: Option<String>,
}

/// The NFTs a wallet holds, and whether the inventory was read to its end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WalletNfts {
    pub chain: Chain,
    pub nfts: Vec<WalletNft>,
    pub complete: bool,
}

#[uniffi::export(async_runtime = "tokio")]
impl WalletService {
    /// The NFTs the wallet holds, from its network's Blockscout inventory. A
    /// network with no explorer that keeps one is refused rather than
    /// answered with an empty list, which would read as "none".
    pub async fn wallet_nfts(&self, wallet_id: String) -> Result<WalletNfts, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let (_, chain, owner) = this
                .action_wallet(&wallet_id, WalletAction::Nfts, NFT_REFUSAL)
                .await?;
            if chain.mainnet_counterpart() == Chain::Cardano {
                return this.cardano_nfts(chain, &owner).await;
            }
            if chain.carries_ordinals() {
                return this.inscription_nfts(&wallet_id, chain).await;
            }
            let owner = owner.to_ascii_lowercase();
            let explorers: Vec<String> = this
                .api_endpoints(
                    chain,
                    EndpointApi::Blockscout,
                    &[EndpointCapability::TokenDiscovery],
                )
                .await?
                .into_iter()
                .filter(|base| crate::api::blockscout::serves_nft_inventory(base))
                .collect();
            if explorers.is_empty() {
                return Err(SpectraBridgeError::refused(
                    "%@ needs a Blockscout explorer to list NFTs. Add one for it.",
                    [chain.chain_display_name()],
                ));
            }
            let client = crate::api::blockscout::BlockscoutClient::new();
            let (holdings, complete) = crate::api::http::race(&explorers, |base| {
                let client = &client;
                let owner = &owner;
                async move { client.fetch_nft_inventory(owner, &base).await }
            })
            .await?;
            Ok(WalletNfts {
                chain,
                nfts: holdings
                    .into_iter()
                    .map(|holding| WalletNft {
                        standard: holding.standard,
                        contract: holding.contract,
                        token_id: holding.token_id,
                        quantity: holding.quantity,
                        collection: holding.collection,
                        symbol: crate::catalog::tokens::nft_symbol(&holding.symbol),
                        name: holding.name,
                    })
                    .collect(),
                complete,
            })
        })
        .await
    }

    /// Build the transaction that sends `quantity` of the NFT `token_id` of
    /// `contract` to `recipient`: the collection's `safeTransferFrom`,
    /// prepared and stored like any send, to be signed and broadcast
    /// through the same stages. The standard is read from the contract and
    /// the wallet's ownership or quantity is read live; an ERC-721 token is
    /// sent with a quantity of one.
    pub async fn build_nft_transfer(
        &self,
        wallet_id: String,
        contract: String,
        token_id: String,
        quantity: String,
        recipient: String,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let (_, chain, owner) = this
                .action_wallet(&wallet_id, WalletAction::Nfts, NFT_REFUSAL)
                .await?;
            if this.stored_wallet(&wallet_id).await?.is_watch_only() {
                return Err(SpectraBridgeError::invalid(
                    "a watch-only wallet cannot send",
                ));
            }
            if chain.mainnet_counterpart() == Chain::Cardano {
                return this
                    .build_cardano_nft_transfer(
                        &wallet_id, chain, &owner, &contract, &token_id, &quantity, &recipient,
                    )
                    .await;
            }
            if chain.carries_ordinals() {
                return this
                    .build_inscription_transfer(
                        &wallet_id, chain, &owner, &contract, &token_id, &quantity, &recipient,
                    )
                    .await;
            }
            let owner = owner.to_ascii_lowercase();
            for address in [&contract, &recipient] {
                if !crate::send::flow::is_valid_send_address(chain, address.clone()) {
                    return Err(SpectraBridgeError::refused(
                        "Not an address on %@: %@",
                        [chain.chain_display_name(), address.as_str()],
                    ));
                }
            }
            let contract = contract.to_ascii_lowercase();
            let recipient = recipient.to_ascii_lowercase();
            if recipient == owner {
                return Err(SpectraBridgeError::invalid(
                    "The recipient is this wallet's own address.",
                ));
            }
            if recipient == ZERO_ADDRESS {
                return Err(SpectraBridgeError::invalid(
                    "An NFT cannot be sent to the zero address.",
                ));
            }
            let token_id = crate::api::evm_nft::canonical_uint256(&token_id)
                .ok_or_else(|| SpectraBridgeError::invalid("Invalid token id"))?;
            let quantity = crate::api::evm_nft::canonical_uint256(&quantity)
                .ok_or_else(|| SpectraBridgeError::invalid("Invalid quantity"))?;
            let rpc = EvmClient::new(
                this.endpoints_for(chain, &[EndpointCapability::TokenBalance])
                    .await?,
                chain.evm_chain_id()?,
            );
            let standard = rpc.fetch_nft_standard(&contract).await?.ok_or_else(|| {
                SpectraBridgeError::refused(
                    "%@ is not an ERC-721 or ERC-1155 collection.",
                    [contract.as_str()],
                )
            })?;
            validate_nft_holding(&rpc, standard, &contract, &owner, &token_id, &quantity).await?;
            let data = crate::send::evm::encode_nft_transfer(
                standard, &owner, &recipient, &token_id, &quantity,
            )?;
            let overrides = crate::send::evm::EvmSendOverrides {
                nonce: Some(this.next_send_nonce(chain, &owner).await?),
                ..Default::default()
            };
            let endpoints = this
                .endpoints_for(chain, &[EndpointCapability::Fee])
                .await?;
            let prepared = crate::api::http::race(&endpoints, |endpoint| {
                let owner = &owner;
                let contract = &contract;
                let data = &data;
                let overrides = &overrides;
                async move {
                    crate::send::evm::prepare_transfer(
                        &EvmClient::new(Arc::new(vec![endpoint]), chain.evm_chain_id()?),
                        owner,
                        contract,
                        0,
                        data,
                        overrides,
                    )
                    .await
                }
            })
            .await?;
            this.validate_evm_funds(chain, &owner, &prepared).await?;
            // Display only: a collection without `name()` or `symbol()` is
            // still sent, under its contract and `NFT`.
            let (collection, symbol) = rpc
                .fetch_collection_label(&contract)
                .await
                .unwrap_or_default();
            let signing_payload_hex = hex::encode(prepared.signing_payload()?);
            let request = crate::send::SendExecutionRequest {
                chain_id: chain,
                wallet_id: wallet_id.clone(),
                password: None,
                to_address: recipient.clone(),
                amount_str: quantity.clone(),
                contract_address: None,
                token_standard: None,
                token_decimals: None,
                fee_rate_svb: None,
                fee_sat: None,
                gas_budget: None,
                fee_amount: None,
                evm_overrides: None,
                memo: None,
                coins: Vec::new(),
                additional_payments: Vec::new(),
                fee_priority: None,
            };
            let prepared = PreparedPayload::Evm(prepared);
            this.save_prepared_send(crate::send::stages::NewArtifact {
                sender: owner,
                asset: contract.clone(),
                symbol: crate::catalog::tokens::nft_symbol(&symbol),
                staking: None,
                operation: Some(WalletOperation::TransferNft {
                    contract,
                    standard,
                    token_id,
                    quantity,
                    collection,
                }),
                review: SendArtifactReview::default(),
                signing_payload_hex,
                request,
                prepared,
            })
            .await
        })
        .await
    }
}

impl WalletService {
    /// The CIP-25 and CIP-68 NFTs the Cardano wallet at `owner` holds across
    /// its account's addresses.
    async fn cardano_nfts(
        &self,
        chain: Chain,
        owner: &str,
    ) -> Result<WalletNfts, SpectraBridgeError> {
        let client = KoiosClient::new(
            self.endpoints_for(chain, &[EndpointCapability::TokenDiscovery])
                .await?,
        );
        let owned = self.cardano_owned_addresses(&client, chain, owner).await?;
        let held = client
            .fetch_held_assets(&crate::service::cardano_account::addresses(&owned))
            .await?;
        let info = client
            .fetch_asset_info(&held.keys().cloned().collect::<Vec<_>>())
            .await?;
        Ok(WalletNfts {
            chain,
            nfts: held
                .into_iter()
                .filter_map(|(asset, quantity)| {
                    let nft = info.get(&asset)?.nft.clone()?;
                    Some(WalletNft {
                        standard: nft.standard,
                        contract: hex::encode(asset.policy),
                        token_id: hex::encode(&asset.name),
                        quantity: quantity.to_string(),
                        collection: String::new(),
                        symbol: crate::catalog::tokens::nft_symbol(""),
                        name: nft.name,
                    })
                })
                .collect(),
            complete: true,
        })
    }

    /// A native-asset transfer of `quantity` of the NFT named `token_id`
    /// under the policy `contract`, from the wallet's account to
    /// `recipient`, the minimum ADA its output needs going with it.
    #[allow(clippy::too_many_arguments)]
    async fn build_cardano_nft_transfer(
        &self,
        wallet_id: &str,
        chain: Chain,
        owner: &str,
        contract: &str,
        token_id: &str,
        quantity: &str,
        recipient: &str,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        if !crate::send::flow::is_valid_send_address(chain, recipient.to_string()) {
            return Err(SpectraBridgeError::refused(
                "Not an address on %@: %@",
                [chain.chain_display_name(), recipient],
            ));
        }
        if recipient == owner {
            return Err(SpectraBridgeError::invalid(
                "The recipient is this wallet's own address.",
            ));
        }
        let asset = crate::registry::cardano_asset::CardanoAssetId::new(contract, token_id)?;
        let count = quantity
            .parse::<u64>()
            .ok()
            .filter(|count| *count > 0 && count.to_string() == quantity)
            .ok_or_else(|| SpectraBridgeError::invalid("Invalid quantity"))?;
        let client = KoiosClient::new(
            self.endpoints_for(chain, &[EndpointCapability::TokenDiscovery])
                .await?,
        );
        let nft = client
            .fetch_asset_info(std::slice::from_ref(&asset))
            .await?
            .remove(&asset)
            .and_then(|info| info.nft)
            .ok_or_else(|| {
                SpectraBridgeError::refused(
                    "%@ is not a CIP-25 or CIP-68 NFT.",
                    [asset.identifier()],
                )
            })?;
        let utxos = self.cardano_inputs(chain, owner).await?;
        let ttl = client
            .fetch_latest_slot()
            .await?
            .checked_add(7200)
            .ok_or_else(|| SpectraBridgeError::failure("Slot overflow"))?;
        let prepared = crate::send::cardano::PreparedCardanoTransaction::plan(
            &utxos,
            &client.fetch_protocol_params().await?,
            owner,
            recipient,
            &crate::send::cardano::CardanoTransfer::Asset {
                asset: asset.clone(),
                quantity: count,
            },
            ttl,
            None,
            &[],
        )?;
        let review = SendArtifactReview {
            transfer_terms: prepared.terms(0),
            ..SendArtifactReview::default()
        };
        let request = crate::send::SendExecutionRequest {
            chain_id: chain,
            wallet_id: wallet_id.to_string(),
            password: None,
            to_address: recipient.to_string(),
            amount_str: quantity.to_string(),
            contract_address: Some(asset.identifier()),
            token_standard: None,
            token_decimals: Some(0),
            fee_rate_svb: None,
            fee_sat: None,
            gas_budget: None,
            fee_amount: None,
            evm_overrides: None,
            memo: None,
            coins: Vec::new(),
            additional_payments: Vec::new(),
            fee_priority: None,
        };
        self.save_prepared_send(crate::send::stages::NewArtifact {
            sender: owner.to_string(),
            asset: asset.identifier(),
            symbol: crate::catalog::tokens::nft_symbol(""),
            staking: None,
            // The asset as decoded, in lowercase hex whatever was typed.
            operation: Some(WalletOperation::TransferNft {
                contract: hex::encode(asset.policy),
                standard: nft.standard,
                token_id: hex::encode(&asset.name),
                quantity: quantity.to_string(),
                collection: nft.name.unwrap_or_default(),
            }),
            review,
            signing_payload_hex: String::new(),
            request,
            prepared: PreparedPayload::Cardano(prepared),
        })
        .await
    }

    /// Before signing an NFT transfer: the wallet still owns the token, or
    /// still holds the quantity, read live again.
    pub(super) async fn validate_nft_transfer_state(
        &self,
        stored: &StoredSend,
    ) -> Result<(), SpectraBridgeError> {
        let Some(WalletOperation::TransferNft {
            contract,
            standard,
            token_id,
            quantity,
            ..
        }) = &stored.view.operation
        else {
            return Ok(());
        };
        let chain = stored.view.chain_id;
        let rpc = EvmClient::new(
            self.endpoints_for(chain, &[EndpointCapability::TokenBalance])
                .await?,
            chain.evm_chain_id()?,
        );
        validate_nft_holding(
            &rpc,
            *standard,
            contract,
            &stored.view.sender,
            token_id,
            quantity,
        )
        .await
    }
}

/// That `owner` can send `quantity` of `token_id`: owns the ERC-721 token
/// (and sends exactly one), or holds at least `quantity` of the ERC-1155 id.
async fn validate_nft_holding(
    rpc: &EvmClient,
    standard: NftStandard,
    contract: &str,
    owner: &str,
    token_id: &str,
    quantity: &str,
) -> Result<(), SpectraBridgeError> {
    let wanted = crate::api::evm_nft::parse_uint256(quantity)?;
    match standard {
        NftStandard::Erc721 => {
            if wanted != num_bigint::BigUint::from(1u8) {
                return Err(SpectraBridgeError::invalid(
                    "An ERC-721 token is sent one at a time.",
                ));
            }
            if !rpc
                .fetch_erc721_owner(contract, token_id)
                .await?
                .is_some_and(|holder| holder.eq_ignore_ascii_case(owner))
            {
                return Err(SpectraBridgeError::refused(
                    "This wallet does not own token %@ of this collection.",
                    [token_id],
                ));
            }
        }
        NftStandard::Cip25 | NftStandard::Cip68 | NftStandard::Ordinals => {
            return Err(SpectraBridgeError::invalid(
                "A Cardano NFT or an inscription is held in the wallet's outputs",
            ));
        }
        NftStandard::Erc1155 => {
            if wanted == num_bigint::BigUint::ZERO {
                return Err(SpectraBridgeError::invalid(
                    "The quantity must be at least one.",
                ));
            }
            let held = rpc.fetch_erc1155_balance(contract, owner, token_id).await?;
            if held < wanted {
                return Err(SpectraBridgeError::refused(
                    "This wallet holds %@ of token %@, fewer than %@.",
                    [held.to_string(), token_id.to_string(), quantity.to_string()],
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/wallet_nfts.rs"]
mod tests;
