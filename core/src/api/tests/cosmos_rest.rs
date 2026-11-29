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

fn block_at(height: u64, time: &str) -> wiremock::ResponseTemplate {
    wiremock::ResponseTemplate::new(200).set_body_json(json!({
        "sdk_block": {"header": {"height": height.to_string(), "time": time}},
    }))
}

/// The block a request asks for, when it asks for one.
fn block_asked(request: &wiremock::Request) -> Option<u64> {
    request
        .url
        .path()
        .rsplit_once("/blocks/")
        .and_then(|(_, height)| height.parse().ok())
}

/// The requests `server` received for blocks and for searches.
async fn requests(server: &wiremock::MockServer) -> (usize, usize) {
    let received = server.received_requests().await.unwrap();
    let blocks = received
        .iter()
        .filter(|request| block_asked(request).is_some())
        .count();
    (blocks, received.len() - blocks)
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
            if path.ends_with("/blocks/1") {
                return refusal(code, "height 1 is not available, lowest height is 100");
            }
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

/// A node that keeps every block is read whole, however much sooner a
/// pruned one answers, and the history is not cut.
#[tokio::test]
async fn a_node_that_keeps_every_block_is_read_and_cuts_nothing() {
    use wiremock::{Mock, MockServer, Request, matchers::any};
    let pruned = pruned_node(13, "uatom").await;
    let archive = MockServer::start().await;
    Mock::given(any())
        .respond_with(|request: &Request| {
            if block_asked(request) == Some(1) {
                return block_at(1, "2021-02-18T06:00:00Z")
                    .set_delay(std::time::Duration::from_millis(300));
            }
            let (terms, page) = search_terms(request);
            match (terms.contains("message.sender"), page) {
                (true, 1) => txs(vec![
                    sent_at("aa", 120, "uatom"),
                    sent_at("cc", 90, "uatom"),
                ]),
                (false, 1) => txs(Vec::new()),
                _ => refusal(13, "page should be within [1, 1] range, given 2"),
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
    assert_eq!(
        requests(&pruned).await.1,
        0,
        "the pruned node is not searched"
    );
}

/// Three nodes that keep different blocks, as BandChain's did on
/// 2026-11-29, and one that cannot say which it keeps. A node synced from
/// a snapshot names as its lowest a block it holds no block for and keeps
/// the next; one whose named block and the next are both missing says
/// nothing it can be ranked by, however low the block it names.
///
/// A read goes to the node that keeps the most, cut at its first block,
/// and every page of it stays there; each new read asks every node again.
#[tokio::test]
async fn a_read_goes_to_the_node_that_keeps_the_most_and_is_cut_at_its_first_block() {
    use wiremock::{Mock, MockServer, Request, matchers::any};
    // Indexes nothing before its lowest block, 500: answers no history.
    let snapshot = MockServer::start().await;
    Mock::given(any())
        .respond_with(|request: &Request| match block_asked(request) {
            Some(1) => refusal(2, "height 1 is not available, lowest height is 500"),
            Some(_) => block_at(500, "2026-11-25T14:50:18Z"),
            None => txs(Vec::new()),
        })
        .mount(&snapshot)
        .await;
    // Names block 200, holds 201 on, and still indexes a send at 150.
    let synced = MockServer::start().await;
    Mock::given(any())
        .respond_with(|request: &Request| {
            match block_asked(request) {
                Some(1) => return refusal(2, "height 1 is not available, lowest height is 200"),
                Some(200) => return refusal(2, "nil Block"),
                Some(201) => return block_at(201, "2026-11-10T06:54:49Z"),
                Some(height) => panic!("block {height} asked of the synced node"),
                None => {}
            }
            let (terms, page) = search_terms(request);
            match (
                terms.contains("message.sender"),
                terms.contains("tx.height>=200"),
                page,
            ) {
                (true, false, _) => {
                    refusal(13, "height 150 is not available, lowest height is 200")
                }
                (true, true, 1) => txs(vec![sent_at("aa", 300, "uband")]),
                (false, _, 1) => txs(vec![received_at("bb", 250, "uband")]),
                _ => refusal(
                    13,
                    &format!("page should be within [1, 1] range, given {page}"),
                ),
            }
        })
        .mount(&synced)
        .await;
    // Names block 100 but holds neither it nor 101.
    let stale = MockServer::start().await;
    Mock::given(any())
        .respond_with(|request: &Request| match block_asked(request) {
            Some(1) => refusal(2, "height 1 is not available, lowest height is 100"),
            Some(_) => refusal(2, "nil Block"),
            None => txs(vec![sent_at("cc", 400, "uband")]),
        })
        .mount(&stale)
        .await;
    // Answers no block at all.
    let silent = MockServer::start().await;
    Mock::given(any())
        .respond_with(|request: &Request| match block_asked(request) {
            Some(_) => wiremock::ResponseTemplate::new(404),
            None => txs(vec![sent_at("dd", 400, "uband")]),
        })
        .mount(&silent)
        .await;
    let nodes = [&snapshot, &stale, &silent, &synced];
    let client = CosmosClient::new(Arc::new(nodes.iter().map(|node| node.uri()).collect()));
    let kept_since = crate::api::time::parse_iso8601_timestamp("2026-11-10T06:54:49Z");

    let first = client
        .fetch_history_page(Chain::Band, ADDRESS, None)
        .await
        .unwrap();
    let hashes: Vec<_> = first.items.iter().map(|item| item.txid.clone()).collect();
    assert_eq!(hashes, ["AA".repeat(32), "BB".repeat(32)]);
    assert_eq!(first.truncated_before, kept_since);
    for node in [&snapshot, &stale, &silent] {
        assert_eq!(
            requests(node).await.1,
            0,
            "only the chosen node is searched"
        );
    }
    let asked = futures::future::join_all(nodes.iter().map(|node| requests(node))).await;

    let last = client
        .fetch_history_page(Chain::Band, ADDRESS, first.next_cursor.as_deref())
        .await
        .unwrap();
    assert_eq!(last.next_cursor, None);
    assert_eq!(last.truncated_before, kept_since);
    let after = futures::future::join_all(nodes.iter().map(|node| requests(node))).await;
    for ((before, after), node) in asked.iter().zip(&after).zip(nodes) {
        assert_eq!(
            before.0,
            after.0,
            "a later page asks {} no block",
            node.uri()
        );
    }
    assert_eq!(after[3].1, asked[3].1 + 1, "the read stays on its node");

    client
        .fetch_history_page(Chain::Band, ADDRESS, None)
        .await
        .unwrap();
    let again = futures::future::join_all(nodes.iter().map(|node| requests(node))).await;
    for (before, again) in after.iter().zip(&again) {
        assert!(again.0 > before.0, "a new read asks every node again");
    }

    // A read whose node this client lacks starts again on the best it has.
    let without_synced =
        CosmosClient::new(Arc::new(vec![snapshot.uri(), stale.uri(), silent.uri()]));
    let restarted = without_synced
        .fetch_history_page(Chain::Band, ADDRESS, first.next_cursor.as_deref())
        .await
        .unwrap();
    assert!(restarted.items.is_empty());
    assert_eq!(
        restarted.truncated_before,
        crate::api::time::parse_iso8601_timestamp("2026-11-25T14:50:18Z")
    );
}

/// When no node can say which blocks it keeps, the first in order that
/// answers the first page is read, and nothing marks the history cut but a
/// refusal; a node that fails the first page gives way to the next.
#[tokio::test]
async fn without_any_node_naming_its_blocks_the_first_that_answers_is_read() {
    use wiremock::{Mock, MockServer, Request, matchers::any};
    let failing = MockServer::start().await;
    Mock::given(any())
        .respond_with(wiremock::ResponseTemplate::new(403))
        .mount(&failing)
        .await;
    let answering = MockServer::start().await;
    Mock::given(any())
        .respond_with(|request: &Request| match block_asked(request) {
            Some(_) => wiremock::ResponseTemplate::new(403),
            None => match search_terms(request) {
                (terms, 1) if terms.contains("message.sender") => {
                    txs(vec![sent_at("aa", 120, "uatom")])
                }
                _ => txs(Vec::new()),
            },
        })
        .mount(&answering)
        .await;
    let client = CosmosClient::new(Arc::new(vec![failing.uri(), answering.uri()]));
    let page = client
        .fetch_history_page(Chain::CosmosHub, ADDRESS, None)
        .await
        .unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.truncated_before, None);
    assert!(
        requests(&failing).await.1 > 0,
        "the first node was searched first"
    );
    assert_eq!(
        history_node(page.next_cursor.as_deref()).unwrap(),
        Some(answering.uri())
    );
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
