use super::*;
use crate::api::endpoint::EndpointCapability;
use crate::store::state::WalletState;

fn wallet(id: &str, chain: Chain, address: Option<&str>) -> WalletState {
    WalletState {
        id: id.to_string(),
        name: format!("{id} wallet"),
        signing: crate::store::state::WalletSigning::SeedPhrase {
            password_protected: false,
        },
        include_in_portfolio_total: true,
        chain_id: chain,
        xpub: None,
        derivation_path: None,
        derivation_profile: None,
        derivation_flags: Default::default(),
        holdings: Vec::new(),
        address: address.map(str::to_string),
        restore_height: None,
        hidden_holdings: Vec::new(),
        icp_principal: None,
        near_account_key: None,
        starknet_public_key: None,
        multisig_policy: None,
        balances_read_at: None,
    }
}

/// Only the wallets on the chain, only the ones with an address, and the
/// address for the network each is on.
#[test]
fn targets_are_the_chains_wallets_that_have_an_address() {
    let state = ResidentState {
        wallets: vec![
            wallet("w1", Chain::Solana, Some("So1")),
            wallet("w2", Chain::Solana, None),
            wallet("w3", Chain::Bitcoin, Some("bc1")),
        ],
        ..Default::default()
    };

    let solana = targets(&state, Chain::Solana, &[]);
    assert_eq!(solana.len(), 1);
    assert_eq!(solana[0].wallet_id, "w1");
    assert_eq!(solana[0].address, "So1");
    assert_eq!(solana[0].wallet_name, "w1 wallet");

    // Scoped to one wallet.
    assert!(targets(&state, Chain::Solana, &["w1".to_string()]).len() == 1);
    assert!(targets(&state, Chain::Solana, &["w3".to_string()]).is_empty());
}

/// A wallet on a testnet fetches that network's history, and the record
/// still lands under the family.
///
/// Filing under the network would rename the asset and leave the mainnet
/// holding beside it; fetching from the family read the mainnet chain and
/// found nothing. The two are separate answers.
#[test]
fn a_testnet_wallet_fetches_and_persists_its_exact_network() {
    let state = ResidentState {
        wallets: vec![wallet("w1", Chain::BitcoinTestnet4, Some("tb1test"))],
        ..Default::default()
    };
    let target = &targets(&state, Chain::Bitcoin, &[])[0];
    assert_eq!(target.network, Chain::BitcoinTestnet4, "fetched from");
    assert_eq!(target.address, "tb1test");

    let record = record_for(
        target,
        &Default::default(),
        crate::service::network_history::NormalizedHistoryItem {
            deployment_id: Some("bitcoin-testnet-4:native".to_string()),
            kind: crate::store::wallet_domain::TransactionKind::Receive,
            status: crate::store::wallet_domain::TransactionStatus::Confirmed,
            asset_display_name: "Bitcoin".to_string(),
            symbol: "tBTC".to_string(),
            chain_id: crate::registry::Chain::BitcoinTestnet4,
            amount: "1".into(),
            counterparty: "tb1other".to_string(),
            tx_hash: "abc".to_string(),
            block_height: None,
            timestamp: 1.0,
        },
    );
    assert_eq!(
        record.chain_id,
        crate::registry::Chain::BitcoinTestnet4,
        "filed under"
    );
    assert_eq!(
        record.deployment_id.as_deref(),
        Some("bitcoin-testnet-4:native")
    );
}

/// An entry the chain has not dated yet is stored as the unknown sentinel the
/// other history paths use, not as the Unix epoch.
#[test]
fn an_undated_entry_is_stored_as_unknown() {
    let state = ResidentState {
        wallets: vec![wallet("w1", Chain::Litecoin, Some("ltc1me"))],
        ..Default::default()
    };
    let target = &targets(&state, Chain::Litecoin, &[])[0];
    let entry = |timestamp| crate::service::network_history::NormalizedHistoryItem {
        deployment_id: Some("litecoin:native".to_string()),
        kind: crate::store::wallet_domain::TransactionKind::Receive,
        status: crate::store::wallet_domain::TransactionStatus::Pending,
        asset_display_name: "Litecoin".to_string(),
        symbol: "LTC".to_string(),
        chain_id: crate::registry::Chain::Litecoin,
        amount: "1".into(),
        counterparty: String::new(),
        tx_hash: "abc".to_string(),
        block_height: None,
        timestamp,
    };
    assert_eq!(
        record_for(target, &Default::default(), entry(0.0)).created_at_unix,
        SENTINEL_CREATED_AT_UNIX
    );
    assert_eq!(
        record_for(target, &Default::default(), entry(1_700_000_000.0)).created_at_unix,
        1_700_000_000.0
    );
}

/// A wallet on a testnet fetches the address for that network.
#[test]
fn a_target_follows_the_network_the_wallet_is_on() {
    let state = ResidentState {
        wallets: vec![
            wallet("w1", Chain::Bitcoin, Some("bc1main")),
            wallet("w2", Chain::BitcoinTestnet4, Some("tb1test")),
        ],
        ..Default::default()
    };
    let addresses: Vec<_> = targets(&state, Chain::Bitcoin, &[])
        .into_iter()
        .map(|target| (target.network, target.address))
        .collect();
    assert!(addresses.contains(&(Chain::Bitcoin, "bc1main".to_string())));
    assert!(addresses.contains(&(Chain::BitcoinTestnet4, "tb1test".to_string())));
}

