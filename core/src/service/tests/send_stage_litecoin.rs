use super::*;
use crate::secrets::backends::InMemorySecretStore;
use crate::secrets::wallet::store_seed_phrase;
use crate::send::SendExecutionRequest;
use crate::send::stages::SendStage;
use crate::store::state::{WalletSigning, WalletState};
use serde_json::json;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

const SEED: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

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

fn request(chain: Chain, recipient: String) -> SendExecutionRequest {
    SendExecutionRequest {
        token_standard: None,
        chain_id: chain,
        wallet_id: "w".into(),
        password: None,
        to_address: recipient,
        amount_str: "0.0001".into(),
        contract_address: None,
        token_decimals: None,
        fee_rate_svb: Some("1.001".into()),
        fee_sat: None,
        gas_budget: None,
        fee_amount: None,
        evm_overrides: None,
        memo: None,
        coins: Vec::new(),
        additional_payments: Vec::new(),
        fee_priority: None,
    }
}

/// A Blockbook indexer's answers for one output of each `(address,
/// value)`: output 0 of a transaction of its own, which it also serves, as a
/// send reads a legacy output from its transaction.
struct Funding {
    lists: std::collections::HashMap<String, Vec<serde_json::Value>>,
    transactions: std::collections::HashMap<String, String>,
}

impl Funding {
    fn new(chain: Chain, funded: &[(String, u64)]) -> Self {
        use bitcoin::hashes::Hash as _;
        let mut lists = std::collections::HashMap::<String, Vec<_>>::new();
        let mut transactions = std::collections::HashMap::new();
        for (serial, (address, value)) in funded.iter().enumerate() {
            let script = crate::derivation::utxo_address::parse_utxo_address(chain, address)
                .unwrap()
                .script_pubkey();
            let tx = bitcoin::Transaction {
                version: bitcoin::transaction::Version::TWO,
                lock_time: bitcoin::absolute::LockTime::ZERO,
                input: vec![bitcoin::TxIn {
                    previous_output: bitcoin::OutPoint {
                        txid: bitcoin::Txid::from_byte_array([serial as u8 + 1; 32]),
                        vout: 0,
                    },
                    ..Default::default()
                }],
                output: vec![bitcoin::TxOut {
                    value: bitcoin::Amount::from_sat(*value),
                    script_pubkey: bitcoin::ScriptBuf::from_bytes(script),
                }],
            };
            let txid = tx.compute_txid().to_string();
            lists.entry(address.clone()).or_default().push(json!({
                "txid": txid, "vout": 0, "value": value.to_string(),
                "confirmations": 1, "height": 1,
            }));
            transactions.insert(txid, bitcoin::consensus::encode::serialize_hex(&tx));
        }
        Self {
            lists,
            transactions,
        }
    }

    /// The answer to a request for `path`: an address's outputs or a
    /// transaction.
    fn answer(&self, path: &str) -> Option<serde_json::Value> {
        if let Some(address) = path.strip_prefix("/api/v2/utxo/") {
            return Some(json!(self.lists.get(address).cloned().unwrap_or_default()));
        }
        let txid = path.strip_prefix("/api/v2/tx/")?;
        Some(json!({"txid": txid, "hex": self.transactions.get(txid)?}))
    }
}

