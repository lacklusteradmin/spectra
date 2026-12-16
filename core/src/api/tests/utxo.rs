use super::*;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// A txid is 32 bytes of hex in either case, spelled back in lowercase;
/// anything else is refused rather than read as some other outpoint.
#[test]
fn a_txid_has_one_spelling_and_refuses_anything_else() {
    let lower = format!("{}01", "ab".repeat(31));
    let upper: Txid = lower.to_ascii_uppercase().parse().unwrap();
    assert_eq!(upper, lower.parse::<Txid>().unwrap());
    assert_eq!(upper.to_string(), lower);
    assert_eq!(
        serde_json::to_string(&upper).unwrap(),
        format!("\"{lower}\"")
    );
    assert_eq!(upper.wire_bytes()[0], 0x01);
    assert_eq!(upper.display_bytes()[31], 0x01);
    for bad in [
        String::new(),
        "not hex".into(),
        "0102".into(),
        "00".repeat(31),
        "00".repeat(33),
        format!(" {}", "00".repeat(32)),
    ] {
        assert!(bad.parse::<Txid>().is_err(), "{bad:?}");
        assert!(serde_json::from_value::<Txid>(serde_json::json!(bad)).is_err());
    }
}

fn endpoint(api: EndpointApi, server: &MockServer) -> Endpoint {
    Endpoint {
        api,
        url: server.uri(),
    }
}

/// Litecoin speaks Esplora and BlockCypher. One dead endpoint of either
/// API costs nothing while the other answers, and both answer alike.
#[tokio::test]
async fn every_api_answers_a_chain_in_the_same_terms() {
    let esplora = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/address/ltc1holder"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "address": "ltc1holder",
            "chain_stats": {"funded_txo_sum": 900, "spent_txo_sum": 100, "tx_count": 2},
            "mempool_stats": {"funded_txo_sum": 0, "spent_txo_sum": 50, "tx_count": 1}
        })))
        .mount(&esplora)
        .await;
    let blockcypher = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/addrs/ltc1holder/balance"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "balance": 800, "unconfirmed_balance": -50, "n_tx": 2, "unconfirmed_n_tx": 1
        })))
        .mount(&blockcypher)
        .await;
    let dead = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&dead)
        .await;

    for (label, live) in [
        ("esplora", endpoint(EndpointApi::Esplora, &esplora)),
        (
            "blockcypher",
            endpoint(EndpointApi::Blockcypher, &blockcypher),
        ),
    ] {
        for dead_api in [EndpointApi::Esplora, EndpointApi::Blockcypher] {
            let client = UtxoClient::new(
                Chain::Litecoin,
                vec![endpoint(dead_api, &dead), live.clone()],
            );
            let balance = client.fetch_balance("ltc1holder").await.expect(label);
            assert_eq!(
                (balance.confirmed_sats, balance.unconfirmed_sats),
                (800, -50),
                "{label} behind a dead {}",
                dead_api.as_str()
            );
        }
    }
}

/// A broadcast reaches every endpoint, even after one has accepted it.
#[tokio::test]
async fn a_broadcast_is_submitted_everywhere() {
    let txid = "ab".repeat(32);
    let esplora = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/tx"))
        .respond_with(ResponseTemplate::new(200).set_body_string(txid.clone()))
        .expect(1)
        .mount(&esplora)
        .await;
    let blockcypher = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/txs/push"))
        .respond_with(
            ResponseTemplate::new(201)
                .set_body_json(serde_json::json!({"tx": {"hash": txid}}))
                .set_delay(std::time::Duration::from_millis(200)),
        )
        .expect(1)
        .mount(&blockcypher)
        .await;
    let client = UtxoClient::new(
        Chain::Bitcoin,
        vec![
            endpoint(EndpointApi::Esplora, &esplora),
            endpoint(EndpointApi::Blockcypher, &blockcypher),
        ],
    );
    assert_eq!(client.broadcast("00").await.unwrap(), txid);
}

