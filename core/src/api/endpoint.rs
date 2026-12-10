//! Endpoint wire contracts, independent of operator and network identity.
use serde::{Deserialize, Serialize};

/// The adapter a URL speaks, not the company operating it. A catalog entry
/// does not imply every operation of that API is implemented by Spectra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "kebab-case")]
pub enum EndpointApi {
    EvmJsonRpc,
    SolanaJsonRpc,
    SuiGraphql,
    NearJsonRpc,
    XrplJsonRpc,
    SubstrateJsonRpc,
    MoneroDaemonRpc,
    Esplora,
    Blockbook,
    Blockcypher,
    Whatsonchain,
    Blockscout,
    ToncenterV2,
    ToncenterV3,
    Koios,
    Horizon,
    AptosRest,
    AptosIndexer,
    IcpRosetta,
    IcpReplica,
    TronHttp,
    TrongridV1,
    Nearblocks,
    Fastnear,
    Insight,
    KaspaRest,
    BchRestV2,
    Lightwalletd,
    LitecoinP2p,
    CosmosRest,
    Algod,
    AlgorandIndexer,
    Chronik,
    UnisatOpenApi,
    ThorRest,
    LotusJsonRpc,
    Filfox,
    TezosRpc,
    Tzkt,
    StarknetJsonRpc,
    HederaMirror,
    HederaHapi,
}

impl EndpointApi {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EvmJsonRpc => "evm-json-rpc",
            Self::SolanaJsonRpc => "solana-json-rpc",
            Self::SuiGraphql => "sui-graphql",
            Self::NearJsonRpc => "near-json-rpc",
            Self::XrplJsonRpc => "xrpl-json-rpc",
            Self::SubstrateJsonRpc => "substrate-json-rpc",
            Self::MoneroDaemonRpc => "monero-daemon-rpc",
            Self::Esplora => "esplora",
            Self::Blockbook => "blockbook",
            Self::Blockcypher => "blockcypher",
            Self::Whatsonchain => "whatsonchain",
            Self::Blockscout => "blockscout",
            Self::ToncenterV2 => "toncenter-v2",
            Self::ToncenterV3 => "toncenter-v3",
            Self::Koios => "koios",
            Self::Horizon => "horizon",
            Self::AptosRest => "aptos-rest",
            Self::AptosIndexer => "aptos-indexer",
            Self::IcpRosetta => "icp-rosetta",
            Self::IcpReplica => "icp-replica",
            Self::TronHttp => "tron-http",
            Self::TrongridV1 => "trongrid-v1",
            Self::Nearblocks => "nearblocks",
            Self::Fastnear => "fastnear",
            Self::Insight => "insight",
            Self::KaspaRest => "kaspa-rest",
            Self::BchRestV2 => "bch-rest-v2",
            Self::Lightwalletd => "lightwalletd",
            Self::LitecoinP2p => "litecoin-p2p",
            Self::CosmosRest => "cosmos-rest",
            Self::Algod => "algod",
            Self::AlgorandIndexer => "algorand-indexer",
            Self::Chronik => "chronik",
            Self::UnisatOpenApi => "unisat-open-api",
            Self::ThorRest => "thor-rest",
            Self::LotusJsonRpc => "lotus-json-rpc",
            Self::Filfox => "filfox",
            Self::TezosRpc => "tezos-rpc",
            Self::Tzkt => "tzkt",
            Self::StarknetJsonRpc => "starknet-json-rpc",
            Self::HederaMirror => "hedera-mirror",
            Self::HederaHapi => "hedera-hapi",
        }
    }

    /// An address indexer for the Bitcoin family, served by `api::utxo`.
    pub fn is_utxo_indexer(self) -> bool {
        matches!(
            self,
            Self::Esplora
                | Self::Blockbook
                | Self::Blockcypher
                | Self::Whatsonchain
                | Self::BchRestV2
                | Self::Chronik
                | Self::UnisatOpenApi
        )
    }
}

/// One URL and the API it speaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub api: EndpointApi,
    pub url: String,
}

/// What an endpoint is used *for*. A capability is a claim about the endpoint
/// that has to be true — see `no_evm_node_claims_history`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, uniffi::Enum,
)]
#[serde(rename_all = "kebab-case")]
pub enum EndpointCapability {
    /// The native coin's balance.
    Balance,
    /// The native coin's address history.
    History,
    /// Fungible-token transfers, not approvals or arbitrary contract activity.
    TokenHistory,
    /// Holdings enumerated without a caller-supplied token list.
    TokenDiscovery,
    /// A specified token's balance, including its metadata.
    TokenBalance,
    Utxo,
    Fee,
    Broadcast,
    Verification,
    Staking,
    /// Which unspent outputs carry inscriptions, runes or another asset
    /// beside the coin, and what an address holds of them: an Ordinals
    /// indexer.
    Ordinals,
}