async fn service(
    chain: Chain,
    endpoint: String,
    path: &str,
    password: Option<&str>,
) -> (
    Arc<WalletService>,
    crate::test_support::TempPath,
    Arc<InMemorySecretStore>,
) {
    let service = WalletService::serving(vec![ChainEndpoints {
        capabilities: EndpointCapability::ALL.to_vec(),
        chain_id: chain,
        endpoints: vec![endpoint],
    }])
    .unwrap();
    let db = crate::test_support::temp_path("ltc-send.sqlite");
    service.opened(db.string()).await.unwrap();
    let secrets = Arc::new(InMemorySecretStore::new());
    store_seed_phrase(&*secrets, "w", SEED, &Default::default(), password).unwrap();
    service.set_secret_store(secrets.clone());
    let mut wallet = WalletState::single_address(
        "w",
        "Litecoin",
        chain,
        address(chain, path),
        Some(path.into()),
        false,
    );
    wallet.signing = WalletSigning::SeedPhrase {
        password_protected: password.is_some(),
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
    (service, db, secrets)
}

#[test]
fn litecoin_fee_rate_uses_exact_checked_rounding() {
    assert_eq!(fee_for_vsize("1.001", 141).unwrap(), 142);
    assert_eq!(fee_for_vsize("0.0000000000000000001", 141).unwrap(), 1);
    assert_eq!(fee_for_vsize("18446744073709551615", 1).unwrap(), u64::MAX);
    for rate in ["0", "-1", "NaN", "1e3", "18446744073709551616"] {
        assert!(fee_for_vsize(rate, 2).is_err(), "{rate}");
    }
}

#[tokio::test]
async fn protected_litecoin_wallet_builds_and_signs_known_receive_and_change_after_restart() {
    for chain in [Chain::Litecoin, Chain::LitecoinTestnet] {
        for purpose in [44, 49, 84] {
            let server = MockServer::start().await;
            let coin = if chain == Chain::Litecoin { 2 } else { 1 };
            let root_path = format!("m/{purpose}'/{coin}'/0'/0/0");
            let receive_path = format!("m/{purpose}'/{coin}'/0'/0/4");
            let change_path = format!("m/{purpose}'/{coin}'/0'/1/3");
            let receive = address(chain, &receive_path);
            let change = address(chain, &change_path);
            let funding = Funding::new(
                chain,
                &[(receive.clone(), 100_000), (change.clone(), 100_000)],
            );
            Mock::given(any())
                .respond_with(move |r: &Request| {
                    let body = funding.answer(r.url.path()).unwrap_or(json!([]));
                    ResponseTemplate::new(200).set_body_json(body)
                })
                .mount(&server)
                .await;
            let (wallet, db, secrets) =
                service(chain, server.uri(), &root_path, Some("secret")).await;
            for (a, path, branch, index) in [
                (
                    &receive,
                    &receive_path,
                    crate::wallet_db::AddressBranch::Receive,
                    4,
                ),
                (
                    &change,
                    &change_path,
                    crate::wallet_db::AddressBranch::Change,
                    3,
                ),
            ] {
                wallet
                    .register_owned_address(
                        "w".into(),
                        chain,
                        a.clone(),
                        Some(path.clone()),
                        Some(branch),
                        Some(index),
                    )
                    .await
                    .unwrap();
            }
            let built = wallet
                .build_send(request(
                    chain,
                    address(chain, &format!("m/{purpose}'/{coin}'/0'/0/9")),
                ))
                .await
                .unwrap();
            let prepared = wallet.load_send_artifact(built.id.clone()).await.unwrap();
            let PreparedPayload::Litecoin(prepared) = &prepared.prepared else {
                panic!("not Litecoin")
            };
            assert_eq!(prepared.inputs.len(), 2);
            assert!(
                prepared
                    .inputs
                    .iter()
                    .all(|input| input.source.derivation_path.as_ref().is_some())
            );
            assert!(
                prepared
                    .inputs
                    .iter()
                    .any(|input| input.source.address == receive)
            );
            assert!(
                prepared
                    .inputs
                    .iter()
                    .any(|input| input.source.address == change)
            );
            drop(wallet);
            let resumed = WalletService::serving(vec![ChainEndpoints {
                capabilities: EndpointCapability::ALL.to_vec(),
                chain_id: chain,
                endpoints: vec![server.uri()],
            }])
            .unwrap();
            resumed.opened(db.string()).await.unwrap();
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
            let tx: bitcoin::Transaction = bitcoin::consensus::deserialize(
                &hex::decode(signed.signed_payload.as_ref().unwrap()).unwrap(),
            )
            .unwrap();
            assert_eq!(tx.input.len(), 2);
            assert_eq!(tx.output.len(), 2);
            assert_eq!(signed.transaction_hash, Some(tx.compute_txid().to_string()));
            assert_eq!(
                tx.input.iter().all(|i| !i.witness.is_empty()),
                purpose != 44
            );
        }
    }
}

#[tokio::test]
async fn stale_and_duplicate_litecoin_inputs_are_refused() {
    let server = MockServer::start().await;
    let path = "m/84'/2'/0'/0/0";
    let (wallet, _database, _) = service(Chain::Litecoin, server.uri(), path, None).await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!([{"txid": "01".repeat(32), "vout": 0, "value": "100000", "confirmations": 1}]),
        ))
        .mount(&server)
        .await;
    let req = request(Chain::Litecoin, address(Chain::Litecoin, "m/84'/2'/0'/0/9"));
    let built = wallet.build_send(req.clone()).await.unwrap();
    server.reset().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!([{"txid": "01".repeat(32), "vout": 0, "value": "99999", "confirmations": 1}]),
        ))
        .mount(&server)
        .await;
    assert!(
        wallet
            .sign_send(built.id, built.review_digest, None, None)
            .await
            .unwrap_err()
            .to_string()
            .contains("changed or was spent")
    );
    server.reset().await;
    let utxo = json!({"txid": "01".repeat(32), "vout": 0, "value": "100000", "confirmations": 1});
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([utxo.clone(), utxo])))
        .mount(&server)
        .await;
    assert!(
        wallet
            .build_send(req)
            .await
            .unwrap_err()
            .to_string()
            .contains("Invalid or duplicate input")
    );
}