/// The record carries the wallet the entry belongs to, and an id a front
/// end can parse back.
#[test]
fn a_record_names_its_wallet_and_carries_a_uuid() {
    let target = Target {
        wallet_id: "w1".to_string(),
        wallet_name: "Main".to_string(),
        address: "So1".to_string(),
        network: Chain::Solana,
    };
    let record = record_for(
        &target,
        &Default::default(),
        crate::service::network_history::NormalizedHistoryItem {
            deployment_id: None,
            kind: crate::store::wallet_domain::TransactionKind::Receive,
            status: crate::store::wallet_domain::TransactionStatus::Confirmed,
            asset_display_name: "Solana".to_string(),
            symbol: "SOL".to_string(),
            chain_id: crate::registry::Chain::Solana,
            amount: "1.5".into(),
            counterparty: "So2".to_string(),
            tx_hash: "sig".to_string(),
            block_height: Some(7),
            timestamp: 1_700_000_000.0,
        },
    );
    assert_eq!(record.wallet_id.as_deref(), Some("w1"));
    assert_eq!(record.wallet_name, "Main");
    assert_eq!(
        record.history_source,
        Some(crate::store::persistence_models::HistorySource::Internal)
    );
    assert_eq!(record.created_at_unix, 1_700_000_000.0);
    assert_eq!(record.receipt_block_number, Some(7));
    // Parseable as a UUID: a front end drops a row whose id is not.
    assert_eq!(record.id.len(), 36);
    assert_eq!(
        record.id.chars().filter(|c| *c == '-').count(),
        4,
        "{}",
        record.id
    );
    assert_eq!(&record.id[14..15], "4", "version nibble: {}", record.id);

    // An empty hash is no hash, not an empty one.
    let mut entry = crate::service::network_history::NormalizedHistoryItem {
        deployment_id: None,
        kind: crate::store::wallet_domain::TransactionKind::Send,
        status: crate::store::wallet_domain::TransactionStatus::Confirmed,
        asset_display_name: "Solana".to_string(),
        symbol: "SOL".to_string(),
        chain_id: crate::registry::Chain::Solana,
        amount: "0".into(),
        counterparty: String::new(),
        tx_hash: String::new(),
        block_height: None,
        timestamp: 0.0,
    };
    assert_eq!(
        record_for(&target, &Default::default(), entry.clone()).transaction_hash,
        None
    );
    entry.tx_hash = "abc".to_string();
    assert_eq!(
        record_for(&target, &Default::default(), entry)
            .transaction_hash
            .as_deref(),
        Some("abc")
    );
}

/// A row of a token the user lists is named as the list names it, as its
/// sends are; the feed's name for an unknown contract is the contract.
#[test]
fn a_listed_token_is_named_as_the_list_names_it() {
    let target = Target {
        wallet_id: "w1".to_string(),
        wallet_name: "Main".to_string(),
        address: "rHolder".to_string(),
        network: Chain::Xrp,
    };
    let id = "xrp:trust line token:USD.rhub8VRN55s94qWKDv6jmDy1pUykJzF3wq";
    let entry = crate::service::network_history::NormalizedHistoryItem {
        deployment_id: Some(id.into()),
        kind: crate::store::wallet_domain::TransactionKind::Receive,
        status: crate::store::wallet_domain::TransactionStatus::Confirmed,
        asset_display_name: "USD.rhub8VRN55s94qWKDv6jmDy1pUykJzF3wq".to_string(),
        symbol: "USD.rhub8VRN55s94qWKDv6jmDy1pUykJzF3wq".to_string(),
        chain_id: Chain::Xrp,
        amount: "5".into(),
        counterparty: "rOther".to_string(),
        tx_hash: "hash".to_string(),
        block_height: None,
        timestamp: 1_700_000_000.0,
    };
    let names = [(
        id.to_string(),
        ("GateHub USD".to_string(), "USD".to_string()),
    )]
    .into();
    let named = record_for(&target, &names, entry.clone());
    assert_eq!(
        (named.asset_display_name.as_str(), named.symbol.as_str()),
        ("GateHub USD", "USD")
    );
    let unnamed = record_for(&target, &Default::default(), entry);
    assert_eq!(unnamed.symbol, "USD.rhub8VRN55s94qWKDv6jmDy1pUykJzF3wq");
}