impl EndpointCapability {
    pub const ALL: [Self; 11] = [
        Self::Balance,
        Self::History,
        Self::TokenHistory,
        Self::TokenDiscovery,
        Self::TokenBalance,
        Self::Utxo,
        Self::Fee,
        Self::Broadcast,
        Self::Verification,
        Self::Staking,
        Self::Ordinals,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Balance => "balance",
            Self::History => "history",
            Self::TokenHistory => "token-history",
            Self::TokenDiscovery => "token-discovery",
            Self::TokenBalance => "token-balance",
            Self::Utxo => "utxo",
            Self::Fee => "fee",
            Self::Broadcast => "broadcast",
            Self::Verification => "verification",
            Self::Staking => "staking",
            Self::Ordinals => "ordinals",
        }
    }
}

impl std::str::FromStr for EndpointCapability {
    type Err = crate::error::SpectraBridgeError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|capability| capability.as_str() == value)
            .ok_or_else(|| {
                crate::error::SpectraBridgeError::invalid(format!(
                    "unknown endpoint capability {value:?}"
                ))
            })
    }
}

/// The capability's catalog name, such as `token-history`.
#[uniffi::export]
pub fn endpoint_capability_id(capability: EndpointCapability) -> String {
    capability.as_str().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both apps label a capability from the shared string tables:
    /// `endpointCapability.<id>` and `endpointCapabilityDescription.<id>`, in
    /// every locale the manifest declares.
    #[test]
    fn every_capability_is_labelled_in_every_locale() {
        let strings = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../strings");
        let read = |name: &str| -> serde_json::Value {
            serde_json::from_str(&std::fs::read_to_string(strings.join(name)).unwrap()).unwrap()
        };
        let manifest = read("RuntimeStrings.manifest.json");
        let locales = manifest["availableLocales"].as_array().unwrap();
        assert!(!locales.is_empty());
        for locale in locales {
            let table = read(&format!("RuntimeStrings.{}.json", locale.as_str().unwrap()));
            for capability in EndpointCapability::ALL {
                for prefix in ["endpointCapability", "endpointCapabilityDescription"] {
                    let key = format!("{prefix}.{}", capability.as_str());
                    let text = table[&key].as_str().unwrap_or_default();
                    assert!(!text.is_empty(), "{locale} {key}");
                }
            }
        }
    }

    #[test]
    fn capability_names_round_trip() {
        for capability in EndpointCapability::ALL {
            assert_eq!(
                capability.as_str().parse::<EndpointCapability>().unwrap(),
                capability
            );
            assert_eq!(
                serde_json::to_value(capability).unwrap(),
                capability.as_str()
            );
        }
        assert!("made-up".parse::<EndpointCapability>().is_err());
    }
}

/// An API a network takes a custom endpoint in, with what Spectra's adapter
/// for it reads there.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EndpointApiOption {
    pub api: EndpointApi,
    /// The API's name as `endpoints.toml` and `AddCustomEndpoint` spell it.
    pub id: String,
    pub capabilities: Vec<EndpointCapability>,
}

/// The APIs `chain` takes a custom endpoint in — every one with an adapter
/// operation there, whether or not the catalog lists an endpoint for it, so a
/// network with no built-in provider can still be given one.
#[uniffi::export]
pub fn endpoint_api_options(chain: crate::registry::Chain) -> Vec<EndpointApiOption> {
    chain
        .compatible_endpoint_apis()
        .into_iter()
        .map(|api| EndpointApiOption {
            api,
            id: api.as_str().into(),
            capabilities: endpoint_capability_options(chain, api),
        })
        .filter(|option| !option.capabilities.is_empty())
        .collect()
}

