//! A Cardano native script watched at its address (`cardano-multisig.json`,
//! CSL's 2-of-3): the transfer a session builds from its outputs, the
//! wallets that may witness it, the outputs and slot read again before a
//! witness and a submission, and the native assets no session moves; and
//! scripts of its cosigners' keys with time bounds, which a session meets
//! branch by branch.

use super::*;
use crate::secrets::backends::InMemorySecretStore;
use crate::secrets::wallet::{store_private_key, store_seed_phrase};
use crate::store::state::WalletSigning;
use serde_json::Value;
use std::sync::Mutex;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

const OUTSIDER: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
const INPUT: u64 = 10_000_000;

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/cardano-multisig.json"
    ))
    .unwrap()
}

fn script_address() -> String {
    fixture()["scripts"]["s1"]["addresses"]["cardano"]["address"]
        .as_str()
        .unwrap()
        .to_string()
}

fn recipient() -> String {
    fixture()["recipient"]["address"]
        .as_str()
        .unwrap()
        .to_string()
}

fn key_hash(index: usize) -> String {
    fixture()["cosigners"][index]["key_hash"]
        .as_str()
        .unwrap()
        .to_string()
}

/// What the loopback Koios holds: the tip's slot, whether the script's one
/// output is unspent and whether it holds a token, and every path asked.
struct Koios {
    slot: u64,
    unspent: bool,
    token: bool,
    paths: Vec<String>,
}

/// The token the script's output holds when `Koios::token` says so.
const POLICY: &str = "abababababababababababababababababababababababababababab";

async fn koios() -> (MockServer, Arc<Mutex<Koios>>) {
    koios_at(script_address()).await
}

/// The loopback Koios of the script at `address`.
async fn koios_at(address: String) -> (MockServer, Arc<Mutex<Koios>>) {
    let live = Arc::new(Mutex::new(Koios {
        slot: 1_000,
        unspent: true,
        token: false,
        paths: Vec::new(),
    }));
    let state = live.clone();
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(move |request: &Request| {
            let mut live = state.lock().unwrap();
            let path = request.url.path().to_string();
            live.paths.push(path.clone());
            let body = match path.as_str() {
                "/genesis" => json!([{"networkmagic": "764824073", "networkid": "Mainnet"}]),
                "/tip" => json!([{"abs_slot": live.slot}]),
                "/epoch_params" => json!([{"epoch_no": 660, "min_fee_a": 44, "min_fee_b": 155381,
                    "coins_per_utxo_size": "4310", "max_tx_size": 16384, "max_val_size": 5000}]),
                "/address_utxos" => {
                    let query: Value = serde_json::from_slice(&request.body).unwrap();
                    assert_eq!(query["_addresses"], json!([address]));
                    let assets = if live.token {
                        json!([{"policy_id": POLICY, "asset_name": "746f6b656e", "quantity": "5"}])
                    } else {
                        json!([])
                    };
                    let utxos = if live.unspent {
                        vec![
                            json!({"address": address, "tx_hash": "aa".repeat(32), "tx_index": 0,
                            "value": INPUT.to_string(), "is_spent": false, "asset_list": assets}),
                        ]
                    } else {
                        Vec::new()
                    };
                    json!(utxos)
                }
                other => panic!("unexpected {other}"),
            };
            ResponseTemplate::new(200).set_body_json(body)
        })
        .mount(&server)
        .await;
    (server, live)
}

/// The watched script; the wallets of its cosigners 0 and 2; a phrase
/// holding none of its keys; and a wallet holding cosigner 0's key alone.
async fn wallets(endpoint: String) -> (Arc<WalletService>, crate::test_support::TempPath) {
    wallets_of(endpoint, &fixture()["scripts"]["s1"]["json"]).await
}