/// What spends a transaction's outputs, and theirs in turn, as Esplora
/// lists them: each spender once, with its fee, its weight and every
/// transaction of the walk it spends. A list of spenders of another length
/// than the outputs is refused rather than read as unspent, as is a
/// transaction listed spending its own descendant; the walk ends at a
/// confirmed spender and past its limit; an indexer that lists no spenders
/// is passed over, and alone refuses.
#[tokio::test]
async fn esplora_lists_what_spends_a_transaction() {
    let id = |byte: u8| hex::encode([byte; 32]);
    let txid = |byte: u8| -> Txid { id(byte).parse().unwrap() };
    let server = MockServer::start().await;
    let answer = |at: String, body: serde_json::Value| {
        Mock::given(method("GET"))
            .and(path(at))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
    };
    let spent = |by: u8, confirmed: bool| serde_json::json!({"spent": true, "txid": id(by), "vin": 0, "status": {"confirmed": confirmed}});
    let unspent = serde_json::json!({"spent": false});
    let tx = |byte: u8, fee: u64, weight: u64, outputs: usize, confirmed: bool| {
        serde_json::json!({"txid": id(byte), "fee": fee, "weight": weight,
            "vout": vec![serde_json::json!({"value": 1}); outputs],
            "status": {"confirmed": confirmed}})
    };
    // 2 spends two of 1's outputs and 4 the third; 3 spends 2's one output
    // and 4's.
    for mock in [
        answer(
            format!("/tx/{}/outspends", id(1)),
            serde_json::json!([spent(2, false), spent(2, false), spent(4, false)]),
        ),
        answer(format!("/tx/{}", id(2)), tx(2, 500, 561, 1, false)),
        answer(format!("/tx/{}", id(4)), tx(4, 200, 440, 1, false)),
        answer(
            format!("/tx/{}/outspends", id(2)),
            serde_json::json!([spent(3, false)]),
        ),
        answer(
            format!("/tx/{}/outspends", id(4)),
            serde_json::json!([spent(3, false)]),
        ),
        answer(format!("/tx/{}", id(3)), tx(3, 300, 400, 2, false)),
        answer(
            format!("/tx/{}/outspends", id(3)),
            serde_json::json!([unspent.clone(), unspent]),
        ),
        // 6, confirmed, spends 5's one output; nothing is asked of 6's.
        answer(
            format!("/tx/{}/outspends", id(5)),
            serde_json::json!([spent(6, true)]),
        ),
        answer(format!("/tx/{}", id(6)), tx(6, 100, 400, 1, true)),
        // 7's output is listed spent by 7.
        answer(
            format!("/tx/{}/outspends", id(7)),
            serde_json::json!([spent(7, false)]),
        ),
    ] {
        mock.mount(&server).await;
    }
    let descendant = |byte: u8, fee, weight, spends: &[u8], confirmed| Descendant {
        txid: txid(byte),
        fee,
        weight,
        spends: spends.iter().map(|byte| txid(*byte)).collect(),
        confirmed,
    };
    let esplora = endpoint(EndpointApi::Esplora, &server);
    let blockcypher = endpoint(EndpointApi::Blockcypher, &server);
    let client = UtxoClient::new(Chain::Bitcoin, vec![blockcypher.clone(), esplora]);
    assert_eq!(
        client.fetch_descendants(txid(1), 3, 99).await.unwrap(),
        [
            descendant(2, 500, 561, &[1], false),
            descendant(4, 200, 440, &[1], false),
            descendant(3, 300, 400, &[2, 4], false)
        ]
    );
    assert_eq!(
        client.fetch_descendants(txid(1), 3, 0).await.unwrap(),
        [descendant(2, 500, 561, &[1], false)]
    );
    assert!(client.fetch_descendants(txid(1), 4, 99).await.is_err());
    assert_eq!(
        client.fetch_descendants(txid(5), 1, 99).await.unwrap(),
        [descendant(6, 100, 400, &[5], true)]
    );
    assert!(client.fetch_descendants(txid(7), 1, 99).await.is_err());
    let alone = UtxoClient::new(Chain::Bitcoin, vec![blockcypher]);
    assert!(alone.fetch_descendants(txid(1), 3, 99).await.is_err());
}

