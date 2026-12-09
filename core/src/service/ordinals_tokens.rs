//! The runes and BRC-20 tokens a Bitcoin wallet holds, read from the
//! Ordinals indexer. A rune is held by outputs and a BRC-20 balance by an
//! address, so a wallet's holding of either is the sum over every address
//! it is known to hold, the way its coin balance is.

use super::*;
use crate::api::HeldToken;
use crate::registry::TokenStandard;
use std::collections::BTreeMap;

impl WalletService {
    /// Every rune and BRC-20 token `address` holds, summed over the
    /// addresses of the wallet whose address it is (or `address` alone for
    /// one no wallet holds); `None` with no Ordinals indexer enabled.
    pub(super) async fn ordinals_held_tokens(
        &self,
        chain: Chain,
        address: &str,
    ) -> Result<Option<Vec<HeldToken>>, SpectraBridgeError> {
        let urls = self
            .api_endpoints(
                chain,
                crate::api::endpoint::EndpointApi::UnisatOpenApi,
                &[EndpointCapability::Ordinals],
            )
            .await?;
        if urls.is_empty() {
            return Ok(None);
        }
        let client =
            crate::api::unisat_open_api::UnisatOpenApiClient::new(std::sync::Arc::new(urls), chain);
        let mut held: BTreeMap<(TokenStandard, String), (u128, u8)> = BTreeMap::new();
        let mut add = |standard, contract: String, amount: u128, decimals| {
            let (sum, _) = held.entry((standard, contract)).or_insert((0, decimals));
            *sum = sum
                .checked_add(amount)
                .ok_or_else(|| SpectraBridgeError::failure("token balance overflow"))?;
            Ok::<_, SpectraBridgeError>(())
        };
        for address in self.owner_utxo_addresses(chain, address).await? {
            let runes = client.fetch_address_runes(&address).await?;
            let brc20 = client.fetch_address_brc20(&address).await?;
            // A balance the indexer pages only part of would read as less
            // than the wallet holds.
            if !runes.complete || !brc20.complete {
                return Err(SpectraBridgeError::failure(
                    "The Ordinals indexer lists more tokens for an address than it pages",
                ));
            }
            for rune in runes.items {
                add(TokenStandard::Rune, rune.id, rune.amount, rune.divisibility)?;
            }
            for token in brc20.items {
                add(
                    TokenStandard::Brc20,
                    token.ticker.to_lowercase(),
                    token.overall,
                    token.decimals,
                )?;
            }
        }
        Ok(Some(
            held.into_iter()
                .map(
                    |((standard, contract), (balance_raw, decimals))| HeldToken {
                        standard: Some(standard),
                        contract,
                        balance_raw,
                        decimals: Some(decimals),
                    },
                )
                .collect(),
        ))
    }

    /// A rune's places (its divisibility) or a BRC-20 token's, as the
    /// Ordinals indexer states them.
    pub(super) async fn ordinals_token_decimals(
        &self,
        chain: Chain,
        standard: TokenStandard,
        contract: &str,
    ) -> Result<u8, SpectraBridgeError> {
        let client = self.ordinals_client(chain).await?;
        Ok(match standard {
            TokenStandard::Rune => {
                let id = crate::send::runes::RuneId::parse(contract)
                    .ok_or_else(|| SpectraBridgeError::invalid("invalid rune ID"))?;
                client.fetch_rune_info(&id).await?.divisibility
            }
            TokenStandard::Brc20 => client.fetch_brc20_decimals(contract).await?,
            _ => {
                return Err(SpectraBridgeError::invalid(
                    "Not a token the Ordinals indexer reads",
                ));
            }
        })
    }

    /// The addresses of the wallet whose address on `chain` is `address`,
    /// or `address` alone when no wallet's is.
    pub(super) async fn owner_utxo_addresses(
        &self,
        chain: Chain,
        address: &str,
    ) -> Result<Vec<String>, SpectraBridgeError> {
        let owner = self
            .wallet_state
            .read()
            .await
            .wallets
            .iter()
            .find(|wallet| wallet.address_on(chain) == Some(address))
            .map(|wallet| wallet.id.clone());
        Ok(match owner {
            Some(wallet_id) => self.known_utxo_addresses(wallet_id, chain).await?,
            None => vec![address.to_string()],
        })
    }
}
