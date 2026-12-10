use super::*;
use crate::secrets::backends::InMemorySecretStore;
use crate::secrets::wallet::store_seed_phrase;
use crate::send::{SendExecutionRequest, stages::SendStage};
use crate::store::state::{WalletSigning, WalletState};
use bitcoin::{Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Witness};
use serde_json::json;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

const SEED: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

struct TestDirectory(std::path::PathBuf);
impl TestDirectory {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
}
impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn address(chain: Chain, path: &str) -> String {
    crate::derivation::dispatch::derive_for_chain(
        chain,
        SEED,
        path,
        None,
        None,
        None,
        crate::derivation::types::Wants::ADDRESS,
    )
    .unwrap()
    .address
    .unwrap()
}

fn parent(script: Vec<u8>, reward: bool, nonce: u32) -> Transaction {
    let mut outputs = Vec::new();
    if reward {
        outputs.push(TxOut {
            value: Amount::ZERO,
            script_pubkey: ScriptBuf::new(),
        });
    }
    outputs.push(TxOut {
        value: Amount::from_sat(1_000_000),
        script_pubkey: ScriptBuf::from_bytes(script),
    });
    Transaction {
        version: bitcoin::transaction::Version(3),
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint {
                txid: "11".repeat(32).parse().unwrap(),
                vout: nonce,
            },
            script_sig: ScriptBuf::new(),
            sequence: Sequence::MAX,
            witness: Witness::new(),
        }],
        output: outputs,
    }
}

fn request(chain: Chain, recipient: String) -> SendExecutionRequest {
    SendExecutionRequest {
        token_standard: None,
        chain_id: chain,
        wallet_id: "w".into(),
        password: None,
        to_address: recipient,
        amount_str: "0.5".into(),
        contract_address: None,
        token_decimals: None,
        fee_rate_svb: None,
        fee_sat: None,
        gas_budget: None,
        fee_amount: None,
        evm_overrides: None,
        memo: None,
        coins: Vec::new(),
        additional_payments: Vec::new(),
    }
}

async fn service(
    chain: Chain,
    endpoint: String,
    path: &str,
) -> (Arc<WalletService>, TestDirectory, Arc<InMemorySecretStore>) {
    let directory = TestDirectory(
        std::env::temp_dir().join(format!("spectra-peercoin-{}", crate::store::new_id())),
    );
    std::fs::create_dir_all(directory.path()).unwrap();
    let service = WalletService::serving(vec![ChainEndpoints {
        capabilities: EndpointCapability::ALL.to_vec(),
        chain_id: chain,
        endpoints: vec![endpoint],
    }])
    .unwrap();
    service
        .opened(
            directory
                .path()
                .join("wallet.sqlite")
                .to_string_lossy()
                .into(),
        )
        .await
        .unwrap();
    let secrets = Arc::new(InMemorySecretStore::new());
    store_seed_phrase(&*secrets, "w", SEED, &Default::default(), Some("secret")).unwrap();
    service.set_secret_store(secrets.clone());
    let mut wallet = WalletState::single_address(
        "w",
        "Peercoin",
        chain,
        address(chain, path),
        Some(path.into()),
        false,
    );
    wallet.signing = WalletSigning::SeedPhrase {
        password_protected: true,
    };
    wallet.xpub = Some(
        crate::service::address_discovery::UtxoDerivation::account_xpub(
            chain,
            SEED,
            path,
            &Default::default(),
        )
        .unwrap(),
    );
    service.upsert_wallet(wallet).await.unwrap();
    (service, directory, secrets)
}

