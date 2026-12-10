//! Proving that an endpoint serves the network it is configured for, through
//! the client of the API it speaks: what the health probe reports, and what
//! [`NetworkChecks`] requires of an endpoint before any request is sent to it.

use std::collections::HashMap;
use std::sync::Arc;

use crate::api::endpoint::{Endpoint, EndpointApi};
use crate::api::error::ApiError;
use crate::registry::Chain;

/// Whether an endpoint of `api` on `chain` can be asked which network it
/// serves. A Bitcoin-family indexer can where the registry names the
/// network's identity block and the indexer names blocks by height.
pub(crate) fn asks_network(chain: Chain, api: EndpointApi) -> bool {
    use EndpointApi as Api;
    match api {
        Api::Blockbook if chain.mainnet_counterpart() == Chain::Peercoin => true,
        Api::Esplora | Api::Blockbook | Api::Blockcypher | Api::Chronik | Api::UnisatOpenApi => {
            chain.identity_block().is_ok()
        }
        Api::Whatsonchain
        | Api::BchRestV2
        | Api::Insight
        | Api::KaspaRest
        | Api::Blockscout
        | Api::TrongridV1
        | Api::Nearblocks
        | Api::Fastnear
        | Api::Filfox
        | Api::IcpReplica => false,
        _ => true,
    }
}

