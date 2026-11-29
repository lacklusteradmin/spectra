use super::*;

const ADDRESS: &str = "cosmos1qypqxpq9qcrsszg2pvxq6rs0zqg3yyc5lzv7xu";
const OTHER: &str = "cosmos1zg69v7ys40x77y352eufp27daufrg4ncnjqz7q";

#[test]
fn an_account_is_read_from_every_type_that_holds_one() {
    let base = json!({
        "@type": "/cosmos.auth.v1beta1.BaseAccount",
        "address": ADDRESS, "account_number": "12", "sequence": "3",
    });
    let eth = json!({
        "@type": "/injective.types.v1beta1.EthAccount",
        "base_account": {"address": ADDRESS, "account_number": "12", "sequence": "3"},
        "code_hash": "xdJGAYb3IzySfn2y3McDwOUAtlPKgic7e/rYBF2FpHA=",
    });
    let vesting = json!({
        "@type": "/cosmos.vesting.v1beta1.ContinuousVestingAccount",
        "base_vesting_account": {
            "base_account": {"address": ADDRESS, "account_number": "12", "sequence": "3"},
            "original_vesting": [],
        },
    });
    let expected = CosmosAccount {
        account_number: 12,
        sequence: 3,
    };
    for account in [base, eth, vesting] {
        assert_eq!(account_from(&account, ADDRESS).unwrap(), expected);
    }
    // A module account holds no base account a key signs for, and an
    // answer for another address is not this one's.
    let module = json!({"@type": "/cosmos.auth.v1beta1.ModuleAccount", "name": "distribution"});
    assert!(account_from(&module, ADDRESS).is_err());
    let other = json!({"address": OTHER, "account_number": "1", "sequence": "0"});
    assert!(account_from(&other, ADDRESS).is_err());
}

#[test]
fn gas_prices_are_exact_fractions_of_their_decimals() {
    let price = decimal_gas_price("0.005000000000000000").unwrap();
    assert_eq!((price.numerator, price.denominator), (5, 1000));
    let price = decimal_gas_price("160000000").unwrap();
    assert_eq!((price.numerator, price.denominator), (160_000_000, 1));
    assert_eq!(
        decimal_gas_price("0.0025").unwrap().fee_for(100_001),
        Some(251)
    );
    for text in ["", ".", "-1", "1e5", "0.5x", "1.2.3"] {
        assert!(decimal_gas_price(text).is_none(), "{text}");
    }
}

#[test]
fn a_coin_list_is_summed_for_one_denomination() {
    assert_eq!(
        coins_of("100uatom,5ibc/27394FB0,7uatom", "uatom").unwrap(),
        107
    );
    assert_eq!(coins_of("5ibc/27394FB0", "uatom").unwrap(), 0);
    assert_eq!(coins_of("", "uatom").unwrap(), 0);
    assert!(coins_of("uatom", "uatom").is_err());
}

fn attribute(key: &str, value: &str) -> Value {
    json!({"key": key, "value": value, "index": true})
}