#[tokio::test]
async fn protected_peercoin_account_quotes_and_signs_all_sources_after_restart() {
    for chain in [Chain::Peercoin, Chain::PeercoinTestnet] {
        for purpose in [44, 49, 84, 86] {
            let coin = if chain.is_testnet() { 1 } else { 6 };
            let root_path = format!("m/{purpose}'/{coin}'/0'/0/0");
            let receive_path = format!("m/{purpose}'/{coin}'/0'/0/4");
            let change_path = format!("m/{purpose}'/{coin}'/0'/1/3");
            let paths = [&receive_path, &change_path];
            let mut parents = Vec::new();
            for (index, path) in paths.iter().enumerate() {
                let a = address(chain, path);
                let script = crate::derivation::utxo_address::parse_utxo_address(chain, &a)
                    .unwrap()
                    .script_pubkey();
                parents.push((a, parent(script, false, index as u32), 0));
            }
            // A mature P2PK reward and an immature reward on the root address.
            let root = address(chain, &root_path);
            let root_script = crate::derivation::utxo_address::parse_utxo_address(chain, &root)
                .unwrap()
                .script_pubkey();
            if purpose == 44 {
                let derived = crate::derivation::dispatch::derive_for_chain(
                    chain,
                    SEED,
                    &root_path,
                    None,
                    None,
                    None,
                    crate::derivation::types::Wants {
                        address: true,
                        public_key: false,
                        private_key: true,
                    },
                )
                .unwrap();
                let key = bitcoin::secp256k1::SecretKey::from_slice(
                    &hex::decode(derived.private_key_hex.unwrap()).unwrap(),
                )
                .unwrap();
                let public = bitcoin::secp256k1::PublicKey::from_secret_key(
                    &bitcoin::secp256k1::Secp256k1::new(),
                    &key,
                );
                let mut p2pk = vec![33];
                p2pk.extend(public.serialize());
                p2pk.push(0xac);
                parents.push((root.clone(), parent(p2pk, true, 8), 1));
            }
            parents.push((root.clone(), parent(root_script, true, 9), 1));
            let fixture = parents.clone();
            let server = MockServer::start().await;
            Mock::given(any()).respond_with(move |r: &Request| {
                let path = r.url.path();
                let body = if path == "/api/v2" {
                    json!({"blockbook":{"coin": if chain.is_testnet() {"Peercoin Testnet"} else {"Peercoin"}, "decimals":6,"bestHeight":900000},
                        "backend":{"chain": if chain.is_testnet() {"testnet"} else {"livenet"}, "blocks":900000}})
                } else if let Some(a) = path.strip_prefix("/api/v2/utxo/") {
                    json!(fixture.iter().filter(|(address, _, _)| address == a).map(|(_, tx, vout)| {
                        let confirmations = if tx.input[0].previous_output.vout == 9 { 1 } else { 500 };
                        json!({"txid":tx.compute_txid().to_string(),"vout":vout,"value":"1000000","confirmations":confirmations,"height":900_001 - confirmations})
                    }).collect::<Vec<_>>())
                } else if let Some(id) = path.strip_prefix("/api/v2/tx/") {
                    let (_, tx, _) = fixture.iter().find(|(_, tx, _)| tx.compute_txid().to_string() == id).unwrap();
                    json!({"txid":id,"hex":hex::encode(bitcoin::consensus::serialize(tx)),
                        "confirmations":if tx.input[0].previous_output.vout == 9 {1} else {500}, "blockHeight":1})
                } else { panic!("unexpected provider request {path}"); };
                ResponseTemplate::new(200).set_body_json(body)
            }).mount(&server).await;
            let (wallet, directory, secrets) = service(chain, server.uri(), &root_path).await;
            for (path, branch, index) in [
                (&receive_path, crate::wallet_db::AddressBranch::Receive, 4),
                (&change_path, crate::wallet_db::AddressBranch::Change, 3),
            ] {
                wallet
                    .register_owned_address(
                        "w".into(),
                        chain,
                        address(chain, path),
                        Some(path.clone()),
                        Some(branch),
                        Some(index),
                    )
                    .await
                    .unwrap();
            }
            let to = address(chain, &format!("m/{purpose}'/{coin}'/0'/0/9"));
            let small_preview = wallet
                .preview_peercoin_owned_send(chain, "w", "0.5", &to)
                .await
                .unwrap();
            let selected = |preview: &crate::send::preview_types::SendPreview| match preview.terms {
                crate::send::preview_types::SendFeeTerms::Utxo {
                    selected_input_count,
                    ..
                } => selected_input_count,
                _ => panic!("UTXO terms"),
            };
            assert_eq!(selected(&small_preview), 1);
            let amount = if purpose == 44 { "2.9" } else { "1.9" };
            let preview = wallet
                .preview_peercoin_owned_send(chain, "w", amount, &to)
                .await
                .unwrap();
            let expected_inputs = if purpose == 44 { 3 } else { 2 };
            assert_eq!(selected(&preview), expected_inputs);
            assert_eq!(
                preview.spendable_balance,
                if purpose == 44 { "3" } else { "2" }
            );
            // The registry's fee per kilobyte, in the network's coin.
            assert_eq!(
                preview.fee_basis.as_ref().map(ToString::to_string),
                Some(format!("0.01 {}/kB", chain.coin_symbol()))
            );
            let mut req = request(chain, to);
            req.amount_str = amount.into();
            req.fee_sat =
                Some(crate::send::payload::fee_units(&preview.estimated_network_fee, 6).unwrap());
            let built = wallet.build_send(req).await.unwrap();
            let persisted = wallet.load_send_artifact(built.id.clone()).await.unwrap();
            let PreparedPayload::Peercoin(prepared) = &persisted.prepared else {
                panic!("wrong protocol");
            };
            assert_eq!(prepared.inputs.len() as i64, expected_inputs);
            assert_eq!(
                preview.estimated_network_fee,
                crate::amount::decimal::from_units(prepared.fee.into(), 6)
            );
            assert!(
                prepared
                    .inputs
                    .iter()
                    .any(|input| input.source.address == parents[0].0)
            );
            drop(wallet);
            let resumed = WalletService::serving(vec![ChainEndpoints {
                capabilities: EndpointCapability::ALL.to_vec(),
                chain_id: chain,
                endpoints: vec![server.uri()],
            }])
            .unwrap();
            resumed
                .opened(
                    directory
                        .path()
                        .join("wallet.sqlite")
                        .to_string_lossy()
                        .into(),
                )
                .await
                .unwrap();
            resumed.set_secret_store(secrets);
            assert!(
                resumed
                    .sign_send(
                        built.id.clone(),
                        built.review_digest.clone(),
                        Some("wrong".into()),
                        None
                    )
                    .await
                    .is_err()
            );
            let signed = resumed
                .sign_send(built.id, built.review_digest, Some("secret".into()), None)
                .await
                .unwrap();
            assert_eq!(signed.stage, SendStage::Signed);
            let tx: Transaction = bitcoin::consensus::deserialize(
                &hex::decode(signed.signed_payload.unwrap()).unwrap(),
            )
            .unwrap();
            assert_eq!(tx.version.0, 3);
            assert_eq!(tx.input.len() as i64, expected_inputs);
            assert_eq!(
                tx.output[0].value.to_sat(),
                crate::amount::decimal::to_units(amount, 6).unwrap() as u64
            );
            assert_eq!(signed.transaction_hash, Some(tx.compute_txid().to_string()));
            assert_eq!(
                tx.input.iter().all(|input| input.witness.is_empty()),
                purpose == 44
            );
        }
    }
}

