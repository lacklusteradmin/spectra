use super::*;
use crate::registry::Chain;
use bitcoin::hashes::Hash;
use bitcoin::{Amount, ScriptBuf, Transaction, TxIn, TxOut, Txid, Witness, absolute, transaction};
use serde_json::{Value, json};
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

fn transaction(kind: &str, witness: bool) -> Transaction {
    let input = TxIn {
        previous_output: if kind == "coinbase" {
            bitcoin::OutPoint::null()
        } else {
            bitcoin::OutPoint {
                txid: Txid::from_byte_array([7; 32]),
                vout: 1,
            }
        },
        script_sig: ScriptBuf::from_bytes(vec![1, 1]),
        sequence: bitcoin::Sequence::MAX,
        witness: if witness {
            Witness::from_slice(&[vec![1, 2, 3]])
        } else {
            Witness::new()
        },
    };
    let mut outputs = vec![TxOut {
        value: Amount::from_sat(50_000),
        script_pubkey: ScriptBuf::from_bytes(
            [vec![0x76, 0xa9, 0x14], vec![2; 20], vec![0x88, 0xac]].concat(),
        ),
    }];
    if kind == "coinstake" {
        outputs.insert(
            0,
            TxOut {
                value: Amount::ZERO,
                script_pubkey: ScriptBuf::new(),
            },
        );
    }
    Transaction {
        version: transaction::Version(3),
        lock_time: absolute::LockTime::ZERO,
        input: vec![input],
        output: outputs,
    }
}

fn status(chain: Chain) -> Value {
    json!({"blockbook":{"coin":if chain.is_testnet() {"Peercoin Testnet"} else {"Peercoin"},"decimals":6},
        "backend":{"chain":if chain.is_testnet() {"testnet"} else {"livenet"},"blocks":900_000}})
}

async fn client_for(
    chain: Chain,
    tx: &Transaction,
    modify: impl FnOnce(&mut Value),
) -> (MockServer, BlockbookClient) {
    let server = MockServer::start().await;
    let id = tx.compute_txid().to_string();
    let identity = status(chain);
    let mut response = json!({"txid":id,"hex":hex::encode(bitcoin::consensus::serialize(tx)),"confirmations":1000});
    modify(&mut response);
    Mock::given(any())
        .respond_with(move |request: &Request| {
            ResponseTemplate::new(200).set_body_json(if request.url.path() == "/api/v2" {
                identity.clone()
            } else {
                response.clone()
            })
        })
        .mount(&server)
        .await;
    let client = BlockbookClient::new(Arc::new(vec![server.uri()]), chain);
    (server, client)
}

#[tokio::test]
async fn transaction_status_must_match_the_requested_identity() {
    let tx = transaction("ordinary", false);
    let id = tx.compute_txid().to_string();
    for chain in [Chain::Peercoin, Chain::PeercoinTestnet] {
        let (_server, client) = client_for(chain, &tx, |response| {
            response["blockHeight"] = json!(899_001);
        })
        .await;
        let confirmed = client.fetch_tx_status(&id).await.unwrap();
        assert!(confirmed.confirmed);
        assert_eq!(confirmed.txid, id);

        let (_server, client) = client_for(chain, &tx, |response| {
            response["txid"] = json!("ff".repeat(32));
            response["blockHeight"] = json!(899_001);
        })
        .await;
        assert!(client.fetch_tx_status(&id).await.is_err());
    }
}