/// Check that `url`, speaking `api`, answers as `chain`.
///
/// `Ok(false)` when the API gives core no way to ask the network who it is
/// ([`asks_network`]); the caller decides whether an endpoint it cannot
/// verify is acceptable.
pub(crate) async fn verify_network(
    chain: Chain,
    api: EndpointApi,
    url: &str,
) -> Result<bool, ApiError> {
    use crate::api::*;
    use EndpointApi as Api;
    if !asks_network(chain, api) {
        return Ok(false);
    }
    let urls = Arc::new(vec![url.to_string()]);
    match api {
        Api::EvmJsonRpc => {
            evm_json_rpc::EvmClient::new(urls, chain.evm_chain_id()?)
                .verify_network()
                .await?
        }
        Api::CosmosRest => {
            cosmos_rest::CosmosClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::SubstrateJsonRpc => {
            substrate_json_rpc::SubstrateClient::new(urls)
                .verify_substrate_genesis(chain)
                .await?;
        }
        // The address book's own mirror node.
        Api::HederaHapi => {
            hedera_hapi::HederaHapiClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::HederaMirror => {
            hedera_mirror::HederaMirrorClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::SuiGraphql => {
            sui_graphql::SuiClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::SolanaJsonRpc => {
            solana_json_rpc::SolanaClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::NearJsonRpc => {
            near_json_rpc::NearClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::Horizon => {
            horizon::HorizonClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::XrplJsonRpc => {
            xrpl_json_rpc::XrplClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::Koios => koios::KoiosClient::new(urls).verify_network(chain).await?,
        Api::ThorRest => {
            thor_rest::ThorClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::TronHttp => {
            tron_http::TronHttpClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::ToncenterV2 => {
            toncenter_v2::ToncenterV2Client::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::ToncenterV3 => {
            toncenter_v3::ToncenterV3Client::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::AptosRest => {
            aptos_rest::AptosClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::AptosIndexer => {
            aptos_indexer::AptosIndexerClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::StarknetJsonRpc => {
            starknet_json_rpc::StarknetClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::Blockbook if chain.mainnet_counterpart() == Chain::Peercoin => {
            blockbook::BlockbookClient::new(urls, chain)
                .verify_peercoin_network()
                .await?
        }
        // The indexer names the network's identity block: its genesis block,
        // or a later one where networks share it.
        Api::Esplora | Api::Blockbook | Api::Blockcypher | Api::Chronik | Api::UnisatOpenApi => {
            utxo::UtxoClient::new(
                chain,
                vec![Endpoint {
                    api,
                    url: url.to_string(),
                }],
            )
            .verify_network()
            .await?
        }
        Api::IcpRosetta => icp_rosetta::IcpClient::new(urls).verify_network().await?,
        Api::Algod => algod::AlgodClient::new(urls).verify_network(chain).await?,
        Api::AlgorandIndexer => {
            algorand_indexer::AlgorandIndexerClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::LotusJsonRpc => {
            lotus_json_rpc::LotusClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::TezosRpc => {
            tezos_rpc::TezosClient::new(urls)
                .verify_network(chain)
                .await?
        }
        Api::Tzkt => tzkt::TzktClient::new(urls).verify_network(chain).await?,
        Api::MoneroDaemonRpc => monero_daemon_rpc::verify_network(url, chain).await?,
        // The server's chain name and Sapling activation height.
        Api::Lightwalletd => {
            lightwalletd::LightwalletdClient::new(urls)
                .verify_network(chain)
                .await?
        }
        // The node's headers, checked back to the network's checkpoint.
        Api::LitecoinP2p => {
            litecoin_p2p::LitecoinP2pClient::new(urls)
                .session(chain, &Default::default())
                .await?;
        }
        Api::Whatsonchain
        | Api::BchRestV2
        | Api::Insight
        | Api::KaspaRest
        | Api::Blockscout
        | Api::TrongridV1
        | Api::Nearblocks
        | Api::Fastnear
        | Api::Filfox
        | Api::IcpReplica => return Ok(false),
    }
    Ok(true)
}

/// An endpoint as [`NetworkChecks`] keys it: the network it is configured
/// for, the API it is asked through and its URL.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    chain: Chain,
    api: EndpointApi,
    url: String,
}

/// What an endpoint's network check came to: `Ok` when it named the network
/// it is configured for, [`ApiError::WrongNetwork`] when it named another,
/// and any other error when it gave no answer that names a network.
type Outcome = Result<(), ApiError>;

/// Whether `outcome` is the endpoint's answer, which stands for the process,
/// rather than a check that got none.
fn answered(outcome: &Outcome) -> bool {
    matches!(outcome, Ok(()) | Err(ApiError::WrongNetwork(_)))
}

enum Slot {
    /// The endpoint answered, as its network or as another.
    Answered(Outcome),
    /// A check in flight: its task, and the outcome it sends once it ends.
    Asking {
        outcome: tokio::sync::watch::Receiver<Option<Outcome>>,
        task: tokio::task::AbortHandle,
    },
}

/// Where an endpoint's check stands when a request would go to it.
enum Standing {
    Known(Outcome),
    Asking(tokio::sync::watch::Receiver<Option<Outcome>>),
}

/// Each endpoint's network, asked once per process before any request is
/// sent to it.
///
/// The first time an endpoint would be asked anything, it is asked its
/// network through [`verify_network`], in a task of its own; every later
/// request waits for that check or reads its outcome. An answer, as the
/// network or as another, stands for the process. A check that got no answer
/// that names a network (the endpoint was unreachable, refused the question
/// or answered something else) is asked again the next time. An endpoint of
/// an API that cannot name its network ([`asks_network`]) is admitted
/// unasked, as the health probe reports it.
///
/// A check runs on after the request that started it, but not after these
/// checks: dropping them, with the service that holds them, aborts every
/// check in flight, so no retry reaches an endpoint once they are gone.
#[derive(Default)]
pub(crate) struct NetworkChecks {
    slots: parking_lot::Mutex<HashMap<Key, Slot>>,
}

impl Drop for NetworkChecks {
    fn drop(&mut self) {
        for slot in self.slots.get_mut().values() {
            if let Slot::Asking { task, .. } = slot {
                task.abort();
            }
        }
    }
}

impl NetworkChecks {
    /// The endpoints in `endpoints` known to be on `chain`'s network.
    ///
    /// Starts a check for each endpoint not yet asked. When none is known to
    /// be on the network yet, waits until a check admits one and answers with
    /// it, while the other checks run on. `Err` when no endpoint is: the error
    /// of a check that got no answer, which a later one may get, before that
    /// of an endpoint on another network.
    pub(crate) async fn admit(
        self: &Arc<Self>,
        chain: Chain,
        endpoints: Vec<Endpoint>,
    ) -> Result<Vec<Endpoint>, ApiError> {
        self.admit_waiting(chain, endpoints, false).await
    }

    /// The endpoints in `endpoints` on `chain`'s network, in their order,
    /// once every one's check has ended: for a request that weighs the
    /// endpoints against each other, which one admitted endpoint cannot
    /// answer. `Err` as [`Self::admit`] when none is.
    pub(crate) async fn admit_every(
        self: &Arc<Self>,
        chain: Chain,
        endpoints: Vec<Endpoint>,
    ) -> Result<Vec<Endpoint>, ApiError> {
        self.admit_waiting(chain, endpoints, true).await
    }

    async fn admit_waiting(
        self: &Arc<Self>,
        chain: Chain,
        endpoints: Vec<Endpoint>,
        every: bool,
    ) -> Result<Vec<Endpoint>, ApiError> {
        use futures::StreamExt;
        let mut admitted = Vec::new();
        let mut refusals = Vec::new();
        let mut asking = futures::stream::FuturesUnordered::new();
        for (position, endpoint) in endpoints.into_iter().enumerate() {
            match self.standing(chain, &endpoint) {
                Standing::Known(Ok(())) => admitted.push((position, endpoint)),
                Standing::Known(Err(error)) => refusals.push(error),
                Standing::Asking(mut outcome) => asking.push(async move {
                    let found = outcome
                        .wait_for(Option::is_some)
                        .await
                        .ok()
                        .and_then(|found| found.clone());
                    let outcome = found.unwrap_or_else(|| {
                        Err(ApiError::Transport(
                            "The endpoint's network check ended without an answer".into(),
                        ))
                    });
                    (position, endpoint, outcome)
                }),
            }
        }
        while every || admitted.is_empty() {
            let Some((position, endpoint, outcome)) = asking.next().await else {
                break;
            };
            match outcome {
                Ok(()) => admitted.push((position, endpoint)),
                Err(error) => refusals.push(error),
            }
        }
        if !admitted.is_empty() || refusals.is_empty() {
            admitted.sort_by_key(|(position, _)| *position);
            return Ok(admitted.into_iter().map(|(_, endpoint)| endpoint).collect());
        }
        refusals.sort_by_key(|error| matches!(error, ApiError::WrongNetwork(_)));
        Err(refusals.swap_remove(0))
    }

    /// `endpoint`'s check, started now if it has not been asked or its last
    /// check got no answer.
    fn standing(self: &Arc<Self>, chain: Chain, endpoint: &Endpoint) -> Standing {
        if !asks_network(chain, endpoint.api) {
            return Standing::Known(Ok(()));
        }
        let key = Key {
            chain,
            api: endpoint.api,
            url: endpoint.url.clone(),
        };
        let mut slots = self.slots.lock();
        match slots.get(&key) {
            Some(Slot::Answered(outcome)) => return Standing::Known(outcome.clone()),
            // A check whose task ended without sending an outcome, as when
            // its runtime shut down, is asked again.
            Some(Slot::Asking { outcome, .. }) if outcome.has_changed().is_ok() => {
                return Standing::Asking(outcome.clone());
            }
            _ => {}
        }
        let (sender, outcome) = tokio::sync::watch::channel(None);
        // Held weakly, so that the checks can drop, and abort the task, while
        // it runs. The slot is filled before the lock is released, which the
        // task waits for before it records its outcome.
        let checks = Arc::downgrade(self);
        let slot = key.clone();
        let task = tokio::spawn(async move {
            let found = verify_network(key.chain, key.api, &key.url).await.map(drop);
            if let Some(checks) = checks.upgrade() {
                let mut slots = checks.slots.lock();
                if answered(&found) {
                    slots.insert(key, Slot::Answered(found.clone()));
                } else {
                    slots.remove(&key);
                }
            }
            sender.send_replace(Some(found));
        });
        slots.insert(
            slot,
            Slot::Asking {
                outcome: outcome.clone(),
                task: task.abort_handle(),
            },
        );
        Standing::Asking(outcome)
    }

    /// Forget every answer, as a new process would: each endpoint is asked
    /// again.
    #[cfg(test)]
    pub(crate) fn forget(&self) {
        self.slots.lock().clear();
    }

    /// Take `endpoint` to be on `chain`'s network without asking it: a
    /// test's own endpoints are, by construction.
    #[cfg(test)]
    pub(crate) fn assume(&self, chain: Chain, endpoint: &Endpoint) {
        self.slots.lock().insert(
            Key {
                chain,
                api: endpoint.api,
                url: endpoint.url.clone(),
            },
            Slot::Answered(Ok(())),
        );
    }
}

#[cfg(test)]
#[path = "tests/network.rs"]
mod tests;