#[tokio::test]
async fn unsupported_and_other_account_litecoin_sources_fail_before_provider_reads() {
    let server = MockServer::start().await;
    let (wallet, _database, _) =
        service(Chain::Litecoin, server.uri(), "m/84'/2'/0'/0/0", None).await;
    let path = "m/84'/2'/1'/0/0";
    wallet
        .register_owned_address(
            "w".into(),
            Chain::Litecoin,
            address(Chain::Litecoin, path),
            Some(path.into()),
            Some(crate::wallet_db::AddressBranch::Receive),
            Some(0),
        )
        .await
        .unwrap();
    assert!(
        wallet
            .collect_litecoin_inputs(Chain::Litecoin, "w")
            .await
            .unwrap_err()
            .to_string()
            .contains("different wallet account")
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

/// An MWEB recipient is paid by a peg-in from the wallet's inputs: signed,
/// the transaction's MWEB part pays the address the amount, and its kernel's
/// fee rides beside it. A malformed MWEB address is refused before any
/// provider read.
#[tokio::test]
async fn an_mweb_destination_is_paid_by_a_peg_in() {
    use crate::send::litecoin_mweb::keys::ViewKeys;
    let server = MockServer::start().await;
    let path = "m/84'/2'/0'/0/0";
    let (wallet, _database, _) = service(Chain::Litecoin, server.uri(), path, None).await;
    let malformed = request(Chain::Litecoin, "ltcmweb1unsupported".into());
    assert!(
        wallet
            .prepare_litecoin(
                Chain::Litecoin,
                &malformed,
                &address(Chain::Litecoin, path),
                1_000
            )
            .await
            .is_err()
    );
    assert!(server.received_requests().await.unwrap().is_empty());

    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!([{"txid": "01".repeat(32), "vout": 0, "value": "1000000", "confirmations": 1}]),
        ))
        .mount(&server)
        .await;
    let (view, _) = ViewKeys::from_seed(&[7; 64]).unwrap();
    let recipient = view.address(2).unwrap().encode(Chain::Litecoin).unwrap();
    let built = wallet
        .build_send(request(Chain::Litecoin, recipient.clone()))
        .await
        .unwrap();
    let stored = wallet.load_send_artifact(built.id.clone()).await.unwrap();
    let PreparedPayload::LitecoinPegIn(pegin) = &stored.prepared else {
        panic!("not a peg-in")
    };
    assert_eq!(
        (pegin.amount, pegin.mweb_fee, pegin.recipient.as_str()),
        (10_000, 2_100, recipient.as_str())
    );
    let signed = wallet
        .sign_send(built.id, built.review_digest, None, None)
        .await
        .unwrap();
    let raw = hex::decode(signed.signed_payload.unwrap()).unwrap();
    let outputs = crate::send::litecoin_mweb::transaction::mweb_outputs(&raw).unwrap();
    let keys = view.spend_keys().unwrap();
    let paid: Vec<_> = outputs
        .iter()
        .filter_map(|output| crate::send::litecoin_mweb::output::rewind(output, &view, &keys))
        .map(|coin| (coin.value, coin.address_index))
        .collect();
    assert_eq!(paid, [(10_000, 2)]);
}