/// The tokens a page decodes with are the known ones for that chain,
/// contracts in their canonical form.
#[test]
fn descriptors_are_the_known_tokens_for_the_chain() {
    use crate::store::wallet_domain::TokenPreferenceEntry;
    fn entry(chain: crate::registry::Chain, contract: &str) -> TokenPreferenceEntry {
        TokenPreferenceEntry {
            token: crate::catalog::tokens::TokenDeploymentEntry {
                deployment_id: "fixture:token".into(),
                token_id: "fixture:token".into(),
                chain_id: chain,
                name: "Token".to_string(),
                symbol: "TKN".to_string(),
                token_standard: Some(crate::registry::TokenStandard::Erc20),
                contract: contract.to_string(),
                coingecko_id: String::new(),
                coinpaprika_id: String::new(),
                decimals: 6,
                tags: Vec::new(),
                color: None,
                artwork_name: String::new(),
            },
            is_built_in: true,
        }
    }
    let state = ResidentState {
        token_preferences: vec![
            entry(
                crate::registry::Chain::Ethereum,
                "0xAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            ),
            entry(
                crate::registry::Chain::Solana,
                "So11111111111111111111111111111111111111112",
            ),
        ],
        ..Default::default()
    };

    let descriptors = token_descriptors(&state, Chain::Ethereum);
    assert_eq!(descriptors.len(), 1);
    assert_eq!(
        descriptors[0].contract, "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "the contract crosses in its canonical form"
    );
    assert_eq!(descriptors[0].decimals, 6);
    // A chain that hosts no known tokens decodes none.
    assert!(token_descriptors(&state, Chain::EthereumClassic).is_empty());
}

#[test]
fn descriptors_use_each_concrete_networks_token_deployments() {
    let state = ResidentState {
        token_preferences: crate::store::state::built_in_token_preferences(),
        ..Default::default()
    };
    for network in Chain::all().filter(|chain| chain.is_evm()) {
        let expected: std::collections::BTreeSet<_> = state
            .token_preferences
            .iter()
            .filter(|entry| entry.hosting_chain() == Some(network))
            .map(|entry| entry.token.contract.clone())
            .collect();
        let actual: std::collections::BTreeSet<_> = token_descriptors(&state, network)
            .into_iter()
            .map(|descriptor| descriptor.contract)
            .collect();
        assert_eq!(actual, expected, "{network} history deployment identities");
    }
}

/// A chain no explorer serves fails per wallet and says so, rather than
/// raising and losing the wallets that did answer.
///
/// Offline: `explorer_query_url` refuses before any request is made.
#[tokio::test]
async fn a_chain_no_explorer_serves_counts_a_failure_and_reports_it() {
    let service = WalletService::new(Vec::new()).expect("service");
    // The merge writes, so the store has to be open — a failed page still
    // ends in a merge of nothing.
    let db = std::env::temp_dir()
        .join(format!(
            "spectra-evm-history-{}.sqlite",
            crate::store::new_id()
        ))
        .to_string_lossy()
        .into_owned();
    service.opened(db).await.expect("open");
    service
        .upsert_wallet(wallet("w1", Chain::Cronos, Some("0xabc")))
        .await
        .expect("wallet");

    let outcome = service
        .refresh_evm_chain_history(Chain::Cronos, Vec::new(), false, None)
        .await
        .expect("refresh");
    assert_eq!(outcome.wallets_refreshed, 0);
    assert_eq!(outcome.wallets_failed, 1);
    assert_eq!(outcome.added, 0);
    assert!(!outcome.exhausted, "a failed page is not the last page");
    assert_eq!(outcome.diagnostics.len(), 1);
    assert_eq!(outcome.diagnostics[0].wallet_id, "w1");
    assert_eq!(outcome.diagnostics[0].source_used, "none");
    assert!(outcome.diagnostics[0].error.is_some());
}

/// A UTXO wallet with no known addresses cannot claim complete history, and asking for
/// an unknown chain is refused.
///
/// Offline: the keypool is empty, so no provider is reached.
#[tokio::test]
async fn a_utxo_wallet_with_no_known_addresses_is_not_exhausted() {
    let service = WalletService::new(Vec::new()).expect("service");
    let db = std::env::temp_dir()
        .join(format!(
            "spectra-utxo-history-{}.sqlite",
            crate::store::new_id()
        ))
        .to_string_lossy()
        .into_owned();
    service.opened(db).await.expect("open");
    service
        .upsert_wallet(wallet("w1", Chain::Litecoin, Some("ltc1")))
        .await
        .expect("wallet");

    let outcome = service
        .refresh_utxo_chain_history(Chain::Litecoin, Vec::new(), false, None)
        .await
        .expect("refresh");
    assert_eq!(outcome.wallets_refreshed, 0);
    assert_eq!(outcome.wallets_failed, 1);
    assert!(!outcome.exhausted);
    assert_eq!(outcome.added, 0);
}

/// A UTXO wallet one of whose addresses did not answer stores nothing.
///
/// Netting is over the whole address set, so an address that did not answer
/// is a wrong amount rather than a missing row. The wallet is counted failed,
/// nothing is merged for it, and its cursor is left loadable so a later
/// refresh nets the whole set again.
///
/// One address answers with a transaction and the other refuses, which is
/// the case the offline gate cannot reach — hence the mock backend.
#[tokio::test]
async fn a_utxo_wallet_whose_address_did_not_answer_stores_nothing() {
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};
    const ANSWERS: &str = "ltc1qw508d6qejxtdg4y5r3zarvary0c5xw7kgmn4n9";
    const REFUSES: &str = "LhK2kQwiaAvhjWY799cZvMyYwnQAcxkarr";

    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(|request: &Request| {
            if !request.url.path().contains(ANSWERS) {
                return ResponseTemplate::new(500);
            }
            ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "transactions": [{
                    "txid": "aa11",
                    "blockTime": 1_700_000_000u64,
                    "blockHeight": 900_000u64,
                    "value": "100000",
                    "fees": "500",
                    "vin": [{ "addresses": [ANSWERS] }],
                }]
            }))
        })
        .mount(&server)
        .await;

    let service = WalletService::serving(vec![crate::service::ChainEndpoints {
        capabilities: EndpointCapability::ALL.to_vec(),
        chain_id: Chain::Litecoin,
        endpoints: vec![server.uri()],
    }])
    .expect("service");
    let db = std::env::temp_dir()
        .join(format!(
            "spectra-utxo-fail-{}.sqlite",
            crate::store::new_id()
        ))
        .to_string_lossy()
        .into_owned();
    service.opened(db).await.expect("open");
    service
        .upsert_wallet(wallet("w1", Chain::Litecoin, Some(ANSWERS)))
        .await
        .expect("wallet");
    // The second address is the wallet's keypool, which is where the
    // refresh reads the rest of the set from.
    service
        .register_owned_address(
            "w1".to_string(),
            Chain::Litecoin,
            REFUSES.to_string(),
            None,
            None,
            None,
        )
        .await
        .expect("owned address");

    let outcome = service
        .refresh_utxo_chain_history(Chain::Litecoin, Vec::new(), false, None)
        .await
        .expect("refresh");
    assert_eq!(outcome.wallets_refreshed, 0);
    assert_eq!(outcome.wallets_failed, 1);
    assert_eq!(
        outcome.added, 0,
        "a half-fetched transaction nets to a figure no address agrees with"
    );
    assert_eq!(outcome.updated, 0);
    assert!(
        !service
            .history_cursor(Chain::Litecoin, "w1".to_string())
            .is_exhausted,
        "a wallet that failed must stay loadable"
    );
}

/// Only an EVM chain has an explorer page to fetch.
#[tokio::test]
async fn a_non_evm_chain_is_refused() {
    let service = WalletService::new(Vec::new()).expect("service");
    assert!(
        service
            .refresh_evm_chain_history(Chain::Solana, Vec::new(), false, None)
            .await
            .is_err()
    );
    // With no wallets there is nothing to fetch, no error and no store to
    // write to.
    let outcome = service
        .refresh_evm_chain_history(Chain::Ethereum, Vec::new(), false, None)
        .await
        .expect("refresh");
    assert_eq!(outcome.wallets_refreshed, 0);
    assert!(outcome.exhausted);
}