/// As `wallets`, the account watching `policy`.
async fn wallets_of(
    endpoint: String,
    policy: &Value,
) -> (Arc<WalletService>, crate::test_support::TempPath) {
    let service = WalletService::serving(vec![ChainEndpoints {
        capabilities: EndpointCapability::ALL.to_vec(),
        chain_id: Chain::Cardano,
        endpoints: vec![endpoint],
    }])
    .unwrap();
    let db = crate::test_support::temp_path("cardano-multisig.sqlite");
    service.opened(db.to_string_lossy().into()).await.unwrap();
    let secrets = Arc::new(InMemorySecretStore::new());
    service.set_secret_store(secrets.clone());
    let fixture = fixture();
    let mut vault = WalletState::single_address(
        "vault",
        "Vault",
        Chain::Cardano,
        NativeScript::parse(&policy.to_string())
            .unwrap()
            .address(Chain::Cardano)
            .unwrap(),
        None,
        true,
    );
    vault.multisig_policy = Some(policy.to_string());
    let mut wallets = vec![vault];
    let path = crate::derivation::path::default_path_from_catalog(Chain::Cardano).unwrap();
    for (id, phrase) in [
        (
            "cosigner0",
            fixture["cosigners"][0]["phrase"].as_str().unwrap(),
        ),
        (
            "cosigner2",
            fixture["cosigners"][2]["phrase"].as_str().unwrap(),
        ),
        ("outsider", OUTSIDER),
    ] {
        let address = crate::derivation::dispatch::derive_for_chain(
            Chain::Cardano,
            phrase,
            &path,
            None,
            None,
            None,
            crate::derivation::types::Wants::ADDRESS,
        )
        .unwrap()
        .address
        .unwrap();
        wallets.push(WalletState::single_address(
            id,
            id,
            Chain::Cardano,
            address,
            Some(path.clone()),
            false,
        ));
        store_seed_phrase(&*secrets, id, phrase, &Default::default(), None).unwrap();
    }
    let mut key_only = wallets[1].clone();
    key_only.id = "key-only".into();
    key_only.signing = WalletSigning::PrivateKey {
        password_protected: false,
    };
    store_private_key(
        &*secrets,
        "key-only",
        fixture["cosigners"][0]["private_key"].as_str().unwrap(),
        None,
    )
    .unwrap();
    wallets.push(key_only);
    for wallet in wallets {
        service.upsert_wallet(wallet).await.unwrap();
    }
    (service, db)
}

async fn create(service: &WalletService) -> MultisigSession {
    try_create(service).await.unwrap()
}

async fn try_create(service: &WalletService) -> Result<MultisigSession, SpectraBridgeError> {
    service
        .create_multisig(
            "vault".into(),
            MultisigSpend {
                to_address: recipient(),
                amount: "2".into(),
                fee_rate: None,
                expires_in_secs: None,
                memo: None,
            },
        )
        .await
}

/// A script naming cosigner `index`'s key.
fn key(index: usize) -> Value {
    json!({"type": "sig", "keyHash": key_hash(index)})
}

/// The account watching `policy` among the wallets `wallets` adds, and the
/// loopback Koios of its address.
async fn account_of(
    policy: &Value,
) -> (
    Arc<WalletService>,
    crate::test_support::TempPath,
    MockServer,
    Arc<Mutex<Koios>>,
) {
    let address = NativeScript::parse(&policy.to_string())
        .unwrap()
        .address(Chain::Cardano)
        .unwrap();
    let (server, live) = koios_at(address).await;
    let (service, database) = wallets_of(server.uri(), policy).await;
    (service, database, server, live)
}

async fn sign(
    service: &WalletService,
    session: &MultisigSession,
    signer: &str,
) -> Result<MultisigSession, SpectraBridgeError> {
    service
        .sign_multisig(
            session.id.clone(),
            session.review_digest.clone(),
            Some(signer.into()),
            None,
        )
        .await
}

fn signed(session: &MultisigSession) -> Vec<String> {
    session
        .signers
        .iter()
        .filter(|signer| signer.signed)
        .map(|signer| signer.signer.clone())
        .collect()
}

