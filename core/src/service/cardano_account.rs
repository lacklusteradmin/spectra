//! A Cardano wallet's addresses: every address of its account it has used.
//!
//! A phrase wallet holds its CIP-1852 account's key, and its balance,
//! tokens, history and spends cover each base address of the account that
//! has held funds: the receive chain (role 0) and the change chain (role 1),
//! each read to `ADDRESS_GAP` unused addresses past its last used one, as
//! CIP-1852 takes BIP-44's gap. Koios lists the addresses that have named
//! the account's stake key, but anyone can build an address naming any
//! stake key with their own payment key, so only those whose payment key
//! the account derives are the wallet's. A wallet without an account key,
//! watched or of a raw key, owns its own address alone.

use super::*;
use crate::derivation::cardano::{CardanoAccountKey, CardanoKeyPath};
use crate::derivation::error::DerivationError;

/// How many unused addresses past a role's last used one are read.
pub(crate) const ADDRESS_GAP: u32 = 20;

/// An address a Cardano wallet holds, and where under its account its
/// payment key is: `None` for the wallet's own address, which its own key
/// signs for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OwnedCardanoAddress {
    pub address: String,
    pub path: Option<CardanoKeyPath>,
}

impl WalletService {
    /// The addresses the wallet at `address` on `chain` holds, its own
    /// first.
    pub(crate) async fn cardano_owned_addresses(
        &self,
        client: &KoiosClient,
        chain: Chain,
        address: &str,
    ) -> Result<Vec<OwnedCardanoAddress>, SpectraBridgeError> {
        let key = self
            .wallet_state
            .read()
            .await
            .wallets
            .iter()
            .filter(|wallet| wallet.address_on(chain) == Some(address))
            .find_map(|wallet| wallet.xpub.clone());
        let Some(key) = key else {
            return Ok(vec![OwnedCardanoAddress {
                address: address.to_string(),
                path: None,
            }]);
        };
        let account = CardanoAccountKey::parse(&key)?;
        let stake_address = account.stake_address(!chain.is_testnet())?;
        if crate::derivation::cardano::cardano_stake_address(address)?.as_deref()
            != Some(stake_address.as_str())
        {
            return Err(SpectraBridgeError::failure(
                "The wallet's Cardano address is not its account's",
            ));
        }
        let used = client.fetch_account_addresses(&stake_address).await?;
        Ok(owned_addresses(
            &account,
            address,
            &used,
            !chain.is_testnet(),
        )?)
    }
}

/// `own`, then each address of `used` the account derives on the receive
/// and change chains, in that order and by index. An address in `used`
/// that the account does not derive within the gap is not the wallet's.
pub(crate) fn owned_addresses(
    account: &CardanoAccountKey,
    own: &str,
    used: &[String],
    is_mainnet: bool,
) -> Result<Vec<OwnedCardanoAddress>, DerivationError> {
    let used: std::collections::BTreeSet<&str> = used.iter().map(String::as_str).collect();
    let mut owned = vec![OwnedCardanoAddress {
        address: own.to_string(),
        path: None,
    }];
    for role in 0..2 {
        let mut end = ADDRESS_GAP;
        let mut index = 0;
        while index < end {
            let address = account.base_address((role, index), is_mainnet)?;
            if used.contains(address.as_str()) {
                end = index + 1 + ADDRESS_GAP;
                if address != own {
                    owned.push(OwnedCardanoAddress {
                        address,
                        path: Some((role, index)),
                    });
                }
            }
            index += 1;
        }
    }
    Ok(owned)
}

/// The addresses alone, the wallet's own first.
pub(crate) fn addresses(owned: &[OwnedCardanoAddress]) -> Vec<String> {
    owned.iter().map(|owned| owned.address.clone()).collect()
}

#[cfg(test)]
#[path = "tests/cardano_account.rs"]
mod tests;