/// A chain with no wallets is not an error and not a network call.
#[tokio::test]
async fn a_chain_with_no_wallets_refreshes_nothing() {
    let service = WalletService::new(Vec::new()).expect("service");
    let outcome = service
        .refresh_chain_history_page(Chain::Solana, Vec::new(), false)
        .await
        .expect("refresh");
    assert_eq!(outcome.wallets_refreshed, 0);
    assert_eq!(outcome.added, 0);
}

#[tokio::test]
async fn owned_history_scope_and_failed_clock_are_core_decisions() {
    use crate::service::HistoryRefreshScope;
    let service = WalletService::new(vec![]).unwrap();
    assert!(
        service
            .refresh_history(HistoryRefreshScope::All, false, None, 0.0)
            .await
            .is_err()
    );
    let path =
        std::env::temp_dir().join(format!("history-owned-{}.sqlite", crate::store::new_id()));
    service.opened(path.to_string_lossy().into()).await.unwrap();
    service
        .upsert_wallet(wallet("w1", Chain::Cronos, Some("0xabc")))
        .await
        .unwrap();
    assert!(
        service
            .refresh_history(
                HistoryRefreshScope::Wallets { wallet_ids: vec![] },
                false,
                None,
                0.0
            )
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        service
            .refresh_history(
                HistoryRefreshScope::Chains { chains: vec![] },
                false,
                None,
                0.0
            )
            .await
            .unwrap()
            .is_empty()
    );
    for _ in 0..2 {
        let result = service
            .refresh_history(HistoryRefreshScope::All, false, None, 3600.0)
            .await
            .unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].outcome.as_ref().unwrap().wallets_failed, 1);
    }
    assert!(
        !service
            .history_cursor(crate::registry::Chain::Cronos, "w1".into())
            .is_exhausted
    );
    // The run records its own outcome where the diagnostics screen reads it:
    // a failed read marks the chain degraded, in the English template the
    // screen localizes.
    assert_eq!(
        service
            .diagnostic_state()
            .await
            .degraded
            .get(&crate::registry::Chain::Cronos),
        Some(&crate::service::ChainDegradation::HistoryRefreshFailed)
    );
}

#[test]
fn evm_groups_share_only_the_same_network_and_address() {
    let target = |id: &str, network, address: &str| Target {
        wallet_id: id.into(),
        wallet_name: id.into(),
        address: address.into(),
        network,
    };
    let targets = vec![
        target("main-a", Chain::Ethereum, "0xAbC"),
        target("test", Chain::EthereumSepolia, "0xabc"),
        target("main-b", Chain::Ethereum, "0xabc"),
    ];
    let groups = evm_history_groups(&targets, false);
    assert_eq!(groups.len(), 2);
    assert!(
        groups
            .iter()
            .any(|(ids, _)| ids == &vec!["main-a", "main-b"])
    );
    assert!(groups.iter().any(|(ids, _)| ids == &vec!["test"]));
    assert_eq!(evm_history_groups(&targets, true).len(), 3);
}

#[tokio::test]
async fn wallet_history_scope_does_not_consume_another_wallet_cooldown() {
    use crate::service::HistoryRefreshScope;
    use crate::service::refresh_policy::HistoryRefreshKey;
    let service = WalletService::new(vec![]).unwrap();
    let path =
        std::env::temp_dir().join(format!("history-clock-{}.sqlite", crate::store::new_id()));
    service.opened(path.to_string_lossy().into()).await.unwrap();
    // Cronos has no keyless history provider: refusal is offline and remains retryable.
    for id in ["a", "b"] {
        service
            .upsert_wallet(wallet(id, Chain::Cronos, Some("0xabc")))
            .await
            .unwrap();
    }
    service
        .record_history_refresh(HistoryRefreshKey::new("a", crate::registry::Chain::Cronos))
        .await;
    let scope = |id: &str| HistoryRefreshScope::Wallets {
        wallet_ids: vec![id.into()],
    };
    assert!(
        service
            .refresh_history(scope("a"), false, None, 3600.0)
            .await
            .unwrap()
            .is_empty()
    );
    for _ in 0..2 {
        let results = service
            .refresh_history(scope("b"), false, None, 3600.0)
            .await
            .unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].outcome.as_ref().unwrap().wallets_failed, 1);
    }
}

#[tokio::test]
async fn history_identity_merges_sends_on_the_exact_network_and_rejects_deleted_wallets() {
    use crate::service::history_decode::*;
    let service = WalletService::new(vec![]).unwrap();
    let path = std::env::temp_dir().join(format!(
        "history-identity-{}.sqlite",
        crate::store::new_id()
    ));
    let db = path.to_string_lossy().to_string();
    service.opened(db.clone()).await.unwrap();
    let mut w = wallet(
        "w",
        Chain::Ethereum,
        Some("0x1111111111111111111111111111111111111111"),
    );
    w.chain_id = Chain::EthereumSepolia;
    service.upsert_wallet(w).await.unwrap();
    let page = EvmHistoryPageDecoded {
        native: vec![EvmNativeTransferItem {
            status: crate::store::wallet_domain::TransactionStatus::Failed,
            from_address: "0x1111111111111111111111111111111111111111".into(),
            to_address: "0x2222222222222222222222222222222222222222".into(),
            amount_decimal: "1".into(),
            transaction_hash: "same-hash".into(),
            block_number: 123,
            timestamp: 1700000000.0,
        }],
        ..Default::default()
    };
    let fetched = build_evm_transaction_records(EvmTransactionRecordRequest {
        decoded_page: page,
        normalized_address: "0x1111111111111111111111111111111111111111".into(),
        chain_id: Chain::EthereumSepolia,
        wallets: vec![EvmTransactionRecordWalletInput {
            wallet_id: "w".into(),
            wallet_name: "W".into(),
        }],
        unknown_timestamp_sentinel_unix: 0.0,
    })
    .remove(0);
    assert_eq!(
        fetched.status,
        crate::store::wallet_domain::TransactionStatus::Failed
    );
    assert_eq!(fetched.asset_display_name, "Test Ethereum");
    assert_eq!(fetched.symbol, "tETH");
    assert_eq!(
        fetched.deployment_id.as_deref(),
        Some("ethereum-sepolia:native")
    );
    let mut local = fetched.clone();
    local.id = "local-send".into();
    local.status = crate::store::wallet_domain::TransactionStatus::Pending;
    service.upsert_history_records(vec![local]).await.unwrap();
    let change = service
        .merge_fetched_history(vec![fetched.clone()])
        .await
        .unwrap();
    assert!(change.added.is_empty());
    assert_eq!(change.updated, vec!["local-send"]);
    let stored = service.transactions().await.unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(
        stored[0].status,
        crate::store::wallet_domain::TransactionStatus::Failed
    );
    assert_eq!(stored[0].chain_id, Chain::EthereumSepolia);
    let mut wrong_network = fetched.clone();
    wrong_network.chain_id = crate::registry::Chain::Ethereum;
    wrong_network.id = "wrong-network".into();
    assert!(
        service
            .merge_fetched_history(vec![wrong_network])
            .await
            .unwrap()
            .is_empty()
    );
    // The response was fetched before deletion and is submitted after the wallet transaction commits.
    service.set_secret_store(std::sync::Arc::new(
        crate::secrets::backends::InMemorySecretStore::new(),
    ));
    service
        .apply_state_command(crate::store::state::StateCommand::RemoveWallet {
            wallet_id: "w".into(),
        })
        .await
        .unwrap();
    assert!(
        service
            .merge_fetched_history(vec![fetched])
            .await
            .unwrap()
            .is_empty()
    );
    let reopened = WalletService::new(vec![]).unwrap();
    reopened.opened(db).await.unwrap();
    assert!(reopened.transactions().await.unwrap().is_empty());
}