#[tokio::test]
async fn a_session_pays_from_the_scripts_outputs_until_its_last_slot() {
    let (server, _) = koios().await;
    let (service, _database) = wallets(server.uri()).await;
    let created = create(&service).await;
    assert_eq!(created.scheme, MultisigScheme::CardanoNativeScript);
    assert_eq!(created.threshold, 2);
    let [input] = created.inputs.as_slice() else {
        panic!("{created:?}");
    };
    assert_eq!(
        (
            input.outpoint.as_str(),
            input.address.as_str(),
            input.value.as_str()
        ),
        (
            format!("{}#0", "aa".repeat(32)).as_str(),
            script_address().as_str(),
            "10000000"
        )
    );
    let [payment, change] = created.outputs.as_slice() else {
        panic!("{created:?}");
    };
    assert_eq!(
        (
            payment.address.clone(),
            payment.value.as_str(),
            payment.is_change
        ),
        (recipient(), "2000000", false)
    );
    // What is not paid comes back to the script, less the fee.
    assert_eq!(change.address, script_address());
    assert!(change.is_change);
    let fee: u64 = created.fee.parse().unwrap();
    assert!(fee > 0);
    assert_eq!(
        change.value.parse::<u64>().unwrap() + fee,
        INPUT - 2_000_000
    );
    // As long as an ordinary send allows, from the tip.
    assert_eq!(created.expires_at_height, Some(1_000 + 7_200));
    assert!(!created.complete);
}

#[tokio::test]
async fn only_a_phrase_holding_one_of_the_scripts_keys_witnesses() {
    let (server, _) = koios().await;
    let (service, _database) = wallets(server.uri()).await;
    let created = create(&service).await;
    for (signer, expected) in [
        ("outsider", "holds none of the script's keys"),
        ("key-only", "holds no phrase"),
    ] {
        let refusal = sign(&service, &created, signer)
            .await
            .unwrap_err()
            .to_string();
        assert!(refusal.contains(expected), "{refusal}");
    }
    let stored = service.multisig_session(created.id.clone()).await.unwrap();
    assert!(signed(&stored).is_empty());
    let by_cosigner = sign(&service, &created, "cosigner0").await.unwrap();
    assert_eq!(signed(&by_cosigner), [key_hash(0)]);
}

