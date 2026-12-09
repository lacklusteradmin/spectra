//! The token protocols a network hosts.

use super::*;

impl TokenStandard {
    pub const ALL: [Self; 19] = [
        Self::Erc20,
        Self::Bep20,
        Self::Arc20,
        Self::Spl,
        Self::Trc10,
        Self::Trc20,
        Self::Tep74,
        Self::Nep141,
        Self::SuiCoin,
        Self::AptosCoin,
        Self::Aip21,
        Self::TrustLineToken,
        Self::StellarAsset,
        Self::CardanoNativeToken,
        Self::Cip113,
        Self::AssetHubAsset,
        Self::Vip180,
        Self::Rune,
        Self::Brc20,
    ];

    /// The protocol's name, as the catalogs, the store and a person spell it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Erc20 => "ERC-20",
            Self::Bep20 => "BEP-20",
            Self::Arc20 => "ARC-20",
            Self::Spl => "SPL",
            Self::Trc10 => "TRC-10",
            Self::Trc20 => "TRC-20",
            Self::Tep74 => "TEP-74",
            Self::Nep141 => "NEP-141",
            Self::SuiCoin => "Sui Coin",
            Self::AptosCoin => "Aptos Coin",
            Self::Aip21 => "AIP-21",
            Self::TrustLineToken => "Trust Line Token",
            Self::StellarAsset => "Stellar Asset",
            Self::CardanoNativeToken => "Cardano Native Token",
            Self::Cip113 => "CIP-113",
            Self::AssetHubAsset => "Asset Hub Asset",
            Self::Vip180 => "VIP-180",
            Self::Rune => "Rune",
            Self::Brc20 => "BRC-20",
        }
    }

    /// A protocol named as [`TokenStandard::as_str`] spells it.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|standard| standard.as_str() == name)
    }

    /// What a token of this protocol is identified by, as a field asks for it.
    pub fn identifier_prompt(self) -> &'static str {
        match self {
            Self::Erc20 | Self::Bep20 | Self::Arc20 | Self::Trc20 | Self::Vip180 => {
                "Contract Address"
            }
            Self::Trc10 => "Token ID",
            Self::Spl => "Mint Address",
            Self::Tep74 => "Jetton Master Address",
            Self::Nep141 => "Contract Account ID",
            Self::SuiCoin => "Coin Standard Type",
            Self::AptosCoin => "Coin Type",
            Self::Aip21 => "Fungible Asset Metadata Address",
            Self::TrustLineToken => "Currency Code and Issuer (CODE.rIssuer)",
            Self::StellarAsset => "Asset Code and Issuer (CODE:ISSUER)",
            Self::CardanoNativeToken | Self::Cip113 => "Policy ID and Asset Name (POLICY.NAME)",
            Self::AssetHubAsset => "Asset ID",
            Self::Rune => "Rune ID (BLOCK:TX)",
            Self::Brc20 => "Ticker",
        }
    }

    /// The places a protocol's amounts always have, when it fixes them rather
    /// than each token: seven for Stellar assets (stroops), and the fifteen
    /// Spectra keeps of an XRP Ledger issued currency, whose values are
    /// sixteen significant digits at a floating exponent.
    pub fn fixed_decimals(self) -> Option<u32> {
        match self {
            Self::StellarAsset => Some(7),
            Self::TrustLineToken => Some(15),
            _ => None,
        }
    }
}

impl std::fmt::Display for TokenStandard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A protocol's name, for a front end to show.
#[uniffi::export]
pub fn token_standard_name(standard: TokenStandard) -> String {
    standard.as_str().to_string()
}

impl Chain {
    /// Whether this network supports any token protocols.
    pub fn hosts_tokens(self) -> bool {
        !self.token_standards().is_empty()
    }

    /// Whether a service can list every token an address on this network
    /// holds, rather than answer only about a token named to it. Whether one
    /// is configured is the endpoints' question.
    pub fn lists_held_tokens(self) -> bool {
        self.is_evm()
            || matches!(
                self.mainnet_counterpart(),
                Self::Solana
                    | Self::Sui
                    | Self::Aptos
                    | Self::Near
                    | Self::Tron
                    | Self::Ton
                    | Self::Xrp
                    | Self::Cardano
                    | Self::Stellar
                    | Self::Bitcoin
                    | Self::FractalBitcoin
            )
    }

