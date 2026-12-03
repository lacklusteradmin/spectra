//! Every request core sends to a chain service, and the parsing of its answer.
//!
//! One module per `EndpointApi`, named after its `as_str()`: each is that wire
//! contract's reads and submissions, whichever chain uses it. `utxo` is the one
//! module that spans several APIs — the UTXO family's client over them and the
//! answer types they share. `http`, `json_rpc` and `grpc` are the transport
//! under all of them, `time` the provider timestamps they read. Every history
//! adapter converts its answer into one `history_page::HistoryEntry`. `price`
//! is the market-quote and fiat-rate providers. `network` proves an endpoint
//! is the network it is configured for, and `health` probes its reads.
//!
//! `send`, `staking` and `service` call `api`, never the other way round. It
//! may use what sits below them: `registry`, `catalog`, `amount` and
//! `derivation`'s address codecs and hashes; `tor` also reads the committed
//! `AppSettings`. Building and signing transactions is per chain and lives in
//! `send`.

pub(crate) mod coin_amount;
pub mod endpoint;
pub mod error;
pub(crate) mod grpc;
pub(crate) mod health;
pub(crate) mod history_page;
pub mod http;
pub(crate) mod json_rpc;
pub(crate) mod network;
pub mod price;
pub(crate) mod tcp;
pub mod time;
pub mod tor;
pub(crate) mod transaction_status;
pub use history_page::HistoryPage;
pub(crate) mod tron_metadata_cache;
pub mod utxo;

pub mod algod;
pub mod algorand_indexer;
pub mod aptos_indexer;
pub mod aptos_rest;
pub mod bch_rest_v2;
pub mod blockbook;
pub mod blockcypher;
pub mod blockscout;
pub mod chronik;
pub mod cosmos_rest;
pub mod esplora;
pub mod evm_json_rpc;
pub mod evm_nft;
pub(crate) mod evm_safe;
pub mod fastnear;
pub mod filfox;
pub(crate) mod hedera_hapi;
pub(crate) mod hedera_mirror;
pub mod horizon;
pub mod icp_replica;
pub mod icp_rosetta;
pub mod insight;
pub mod kaspa_rest;
pub mod koios;
pub mod lightwalletd;
pub mod litecoin_p2p;
pub mod lotus_json_rpc;
pub mod monero_daemon_rpc;
pub mod near_json_rpc;
pub mod nearblocks;
pub mod solana_json_rpc;
pub mod starknet_json_rpc;
pub mod substrate_json_rpc;
pub mod sui_graphql;
pub mod tezos_rpc;
pub mod thor_rest;
pub mod toncenter_v2;
pub mod toncenter_v3;
pub mod tron_http;
pub mod trongrid_v1;
pub mod tzkt;
pub mod unisat_open_api;
pub mod whatsonchain;
pub mod xrpl_json_rpc;
pub(crate) mod zcash_parameters;

/// One token holding an address turned out to have, as the service that
/// enumerated it reports it.
///
/// Discovery asks what an address holds instead of asking a hand-kept list
/// what to look for, so the contract address is the only field always
/// supplied. `decimals` is `None` where the listing does not carry it; the
/// caller reads it from the contract for the holdings it needs. No symbol is
/// carried: an on-chain symbol is whatever the deployer wrote.
#[derive(Debug, Clone)]
pub struct HeldToken {
    /// The holding's protocol where the listing knows it beyond the
    /// identifier's shape (a CIP-113 token, which a registry names); `None`
    /// resolves from the identifier.
    pub standard: Option<crate::registry::TokenStandard>,
    pub contract: String,
    pub balance_raw: u128,
    pub decimals: Option<u8>,
}

/// Core amounts use u128 and decimal scaling up to 10^38.
pub(crate) fn checked_token_decimals(value: u128) -> Result<u8, error::ApiError> {
    if value > 38 {
        return Err(error::ApiError::decode(
            "token decimals exceed core precision limit (38)",
        ));
    }
    Ok(value as u8)
}