#[test]
fn history_tokens_with_the_same_symbol_keep_distinct_contract_identities() {
    assert_eq!(
        crate::catalog::tokens::deployment_id_for(
            Chain::EthereumSepolia,
            Some("0x1111111111111111111111111111111111111111")
        )
        .as_deref(),
        Some("ethereum-sepolia:erc-20:0x1111111111111111111111111111111111111111")
    );

    use crate::service::history_decode::*;
    let tokens = [
        "0x1111111111111111111111111111111111111111",
        "0x2222222222222222222222222222222222222222",
    ]
    .into_iter()
    .map(|contract| EvmTokenTransferItem {
        standard: None,
        contract_address: contract.into(),
        token_name: "Same".into(),
        symbol: "SAME".into(),
        from_address: "from".into(),
        to_address: "to".into(),
        amount_decimal: "1".into(),
        transaction_hash: "tx".into(),
        block_number: 1,
        timestamp: 1.0,
    })
    .collect();
    let rows = build_evm_transaction_records(EvmTransactionRecordRequest {
        decoded_page: EvmHistoryPageDecoded {
            tokens,
            ..Default::default()
        },
        normalized_address: "from".into(),
        chain_id: crate::registry::Chain::Ethereum,
        wallets: vec![EvmTransactionRecordWalletInput {
            wallet_id: "w".into(),
            wallet_name: "W".into(),
        }],
        unknown_timestamp_sentinel_unix: 0.0,
    });
    let merged = crate::store::transaction_merge::merge_transactions(
        crate::store::transaction_merge::TransactionMergeRequest {
            existing_transactions: vec![],
            incoming_transactions: rows,
            strategy: crate::registry::HistoryFamily::Evm,
            chain_id: crate::registry::Chain::Ethereum,
            preserve_created_at_sentinel_unix: None,
        },
    );
    assert_eq!(merged.len(), 2);
    assert_ne!(merged[0].deployment_id, merged[1].deployment_id);
    assert!(merged.iter().all(|r| r.deployment_id.is_some()));
}

/// A service over `endpoints` on a fresh store.
async fn opened(endpoints: Vec<crate::service::ChainEndpoints>) -> std::sync::Arc<WalletService> {
    let service = WalletService::serving(endpoints).expect("service");
    let path = std::env::temp_dir()
        .join(format!("history-paging-{}.sqlite", crate::store::new_id()))
        .to_string_lossy()
        .into_owned();
    service.opened(path).await.expect("open");
    service
}