#[tokio::test]
async fn litecoin_private_key_wallet_uses_its_actual_network_and_needs_no_path() {
    use crate::secrets::wallet::store_private_key;
    for chain in [Chain::Litecoin, Chain::LitecoinTestnet] {
        let server = MockServer::start().await;
        let coin = if chain == Chain::Litecoin { 2 } else { 1 };
        let (wallet, _database, secrets) =
            service(chain, server.uri(), &format!("m/44'/{coin}'/0'/0/0"), None).await;
        crate::secrets::wallet::delete(&*secrets, "w").unwrap();
        let key = format!("{:064x}", 1);
        store_private_key(&*secrets, "w", &key, None).unwrap();
        let derived = crate::derivation::dispatch::derive_from_private_key(chain, key, true, false)
            .unwrap()
            .address
            .unwrap();
        let funding = Funding::new(chain, &[(derived.clone(), 100_000)]);
        Mock::given(any())
            .respond_with(move |r: &Request| {
                ResponseTemplate::new(200).set_body_json(funding.answer(r.url.path()).unwrap())
            })
            .mount(&server)
            .await;
        let mut state =
            WalletState::single_address("w", "Private", chain, derived.clone(), None, false);
        state.signing = WalletSigning::PrivateKey {
            password_protected: false,
        };
        wallet.upsert_wallet(state).await.unwrap();
        assert_eq!(
            wallet
                .send_identity_address("w".into(), chain, None)
                .await
                .unwrap(),
            derived
        );
        let sources = wallet.account_utxo_send_sources("w", chain).await.unwrap();
        assert_eq!(sources.len(), 1);
        assert!(sources[0].derivation_path.is_none());
        let built = wallet
            .build_send(request(chain, address(chain, "m/84'/2'/0'/0/9")))
            .await
            .unwrap();
        let signed = wallet
            .sign_send(built.id, built.review_digest, None, None)
            .await
            .unwrap();
        assert_eq!(signed.stage, SendStage::Signed);
    }
}

#[tokio::test]
async fn same_account_address_path_mismatch_is_refused_before_sign_provider_reads() {
    let server = MockServer::start().await;
    let (wallet, _database, _) =
        service(Chain::Litecoin, server.uri(), "m/84'/2'/0'/0/0", None).await;
    wallet
        .register_owned_address(
            "w".into(),
            Chain::Litecoin,
            address(Chain::Litecoin, "m/84'/2'/0'/0/4"),
            Some("m/84'/2'/0'/0/3".into()),
            Some(crate::wallet_db::AddressBranch::Receive),
            Some(3),
        )
        .await
        .unwrap();
    assert!(
        wallet
            .send_identity_address("w".into(), Chain::Litecoin, None)
            .await
            .unwrap_err()
            .to_string()
            .contains("does not match its wallet derivation path")
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn unconfirmed_litecoin_inputs_are_excluded_and_zero_input_values_are_refused() {
    let server = MockServer::start().await;
    let (wallet, _database, _) =
        service(Chain::Litecoin, server.uri(), "m/84'/2'/0'/0/0", None).await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!([{"txid": "01".repeat(32), "vout": 0, "value": "100000", "confirmations": 0}]),
        ))
        .mount(&server)
        .await;
    assert!(
        wallet
            .collect_litecoin_inputs(Chain::Litecoin, "w")
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        wallet
            .build_send(request(
                Chain::Litecoin,
                address(Chain::Litecoin, "m/84'/2'/0'/0/9")
            ))
            .await
            .unwrap_err()
            .to_string()
            .contains("No spendable inputs")
    );
    server.reset().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!([{"txid": "01".repeat(32), "vout": 0, "value": "0", "confirmations": 1}]),
        ))
        .mount(&server)
        .await;
    assert!(
        wallet
            .collect_litecoin_inputs(Chain::Litecoin, "w")
            .await
            .unwrap_err()
            .to_string()
            .contains("Invalid or duplicate input")
    );
}

#[tokio::test]
async fn litecoin_build_boundaries_reject_null_outpoints_before_storing() {
    let server = MockServer::start().await;
    let (wallet, _database, _) =
        service(Chain::Litecoin, server.uri(), "m/84'/2'/0'/0/0", None).await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{
            "txid": "00".repeat(32), "vout": u32::MAX, "value": "100000", "confirmations": 1,
        }])))
        .mount(&server)
        .await;
    assert!(
        wallet
            .build_send(request(
                Chain::Litecoin,
                address(Chain::Litecoin, "m/84'/2'/0'/0/9")
            ))
            .await
            .unwrap_err()
            .to_string()
            .contains("Invalid or duplicate input")
    );
    assert!(wallet.list_sends().await.unwrap().is_empty());
}

