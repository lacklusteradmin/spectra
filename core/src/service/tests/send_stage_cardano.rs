//! A Cardano transaction lives a fixed span past the tip, is signed only
//! over the inputs it was reviewed with, and is broadcast only to a node on
//! its own network.
use super::*;
use crate::send::stages::SendStage;
use crate::service::send_stage_support::{Secret, Wallet, node, refusal};
use serde_json::{Value, json};
use std::sync::Mutex;
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path},
};

fn vector() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/cardano-emurgo-witness.json"
    ))
    .unwrap()
}

/// What the Koios node says: its network's magic, the tip's slot, and
/// whether the wallet's 1.17 ADA output has since gained a native asset.
struct Koios {
    magic: &'static str,
    tip: u64,
    changed: bool,
}

const MAINNET: &str = "764824073";
const SUBMITTED: &str = "/submittx";

async fn koios(live: Arc<Mutex<Koios>>) -> wiremock::MockServer {
    let server = node(move |path, body| {
        let live = live.lock().unwrap();
        let asset = json!({"policy_id": "a".repeat(56), "asset_name": "01", "quantity": "1"});
        Some(match path {
            "/epoch_params" => json!([{"epoch_no": 660, "min_fee_a": 44, "min_fee_b": 155381,
                "coins_per_utxo_size": "4310", "max_tx_size": 16384, "max_val_size": 5000}]),
            "/genesis" => json!([{"networkmagic": live.magic, "networkid": "Mainnet"}]),
            "/tip" => json!([{"abs_slot": live.tip}]),
            // The account has used no address but the wallet's own.
            "/account_addresses" => json!([]),
            "/address_utxos" => json!([
                {"address": body["_addresses"][0], "tx_hash": "11".repeat(32), "tx_index": 0,
                    "value": "2000000", "is_spent": false, "asset_list": [asset]},
                {"address": body["_addresses"][0], "tx_hash": "00".repeat(32), "tx_index": 0,
                    "value": "1170000", "is_spent": false,
                    "asset_list": if live.changed { json!([asset]) } else { json!([]) }},
            ]),
            other => panic!("unexpected Koios request {other}"),
        })
    })
    .await;
    // Koios accepts a submission with 202 and the transaction's id.
    Mock::given(method("POST"))
        .and(path(SUBMITTED))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!("ab".repeat(32))))
        .with_priority(1)
        .mount(&server)
        .await;
    server
}

async fn wallet(tip: u64) -> (Wallet, wiremock::MockServer, Arc<Mutex<Koios>>) {
    let live = Arc::new(Mutex::new(Koios {
        magic: MAINNET,
        tip,
        changed: false,
    }));
    let server = koios(live.clone()).await;
    let wallet = Wallet::import(
        Chain::Cardano,
        &server.uri(),
        Secret::Phrase(vector()["mnemonic"].as_str().unwrap()),
    )
    .await;
    (wallet, server, live)
}