/// A full page of token transfers is not the end of the history, though no
/// contract on it is one the network knows: the refresh stores nothing from
/// it and says there is more. Loading more reads the next page, where the
/// network's own test token is stored under that network, named and scaled
/// as the catalog has it rather than as the provider says.
#[tokio::test]
async fn a_full_token_page_of_unknown_contracts_is_not_the_end_of_the_history() {
    use crate::store::state::{AppSettingUpdate, StateCommand};
    use serde_json::json;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};
    const OWNER: &str = "0x9858effd232b4033e47d90003d41ec34ecaeda94";
    const TEST_TOKEN: &str = "0xcac524bca292aaade2df8a05cc58f0a65b1b3bb9";
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(|request: &Request| {
            let query: HashMap<String, String> = request.url.query_pairs().into_owned().collect();
            let page: usize = query["page"].parse().unwrap();
            // Page one: a mainnet-only deployment and nineteen unknown contracts.
            let contracts: Vec<String> = match (query["action"].as_str(), page) {
                ("tokentx", 1) => {
                    std::iter::once("0x6c3ea9036406852006290770bedfcaba0e23a0e8".into())
                        .chain((1..20).map(|i| format!("0x{i:040x}")))
                        .collect()
                }
                ("tokentx", 2) => vec![TEST_TOKEN.into()],
                _ => vec![],
            };
            let rows: Vec<_> = contracts
                .iter()
                .enumerate()
                .map(|(i, contract)| {
                    json!({"hash": format!("0x{:064x}", page * 100 + i), "blockNumber": "42",
                        "timeStamp": "1700000000", "from": format!("0x{}", "22".repeat(20)),
                        "to": OWNER, "contractAddress": contract,
                        "tokenName": "Untrusted provider name", "tokenSymbol": "UNTRUSTED",
                        "tokenDecimal": "18", "value": "1250000", "logIndex": i.to_string()})
                })
                .collect();
            ResponseTemplate::new(200)
                .set_body_json(json!({"status": "1", "message": "OK", "result": rows}))
        })
        .mount(&server)
        .await;
    let service = opened(vec![]).await;
    for update in [
        AppSettingUpdate::AddCustomEndpoint {
            capabilities: vec![
                EndpointCapability::History,
                EndpointCapability::TokenHistory,
            ],
            chain_id: Chain::EthereumSepolia,
            api: crate::api::endpoint::EndpointApi::Blockscout,
            endpoint: server.uri(),
        },
        AppSettingUpdate::CustomEndpointsOnly {
            chain_id: Chain::EthereumSepolia,
            value: true,
        },
    ] {
        service
            .apply_state_command(StateCommand::SetAppSetting { update })
            .await
            .expect("endpoint");
    }
    let mut sepolia = wallet("w1", Chain::Ethereum, Some(OWNER));
    sepolia.chain_id = Chain::EthereumSepolia;
    service.upsert_wallet(sepolia).await.expect("wallet");

    let first = service
        .refresh_evm_chain_history(Chain::Ethereum, Vec::new(), false, Some(20))
        .await
        .expect("first page");
    assert_eq!(
        (first.wallets_failed, first.added, first.exhausted),
        (0, 0, false)
    );
    let second = service
        .refresh_evm_chain_history(Chain::Ethereum, Vec::new(), true, Some(20))
        .await
        .expect("second page");
    assert_eq!(
        (second.wallets_failed, second.added, second.exhausted),
        (0, 1, true)
    );
    let token_pages: Vec<String> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter_map(|request| {
            let query: HashMap<String, String> = request.url.query_pairs().into_owned().collect();
            (query.get("action").map(String::as_str) == Some("tokentx"))
                .then(|| query["page"].clone())
        })
        .collect();
    assert_eq!(token_pages, ["1", "2"]);
    let stored = service.transactions().await.unwrap();
    let rows: Vec<_> = stored
        .iter()
        .map(|row| {
            (
                row.chain_id,
                row.symbol.as_str(),
                row.asset_display_name.as_str(),
                row.amount.as_str(),
                row.deployment_id.clone(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [(
            Chain::EthereumSepolia,
            "tPYUSD",
            "Test PayPal USD",
            "1.25",
            Some(format!("ethereum-sepolia:erc-20:{TEST_TOKEN}"))
        )]
    );
}

/// A page of Solana signatures none of which moved anything for the wallet
/// is still a full page: the refresh stores nothing, is not exhausted, and
/// keeps the page's last signature as its cursor. Loading more asks for the
/// signatures before it, whose version 1 transaction is read, and a later
/// refresh of the newest page keeps the older record.
#[tokio::test]
async fn a_solana_page_that_stores_nothing_still_pages_on_from_its_last_signature() {
    use serde_json::{Value, json};
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};
    const OWNER: &str = "11111111111111111111111111111111";
    let older = "A".repeat(88);
    let server = MockServer::start().await;
    {
        let older = older.clone();
        Mock::given(any())
            .respond_with(move |request: &Request| {
                let call: Value = request.body_json().unwrap();
                let result = match call["method"].as_str() {
                    Some("getSignaturesForAddress") => {
                        if call["params"][1]["before"].is_null() {
                            json!(
                                (0..50)
                                    .map(|i| json!({"signature": format!("{i:088}")}))
                                    .collect::<Vec<_>>()
                            )
                        } else {
                            json!([{"signature": older}])
                        }
                    }
                    Some("getTransaction") => {
                        // The older one is a version 1 transaction, which a
                        // node refuses to a client supporting less, as
                        // mainnet's did on 2026-11-26.
                        let version_one = call["params"][0] == older.as_str();
                        if version_one
                            && call["params"][1]["maxSupportedTransactionVersion"]
                                .as_u64()
                                .is_none_or(|supported| supported < 1)
                        {
                            return ResponseTemplate::new(200).set_body_json(json!({
                                "jsonrpc": "2.0", "id": call["id"],
                                "error": {"code": -32015, "message": "Transaction version (1) is not supported by the requesting client"},
                            }));
                        }
                        let after = if version_one { 200 } else { 100 };
                        json!({"slot": 42, "blockTime": 1_700_000_000,
                            "transaction": {"message": {"accountKeys": [OWNER]}},
                            "meta": {"fee": 0, "preBalances": [100], "postBalances": [after]}})
                    }
                    _ => return ResponseTemplate::new(404),
                };
                ResponseTemplate::new(200)
                    .set_body_json(json!({"jsonrpc": "2.0", "id": call["id"], "result": result}))
            })
            .mount(&server)
            .await;
    }
    let service = opened(vec![crate::service::ChainEndpoints {
        capabilities: EndpointCapability::ALL.to_vec(),
        chain_id: Chain::Solana,
        endpoints: vec![server.uri()],
    }])
    .await;
    service
        .upsert_wallet(wallet("w1", Chain::Solana, Some(OWNER)))
        .await
        .expect("wallet");

    let first = service
        .refresh_chain_history_page(Chain::Solana, Vec::new(), false)
        .await
        .expect("first page");
    assert_eq!(
        (first.wallets_failed, first.added, first.exhausted),
        (0, 0, false)
    );
    let last = format!("{:088}", 49);
    assert_eq!(
        service
            .history_cursor(Chain::Solana, "w1".into())
            .next_cursor
            .as_deref(),
        Some(last.as_str())
    );
    let second = service
        .refresh_chain_history_page(Chain::Solana, Vec::new(), true)
        .await
        .expect("second page");
    assert_eq!(
        (second.wallets_failed, second.added, second.exhausted),
        (0, 1, true)
    );
    let before: Vec<Value> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|request| request.body_json::<Value>().unwrap())
        .filter(|call| call["method"] == "getSignaturesForAddress")
        .map(|call| call["params"][1]["before"].clone())
        .collect();
    assert_eq!(before, [Value::Null, json!(last)]);
    let amounts = |stored: Vec<crate::store::persistence_models::TransactionRecord>| {
        stored.into_iter().map(|row| row.amount).collect::<Vec<_>>()
    };
    assert_eq!(
        amounts(service.transactions().await.unwrap()),
        ["0.0000001"]
    );

    let head = service
        .refresh_chain_history_page(Chain::Solana, Vec::new(), false)
        .await
        .expect("head");
    assert_eq!((head.added, head.exhausted), (0, false));
    assert_eq!(
        amounts(service.transactions().await.unwrap()),
        ["0.0000001"]
    );
}