#[tokio::test]
async fn peercoin_rejects_precision_minimum_and_fee_before_network_or_storage() {
    let server = MockServer::start().await;
    let (wallet, _directory, _secrets) =
        service(Chain::Peercoin, server.uri(), "m/44'/6'/0'/0/0").await;
    for amount in ["0.000001", "0.009999", "0.0100001", "21000000.000001"] {
        let mut req = request(Chain::Peercoin, address(Chain::Peercoin, "m/44'/6'/0'/0/9"));
        req.amount_str = amount.into();
        assert!(wallet.build_send(req).await.is_err(), "{amount}");
    }
    let mut req = request(Chain::Peercoin, address(Chain::Peercoin, "m/44'/6'/0'/0/9"));
    req.fee_sat = Some(999);
    assert!(wallet.build_send(req).await.is_err());
    assert!(wallet.list_sends().await.unwrap().is_empty());
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn peercoin_custom_broadcast_endpoint_proves_network_before_submission() {
    for chain in [Chain::Peercoin, Chain::PeercoinTestnet] {
        for correct_network in [true, false] {
            let server = MockServer::start().await;
            let reported_testnet = chain.is_testnet() == correct_network;
            Mock::given(any())
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "blockbook": {
                        "coin": if reported_testnet { "Peercoin Testnet" } else { "Peercoin" },
                        "decimals": 6
                    },
                    "backend": {
                        "chain": if reported_testnet { "testnet" } else { "livenet" },
                        "blocks": 900_000
                    }
                })))
                .mount(&server)
                .await;
            let wallet = WalletService::serving(vec![ChainEndpoints {
                capabilities: vec![EndpointCapability::Broadcast],
                chain_id: chain,
                endpoints: vec![server.uri()],
            }])
            .unwrap();
            wallet.network_checks.forget();
            assert_eq!(
                wallet
                    .validate_broadcast_endpoint(chain, &server.uri())
                    .await
                    .is_ok(),
                correct_network,
                "{chain} reported testnet={reported_testnet}"
            );
            let requests = server.received_requests().await.unwrap();
            assert!(!requests.is_empty());
            assert!(
                requests
                    .iter()
                    .all(|request| { request.method == "GET" && request.url.path() == "/api/v2" })
            );
        }
    }
}