fn recipient() -> String {
    vector()["address"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn a_cardano_transaction_lives_7200_slots_past_the_tip() {
    let (wallet, _server, _) = wallet(1_000).await;
    let built = wallet
        .build(wallet.request(&recipient(), "1"))
        .await
        .unwrap();
    let prepared = wallet.service.prepared_json(&built).await;
    assert_eq!(prepared["Cardano"]["ttl"], 8_200);
}

/// The review states the fee the transaction body carries, whatever the
/// quote it came with said.
#[tokio::test]
async fn a_cardano_review_states_the_fee_the_transaction_carries() {
    use crate::send::stages::{FeeBound, NetworkFee, SendArtifactReview};
    let (wallet, _server, _) = wallet(1_000).await;
    let mut request = wallet.request(&recipient(), "1");
    request.fee_amount = Some("0.000001".into());
    let quoted = SendArtifactReview {
        network_fee: Some(NetworkFee {
            amount: "0.000001".into(),
            bound: FeeBound::Estimate,
            value: None,
        }),
        total: Some("1.000001".into()),
        ..Default::default()
    };
    let built = wallet
        .service
        .build_send_with_review(request, Some(quoted))
        .await
        .unwrap();
    let prepared = wallet.service.prepared_json(&built).await;
    let fee = prepared["Cardano"]["fee"].as_u64().unwrap();
    assert!(fee > 150_000, "{fee}");
    assert_eq!(
        built.review.network_fee.map(|shown| shown.amount),
        Some(crate::amount::decimal::from_units(u128::from(fee), 6))
    );
}

/// A memo is sent as the transaction's CIP-20 message, the review showing
/// it as typed; one past 256 bytes is refused before anything is built.
#[tokio::test]
async fn a_cardano_memo_is_signed_as_a_cip20_message() {
    use crate::registry::PaymentMemoKind;
    use crate::send::payment_memo::PaymentMemo;
    let (wallet, _server, _) = wallet(0).await;
    let memo = |value: &str| {
        Some(PaymentMemo {
            kind: PaymentMemoKind::MemoText,
            value: value.into(),
        })
    };
    let mut request = wallet.request(&recipient(), "1");
    request.memo = memo("Invoice 1234");
    let built = wallet.build(request).await.unwrap();
    let prepared = wallet.service.prepared_json(&built).await;
    assert_eq!(prepared["Cardano"]["message"], json!(["Invoice 1234"]));
    let signed = wallet.sign(&built).await.unwrap();
    assert_eq!(signed.memo, memo("Invoice 1234"));
    // {674: {"msg": ["Invoice 1234"]}} closes the transaction.
    assert!(
        signed
            .signed_payload
            .as_deref()
            .unwrap()
            .ends_with("a11902a2a1636d7367816c496e766f6963652031323334"),
    );
    let mut long = wallet.request(&recipient(), "1");
    long.memo = memo(&"a".repeat(257));
    let error = refusal(wallet.build(long).await);
    assert!(error.contains("1 to 256 bytes"), "{error}");
}

/// An input spent, or holding something other than it did, since the
/// review is a different transaction.
#[tokio::test]
async fn a_cardano_input_changed_since_review_refuses_signing() {
    let (wallet, _server, live) = wallet(0).await;
    let built = wallet
        .build(wallet.request(&recipient(), "1"))
        .await
        .unwrap();
    live.lock().unwrap().changed = true;
    let error = refusal(wallet.sign(&built).await);
    assert!(error.contains("Cardano input changed"), "{error}");
    let stored = wallet.stored(&built).await;
    assert_eq!(stored.stage, SendStage::Prepared);
    assert!(stored.signed_payload.is_none());
}

#[tokio::test]
async fn a_signed_cardano_transaction_is_broadcast_only_to_a_node_on_its_network() {
    let (wallet, server, live) = wallet(0).await;
    let built = wallet
        .build(wallet.request(&recipient(), "1"))
        .await
        .unwrap();
    let signed = wallet.sign(&built).await.unwrap();
    let submissions = || async {
        server
            .received_requests()
            .await
            .unwrap()
            .into_iter()
            .filter(|request| request.url.path() == SUBMITTED)
            .map(|request| hex::encode(request.body))
            .collect::<Vec<_>>()
    };
    // Each broadcast as a process of its own, which asks the node its
    // network before it submits.
    live.lock().unwrap().magic = "1";
    wallet.service.network_checks.forget();
    let error = refusal(wallet.broadcast(&signed).await);
    assert!(error.contains("wrong network"), "{error}");
    assert!(submissions().await.is_empty());
    live.lock().unwrap().magic = MAINNET;
    wallet.service.network_checks.forget();
    wallet.broadcast(&signed).await.unwrap();
    assert_eq!(
        submissions().await,
        [signed.signed_payload.as_deref().unwrap()]
    );
}

/// A wallet spends from every address of its account it has used, each
/// input witnessed by its own address's key, and never reads an address
/// that only names its stake key.
#[tokio::test]
async fn a_cardano_wallet_spends_from_its_accounts_other_addresses() {
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/cardano-account.json")).unwrap();
    let phrase = vectors["phrase"].as_str().unwrap().to_string();
    let account = &vectors["accounts"][0];
    let at = |role: u64, index: u64| {
        account["addresses"]
            .as_array()
            .unwrap()
            .iter()
            .find(|address| address["role"] == role && address["index"] == index)
            .unwrap()["address"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (own, change) = (at(0, 0), at(1, 3));
    let stake = account["stake_address"].clone();
    let franken = vectors["franken"].clone();
    let asked = Arc::new(Mutex::new(Vec::<Value>::new()));
    let listed = asked.clone();
    let (own_row, change_row, used) = (
        own.clone(),
        change.clone(),
        json!([{
        "stake_address": stake, "addresses": [own, change, franken]}]),
    );
    let server = node(move |path, body| {
        Some(match path {
            "/epoch_params" => json!([{"epoch_no": 660, "min_fee_a": 44, "min_fee_b": 155381,
                "coins_per_utxo_size": "4310", "max_tx_size": 16384, "max_val_size": 5000}]),
            "/genesis" => json!([{"networkmagic": MAINNET, "networkid": "Mainnet"}]),
            "/tip" => json!([{"abs_slot": 0}]),
            "/account_addresses" => used.clone(),
            "/address_utxos" => {
                listed.lock().unwrap().push(body["_addresses"].clone());
                json!([
                    {"address": own_row, "tx_hash": "11".repeat(32), "tx_index": 0,
                        "value": "1170000", "is_spent": false, "asset_list": []},
                    {"address": change_row, "tx_hash": "22".repeat(32), "tx_index": 1,
                        "value": "3000000", "is_spent": false, "asset_list": []},
                ])
            }
            other => panic!("unexpected Koios request {other}"),
        })
    })
    .await;
    let wallet = Wallet::import(Chain::Cardano, &server.uri(), Secret::Phrase(&phrase)).await;
    assert_eq!(wallet.address, own);
    let built = wallet
        .build(wallet.request(&recipient(), "3.5"))
        .await
        .unwrap();
    let signed = wallet.sign(&built).await.unwrap();
    for addresses in asked.lock().unwrap().iter() {
        assert_eq!(*addresses, json!([own, change]));
    }
    // Both inputs spent, each address's key witnessing.
    let raw = hex::decode(signed.signed_payload.as_deref().unwrap()).unwrap();
    let transaction: ciborium::Value = ciborium::from_reader(raw.as_slice()).unwrap();
    let field = |value: &ciborium::Value, key: u64| {
        value
            .as_map()
            .unwrap()
            .iter()
            .find(|(k, _)| k.as_integer() == Some(key.into()))
            .map(|(_, v)| v.clone())
            .unwrap()
    };
    let untag = |value: ciborium::Value| match value {
        ciborium::Value::Tag(258, inner) => *inner,
        other => other,
    };
    let parts = transaction.as_array().unwrap();
    assert_eq!(untag(field(&parts[0], 0)).as_array().unwrap().len(), 2);
    let witnesses: Vec<Vec<u8>> = untag(field(&parts[1], 0))
        .as_array()
        .unwrap()
        .iter()
        .map(|witness| witness.as_array().unwrap()[0].as_bytes().unwrap().clone())
        .collect();
    let key_hash = |address: &str| {
        crate::derivation::cardano::decode_cardano_addr_bytes(address).unwrap()[1..29].to_vec()
    };
    let mut hashes: Vec<Vec<u8>> = witnesses
        .iter()
        .map(|key| {
            crate::derivation::cardano::verification_key_hash(key.as_slice().try_into().unwrap())
                .to_vec()
        })
        .collect();
    hashes.sort();
    let mut expected = [key_hash(&own), key_hash(&change)];
    expected.sort();
    assert_eq!(hashes, expected);
}