/// Injective's own node keeps only its newest blocks, and still indexes a
/// sent transaction from before them. The refresh stores the newer history
/// and the transaction snapshot says from when the wallet's history is
/// complete. The cut holds over pages and refreshes that do not reach it,
/// and goes once a read reaches the end of the history on a node that keeps
/// every block: here, once the node has been restored from an archive.
#[tokio::test]
async fn a_pruned_cosmos_node_stores_the_newer_history_and_says_where_it_is_cut() {
    use serde_json::json;
    use std::sync::atomic::{AtomicBool, Ordering};
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};
    const OWNER: &str = "inj1lhgy5ndrfamdtart7u4ula254njj4slydv30qy";
    const OTHER: &str = "inj1g2xq36j0svaqktyss57uw85m89c39ee9jveudx";
    let transfer = |hash: &str, height: u64, from: &str, to: &str| {
        json!({
            "txhash": hash.repeat(32), "height": height.to_string(), "code": 0,
            "timestamp": "2026-11-28T18:00:00Z",
            "events": [{"type": "transfer", "attributes": [
                {"key": "recipient", "value": to}, {"key": "sender", "value": from},
                {"key": "amount", "value": "5000inj"}, {"key": "msg_index", "value": "0"},
            ]}],
        })
    };
    let refusal = |message: String| {
        ResponseTemplate::new(500)
            .set_body_json(json!({"code": 13, "message": message, "details": []}))
    };
    let reindexed = std::sync::Arc::new(AtomicBool::new(false));
    let server = MockServer::start().await;
    {
        let reindexed = reindexed.clone();
        Mock::given(any())
            .respond_with(move |request: &Request| {
                let archived = reindexed.load(Ordering::SeqCst);
                if request.url.path().ends_with("/blocks/1") {
                    return if archived {
                        ResponseTemplate::new(200).set_body_json(json!({
                            "sdk_block": {"header": {"time": "2021-11-08T14:00:00Z"}},
                        }))
                    } else {
                        refusal("height 1 is not available, lowest height is 193725267".into())
                    };
                }
                if request.url.path().ends_with("/blocks/193725267") {
                    return ResponseTemplate::new(200).set_body_json(json!({
                        "sdk_block": {"header": {"time": "2026-11-28T16:08:58Z"}},
                    }));
                }
                let pairs: Vec<(String, String)> =
                    request.url.query_pairs().into_owned().collect();
                let value = |name: &str| {
                    pairs
                        .iter()
                        .find(|(key, _)| key == name)
                        .map(|(_, value)| value.clone())
                        .unwrap_or_default()
                };
                let (query, page) = (value("query"), value("page"));
                let past = || refusal(format!("page should be within [1, 1] range, given {page}"));
                if query.starts_with("message.sender") {
                    match (archived, query.contains("tx.height>=193725267"), page.as_str()) {
                        (false, false, _) => refusal(
                            "height 193723414 is not available, lowest height is 193725267".into(),
                        ),
                        (_, _, "1") => ResponseTemplate::new(200).set_body_json(json!({
                            "tx_responses": [transfer("aa", 193_800_000, OWNER, OTHER)], "total": "1",
                        })),
                        _ => past(),
                    }
                } else if page == "1" {
                    ResponseTemplate::new(200).set_body_json(json!({
                        "tx_responses": [transfer("bb", 193_810_000, OTHER, OWNER)], "total": "1",
                    }))
                } else {
                    past()
                }
            })
            .mount(&server)
            .await;
    }
    let service = opened(vec![crate::service::ChainEndpoints {
        capabilities: EndpointCapability::ALL.to_vec(),
        chain_id: Chain::Injective,
        endpoints: vec![server.uri()],
    }])
    .await;
    service
        .upsert_wallet(wallet("w1", Chain::Injective, Some(OWNER)))
        .await
        .expect("wallet");
    let cut = || async {
        service
            .transaction_snapshot()
            .await
            .unwrap()
            .truncated_history
    };
    let kept_since = vec![crate::service::TruncatedHistory {
        wallet_id: "w1".into(),
        kept_since_unix: crate::api::time::parse_iso8601_timestamp("2026-11-28T16:08:58Z").unwrap(),
    }];

    let first = service
        .refresh_chain_history_page(Chain::Injective, Vec::new(), false)
        .await
        .expect("first page");
    assert_eq!(
        (first.wallets_failed, first.added, first.exhausted),
        (0, 2, false)
    );
    assert_eq!(cut().await, kept_since);
    let last = service
        .refresh_chain_history_page(Chain::Injective, Vec::new(), true)
        .await
        .expect("last page");
    assert_eq!((last.wallets_failed, last.exhausted), (0, true));
    assert_eq!(cut().await, kept_since);

    reindexed.store(true, Ordering::SeqCst);
    let refreshed = service
        .refresh_chain_history_page(Chain::Injective, Vec::new(), false)
        .await
        .expect("refresh");
    assert!(!refreshed.exhausted);
    assert_eq!(
        cut().await,
        kept_since,
        "a refresh that stops short keeps the cut"
    );
    let end = service
        .refresh_chain_history_page(Chain::Injective, Vec::new(), true)
        .await
        .expect("end");
    assert!(end.exhausted);
    assert_eq!(cut().await, Vec::new());
}

