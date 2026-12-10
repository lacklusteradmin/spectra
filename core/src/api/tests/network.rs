use super::*;
use serde_json::json;
use std::time::Duration;
use wiremock::matchers::{any, body_partial_json, method};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// An Ethereum node answering `eth_chainId` with `chain_id`, asked exactly
/// `times` times before the server is dropped.
async fn evm_node(chain_id: &str, times: u64) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(body_partial_json(json!({"method": "eth_chainId"})))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"jsonrpc": "2.0", "id": 1, "result": chain_id})),
        )
        .expect(times)
        .mount(&server)
        .await;
    server
}

fn evm(server: &MockServer) -> Endpoint {
    Endpoint {
        api: EndpointApi::EvmJsonRpc,
        url: server.uri(),
    }
}

/// A node that names another network is never admitted, and is asked once:
/// its answer stands, however often its endpoints are asked for again.
#[tokio::test]
async fn an_endpoint_on_another_network_is_asked_once_and_never_admitted() {
    let checks = Arc::new(NetworkChecks::default());
    let sepolia = evm_node("0xaa36a7", 1).await;
    let mainnet = evm_node("0x1", 1).await;

    let refused = checks
        .admit(Chain::Ethereum, vec![evm(&sepolia)])
        .await
        .unwrap_err();
    assert!(matches!(refused, ApiError::WrongNetwork(_)), "{refused:?}");
    for _ in 0..3 {
        assert_eq!(
            checks
                .admit(Chain::Ethereum, vec![evm(&sepolia), evm(&mainnet)])
                .await,
            Ok(vec![evm(&mainnet)])
        );
    }
}

/// Requests that arrive while an endpoint's check is in flight wait for that
/// one check instead of each asking.
#[tokio::test]
async fn concurrent_requests_share_one_check() {
    let checks = Arc::new(NetworkChecks::default());
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"jsonrpc": "2.0", "id": 1, "result": "0x1"}))
                .set_delay(Duration::from_millis(200)),
        )
        .expect(1)
        .mount(&server)
        .await;
    let admitted = futures::future::join_all(
        (0..10).map(|_| checks.admit(Chain::Ethereum, vec![evm(&server)])),
    )
    .await;
    assert!(admitted.iter().all(|a| a == &Ok(vec![evm(&server)])));
}

/// Once an endpoint is admitted, a request does not wait for a slower
/// endpoint's check; that check runs on, once, and admits it for the
/// requests after it.
#[tokio::test]
async fn a_slow_check_runs_on_without_holding_up_requests() {
    let checks = Arc::new(NetworkChecks::default());
    let fast = evm_node("0x1", 1).await;
    let slow = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"jsonrpc": "2.0", "id": 1, "result": "0x1"}))
                .set_delay(Duration::from_millis(300)),
        )
        .expect(1)
        .mount(&slow)
        .await;
    let both = vec![evm(&fast), evm(&slow)];
    assert_eq!(
        checks.admit(Chain::Ethereum, both.clone()).await,
        Ok(vec![evm(&fast)])
    );
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let admitted = checks.admit(Chain::Ethereum, both.clone()).await.unwrap();
        if admitted.len() == 2 {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the slow check never ended"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A check that runs on ends with the checks that started it: once they
/// are dropped, an endpoint that has not answered is sent no retry.
#[tokio::test]
async fn a_check_ends_when_its_checks_are_dropped() {
    let checks = Arc::new(NetworkChecks::default());
    let fast = evm_node("0x1", 1).await;
    let failing = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&failing)
        .await;
    assert_eq!(
        checks
            .admit(Chain::Ethereum, vec![evm(&fast), evm(&failing)])
            .await,
        Ok(vec![evm(&fast)])
    );
    let asked = || async { failing.received_requests().await.unwrap().len() };
    tokio::time::timeout(Duration::from_secs(10), async {
        while asked().await == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the failing endpoint is asked");
    drop(checks);
    // Past the first retry's delay (`RetryProfile::ChainRead`, at most 420 ms).
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(asked().await, 1);
}

/// A request that weighs every endpoint waits for each one's check, and
/// gets them in the order it gave, whichever answered first; one that
/// answers nothing is left out.
#[tokio::test]
async fn a_request_for_every_endpoint_waits_for_each_check() {
    let checks = Arc::new(NetworkChecks::default());
    let fast = evm_node("0x1", 1).await;
    let slow = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"jsonrpc": "2.0", "id": 1, "result": "0x1"}))
                .set_delay(Duration::from_millis(300)),
        )
        .expect(1)
        .mount(&slow)
        .await;
    let silent = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&silent)
        .await;
    assert_eq!(
        checks
            .admit_every(Chain::Ethereum, vec![evm(&slow), evm(&silent), evm(&fast)])
            .await,
        Ok(vec![evm(&slow), evm(&fast)])
    );
    assert!(matches!(
        checks
            .admit_every(Chain::Ethereum, vec![evm(&silent)])
            .await,
        Err(ApiError::Status { status: 404, .. })
    ));
}