/// A Peercoin indexer holding an ordinary 1 PPC output at each of
/// `addresses` with `confirmations`, until `spent` says they are gone.
async fn two_coin_indexer(
    chain: Chain,
    addresses: [String; 2],
    spent: Arc<std::sync::atomic::AtomicBool>,
    confirmations: Arc<std::sync::atomic::AtomicU64>,
) -> MockServer {
    let parents: Vec<_> = addresses
        .iter()
        .enumerate()
        .map(|(index, a)| {
            let script = crate::derivation::utxo_address::parse_utxo_address(chain, a)
                .unwrap()
                .script_pubkey();
            (a.clone(), parent(script, false, index as u32))
        })
        .collect();
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(move |r: &Request| {
            let path = r.url.path();
            let body = if path == "/api/v2" {
                json!({"blockbook":{"coin":"Peercoin","decimals":6,"bestHeight":900000},
                    "backend":{"chain":"livenet","blocks":900000}})
            } else if let Some(a) = path.strip_prefix("/api/v2/utxo/") {
                if spent.load(std::sync::atomic::Ordering::SeqCst) {
                    json!([])
                } else {
                    let confirmations = confirmations.load(std::sync::atomic::Ordering::SeqCst);
                    json!(parents.iter().filter(|(address, _)| address == a).map(|(_, tx)| {
                        let mut output = json!({
                            "txid": tx.compute_txid().to_string(), "vout": 0, "value": "1000000",
                            "confirmations": confirmations,
                        });
                        if confirmations > 0 {
                            output["height"] = json!(900_001 - confirmations);
                        }
                        output
                    }).collect::<Vec<_>>())
                }
            } else if let Some(id) = path.strip_prefix("/api/v2/tx/") {
                let (_, tx) = parents
                    .iter()
                    .find(|(_, tx)| tx.compute_txid().to_string() == id)
                    .unwrap();
                json!({"txid": id, "hex": hex::encode(bitcoin::consensus::serialize(tx)),
                    "confirmations": 500, "blockHeight": 1})
            } else {
                panic!("unexpected provider request {path}")
            };
            ResponseTemplate::new(200).set_body_json(body)
        })
        .mount(&server)
        .await;
    server
}