#[tokio::test]
async fn litecoin_build_boundaries_default_fee_covers_many_inputs_and_respects_explicit_fee() {
    for count in [1, 20] {
        let server = MockServer::start().await;
        let holder = address(Chain::Litecoin, "m/44'/2'/0'/0/0");
        let funding = Funding::new(Chain::Litecoin, &vec![(holder.clone(), 100_000); count]);
        Mock::given(any())
            .respond_with(move |r: &Request| {
                ResponseTemplate::new(200).set_body_json(funding.answer(r.url.path()).unwrap())
            })
            .mount(&server)
            .await;
        let (wallet, _database, _) =
            service(Chain::Litecoin, server.uri(), "m/44'/2'/0'/0/0", None).await;
        let mut req = request(Chain::Litecoin, address(Chain::Litecoin, "m/44'/2'/0'/0/9"));
        req.fee_rate_svb = None;
        let built = wallet.build_send(req.clone()).await.unwrap();
        let stored = wallet.load_send_artifact(built.id.clone()).await.unwrap();
        let PreparedPayload::Litecoin(prepared) = &stored.prepared else {
            panic!("not Litecoin")
        };
        assert_eq!(prepared.inputs.len(), count);
        assert!(prepared.fee >= 1_000);
        let signed = wallet
            .sign_send(built.id, built.review_digest, None, None)
            .await
            .unwrap();
        let tx: bitcoin::Transaction =
            bitcoin::consensus::deserialize(&hex::decode(signed.signed_payload.unwrap()).unwrap())
                .unwrap();
        let actual_fee = count as u64 * 100_000
            - tx.output
                .iter()
                .map(|output| output.value.to_sat())
                .sum::<u64>();
        assert_eq!(actual_fee, prepared.fee);
        assert!(actual_fee >= tx.vsize() as u64);
        if count > 1 {
            assert!(actual_fee > 1_000);
        }
        assert!(
            server
                .received_requests()
                .await
                .unwrap()
                .iter()
                .all(|request| {
                    let path = request.url.path();
                    path.starts_with("/api/v2/utxo/") || path.starts_with("/api/v2/tx/")
                })
        );
        req.fee_sat = Some(50);
        let explicit = wallet.build_send(req).await.unwrap();
        let explicit = wallet.load_send_artifact(explicit.id).await.unwrap();
        let PreparedPayload::Litecoin(prepared) = explicit.prepared else {
            panic!("not Litecoin")
        };
        assert_eq!(prepared.fee, 50);
    }
}

/// A Litecoin fee is held to the ceiling every UTXO network's rate is:
/// 10,000 per virtual byte, whether a rate or a whole fee states it.
#[tokio::test]
async fn a_litecoin_fee_above_the_rate_ceiling_is_refused() {
    let server = MockServer::start().await;
    let holder = address(Chain::Litecoin, "m/44'/2'/0'/0/0");
    let funding = Funding::new(Chain::Litecoin, &[(holder.clone(), 500_000_000)]);
    Mock::given(any())
        .respond_with(move |r: &Request| {
            ResponseTemplate::new(200).set_body_json(funding.answer(r.url.path()).unwrap())
        })
        .mount(&server)
        .await;
    let (wallet, _database, _) =
        service(Chain::Litecoin, server.uri(), "m/44'/2'/0'/0/0", None).await;
    let mut req = request(Chain::Litecoin, address(Chain::Litecoin, "m/44'/2'/0'/0/9"));
    req.fee_rate_svb = Some("10000".into());
    let built = wallet.build_send(req.clone()).await.unwrap();
    let stored = wallet.load_send_artifact(built.id).await.unwrap();
    let PreparedPayload::Litecoin(prepared) = &stored.prepared else {
        panic!("not Litecoin")
    };
    let at_ceiling = prepared.fee;

    req.fee_rate_svb = Some("10001".into());
    let error = wallet
        .build_send(req.clone())
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("Invalid fee rate"), "{error}");
    req.fee_rate_svb = None;
    req.fee_sat = Some(at_ceiling);
    wallet.build_send(req.clone()).await.unwrap();
    req.fee_sat = Some(at_ceiling + 1);
    let error = wallet.build_send(req).await.unwrap_err().to_string();
    assert!(error.contains("Invalid fee rate"), "{error}");
    assert_eq!(wallet.list_sends().await.unwrap().len(), 2);
}