/// A check that got no answer naming a network is not one: it is reported
/// apart from a wrong network, ahead of it, and asked again next time,
/// when the endpoint may answer.
#[tokio::test]
async fn a_check_without_an_answer_is_asked_again_and_reported_apart() {
    let checks = Arc::new(NetworkChecks::default());
    let flaky = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(404))
        .up_to_n_times(1)
        .expect(1)
        .mount(&flaky)
        .await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"jsonrpc": "2.0", "id": 1, "result": "0x1"})),
        )
        .expect(1)
        .mount(&flaky)
        .await;
    let sepolia = evm_node("0xaa36a7", 1).await;

    let refused = checks
        .admit(Chain::Ethereum, vec![evm(&sepolia), evm(&flaky)])
        .await
        .unwrap_err();
    assert!(
        matches!(refused, ApiError::Status { status: 404, .. }),
        "{refused:?}"
    );
    assert_eq!(
        checks
            .admit(Chain::Ethereum, vec![evm(&sepolia), evm(&flaky)])
            .await,
        Ok(vec![evm(&flaky)])
    );
    assert!(matches!(
        checks.admit(Chain::Ethereum, vec![evm(&sepolia)]).await,
        Err(ApiError::WrongNetwork(_))
    ));
}

/// An endpoint of an API that cannot name its network is admitted without
/// a request, as the health probe reports it; nothing configured is no
/// refusal.
#[tokio::test]
async fn an_api_that_cannot_name_its_network_is_admitted_unasked() {
    let checks = Arc::new(NetworkChecks::default());
    let explorer = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&explorer)
        .await;
    let blockscout = Endpoint {
        api: EndpointApi::Blockscout,
        url: explorer.uri(),
    };
    assert!(!asks_network(Chain::Ethereum, EndpointApi::Blockscout));
    assert_eq!(
        checks
            .admit(Chain::Ethereum, vec![blockscout.clone()])
            .await,
        Ok(vec![blockscout])
    );
    assert_eq!(checks.admit(Chain::Ethereum, vec![]).await, Ok(vec![]));
}

/// The key is the network an endpoint is configured for: one URL saved for
/// two networks is admitted for the one it names alone.
#[tokio::test]
async fn an_endpoint_is_checked_for_each_network_it_is_configured_for() {
    let checks = Arc::new(NetworkChecks::default());
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"jsonrpc": "2.0", "id": 1, "result": "0x1"})),
        )
        .expect(2)
        .mount(&server)
        .await;
    assert_eq!(
        checks.admit(Chain::Ethereum, vec![evm(&server)]).await,
        Ok(vec![evm(&server)])
    );
    assert!(matches!(
        checks
            .admit(Chain::EthereumSepolia, vec![evm(&server)])
            .await,
        Err(ApiError::WrongNetwork(_))
    ));
}