/// An owned build pays exactly the fee the review previewed.
#[tokio::test]
async fn an_owned_peercoin_build_pays_the_fee_its_preview_quoted() {
    let chain = Chain::Peercoin;
    let root_path = "m/84'/6'/0'/0/0";
    let change_path = "m/84'/6'/0'/1/3";
    let server = two_coin_indexer(
        chain,
        [address(chain, root_path), address(chain, change_path)],
        Default::default(),
        Arc::new(500.into()),
    )
    .await;
    let (wallet, _directory, _secrets) = service(chain, server.uri(), root_path).await;
    wallet
        .register_owned_address(
            "w".into(),
            chain,
            address(chain, change_path),
            Some(change_path.into()),
            Some(crate::wallet_db::AddressBranch::Change),
            Some(3),
        )
        .await
        .unwrap();
    let mut state = wallet.app_state().await.wallets[0].clone();
    let mut coin = chain.native_holding_template();
    coin.amount = "2".into();
    state.holdings.push(coin);
    wallet.upsert_wallet(state).await.unwrap();
    let input = crate::service::send_review::SendReviewInput {
        wallet_id: "w".into(),
        holding_key: "peercoin:native".into(),
        amount: "1.5".into(),
        destination: address(chain, "m/84'/6'/0'/0/9"),
        overrides: None,
        memo: None,
        utxo: None,
    };
    let review = wallet.review_owned_send(input.clone()).await.unwrap();
    let quoted = review.preview.unwrap().estimated_network_fee;
    let built = wallet.build_owned_send(input).await.unwrap();
    let stored = wallet.load_send_artifact(built.id).await.unwrap();
    let PreparedPayload::Peercoin(prepared) = &stored.prepared else {
        panic!("wrong protocol");
    };
    assert_eq!(prepared.inputs.len(), 2);
    assert_eq!(
        crate::amount::decimal::from_units(prepared.fee.into(), 6),
        quoted
    );
    assert_eq!(
        built
            .review
            .network_fee
            .as_ref()
            .map(|fee| fee.amount.as_str()),
        Some(quoted.as_str())
    );
}

/// A reviewed input spent since the review is not signed for.
#[tokio::test]
async fn a_peercoin_input_spent_after_review_is_refused_at_signing() {
    let chain = Chain::Peercoin;
    let root_path = "m/84'/6'/0'/0/0";
    let spent = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let server = two_coin_indexer(
        chain,
        [address(chain, root_path), address(chain, "m/84'/6'/0'/0/1")],
        spent.clone(),
        Arc::new(500.into()),
    )
    .await;
    let (wallet, _directory, _secrets) = service(chain, server.uri(), root_path).await;
    let built = wallet
        .build_send(request(chain, address(chain, "m/84'/6'/0'/0/9")))
        .await
        .unwrap();
    spent.store(true, std::sync::atomic::Ordering::SeqCst);
    let refused = wallet
        .sign_send(
            built.id.clone(),
            built.review_digest,
            Some("secret".into()),
            None,
        )
        .await
        .unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("Peercoin input changed or was spent"),
        "{refused}"
    );
    let stored = wallet.inspect_send(built.id).await.unwrap();
    assert_eq!(stored.stage, SendStage::Prepared);
    assert!(stored.signed_payload.is_none());
}

/// An output still in the mempool is not spent, as on every account
/// network: a build finds nothing to spend, and an input no longer in a
/// block when the send is signed is not signed for.
#[tokio::test]
async fn an_unconfirmed_peercoin_output_is_not_spent() {
    let chain = Chain::Peercoin;
    let root_path = "m/84'/6'/0'/0/0";
    let confirmations = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let server = two_coin_indexer(
        chain,
        [address(chain, root_path), address(chain, "m/84'/6'/0'/0/1")],
        Default::default(),
        confirmations.clone(),
    )
    .await;
    let (wallet, _directory, _secrets) = service(chain, server.uri(), root_path).await;
    let recipient = address(chain, "m/84'/6'/0'/0/9");
    let refused = wallet
        .build_send(request(chain, recipient.clone()))
        .await
        .unwrap_err();
    assert!(
        refused.to_string().contains("must have inputs"),
        "{refused}"
    );
    confirmations.store(500, std::sync::atomic::Ordering::SeqCst);
    let built = wallet.build_send(request(chain, recipient)).await.unwrap();
    confirmations.store(0, std::sync::atomic::Ordering::SeqCst);
    let refused = wallet
        .sign_send(
            built.id.clone(),
            built.review_digest,
            Some("secret".into()),
            None,
        )
        .await
        .unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("Peercoin input changed or was spent"),
        "{refused}"
    );
    assert_eq!(
        wallet.inspect_send(built.id).await.unwrap().stage,
        SendStage::Prepared
    );
}