    /// Protocols supported by this concrete network. A deployment carries its
    /// own standard, and no member of this list is a network-wide default.
    pub fn token_standards(self) -> &'static [TokenStandard] {
        &crate::catalog::chains::declared(self).token_standards
    }

    pub fn allows_token_standard(self, standard: TokenStandard) -> bool {
        self.token_standards().contains(&standard)
    }

    /// Infer a protocol only where identifier shapes distinguish it. Explicit
    /// deployments keep their recorded standard, including EVM aliases.
    pub fn token_standard_for_identifier(self, identifier: &str) -> Option<TokenStandard> {
        Some(match self.mainnet_counterpart() {
            chain if chain.is_evm() || chain.is_starknet() => TokenStandard::Erc20,
            Self::Solana => TokenStandard::Spl,
            Self::Tron if identifier.bytes().all(|b| b.is_ascii_digit()) => TokenStandard::Trc10,
            Self::Tron => TokenStandard::Trc20,
            Self::Ton => TokenStandard::Tep74,
            Self::Near => TokenStandard::Nep141,
            Self::Sui => TokenStandard::SuiCoin,
            Self::Aptos if identifier.contains("::") => TokenStandard::AptosCoin,
            Self::Aptos => TokenStandard::Aip21,
            Self::Xrp => TokenStandard::TrustLineToken,
            Self::Stellar => TokenStandard::StellarAsset,
            Self::Cardano => TokenStandard::CardanoNativeToken,
            Self::Polkadot => TokenStandard::AssetHubAsset,
            Self::Vechain => TokenStandard::Vip180,
            Self::Bitcoin | Self::FractalBitcoin
                if crate::send::runes::RuneId::parse(identifier).is_some() =>
            {
                TokenStandard::Rune
            }
            Self::Bitcoin | Self::FractalBitcoin => TokenStandard::Brc20,
            _ => return None,
        })
    }

    /// Whether core has a transfer builder for this actual protocol. A
    /// CIP-113 token moves only through its issuer's transfer logic, which
    /// core does not build; a BRC-20 token only by inscribing a transfer
    /// first, which core does not do.
    pub fn sends_token_standard(self, standard: TokenStandard) -> bool {
        self.allows_token_standard(standard)
            && self.sends_tokens()
            && !matches!(standard, TokenStandard::Cip113 | TokenStandard::Brc20)
    }

    /// Whether a tracked token on this chain can be sent. Every chain sends
    /// its own asset.
    ///
    /// Every representable fungible-token standard has a transfer builder.
    pub fn sends_tokens(self) -> bool {
        let chain = self.mainnet_counterpart();
        match chain {
            Chain::Solana
            | Chain::Tron
            | Chain::Near
            | Chain::Sui
            | Chain::Aptos
            | Chain::Ton
            | Chain::Xrp
            | Chain::Stellar
            | Chain::Cardano
            | Chain::Polkadot
            | Chain::Vechain
            | Chain::Starknet
            | Chain::Bitcoin
            | Chain::FractalBitcoin => true,
            _ => chain.is_evm(),
        }
    }

    /// Whether a wallet on this network lists and sends NFTs: an EVM
    /// network's ERC-721 and ERC-1155 tokens, Cardano's CIP-25 and CIP-68
    /// native assets, or the Ordinals inscriptions of a network whose
    /// outputs carry them.
    pub fn holds_nfts(self) -> bool {
        self.is_evm() || self.mainnet_counterpart() == Chain::Cardano || self.carries_ordinals()
    }
}

/// A non-fungible token standard: on an EVM network, as a contract reports
/// it through ERC-165; on Cardano, as the asset's metadata names it; on
/// Bitcoin, an inscription.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, uniffi::Enum,
)]
pub enum NftStandard {
    /// One owner per token id.
    #[serde(rename = "ERC-721")]
    Erc721,
    /// A quantity of each token id per owner.
    #[serde(rename = "ERC-1155")]
    Erc1155,
    /// A Cardano native asset of one, whose minting transaction's metadata
    /// (label 721) describes it.
    #[serde(rename = "CIP-25")]
    Cip25,
    /// A Cardano native asset under CIP-67's label 222, described by the
    /// datum of its reference token (label 100).
    #[serde(rename = "CIP-68")]
    Cip68,
    /// An Ordinals inscription: content inscribed on one satoshi, which
    /// moves with the output holding it.
    #[serde(rename = "Ordinals")]
    Ordinals,
}

impl NftStandard {
    /// The spelling indexers and people use.
    pub fn label(self) -> &'static str {
        match self {
            Self::Erc721 => "ERC-721",
            Self::Erc1155 => "ERC-1155",
            Self::Cip25 => "CIP-25",
            Self::Cip68 => "CIP-68",
            Self::Ordinals => "Ordinals",
        }
    }

    pub fn parse(label: &str) -> Option<Self> {
        [
            Self::Erc721,
            Self::Erc1155,
            Self::Cip25,
            Self::Cip68,
            Self::Ordinals,
        ]
        .into_iter()
        .find(|standard| standard.label() == label)
    }
}