#[tokio::test]
async fn every_peercoin_request_refuses_wrong_network_or_precision() {
    for chain in [Chain::Peercoin, Chain::PeercoinTestnet] {
        for case in ["coin", "network", "precision", "missing identity"] {
            let server = MockServer::start().await;
            let mut identity = status(chain);
            match case {
                "coin" => identity["blockbook"]["coin"] = json!("Bitcoin"),
                "network" => {
                    identity["backend"]["chain"] = json!(if chain.is_testnet() {
                        "livenet"
                    } else {
                        "testnet"
                    })
                }
                "precision" => identity["blockbook"]["decimals"] = json!(8),
                "missing identity" => {
                    identity.as_object_mut().unwrap().remove("blockbook");
                }
                _ => unreachable!(),
            }
            Mock::given(any())
                .respond_with(ResponseTemplate::new(200).set_body_json(identity))
                .mount(&server)
                .await;
            let client = BlockbookClient::new(Arc::new(vec![server.uri()]), chain);
            assert!(
                client.fetch_balance("holder").await.is_err(),
                "{chain} {case}"
            );
            assert!(
                client
                    .fetch_raw_transaction("ab".repeat(32).parse().unwrap())
                    .await
                    .is_err(),
                "{chain} {case}"
            );
            assert!(client.fetch_fee_rate(6).await.is_err(), "{chain} {case}");
            assert!(
                client.broadcast_raw_tx("00").await.is_err(),
                "{chain} {case}"
            );
            assert!(
                server
                    .received_requests()
                    .await
                    .unwrap()
                    .iter()
                    .all(|r| r.url.path() == "/api/v2")
            );
        }
    }
}

#[tokio::test]
async fn fee_rates_convert_each_networks_native_precision() {
    for (chain, expected) in [
        (Chain::Bitcoin, 1000.0),
        (Chain::Peercoin, 10.0),
        (Chain::PeercoinTestnet, 10.0),
    ] {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(move |request: &Request| {
                ResponseTemplate::new(200).set_body_json(if request.url.path() == "/api/v2" {
                    status(chain)
                } else {
                    json!({"result":"0.01"})
                })
            })
            .mount(&server)
            .await;
        let client = BlockbookClient::new(Arc::new(vec![server.uri()]), chain);
        assert_eq!(
            client.fetch_fee_rate(6).await.unwrap().sats_per_vbyte,
            expected
        );
    }
}

#[tokio::test]
async fn a_client_without_endpoints_reports_rather_than_hangs() {
    let client = BlockbookClient::new(Arc::new(vec![]), crate::registry::Chain::Dash);
    assert!(client.fetch_balance("addr").await.is_err());
    assert!(client.fetch_utxos("addr").await.is_err());
    assert!(client.fetch_fee_rate(6).await.is_err());
}

mod strict_amount_tests {
    use super::*;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};
    #[tokio::test]
    async fn malformed_balances_and_utxos_are_errors() {
        for amount in [
            "0",
            "18446744073709551615",
            "",
            "-1",
            "+1",
            "1.0",
            "junk",
            "18446744073709551616",
        ] {
            let server = MockServer::start().await;
            Mock::given(any())
                .respond_with(move |request: &Request| {
                    let body = if request.url.path().contains("/utxo/") {
                        serde_json::json!([
                            {"txid":"aa".repeat(32),"vout":0,"value":"1"},
                            {"txid":"bb".repeat(32),"vout":1,"value":amount}
                        ])
                    } else {
                        serde_json::json!({"balance":amount})
                    };
                    ResponseTemplate::new(200).set_body_json(body)
                })
                .mount(&server)
                .await;
            let client = BlockbookClient::new(
                Arc::new(vec![server.uri()]),
                crate::registry::Chain::Litecoin,
            );
            let valid = ["0", "18446744073709551615"].contains(&amount);
            assert_eq!(
                client.fetch_balance("holder").await.is_ok(),
                valid,
                "{amount}"
            );
            assert_eq!(
                client.fetch_utxos("holder").await.is_ok(),
                valid,
                "{amount}"
            );
        }
    }
}

