//! What a network keeps for an account beyond its balance, and the tools a
//! wallet's page offers for it.

use super::*;

impl Chain {
    /// Whether the network keeps more for an account than its balance, which
    /// the wallet's Account page reads: Tron's bandwidth and energy, XRP's
    /// and Stellar's reserve, a TON wallet's contract, what a Substrate
    /// balance is made of, NEAR's storage, and the stake account a Cardano
    /// base address names (an enterprise address names none).
    pub(crate) fn keeps_network_account(self) -> bool {
        self.is_substrate()
            || matches!(
                self.mainnet_counterpart(),
                Self::Tron | Self::Xrp | Self::Stellar | Self::Ton | Self::Near | Self::Cardano
            )
    }

    /// Whether an account can be removed into another to recover its
    /// reserve: XRP's `AccountDelete`, Stellar's `AccountMerge`.
    pub(crate) fn closes_accounts(self) -> bool {
        matches!(self.mainnet_counterpart(), Self::Xrp | Self::Stellar)
    }

    /// Whether an account holds several access keys, full or limited to
    /// calls on one contract, and can delete one: NEAR.
    pub(crate) fn has_access_keys(self) -> bool {
        self.mainnet_counterpart() == Self::Near
    }

    /// Whether a token contract keeps a storage deposit for each account it
    /// registers, which the account takes back once it holds none of the
    /// token: NEAR's NEP-145.
    pub(crate) fn keeps_token_storage(self) -> bool {
        self.mainnet_counterpart() == Self::Near
    }

    /// Whether an address owns its coins as objects, several to a type,
    /// which merge into one: Sui.
    pub(crate) fn holds_coin_objects(self) -> bool {
        self.mainnet_counterpart() == Self::Sui
    }

    /// Whether a token balance sits in an account of its own, which holds
    /// rent until it is closed: Solana's token accounts.
    pub(crate) fn holds_token_accounts(self) -> bool {
        self.mainnet_counterpart() == Self::Solana
    }

    /// Whether an account holds an issued asset only through a trust line
    /// it opens to the issuer: XRP's and Stellar's.
    pub(crate) fn holds_trust_lines(self) -> bool {
        matches!(self.mainnet_counterpart(), Self::Xrp | Self::Stellar)
    }
}