#[test]
fn history_reads_what_messages_moved_and_leaves_the_fee_aside() {
    // An SDK 0.50 answer: the fee's transfer has no `msg_index`.
    let sent = json!({
        "txhash": "ab".repeat(32), "height": "100", "code": 0,
        "timestamp": "2026-11-24T08:00:00Z",
        "events": [
            {"type": "transfer", "attributes": [
                attribute("recipient", "cosmos17xpfvakm2amg962yls6f84z3kell8c5lserqta"),
                attribute("sender", ADDRESS),
                attribute("amount", "5000uatom"),
            ]},
            {"type": "transfer", "attributes": [
                attribute("recipient", OTHER),
                attribute("sender", ADDRESS),
                attribute("amount", "1000000uatom"),
                attribute("msg_index", "0"),
            ]},
        ],
    });
    let entry = history_entry(&sent, ADDRESS, "uatom").unwrap().unwrap();
    assert_eq!(entry.txid, "AB".repeat(32));
    assert_eq!(entry.amount, HistoryAmount::Units(1_000_000));
    assert!(!entry.incoming);
    assert_eq!(entry.outcome, HistoryOutcome::Confirmed);
    assert_eq!(entry.counterparty, OTHER);
    assert_eq!(entry.block_height, Some(100));
    assert!(entry.timestamp.is_some());

    // An older node lists each message's events under its log.
    let received = json!({
        "txhash": "cd".repeat(32), "height": "7", "code": 0,
        "logs": [{"msg_index": 0, "events": [
            {"type": "transfer", "attributes": [
                attribute("recipient", ADDRESS),
                attribute("sender", OTHER),
                attribute("amount", "250uatom,9ibc/27394FB0"),
            ]},
        ]}],
        "events": [],
    });
    let entry = history_entry(&received, ADDRESS, "uatom").unwrap().unwrap();
    assert_eq!(entry.amount, HistoryAmount::Units(250));
    assert!(entry.incoming);
    assert_eq!(entry.counterparty, OTHER);

    // Another coin only: nothing happened to this coin's balance.
    let other_coin = json!({
        "txhash": "ef".repeat(32), "height": "8", "code": 0,
        "events": [{"type": "transfer", "attributes": [
            attribute("recipient", ADDRESS), attribute("sender", OTHER),
            attribute("amount", "9ibc/27394FB0"), attribute("msg_index", "0"),
        ]}],
    });
    assert!(
        history_entry(&other_coin, ADDRESS, "uatom")
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_failed_send_is_shown_with_the_amount_it_asked_for() {
    let failed = json!({
        "txhash": "01".repeat(32), "height": "9", "code": 5,
        "tx": {"body": {"messages": [{
            "@type": "/cosmos.bank.v1beta1.MsgSend",
            "from_address": ADDRESS, "to_address": OTHER,
            "amount": [{"denom": "uatom", "amount": "42"}],
        }]}},
        "events": [],
    });
    let entry = history_entry(&failed, ADDRESS, "uatom").unwrap().unwrap();
    assert_eq!(entry.amount, HistoryAmount::Units(42));
    assert_eq!(entry.outcome, HistoryOutcome::Failed);
    assert!(!entry.incoming);
}

#[test]
fn a_missing_account_or_transaction_is_not_found_and_nothing_else_is() {
    assert!(is_not_found(&ApiError::Status {
        status: 404,
        body: String::new()
    }));
    assert!(is_not_found(&ApiError::Status {
        status: 500,
        body:
            r#"{"code":5,"message":"rpc error: code = NotFound desc = account cosmos1… not found"}"#
                .into()
    }));
    assert!(!is_not_found(&ApiError::Status {
        status: 500,
        body: r#"{"code":13,"message":"internal"}"#.into()
    }));
    assert!(!is_not_found(&ApiError::Transport("timed out".into())));
}

/// A transaction search's terms, joined as the node joins them, and the
/// page asked for.
fn search_terms(request: &wiremock::Request) -> (String, u32) {
    let pairs: Vec<(String, String)> = request.url.query_pairs().into_owned().collect();
    let terms = pairs
        .iter()
        .filter(|(key, _)| key == "query" || key == "events")
        .map(|(_, value)| value.as_str())
        .collect::<Vec<_>>()
        .join(" AND ");
    let page = pairs
        .iter()
        .find(|(key, _)| key == "page")
        .and_then(|(_, value)| value.parse().ok())
        .unwrap();
    (terms, page)
}

fn sent_at(hash: &str, height: u64, denom: &str) -> Value {
    json!({
        "txhash": hash.repeat(32), "height": height.to_string(), "code": 0,
        "timestamp": "2026-11-28T18:00:00Z",
        "events": [{"type": "transfer", "attributes": [
            attribute("recipient", OTHER), attribute("sender", ADDRESS),
            attribute("amount", &format!("7{denom}")), attribute("msg_index", "0"),
        ]}],
    })
}

fn received_at(hash: &str, height: u64, denom: &str) -> Value {
    json!({
        "txhash": hash.repeat(32), "height": height.to_string(), "code": 0,
        "timestamp": "2026-11-28T19:00:00Z",
        "events": [{"type": "transfer", "attributes": [
            attribute("recipient", ADDRESS), attribute("sender", OTHER),
            attribute("amount", &format!("9{denom}")), attribute("msg_index", "0"),
        ]}],
    })
}

fn txs(list: Vec<Value>) -> wiremock::ResponseTemplate {
    let total = list.len().to_string();
    wiremock::ResponseTemplate::new(200)
        .set_body_json(json!({"tx_responses": list, "total": total}))
}

fn refusal(code: u32, message: &str) -> wiremock::ResponseTemplate {
    wiremock::ResponseTemplate::new(500)
        .set_body_json(json!({"code": code, "message": message, "details": []}))
}

/// A node that keeps blocks from 101 on and still indexes a sent
/// transaction at 90, as Injective's own did on 2026-11-26: it refuses a
/// page holding that one, naming its lowest block, and answers the page
/// from that block on. By the time its lowest block is read it has pruned
/// it too. `code` is the refusal's: 13 on SDK 0.50, 2 on Kava's 0.47;
/// `denom` the network's coin.
async fn pruned_node(code: u32, denom: &'static str) -> wiremock::MockServer {
    use wiremock::{Mock, MockServer, Request, matchers::any};
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(move |request: &Request| {
            let path = request.url.path();
            if path.ends_with("/blocks/100") {
                return refusal(code, "height 100 is not available, lowest height is 101");
            }
            if path.ends_with("/blocks/101") {
                return wiremock::ResponseTemplate::new(200).set_body_json(json!({
                    "sdk_block": {"header": {"height": "101", "time": "2026-11-28T16:08:58.842017266Z"}},
                }));
            }
            let (terms, page) = search_terms(request);
            match (terms.contains("message.sender"), terms.contains("tx.height>=100"), page) {
                (true, false, _) => refusal(code, "height 90 is not available, lowest height is 100"),
                (true, true, 1) => txs(vec![sent_at("aa", 120, denom)]),
                (false, _, 1) => txs(vec![received_at("bb", 130, denom)]),
                _ => refusal(code, &format!("page should be within [1, 1] range, given {page}")),
            }
        })
        .mount(&server)
        .await;
    server
}

/// A pruned node answers the history from its lowest block, says where the
/// history is cut, and the cut holds while the other direction pages on.
/// Kava's SDK 0.47 node takes the bound as a second `events`.
#[tokio::test]
async fn a_pruned_node_answers_from_its_lowest_block_and_says_where_history_is_cut() {
    for (chain, code) in [(Chain::CosmosHub, 13), (Chain::Kava, 2)] {
        let server = pruned_node(code, chain.cosmos_network().unwrap().denom).await;
        let client = CosmosClient::new(Arc::new(vec![server.uri()]));
        let kept_since =
            crate::api::time::parse_iso8601_timestamp("2026-11-28T16:08:58.842017266Z");

        let first = client
            .fetch_history_page(chain, ADDRESS, None)
            .await
            .unwrap();
        let hashes: Vec<_> = first.items.iter().map(|item| item.txid.clone()).collect();
        assert_eq!(hashes, ["AA".repeat(32), "BB".repeat(32)], "{chain:?}");
        assert_eq!(first.truncated_before, kept_since, "{chain:?}");
        let cursor = first.next_cursor.expect("the received direction pages on");

        let last = client
            .fetch_history_page(chain, ADDRESS, Some(&cursor))
            .await
            .unwrap();
        assert!(last.items.is_empty());
        assert_eq!(
            last.next_cursor, None,
            "{chain:?}: a page past the last ends it"
        );
        assert_eq!(last.truncated_before, kept_since, "{chain:?}");

        let bounded: Vec<Vec<(String, String)>> = server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .map(|request| request.url.query_pairs().into_owned().collect())
            .filter(|pairs: &Vec<(String, String)>| {
                pairs.iter().any(|(_, value)| value.contains("tx.height"))
            })
            .collect();
        let expected: Vec<(String, String)> = match chain {
            Chain::Kava => vec![
                ("events".into(), format!("message.sender='{ADDRESS}'")),
                ("events".into(), "tx.height>=100".into()),
            ],
            _ => vec![(
                "query".into(),
                format!("message.sender='{ADDRESS}' AND tx.height>=100"),
            )],
        };
        assert_eq!(
            bounded.len(),
            1,
            "{chain:?}: one page is asked from the lowest block"
        );
        assert_eq!(
            bounded[0]
                .iter()
                .filter(|(key, _)| key == "query" || key == "events")
                .cloned()
                .collect::<Vec<_>>(),
            expected,
            "{chain:?}"
        );
    }
}

/// A node that answers in full wins over one that can only answer from
/// its lowest block, however much sooner that one refuses.
#[tokio::test]
async fn a_full_answer_wins_over_a_cut_one() {
    use wiremock::{Mock, MockServer, Request, matchers::any};
    let pruned = pruned_node(13, "uatom").await;
    let archive = MockServer::start().await;
    Mock::given(any())
        .respond_with(|request: &Request| {
            let (terms, _) = search_terms(request);
            if terms.contains("message.sender") {
                txs(vec![
                    sent_at("aa", 120, "uatom"),
                    sent_at("cc", 90, "uatom"),
                ])
                .set_delay(std::time::Duration::from_millis(300))
            } else {
                txs(Vec::new())
            }
        })
        .mount(&archive)
        .await;
    let client = CosmosClient::new(Arc::new(vec![pruned.uri(), archive.uri()]));
    let page = client
        .fetch_history_page(Chain::CosmosHub, ADDRESS, None)
        .await
        .unwrap();
    assert!(page.items.iter().any(|item| item.txid == "CC".repeat(32)));
    assert_eq!(page.truncated_before, None);
}

/// A node that refuses a pruned height without naming its lowest block
/// gives core nothing to bound the search by: the page fails, as the node
/// said, and nothing is asked from a guessed height.
#[tokio::test]
async fn a_refusal_naming_no_lowest_block_fails_the_page() {
    use wiremock::{Mock, MockServer, matchers::any};
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(refusal(13, "height 90 is not available"))
        .mount(&server)
        .await;
    let client = CosmosClient::new(Arc::new(vec![server.uri()]));
    let error = client
        .fetch_history_page(Chain::CosmosHub, ADDRESS, None)
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("height 90 is not available"),
        "{error}"
    );
    let requests = server.received_requests().await.unwrap();
    assert!(
        requests
            .iter()
            .all(|request| !request.url.as_str().contains("tx.height")),
    );
}