// ── Outputs read from their transactions

use crate::api::endpoint::EndpointApi as Api;
use bitcoin::hashes::{Hash, sha256d};
use bitcoin::{Amount, ScriptBuf, Transaction, TxIn, TxOut, Witness, absolute, transaction};
use serde_json::{Value, json};
use wiremock::{Request, matchers::any};

fn p2pkh(hash: u8) -> Vec<u8> {
    [vec![0x76, 0xa9, 0x14], vec![hash; 20], vec![0x88, 0xac]].concat()
}

/// A transaction of one input and one output of 50,000 paying `p2pkh(2)`;
/// a coinstake's empty output comes first.
fn staking_transaction(kind: &str, witness: bool) -> Transaction {
    let input = TxIn {
        previous_output: if kind == "coinbase" {
            bitcoin::OutPoint::null()
        } else {
            bitcoin::OutPoint {
                txid: bitcoin::Txid::from_byte_array([7; 32]),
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
        script_pubkey: ScriptBuf::from_bytes(p2pkh(2)),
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

const PEERCOIN_TIP: u64 = 900_000;

fn peercoin_status(chain: Chain) -> Value {
    json!({"blockbook":{"coin":if chain.is_testnet() {"Peercoin Testnet"} else {"Peercoin"},
            "decimals":6,"bestHeight":PEERCOIN_TIP},
        "backend":{"chain":if chain.is_testnet() {"testnet"} else {"livenet"},"blocks":PEERCOIN_TIP}})
}

/// A Peercoin Blockbook listing output `index` of `tx` with
/// `confirmations`, and serving the transaction; `modify` edits the list
/// and the transaction's answer first.
async fn peercoin_client(
    chain: Chain,
    tx: &Transaction,
    index: u32,
    confirmations: u64,
    modify: impl FnOnce(&mut Value, &mut Value),
) -> (MockServer, UtxoClient) {
    let server = MockServer::start().await;
    let id = tx.compute_txid().to_string();
    let identity = peercoin_status(chain);
    let mut output = json!({"txid":id,"vout":index,"value":"50000","confirmations":confirmations});
    if confirmations > 0 {
        output["height"] = json!(PEERCOIN_TIP + 1 - confirmations);
    }
    let mut outputs = json!([output]);
    let mut response = json!({"txid":id,"hex":hex::encode(bitcoin::consensus::serialize(tx))});
    modify(&mut outputs, &mut response);
    Mock::given(any())
        .respond_with(move |request: &Request| {
            ResponseTemplate::new(200).set_body_json(if request.url.path() == "/api/v2" {
                identity.clone()
            } else if request.url.path().contains("/utxo/") {
                outputs.clone()
            } else {
                response.clone()
            })
        })
        .mount(&server)
        .await;
    let client = UtxoClient::new(chain, vec![endpoint(Api::Blockbook, &server)]);
    (server, client)
}

/// The mature outputs among an address's verified ones, as a Peercoin
/// spend takes them.
async fn mature(client: &UtxoClient) -> Result<Vec<UtxoInput>, ApiError> {
    Ok(client
        .fetch_verified_outputs("holder")
        .await?
        .into_iter()
        .filter(|output| output.mature)
        .map(|output| output.input)
        .collect())
}

/// A coinbase or coinstake reward is spent once it has the network's
/// maturity in confirmations, counted from the block it is in to the tip;
/// any other output at once.
#[tokio::test]
async fn generated_outputs_mature_at_each_networks_boundary() {
    for (chain, maturity) in [(Chain::Peercoin, 500), (Chain::PeercoinTestnet, 60)] {
        for kind in ["coinbase", "coinstake"] {
            let tx = staking_transaction(kind, false);
            let index = u32::from(kind == "coinstake");
            for (confirmations, count) in [(maturity - 1, 0), (maturity, 1)] {
                let (_server, client) =
                    peercoin_client(chain, &tx, index, confirmations, |_, _| {}).await;
                let inputs = mature(&client).await.unwrap();
                assert_eq!(inputs.len(), count, "{chain} {kind} at {confirmations}");
                if count == 1 {
                    assert_eq!(inputs[0].txid.to_string(), tx.compute_txid().to_string());
                    assert_eq!(inputs[0].vout, index);
                    assert_eq!(inputs[0].value, 50_000);
                    assert_eq!(
                        inputs[0].script_pubkey,
                        tx.output[index as usize].script_pubkey.to_bytes()
                    );
                }
            }
            // Unconfirmed, a reward is not mature.
            let (_server, client) = peercoin_client(chain, &tx, index, 0, |_, _| {}).await;
            assert!(mature(&client).await.unwrap().is_empty());
        }
        let tx = staking_transaction("ordinary", false);
        let (_server, client) = peercoin_client(chain, &tx, 0, 0, |_, _| {}).await;
        assert_eq!(mature(&client).await.unwrap().len(), 1);
    }
}

#[tokio::test]
async fn verified_zero_valued_outputs_do_not_block_spendable_inputs() {
    for chain in [Chain::Peercoin, Chain::PeercoinTestnet] {
        let mut tx = staking_transaction("ordinary", false);
        let spendable = tx.output[0].clone();
        tx.output[0].value = Amount::ZERO;
        tx.output.push(spendable);
        let id = tx.compute_txid().to_string();
        let (_server, client) = peercoin_client(chain, &tx, 1, 1000, |outputs, _| {
            outputs.as_array_mut().unwrap().insert(
                0,
                json!({"txid":id,"vout":0,"value":"0","confirmations":1000,"height":1}),
            );
        })
        .await;
        let inputs = mature(&client).await.unwrap();
        assert_eq!(inputs.len(), 1);
        assert_eq!(inputs[0].vout, 1);
        assert_eq!(inputs[0].value, 50_000);
        assert_eq!(
            inputs[0].script_pubkey,
            tx.output[1].script_pubkey.to_bytes()
        );

        let (_server, client) = peercoin_client(chain, &tx, 0, 1000, |outputs, _| {
            outputs[0]["value"] = json!("0");
        })
        .await;
        assert!(mature(&client).await.unwrap().is_empty());
    }
}

/// What an indexer says of an output is refused wherever its transaction
/// says otherwise, or the transaction is not the one named.
#[tokio::test]
async fn untrusted_input_metadata_is_refused() {
    let tx = staking_transaction("ordinary", false);
    for case in [
        "no raw",
        "bad raw",
        "wrong hash",
        "wrong response id",
        "value",
        "false zero value",
        "index",
        "duplicate",
    ] {
        let (_server, client) = peercoin_client(
            Chain::Peercoin,
            &tx,
            0,
            1000,
            |outputs, response| match case {
                "no raw" => {
                    response.as_object_mut().unwrap().remove("hex");
                }
                "bad raw" => response["hex"] = json!("00"),
                "wrong hash" => {
                    let other = staking_transaction("coinbase", false);
                    response["hex"] = json!(hex::encode(bitcoin::consensus::serialize(&other)));
                }
                "wrong response id" => response["txid"] = json!("ff".repeat(32)),
                "value" => outputs[0]["value"] = json!("50001"),
                "false zero value" => outputs[0]["value"] = json!("0"),
                "index" => outputs[0]["vout"] = json!(9),
                "duplicate" => {
                    let duplicate = outputs[0].clone();
                    outputs.as_array_mut().unwrap().push(duplicate);
                }
                _ => unreachable!(),
            },
        )
        .await;
        assert!(
            client.fetch_verified_outputs("holder").await.is_err(),
            "{case}"
        );
    }
}

#[test]
fn future_dated_legacy_inputs_are_refused_before_spending() {
    let mut tx = staking_transaction("ordinary", false);
    tx.version = transaction::Version(2);
    let mut raw = bitcoin::consensus::serialize(&tx);
    raw.splice(4..4, u32::MAX.to_le_bytes());
    let id = bitcoin::Txid::from_raw_hash(sha256d::Hash::hash(&raw));
    assert!(decode_transaction(Chain::Peercoin, &raw, txid(id)).is_err());
}

fn txid(id: bitcoin::Txid) -> Txid {
    id.to_string().parse().unwrap()
}

#[test]
fn old_timestamps_and_witness_transaction_ids_are_hash_verified() {
    for version in [1, 2, 3] {
        for witness in [false, true] {
            let mut tx = staking_transaction("ordinary", witness);
            tx.version = transaction::Version(version);
            let mut raw = bitcoin::consensus::serialize(&tx);
            let mut stripped = tx.clone();
            stripped.input[0].witness = Witness::new();
            let mut txid_bytes = bitcoin::consensus::serialize(&stripped);
            if version < 3 {
                // Wire v1/v2 keep timestamp in the txid preimage; witnesses do
                // not. This fixture does not use the decoder to derive its ID.
                let timestamp = 1_700_000_000u32.to_le_bytes();
                raw.splice(4..4, timestamp);
                txid_bytes.splice(4..4, timestamp);
            }
            let id = bitcoin::Txid::from_raw_hash(sha256d::Hash::hash(&txid_bytes));
            assert_eq!(
                decode_transaction(Chain::Peercoin, &raw, txid(id)).unwrap(),
                tx
            );
            let other: Txid = "ff".repeat(32).parse().unwrap();
            assert!(decode_transaction(Chain::Peercoin, &raw, other).is_err());
            if version < 3 {
                assert_ne!(id, tx.compute_txid());
            }
            if witness {
                assert_ne!(id, bitcoin::Txid::from_raw_hash(sha256d::Hash::hash(&raw)));
            }
        }
    }
}

#[test]
fn live_coinstake_fixture_preserves_its_actual_p2pk_script() {
    // Block 894599 on the public mainnet Blockbook, checked 2026-10-04.
    let id = "6ee6e0213f4cd70e020e208d62fe9c6aeeca6db182516175bf4cef16535b8c8d";
    let raw = "03000000017246d049372c7130ec4195cb93648203d396831bfb45942233c7bd4be9dd9829010000004847304402206a87938b258c1aed15edb2c9c3b6696696cd250f6015f8100e1c963cfe017650022041be142cb2ece3d0835f6d8d6de9eaece74be0e584eddf75038ea6e3f93eaff401ffffffff020000000000000000000e44dfdd0100000023210213d8571ead2765e5b98cd0733d8b36ff1bc378a2e5378dc6e33ea709223f7910ac00000000";
    let tx = decode_transaction(
        Chain::Peercoin,
        &hex::decode(raw).unwrap(),
        id.parse().unwrap(),
    )
    .unwrap();
    assert!(!tx.is_coinbase());
    assert_eq!(tx.output[0].value.to_sat(), 0);
    assert!(tx.output[0].script_pubkey.is_empty());
    assert_eq!(tx.output[1].value.to_sat(), 8_017_363_982);
    assert_eq!(
        hex::encode(tx.output[1].script_pubkey.as_bytes()),
        "210213d8571ead2765e5b98cd0733d8b36ff1bc378a2e5378dc6e33ea709223f7910ac"
    );
    assert!(tx.output[1].script_pubkey.is_p2pk());
}

/// A transaction of two outputs, the second paying `script` `value`.
fn paying(script: &[u8], value: u64) -> Transaction {
    Transaction {
        version: transaction::Version::ONE,
        lock_time: absolute::LockTime::ZERO,
        input: vec![TxIn {
            previous_output: bitcoin::OutPoint {
                txid: bitcoin::Txid::from_byte_array([9; 32]),
                vout: 3,
            },
            script_sig: ScriptBuf::from_bytes(vec![1, 1]),
            ..Default::default()
        }],
        output: vec![
            TxOut {
                value: Amount::from_sat(7_000),
                script_pubkey: ScriptBuf::from_bytes(p2pkh(5)),
            },
            TxOut {
                value: Amount::from_sat(value),
                script_pubkey: ScriptBuf::from_bytes(script.to_vec()),
            },
        ],
    }
}

/// An indexer of `api` listing output 1 of `listed` at `holder` with
/// `listed_value`, and serving the transaction `served`.
async fn indexer_listing(
    api: Api,
    holder: &'static str,
    listed: &Transaction,
    listed_value: u64,
    served: &Transaction,
) -> MockServer {
    let server = MockServer::start().await;
    let id = listed.compute_txid().to_string();
    let raw = bitcoin::consensus::encode::serialize_hex(served);
    let script = hex::encode(listed.output[1].script_pubkey.as_bytes());
    Mock::given(any())
        .respond_with(move |request: &Request| {
            let path = request.url.path();
            let query = request.url.query().unwrap_or_default();
            let json = |body: Value| ResponseTemplate::new(200).set_body_json(body);
            match api {
                Api::Esplora if path == format!("/address/{holder}/utxo") => json(json!([{
                    "txid": id, "vout": 1, "value": listed_value,
                    "status": {"confirmed": true, "block_height": 10},
                }])),
                Api::Esplora if path == format!("/tx/{id}/hex") => {
                    ResponseTemplate::new(200).set_body_string(raw.clone())
                }
                Api::Blockcypher if path == format!("/addrs/{holder}") => json(json!({"txrefs": [{
                    "tx_hash": id, "tx_output_n": 1, "value": listed_value,
                    "block_height": 10, "confirmations": 6,
                }]})),
                Api::Blockcypher if path == format!("/txs/{id}") => {
                    assert!(query.contains("includeHex=true"), "{query}");
                    json(json!({"hash": id, "hex": raw}))
                }
                Api::Blockbook if path == format!("/api/v2/utxo/{holder}") => json(json!([{
                    "txid": id, "vout": 1, "value": listed_value.to_string(),
                    "confirmations": 6, "height": 10,
                }])),
                Api::Blockbook if path == format!("/api/v2/tx/{id}") => {
                    json(json!({"txid": id, "hex": raw}))
                }
                Api::UnisatOpenApi
                    if path == format!("/v1/indexer/address/{holder}/available-utxo-data") =>
                {
                    json(
                        json!({"code": 0, "msg": "ok", "data": {"total": 1, "utxo": [{
                            "txid": id, "vout": 1, "satoshi": listed_value, "scriptPk": script,
                            "height": 10, "confirmations": 6,
                        }]}}),
                    )
                }
                Api::UnisatOpenApi if path == format!("/v1/indexer/rawtx/{id}") => {
                    json(json!({"code": 0, "msg": "ok", "data": raw}))
                }
                _ => panic!("unexpected {} read {path}?{query}", api.as_str()),
            }
        })
        .mount(&server)
        .await;
    server
}

/// Every indexer a network whose legacy signatures commit no amount reads
/// serves the transaction behind an output: the amount and script come
/// from it, and an amount the indexer understates, or a transaction that
/// is not the one named, is refused rather than spent with the
/// difference left to the fee.
#[tokio::test]
async fn an_understated_amount_is_refused_on_every_indexer_that_serves_transactions() {
    // Satoshi's address, which Fractal writes as Bitcoin does.
    let holder = "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa";
    let script = crate::derivation::utxo_address::parse_utxo_address(Chain::Bitcoin, holder)
        .unwrap()
        .script_pubkey();
    let tx = paying(&script, 90_000);
    let other = paying(&script, 90_001);
    for (chain, api) in [
        (Chain::Bitcoin, Api::Esplora),
        (Chain::Bitcoin, Api::Blockcypher),
        (Chain::Dogecoin, Api::Blockbook),
        (Chain::FractalBitcoin, Api::UnisatOpenApi),
    ] {
        let read = |listed_value, served| {
            let tx = tx.clone();
            async move {
                let server = indexer_listing(api, holder, &tx, listed_value, served).await;
                let client = UtxoClient::new(chain, vec![endpoint(api, &server)]);
                client.fetch_verified_outputs(holder).await
            }
        };
        let outputs = read(90_000, &tx).await.unwrap();
        assert_eq!(outputs.len(), 1, "{chain} {}", api.as_str());
        let output = &outputs[0];
        assert_eq!(
            (
                output.input.value,
                output.input.vout,
                &output.input.script_pubkey
            ),
            (90_000, 1, &script),
            "{chain} {}",
            api.as_str()
        );
        assert!(output.confirmed && output.mature && output.block_height == Some(10));
        let understated = read(9_000, &tx).await.unwrap_err();
        assert!(
            understated.to_string().contains("does not pay"),
            "{chain} {}: {understated}",
            api.as_str()
        );
        let substituted = read(90_000, &other).await.unwrap_err();
        assert!(
            substituted.to_string().contains("another txid"),
            "{chain} {}: {substituted}",
            api.as_str()
        );
    }
}

/// A Dash special transaction's payload after its lock time and a
/// Litecoin transaction in MWEB's extended format are in their ids as
/// their networks hash them; anything after a plain transaction is
/// refused.
#[test]
fn special_and_extended_transactions_hash_as_their_networks_do() {
    let plain = paying(&p2pkh(3), 60_000);
    let mut dash = plain.clone();
    // DIP-4's coinbase: version 3, type 5.
    dash.version = transaction::Version(3 | (5 << 16));
    let mut raw = bitcoin::consensus::serialize(&dash);
    raw.extend([3, 0xaa, 0xbb, 0xcc]);
    let id = bitcoin::Txid::from_raw_hash(sha256d::Hash::hash(&raw));
    let decoded = decode_transaction(Chain::Dash, &raw, txid(id)).unwrap();
    assert_eq!(decoded.output, dash.output);
    raw.push(0);
    let id = bitcoin::Txid::from_raw_hash(sha256d::Hash::hash(&raw));
    assert!(decode_transaction(Chain::Dash, &raw, txid(id)).is_err());
    let mut trailing = bitcoin::consensus::serialize(&plain);
    trailing.push(0);
    let id = bitcoin::Txid::from_raw_hash(sha256d::Hash::hash(&trailing));
    assert!(decode_transaction(Chain::Dash, &trailing, txid(id)).is_err());
    assert!(decode_transaction(Chain::Dogecoin, &trailing, txid(id)).is_err());

    // Litecoin's extended format: marker, the MWEB flag, then no MWEB body
    // before the lock time, as a HogEx carries it.
    let mut extended = 1i32.to_le_bytes().to_vec();
    extended.extend([0x00, 0x08]);
    extended.extend(bitcoin::consensus::serialize(&plain.input));
    extended.extend(bitcoin::consensus::serialize(&plain.output));
    extended.push(0x00);
    extended.extend(0u32.to_le_bytes());
    let decoded =
        decode_transaction(Chain::Litecoin, &extended, txid(plain.compute_txid())).unwrap();
    assert_eq!(decoded.output, plain.output);
    let other: Txid = "ff".repeat(32).parse().unwrap();
    assert!(decode_transaction(Chain::Litecoin, &extended, other).is_err());
}