/// Operations implemented by Spectra's adapter. This is an editing constraint,
/// never a claim that any particular provider enables those operations.
pub fn endpoint_capability_options(
    chain: crate::registry::Chain,
    api: EndpointApi,
) -> Vec<EndpointCapability> {
    if !chain.compatible_endpoint_apis().contains(&api) {
        return Vec::new();
    }
    use EndpointApi::*;
    use EndpointCapability::{
        Balance, Broadcast, Fee, History, Ordinals, Staking, TokenBalance, TokenDiscovery,
        TokenHistory, Utxo, Verification,
    };
    let values: &[EndpointCapability] = match api {
        EvmJsonRpc => &[Balance, Fee, Broadcast, Verification, TokenBalance],
        SolanaJsonRpc => &[
            Balance,
            History,
            Fee,
            Broadcast,
            Verification,
            TokenBalance,
            TokenDiscovery,
            TokenHistory,
            Staking,
        ],
        SuiGraphql => &[
            Balance,
            History,
            Fee,
            Broadcast,
            Verification,
            TokenBalance,
            TokenDiscovery,
            TokenHistory,
            Staking,
        ],
        // An Aptos node lists the legacy coins an account stores, but not its
        // fungible-asset stores, which hold the tokens that matter now.
        AptosRest => &[Balance, Fee, Broadcast, Verification, TokenBalance, Staking],
        AptosIndexer => &[History, TokenHistory, TokenDiscovery],
        // A node answers an account's balance and pending transactions; an
        // address's history is the indexer's.
        Algod => &[Balance, Fee, Broadcast, Verification],
        AlgorandIndexer => &[History],
        NearJsonRpc => &[Balance, Fee, Broadcast, Verification, TokenBalance, Staking],
        // A node lists an account's trust lines and its payments of every
        // currency, issued ones included.
        XrplJsonRpc => &[
            Balance,
            History,
            Fee,
            Broadcast,
            Verification,
            TokenBalance,
            TokenDiscovery,
            TokenHistory,
        ],
        TronHttp => &[Balance, Fee, Broadcast, Verification, TokenBalance],
        MoneroDaemonRpc => &[Fee, Broadcast, Verification],
        // A fee rate is read where the network prices sends at it
        // (`Chain::reads_indexer_fee_rate`); Kaspa, Decred, WhatsOnChain's
        // and the other indexers' networks pay the registry's fee.
        Esplora | Blockbook | Blockcypher if chain.reads_indexer_fee_rate() => {
            &[Balance, History, Utxo, Fee, Broadcast, Verification]
        }
        // Fractal Bitcoin's indexer, which also says what its outputs carry.
        UnisatOpenApi if chain.mainnet_counterpart() == crate::registry::Chain::FractalBitcoin => {
            &[Balance, History, Utxo, Broadcast, Verification, Ordinals]
        }
        // Bitcoin's Ordinals indexer: what each output carries, and an
        // address's inscriptions, runes and BRC-20 balances.
        UnisatOpenApi => &[Verification, Ordinals, TokenDiscovery, TokenBalance],
        Esplora | Blockbook | Blockcypher | Whatsonchain | Insight | KaspaRest | BchRestV2
        | Chronik => &[Balance, History, Utxo, Broadcast, Verification],
        // The compact blocks a shielded wallet scans are its history; the
        // server also takes the wallet's transactions.
        Lightwalletd => &[History, Broadcast, Verification],
        // A node's MWEB outputs are what an MWEB wallet scans.
        LitecoinP2p => &[History],
        Blockscout => &[History, TokenHistory, TokenDiscovery],
        // A transfer's fee is the registry's, and a jetton's balance is read
        // from TON Center v3's holder listing.
        ToncenterV2 => &[Balance, History, Broadcast, Verification],
        ToncenterV3 => &[Verification, TokenBalance, TokenDiscovery, TokenHistory],
        // An address's outputs name the native assets they hold, and its
        // transactions the assets they moved.
        Koios => &[
            Balance,
            History,
            Utxo,
            Fee,
            Broadcast,
            Verification,
            TokenBalance,
            TokenDiscovery,
            TokenHistory,
            Staking,
        ],
        // An account's balances name every trustline, and its payments every
        // asset.
        Horizon => &[
            Balance,
            History,
            Fee,
            Broadcast,
            Verification,
            TokenBalance,
            TokenDiscovery,
            TokenHistory,
        ],
        IcpRosetta => &[Balance, History, Fee, Broadcast, Verification],
        IcpReplica => &[Broadcast, Verification, Staking],
        TrongridV1 => &[History, TokenHistory, TokenDiscovery],
        Nearblocks => &[History, TokenHistory, TokenDiscovery],
        Fastnear => &[Staking],
        // A node's transaction index answers an address's history, where the
        // node keeps one; a node of the network another's stakes register on
        // answers its staking modules.
        CosmosRest => &[Balance, History, Fee, Broadcast, Verification, Staking],
        // A node's transfer and event logs are an address's VET and token
        // history; a contract call answers for one token the caller names.
        ThorRest => &[
            Balance,
            History,
            TokenHistory,
            TokenBalance,
            Fee,
            Broadcast,
            Verification,
        ],
        // No Lotus node indexes an address's messages; Filfox does.
        LotusJsonRpc => &[Balance, Fee, Broadcast, Verification],
        Filfox => &[History],
        // A Tezos node keeps no index by address; TzKT's indexer answers an
        // address's history and an operation's status.
        TezosRpc => &[Balance, Fee, Broadcast, Verification],
        Tzkt => &[History, Verification],
        // A Hedera mirror node: account keys and balances, transfers, results
        // and the exchange rate a fee bound is priced at.
        HederaMirror => &[Balance, History, Fee, Verification],
        // A mirror node's address book, whose consensus nodes take a signed
        // transaction over gRPC.
        HederaHapi => &[Broadcast],
        // An `Assets` pallet account answers for one asset id the caller names.
        SubstrateJsonRpc => &[Balance, Fee, Broadcast, Verification, Staking, TokenBalance],
        // Every asset is an ERC-20 contract a call reads; a node keeps no
        // index of an address's transactions.
        StarknetJsonRpc => &[Balance, Fee, Broadcast, Verification, TokenBalance],
    };
    values
        .iter()
        .copied()
        .filter(|value| *value != Staking || chain.supports_staking() || chain.registers_staking())
        .filter(|value| *value != TokenBalance || chain.hosts_tokens())
        .collect()
}