mod history_tests {
    use super::*;
    use serde_json::json;
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::path};

    /// A row is what the transaction did to this address: its own outputs
    /// less its own inputs, not the transaction's total value, which counts
    /// every party's outputs. A transaction that nets nothing for it is not a
    /// row.
    #[tokio::test]
    async fn a_row_nets_the_addresss_own_outputs_against_its_own_inputs() {
        let address = "XmineXXXXXXXXXXXXXXXXXXXXXXXXXXXXX";
        let io = |owner: &str, value: &str| json!({"addresses": [owner], "value": value});
        let server = MockServer::start().await;
        Mock::given(path(format!("/api/v2/address/{address}")))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"transactions": [
                    {"txid": "ab".repeat(32), "blockHeight": 42, "blockTime": 1_700_000_000u64,
                     "value": "223456789", "fees": "1000",
                     "vin": [io(address, "50000000"), io("someone-else", "173457789")],
                     "vout": [io(address, "123456789"), io("someone-else", "100000000")]},
                    {"txid": "cd".repeat(32), "blockHeight": 41, "blockTime": 1_699_999_000u64,
                     "value": "5", "fees": "1",
                     "vin": [io("someone-else", "6")], "vout": [io("another", "5")]},
                ]})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let client =
            BlockbookClient::new(Arc::new(vec![server.uri()]), crate::registry::Chain::Dash);
        let page = client.fetch_history_page(address, None).await.unwrap();
        assert_eq!(page.next_cursor, None);
        let rows: Vec<_> = page
            .items
            .iter()
            .map(|row| {
                (
                    row.txid.as_str(),
                    row.net_sats,
                    row.fee_sats,
                    row.block_height,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [(&*"ab".repeat(32), 73_456_789, Some(1000), Some(42))]
        );
    }

    /// A Bitcoin Cash wallet's legacy address is asked as the CashAddr
    /// Blockbook names its inputs and outputs by, and its outputs count:
    /// Blockbook wrote Satoshi's address that way on 2026-11-26.
    #[tokio::test]
    async fn a_legacy_bitcoin_cash_address_reads_its_cashaddr_rows() {
        let legacy = "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa";
        let cashaddr = "bitcoincash:qp3wjpa3tjlj042z2wv7hahsldgwhwy0rq9sywjpyy";
        let io = |owner: &str, value: &str| json!({"addresses": [owner], "value": value});
        let server = MockServer::start().await;
        Mock::given(path(format!("/api/v2/address/{cashaddr}")))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"transactions": [
                    {"txid": "ab".repeat(32), "blockHeight": 42, "blockTime": 1_700_000_000u64,
                     "value": "1000", "fees": "10",
                     "vin": [io("bitcoincash:qq0tsf7h36shzcvuty3y362wa7xh4w0pvuvzsfd4ht", "1010")],
                     "vout": [io(cashaddr, "1000")]},
                ]})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let client = BlockbookClient::new(
            Arc::new(vec![server.uri()]),
            crate::registry::Chain::BitcoinCash,
        );
        let page = client.fetch_history_page(legacy, None).await.unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].net_sats, 1000);
    }

    /// Amounts whose total overflows, or that are not a count of satoshis,
    /// are refused rather than panicking or read as nothing.
    #[tokio::test]
    async fn amounts_that_overflow_or_are_malformed_are_refused() {
        let address = "XmineXXXXXXXXXXXXXXXXXXXXXXXXXXXXX";
        let io = |value: &str| json!({"addresses": [address], "value": value});
        let max = u64::MAX.to_string();
        for vout in [
            json!([io(&max), io(&max)]),
            json!([io("-5")]),
            json!([io("1.5")]),
        ] {
            let server = MockServer::start().await;
            Mock::given(path(format!("/api/v2/address/{address}")))
                .respond_with(
                    ResponseTemplate::new(200).set_body_json(json!({"transactions": [
                        {"txid": "ab".repeat(32), "blockHeight": 42, "blockTime": 1_700_000_000u64,
                         "value": "1", "fees": "1", "vin": [], "vout": vout},
                    ]})),
                )
                .mount(&server)
                .await;
            let client =
                BlockbookClient::new(Arc::new(vec![server.uri()]), crate::registry::Chain::Dash);
            assert!(client.fetch_history_page(address, None).await.is_err());
        }
    }
}
