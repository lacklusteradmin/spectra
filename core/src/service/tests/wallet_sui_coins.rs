//! A Sui wallet's coin objects by type, and what merging them costs,
//! against a node holding three SUI coins, three of a token and one of
//! another.

use super::*;
use crate::api::endpoint::EndpointApi;
use crate::api::sui_graphql::node;
use crate::derivation::setup::WalletSetupMethod;
use serde_json::Value;
use wiremock::{Mock, MockServer, Request, matchers::any};

fn token() -> String {
    format!("0x{}::usdc::USDC", "aa".repeat(32))
}

fn single() -> String {
    format!("0x{}::one::ONE", "bb".repeat(32))
}

/// The wallet's objects of `coin_type`, each SUI coin holding `sui`.
fn coins(coin_type: &str, sui: u64) -> Vec<Value> {
    let coin = |byte: &str, version: u64, balance: u64| {
        node::coin(
            &format!("0x{}", byte.repeat(32)),
            version,
            coin_type,
            balance,
        )
    };
    if coin_type == SUI {
        vec![coin("33", 7, sui), coin("44", 8, sui), coin("55", 9, sui)]
    } else if coin_type == token() {
        vec![
            coin("66", 10, 1_000_000),
            coin("77", 11, 1_000_000),
            coin("88", 12, 1_000_000),
        ]
    } else {
        vec![coin("99", 13, 5)]
    }
}

/// The wallet and a node whose simulation reports 1 MIST of computation and
/// 2 of storage for every million.
async fn wallet() -> (
    crate::service::loopback_service::OpenService,
    MockServer,
    String,
) {
    wallet_answering(4_000_000, [1_000_000, 2_000_000, 2_500_000]).await
}

/// The wallet, its SUI coins holding `sui` each, and a node whose
/// simulation reports `simulated` (computation, storage and rebate).
async fn wallet_answering(
    sui: u64,
    simulated: [u64; 3],
) -> (
    crate::service::loopback_service::OpenService,
    MockServer,
    String,
) {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(move |request: &Request| {
            let (operation, variables) = node::operation(request);
            node::respond(match operation.as_str() {
                "Chain" => node::chain(Chain::Sui),
                // Every coin object, or one type's (`Coin<T>`).
                "Objects" => node::objects(
                    variables["owner"].as_str().unwrap(),
                    match variables["type"].as_str().unwrap() {
                        "0x2::coin::Coin" => [SUI.to_string(), token(), single()]
                            .iter()
                            .flat_map(|kind| coins(kind, sui))
                            .collect(),
                        one => coins(
                            one.strip_prefix("0x2::coin::Coin<")
                                .and_then(|kind| kind.strip_suffix('>'))
                                .unwrap(),
                            sui,
                        ),
                    },
                ),
                "Balance" => node::balance(12_000_000),
                "CoinMetadata" => node::metadata(6),
                "Epoch" => node::epoch(10, 1000),
                "Simulate" => node::simulated(true, simulated),
                other => panic!("unexpected Sui operation {other}"),
            })
        })
        .mount(&server)
        .await;
    let service = crate::service::loopback_service::open().await;
    let wallet = service
        .import(crate::derivation::setup::tests::fixture(
            Chain::Sui,
            WalletSetupMethod::ImportPhrase,
        ))
        .await;
    use EndpointCapability::*;
    service
        .use_endpoint(
            Chain::Sui,
            EndpointApi::SuiGraphql,
            &[Balance, Fee, Broadcast, Verification],
            &server.uri(),
        )
        .await;
    (service, server, wallet)
}

/// Each coin type the wallet holds, SUI first and then by object count,
/// with its objects, its total in the type's decimals and whether a merge
/// would join any.
#[tokio::test]
async fn coin_objects_are_listed_by_type_sui_first() {
    let (service, _server, wallet) = wallet().await;
    let types = service.wallet_coin_objects(wallet).await.unwrap();
    let listed: Vec<_> = types
        .iter()
        .map(|t| {
            (
                t.coin_type.clone(),
                t.objects,
                t.balance.as_str(),
                t.mergeable,
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            (SUI.to_string(), 3, "0.012", true),
            (token(), 3, "3", true),
            (single(), 1, "0.000005", false),
        ]
    );
}

/// A merge's budget is its simulation's computation and storage with a fifth
/// to spare; a type one object holds has nothing to merge, and nothing is
/// stored for it.
#[tokio::test]
async fn a_merge_budgets_its_dry_run_cost_with_a_fifth_to_spare() {
    let (service, _server, wallet) = wallet().await;
    let refusal = service
        .build_coin_merge(wallet.clone(), single())
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("there is nothing to merge"), "{refusal}");
    assert!(service.list_sends().await.unwrap().is_empty());
    for coin_type in [token(), SUI.to_string()] {
        let built = service
            .build_coin_merge(wallet.clone(), coin_type.clone())
            .await
            .unwrap();
        assert_eq!(
            built.operation,
            Some(crate::send::stages::WalletOperation::MergeCoins {
                coin_type,
                objects: 3,
            })
        );
        // (1_000_000 + 2_000_000) × 6/5 MIST, the gas budget.
        let fee = built.review.network_fee.clone().unwrap();
        assert_eq!(
            (fee.amount.as_str(), fee.bound),
            ("0.0036", crate::send::stages::FeeBound::AtMost)
        );
        let prepared: Value = serde_json::from_str(&built.prepared_details).unwrap();
        assert_eq!(prepared["SuiMerge"]["transaction"]["gas_budget"], 3_600_000);
    }
}

/// SUI coins whose balances overflow their total, or a simulation whose
/// costs overflow theirs, refuse the merge rather than panicking.
#[tokio::test]
async fn balances_or_costs_that_overflow_are_refused() {
    let (service, _server, wallet) = wallet_answering(u64::MAX, [1, 2, 0]).await;
    let merged = service.build_coin_merge(wallet, SUI.to_string()).await;
    assert!(
        matches!(merged, Err(SpectraBridgeError::Decode { .. })),
        "{merged:?}"
    );
    let (service, _server, wallet) = wallet_answering(4_000_000, [u64::MAX, 1, 0]).await;
    let merged = service.build_coin_merge(wallet, SUI.to_string()).await;
    assert!(
        matches!(merged, Err(SpectraBridgeError::Decode { .. })),
        "{merged:?}"
    );
    assert!(service.list_sends().await.unwrap().is_empty());
}