#[tokio::test]
async fn litecoin_build_boundaries_recipient_dust_is_checked_before_provider_reads() {
    for (chain, coin) in [(Chain::Litecoin, 2), (Chain::LitecoinTestnet, 1)] {
        for (purpose, dust) in [(44, 5460), (49, 5400), (84, 2940)] {
            let server = MockServer::start().await;
            let (wallet, _database, _) =
                service(chain, server.uri(), &format!("m/84'/{coin}'/0'/0/0"), None).await;
            let mut req = request(
                chain,
                address(chain, &format!("m/{purpose}'/{coin}'/0'/0/9")),
            );
            req.amount_str = crate::amount::decimal::from_units(dust - 1, 8);
            assert!(
                wallet
                    .build_send(req.clone())
                    .await
                    .unwrap_err()
                    .to_string()
                    .contains("below the dust threshold")
            );
            assert!(server.received_requests().await.unwrap().is_empty());
            assert!(wallet.list_sends().await.unwrap().is_empty());
            Mock::given(any())
                .respond_with(ResponseTemplate::new(200).set_body_json(json!([{
                    "txid": "01".repeat(32), "vout": 0, "value": "100000", "confirmations": 1,
                }])))
                .mount(&server)
                .await;
            req.amount_str = crate::amount::decimal::from_units(dust, 8);
            assert!(wallet.build_send(req).await.is_ok());
        }
    }
}

/// An owned build pays exactly the fee the review previewed, on every
/// script type: the review's rate prices the same inputs and outputs.
#[tokio::test]
async fn an_owned_litecoin_build_pays_the_fee_its_preview_quoted() {
    for purpose in [44, 49, 84] {
        let chain = Chain::Litecoin;
        let root_path = format!("m/{purpose}'/2'/0'/0/0");
        let change_path = format!("m/{purpose}'/2'/0'/1/3");
        let funded = [
            (address(chain, &root_path), 100_000),
            (address(chain, &change_path), 200_000),
        ];
        let server = MockServer::start().await;
        let funding = Funding::new(chain, &funded);
        Mock::given(any())
            .respond_with(move |r: &Request| {
                let path = r.url.path();
                let body = if path.starts_with("/api/v2/estimatefee/") {
                    // Two litoshis a virtual byte.
                    json!({"result": "0.00002"})
                } else {
                    funding
                        .answer(path)
                        .unwrap_or_else(|| panic!("unexpected provider request {path}"))
                };
                ResponseTemplate::new(200).set_body_json(body)
            })
            .mount(&server)
            .await;
        let (wallet, _database, _) = service(chain, server.uri(), &root_path, None).await;
        wallet
            .register_owned_address(
                "w".into(),
                chain,
                address(chain, &change_path),
                Some(change_path.clone()),
                Some(crate::wallet_db::AddressBranch::Change),
                Some(3),
            )
            .await
            .unwrap();
        let mut state = wallet.app_state().await.wallets[0].clone();
        let mut coin = chain.native_holding_template();
        coin.amount = "0.003".into();
        state.holdings.push(coin);
        wallet.upsert_wallet(state).await.unwrap();
        let input = crate::service::send_review::SendReviewInput {
            wallet_id: "w".into(),
            holding_key: "litecoin:native".into(),
            amount: "0.0015".into(),
            destination: address(chain, &format!("m/{purpose}'/2'/0'/0/9")),
            overrides: None,
            memo: None,
            options: None,
        };
        let review = wallet.review_owned_send(input.clone()).await.unwrap();
        let quoted = review.preview.unwrap().estimated_network_fee;
        let built = wallet.build_owned_send(input).await.unwrap();
        let stored = wallet.load_send_artifact(built.id).await.unwrap();
        let PreparedPayload::Litecoin(prepared) = &stored.prepared else {
            panic!("not Litecoin")
        };
        assert_eq!(prepared.inputs.len(), 2, "{purpose}");
        assert_eq!(
            crate::amount::decimal::from_units(prepared.fee.into(), 8),
            quoted,
            "{purpose}"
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
}