/// A Cosmos address has history while the chain holds an account for it,
/// which it does from the first transfer it received: its nodes may keep
/// none of its transactions, and none is searched for.
#[tokio::test]
async fn a_cosmos_address_has_history_while_the_chain_holds_its_account() {
    use serde_json::json;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};
    const OWNER: &str = "inj1lhgy5ndrfamdtart7u4ula254njj4slydv30qy";
    const NEW: &str = "inj1g2xq36j0svaqktyss57uw85m89c39ee9jveudx";
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(|request: &Request| {
            let path = request.url.path();
            if path.ends_with(&format!("/accounts/{OWNER}")) {
                return ResponseTemplate::new(200).set_body_json(json!({"account": {
                    "@type": "/injective.types.v1beta1.EthAccount",
                    "base_account": {"address": OWNER, "account_number": "7", "sequence": "0"},
                }}));
            }
            if path.ends_with(&format!("/accounts/{NEW}")) {
                return ResponseTemplate::new(404).set_body_json(json!({
                    "code": 5, "message": format!("account {NEW} not found"),
                }));
            }
            panic!("{path} asked");
        })
        .mount(&server)
        .await;
    let service = opened(vec![crate::service::ChainEndpoints {
        capabilities: EndpointCapability::ALL.to_vec(),
        chain_id: Chain::Injective,
        endpoints: vec![server.uri()],
    }])
    .await;
    assert!(service.has_history(Chain::Injective, OWNER).await.unwrap());
    assert!(!service.has_history(Chain::Injective, NEW).await.unwrap());
}

/// A read's first page weighs every node, so it waits for each one's
/// network check, the slowest included; a later page in a new process
/// waits for the check of the node its read is on rather than going to
/// whichever node is admitted first.
#[tokio::test]
async fn a_cosmos_read_waits_for_every_node_and_continues_on_its_own() {
    use serde_json::json;
    use std::time::Duration;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};
    const OWNER: &str = "inj1lhgy5ndrfamdtart7u4ula254njj4slydv30qy";
    const OTHER: &str = "inj1g2xq36j0svaqktyss57uw85m89c39ee9jveudx";
    let latest = || {
        ResponseTemplate::new(200).set_body_json(json!({
            "sdk_block": {"header": {"chain_id": "injective-1", "height": "193900000"}},
        }))
    };
    let refusal = |message: String| {
        ResponseTemplate::new(500)
            .set_body_json(json!({"code": 2, "message": message, "details": []}))
    };
    // Checked at once; keeps blocks from 193800000 and indexes nothing older.
    let fast = MockServer::start().await;
    Mock::given(any())
        .respond_with(move |request: &Request| {
            let path = request.url.path();
            if path.ends_with("/blocks/latest") {
                latest()
            } else if path.ends_with("/blocks/1") {
                refusal("height 1 is not available, lowest height is 193800000".into())
            } else if path.contains("/blocks/") {
                ResponseTemplate::new(200).set_body_json(json!({
                    "sdk_block": {"header": {"time": "2026-11-28T16:00:00Z"}},
                }))
            } else {
                ResponseTemplate::new(200).set_body_json(json!({"tx_responses": [], "total": "0"}))
            }
        })
        .mount(&fast)
        .await;
    // Checked slowly; keeps blocks from 190916661, where the send is.
    let slow = MockServer::start().await;
    Mock::given(any())
        .respond_with(move |request: &Request| {
            let path = request.url.path();
            if path.ends_with("/blocks/latest") {
                return latest().set_delay(Duration::from_millis(300));
            }
            if path.ends_with("/blocks/1") {
                return refusal("height 1 is not available, lowest height is 190916661".into());
            }
            if path.contains("/blocks/") {
                return ResponseTemplate::new(200).set_body_json(json!({
                    "sdk_block": {"header": {"time": "2026-11-08T20:05:54Z"}},
                }));
            }
            let pairs: Vec<(String, String)> = request.url.query_pairs().into_owned().collect();
            let value = |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| key == name)
                    .map(|(_, value)| value.clone())
                    .unwrap_or_default()
            };
            match (value("query").starts_with("message.sender"), value("page").as_str()) {
                (true, "1") => ResponseTemplate::new(200).set_body_json(json!({
                    "tx_responses": [{
                        "txhash": "aa".repeat(32), "height": "191000000", "code": 0,
                        "timestamp": "2026-11-09T10:00:00Z",
                        "events": [{"type": "transfer", "attributes": [
                            {"key": "recipient", "value": OTHER}, {"key": "sender", "value": OWNER},
                            {"key": "amount", "value": "5000inj"}, {"key": "msg_index", "value": "0"},
                        ]}],
                    }],
                    "total": "1",
                })),
                (false, "1") => {
                    ResponseTemplate::new(200).set_body_json(json!({"tx_responses": [], "total": "0"}))
                }
                (_, page) => refusal(format!("page should be within [1, 1] range, given {page}")),
            }
        })
        .mount(&slow)
        .await;
    let service = opened(vec![crate::service::ChainEndpoints {
        capabilities: EndpointCapability::ALL.to_vec(),
        chain_id: Chain::Injective,
        endpoints: vec![fast.uri(), slow.uri()],
    }])
    .await;
    service
        .upsert_wallet(wallet("w1", Chain::Injective, Some(OWNER)))
        .await
        .expect("wallet");
    service.network_checks.forget();

    let first = service
        .refresh_chain_history_page(Chain::Injective, Vec::new(), false)
        .await
        .expect("first page");
    assert_eq!((first.wallets_failed, first.added), (0, 1));
    let kept_since = crate::api::time::parse_iso8601_timestamp("2026-11-08T20:05:54Z").unwrap();
    assert_eq!(
        service
            .transaction_snapshot()
            .await
            .unwrap()
            .truncated_history,
        vec![crate::service::TruncatedHistory {
            wallet_id: "w1".into(),
            kept_since_unix: kept_since,
        }]
    );

    service.network_checks.forget();
    let searched_on_fast = || async {
        fast.received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|request| request.url.path().ends_with("/txs"))
            .count()
    };
    let before = searched_on_fast().await;
    let last = service
        .refresh_chain_history_page(Chain::Injective, Vec::new(), true)
        .await
        .expect("last page");
    assert_eq!((last.wallets_failed, last.exhausted), (0, true));
    assert_eq!(
        searched_on_fast().await,
        before,
        "the read stays on its node"
    );
}