/// A session moves ADA alone: the script's output holding a token is not
/// spent, a transaction that spends it or pays the token is not imported,
/// and a stored one that pays it is neither reviewed nor witnessed.
#[tokio::test]
async fn a_session_never_moves_a_native_asset() {
    let (server, live) = koios().await;
    let (service, _database) = wallets(server.uri()).await;
    let fixture = fixture();
    let s1 = NativeScript::parse(&fixture["scripts"]["s1"]["json"].to_string()).unwrap();
    // CSL's spend of the script's output, ADA alone.
    let raw = hex::decode(
        fixture["transactions"][0]["signed"][0]["transaction"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let input = crate::send::cardano::CardanoInput {
        address: script_address(),
        path: None,
        tx_hash: "aa".repeat(32),
        tx_index: 0,
        lovelace: INPUT,
        assets: Vec::new(),
    };
    let token = crate::send::cardano::CardanoAssetAmount {
        asset: format!("{POLICY}.746f6b656e"),
        quantity: 5,
    };
    let mut paying = cardano::decode(&raw, &s1)
        .unwrap()
        .prepared(&s1, &[input], &raw)
        .unwrap();
    paying.inputs[0].assets = vec![token.clone()];
    paying.outputs[0].assets = vec![token];
    live.lock().unwrap().token = true;
    let refusal = service
        .create_multisig(
            "vault".into(),
            MultisigSpend {
                to_address: recipient(),
                amount: "2".into(),
                fee_rate: None,
                expires_in_secs: None,
                memo: None,
            },
        )
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("Insufficient funds"), "{refusal}");
    for transaction in [&raw, &paying.encode_signed(&[]).unwrap()] {
        let refusal = service
            .import_multisig("vault".into(), hex::encode(transaction))
            .await
            .unwrap_err()
            .to_string();
        assert!(refusal.contains("moves native assets"), "{refusal}");
    }
    assert!(
        service
            .multisig_sessions("vault".into())
            .await
            .unwrap()
            .is_empty()
    );
    live.lock().unwrap().token = false;
    service
        .import_multisig("vault".into(), hex::encode(&raw))
        .await
        .unwrap();
    let stored = StoredSession::new(
        &service.stored_wallet("vault").await.unwrap(),
        SessionBody::Cardano(CardanoSession {
            transaction: paying,
            witnesses: Vec::new(),
        }),
    );
    service.multisig_save(&stored).await.unwrap();
    for refusal in [
        service
            .multisig_session(stored.id.clone())
            .await
            .unwrap_err(),
        service
            .sign_multisig(
                stored.id.clone(),
                String::new(),
                Some("cosigner0".into()),
                None,
            )
            .await
            .unwrap_err(),
    ] {
        let refusal = refusal.to_string();
        assert!(refusal.contains("moves native assets"), "{refusal}");
    }
}

/// `any[all[sig 0, before 900], sig 2]` in slot 1,000: cosigner 0's branch
/// has expired and cosigner 2's has no bound, so the account is not locked
/// and a session waits for cosigner 2 alone, as long as an ordinary send.
#[tokio::test]
async fn an_expired_branch_leaves_the_others_to_spend() {
    let policy = json!({"type": "any", "scripts": [
        {"type": "all", "scripts": [key(0), {"type": "before", "slot": 900}]},
        key(2),
    ]});
    let (service, _database, _server, _) = account_of(&policy).await;
    let account = service.multisig_account("vault".into()).await.unwrap();
    assert!(account.warnings.is_empty(), "{:?}", account.warnings);
    let created = create(&service).await;
    assert_eq!(
        (created.threshold, created.expires_at_height),
        (1, Some(1_000 + 7_200))
    );
    let by_expired = sign(&service, &created, "cosigner0").await.unwrap();
    assert!(!by_expired.complete);
    let by_open = sign(&service, &created, "cosigner2").await.unwrap();
    assert!(by_open.complete);
}

/// `atLeast 2 of [sig 0, sig 2, after 5,000]`: before slot 5,000 a session
/// takes no start and waits for both keys; from it, for either.
#[tokio::test]
async fn a_start_not_yet_reached_asks_for_both_keys_instead() {
    let policy = json!({"type": "atLeast", "required": 2, "scripts": [
        key(0), key(2), {"type": "after", "slot": 5_000},
    ]});
    let (service, _database, _server, live) = account_of(&policy).await;
    let account = service.multisig_account("vault".into()).await.unwrap();
    assert!(account.warnings.is_empty(), "{:?}", account.warnings);
    let early = create(&service).await;
    assert_eq!(early.threshold, 2);
    assert!(!sign(&service, &early, "cosigner0").await.unwrap().complete);
    assert!(sign(&service, &early, "cosigner2").await.unwrap().complete);
    live.lock().unwrap().slot = 6_000;
    let late = create(&service).await;
    assert_eq!(late.threshold, 1);
    assert!(sign(&service, &late, "cosigner0").await.unwrap().complete);
}

/// `any[all[sig 0, before 500], all[sig 2, before 900]]` is locked for good
/// from slot 900, which the account names; until then cosigner 2's branch
/// spends, until 900.
#[tokio::test]
async fn a_script_whose_every_branch_has_expired_is_locked_for_good() {
    let policy = json!({"type": "any", "scripts": [
        {"type": "all", "scripts": [key(0), {"type": "before", "slot": 500}]},
        {"type": "all", "scripts": [key(2), {"type": "before", "slot": 900}]},
    ]});
    let (service, _database, _server, live) = account_of(&policy).await;
    let account = service.multisig_account("vault".into()).await.unwrap();
    let warnings: Vec<String> = account.warnings.iter().map(|w| w.to_string()).collect();
    assert_eq!(
        warnings,
        ["The script spends only before slot 900; after it the funds are locked for good."]
    );
    let refusal = try_create(&service).await.unwrap_err().to_string();
    assert!(refusal.contains("can no longer be spent"), "{refusal}");
    live.lock().unwrap().slot = 600;
    let created = create(&service).await;
    assert_eq!(
        (created.threshold, created.expires_at_height),
        (1, Some(900))
    );
}

/// `any[all[sig 0, before 500], all[sig 2, after 5,000]]`: spent before
/// slot 500 and from 5,000; between them refused, naming 5,000.
#[tokio::test]
async fn between_its_branches_a_script_names_the_slot_it_opens_again() {
    let policy = json!({"type": "any", "scripts": [
        {"type": "all", "scripts": [key(0), {"type": "before", "slot": 500}]},
        {"type": "all", "scripts": [key(2), {"type": "after", "slot": 5_000}]},
    ]});
    let (service, _database, _server, live) = account_of(&policy).await;
    let refusal = try_create(&service).await.unwrap_err().to_string();
    assert_eq!(refusal, "The script spends only from slot 5000 on.");
    live.lock().unwrap().slot = 300;
    let early = create(&service).await;
    assert_eq!(early.expires_at_height, Some(500));
    assert!(sign(&service, &early, "cosigner0").await.unwrap().complete);
    live.lock().unwrap().slot = 6_000;
    let late = create(&service).await;
    assert_eq!(late.expires_at_height, Some(6_000 + 7_200));
    assert!(!sign(&service, &late, "cosigner0").await.unwrap().complete);
    assert!(sign(&service, &late, "cosigner2").await.unwrap().complete);
}

/// A transaction from another cosigner whose validity no signatures can
/// satisfy the script in is refused: here one valid past the slot its one
/// branch expires.
#[tokio::test]
async fn a_transaction_no_signatures_can_complete_is_refused() {
    let policy = json!({"type": "all", "scripts": [key(0), {"type": "before", "slot": 1_500}]});
    let (service, _database, _server, _) = account_of(&policy).await;
    let created = create(&service).await;
    assert_eq!(created.expires_at_height, Some(1_500));
    let SessionBody::Cardano(session) = service.multisig_load(&created.id).await.unwrap().body
    else {
        panic!("not a Cardano session");
    };
    let mut longer = session.transaction;
    longer.ttl = 8_200;
    let data = hex::encode(longer.encode_signed(&[]).unwrap());
    let refusal = service
        .import_multisig("vault".into(), data)
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(
        refusal,
        "No signatures satisfy the script within this transaction's validity."
    );
}

#[tokio::test]
async fn a_spent_input_or_a_passed_last_slot_stops_a_witness_and_a_submission() {
    let (server, live) = koios().await;
    let (service, _database) = wallets(server.uri()).await;
    let created = create(&service).await;
    type Change = fn(&mut Koios);
    let changes: [(Change, Change, &str); 2] = [
        (
            |k| k.unspent = false,
            |k| k.unspent = true,
            "spent or changed",
        ),
        (
            |k| k.slot = 1_000 + 7_200,
            |k| k.slot = 1_000,
            "last slot has passed",
        ),
    ];
    for (change, restore, expected) in changes {
        change(&mut live.lock().unwrap());
        let refusal = sign(&service, &created, "cosigner0")
            .await
            .unwrap_err()
            .to_string();
        assert!(refusal.contains(expected), "{refusal}");
        restore(&mut live.lock().unwrap());
    }
    assert!(signed(&service.multisig_session(created.id.clone()).await.unwrap()).is_empty());
    sign(&service, &created, "cosigner0").await.unwrap();
    let complete = sign(&service, &created, "cosigner2").await.unwrap();
    assert!(complete.complete);
    for (change, restore, expected) in changes {
        change(&mut live.lock().unwrap());
        let refusal = service
            .submit_multisig(created.id.clone(), None, None)
            .await
            .unwrap_err()
            .to_string();
        assert!(refusal.contains(expected), "{refusal}");
        restore(&mut live.lock().unwrap());
    }
    assert!(!live.lock().unwrap().paths.iter().any(|p| p == "/submittx"));
    let stored = service.multisig_session(created.id).await.unwrap();
    assert_eq!(stored.submitted_txid, None);
}
