//! An XRP Ledger account's signer list as a node shows it (`account_info`
//! with `signer_lists`, in both API versions, from `xrp-multisig.json`), and
//! each rule a session is held to before it is built, signed or submitted.

use super::*;
use crate::registry::PaymentMemoKind;
use crate::secrets::backends::InMemorySecretStore;
use crate::secrets::wallet::store_seed_phrase;
use crate::send::payment_memo::PaymentMemo;
use serde_json::Value;
use std::sync::Mutex;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

const DISABLE_MASTER: u64 = 0x0010_0000;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/xrp-multisig.json")).unwrap()
}

fn key(name: &str, field: &str) -> String {
    fixture()["keys"][name][field].as_str().unwrap().to_string()
}

fn recipient() -> String {
    fixture()["transactions"][0]["tx"]["Destination"]
        .as_str()
        .unwrap()
        .to_string()
}

/// What the loopback node holds: the account's flags, sequence and list
/// quorum, its balance in the validated ledger (the open ledger's stays the
/// fixture's), the open ledger and its fee, each signer's own flags, and
/// every method asked.
struct Ledger {
    v2: bool,
    flags: u64,
    sequence: u64,
    balance: u64,
    ledger: u64,
    fee: u64,
    quorum: u64,
    signer_flags: HashMap<String, u64>,
    recipient_absent: bool,
    methods: Vec<String>,
}

/// The fixture's `account_info` answer for the account, as the ledger now
/// holds it, its list where `v2` puts it.
fn account_info(live: &Ledger, validated: bool) -> Value {
    let version = if live.v2 {
        "account_info_v2"
    } else {
        "account_info_v1"
    };
    let mut result = fixture()["rpc"][version]["response"]["result"].clone();
    result["ledger_index"] = json!(live.ledger);
    result["account_data"]["Flags"] = json!(live.flags);
    result["account_data"]["Sequence"] = json!(live.sequence);
    if validated {
        result["account_data"]["Balance"] = json!(live.balance.to_string());
    }
    let list = if live.v2 {
        &mut result["signer_lists"][0]
    } else {
        &mut result["account_data"]["signer_lists"][0]
    };
    list["SignerQuorum"] = json!(live.quorum);
    result
}

async fn node(v2: bool) -> (MockServer, Arc<Mutex<Ledger>>) {
    let account = key("p0", "address");
    let live = Arc::new(Mutex::new(Ledger {
        v2,
        flags: DISABLE_MASTER,
        sequence: 9,
        balance: 25_000_000,
        ledger: 94_999_990,
        fee: 10,
        quorum: 2,
        signer_flags: HashMap::new(),
        recipient_absent: false,
        methods: Vec::new(),
    }));
    let state = live.clone();
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(move |request: &Request| {
            let body: Value = serde_json::from_slice(&request.body).unwrap();
            let mut live = state.lock().unwrap();
            let method = body["method"].as_str().unwrap().to_string();
            live.methods.push(method.clone());
            let params = &body["params"][0];
            let result = match method.as_str() {
                "server_info" => json!({"info": {"network_id": 0}}),
                "fee" => json!({"drops": {"open_ledger_fee": live.fee.to_string()}}),
                "server_state" => json!({"state": {"validated_ledger": {
                    "seq": live.ledger - 1, "reserve_base": 1_000_000, "reserve_inc": 200_000}}}),
                "account_info" if params["account"] == account.as_str() => {
                    account_info(&live, params["ledger_index"] == "validated")
                }
                "account_info"
                    if live.recipient_absent && params["account"] == recipient().as_str() =>
                {
                    json!({"error": "actNotFound", "status": "error"})
                }
                "account_info" => {
                    let address = params["account"].as_str().unwrap();
                    json!({"account_data": {"Account": address, "Balance": "30000000",
                        "Flags": live.signer_flags.get(address).copied().unwrap_or(0),
                        "OwnerCount": 0, "Sequence": 3},
                        "ledger_current_index": live.ledger})
                }
                other => {
                    json!({"status": "error", "error_message": format!("unexpected {other}")})
                }
            };
            ResponseTemplate::new(200).set_body_json(json!({ "result": result }))
        })
        .mount(&server)
        .await;
    (server, live)
}

async fn service(
    endpoint: String,
) -> (
    Arc<WalletService>,
    Arc<InMemorySecretStore>,
    crate::test_support::TempPath,
) {
    let service = WalletService::serving(vec![ChainEndpoints {
        capabilities: EndpointCapability::ALL.to_vec(),
        chain_id: Chain::Xrp,
        endpoints: vec![endpoint],
    }])
    .unwrap();
    let db = crate::test_support::temp_path("xrp-multisig.sqlite");
    service.opened(db.to_string_lossy().into()).await.unwrap();
    let secrets = Arc::new(InMemorySecretStore::new());
    service.set_secret_store(secrets.clone());
    (service, secrets, db)
}

/// A wallet holding fixture key `name`'s phrase, at its address.
async fn key_wallet(service: &WalletService, secrets: &InMemorySecretStore, name: &str) {
    let path = crate::derivation::path::default_path_from_catalog(Chain::Xrp).unwrap();
    let address = key(name, "address");
    let derived = crate::derivation::dispatch::derive_for_chain(
        Chain::Xrp,
        &key(name, "phrase"),
        &path,
        None,
        None,
        None,
        crate::derivation::types::Wants::ADDRESS,
    )
    .unwrap();
    assert_eq!(derived.address.as_deref(), Some(address.as_str()));
    service
        .upsert_wallet(WalletState::single_address(
            name,
            name,
            Chain::Xrp,
            address,
            Some(path),
            false,
        ))
        .await
        .unwrap();
    store_seed_phrase(
        secrets,
        name,
        &key(name, "phrase"),
        &Default::default(),
        None,
    )
    .unwrap();
}

/// The account (p0's key, its master disabled) and the list's p1 and p2.
async fn wallets(
    v2: bool,
) -> (
    Arc<WalletService>,
    MockServer,
    Arc<Mutex<Ledger>>,
    crate::test_support::TempPath,
) {
    let (server, live) = node(v2).await;
    let (service, secrets, database) = service(server.uri()).await;
    for name in ["p0", "p1", "p2"] {
        key_wallet(&service, &secrets, name).await;
    }
    (service, server, live, database)
}

fn spend() -> MultisigSpend {
    MultisigSpend {
        to_address: recipient(),
        amount: "1".into(),
        fee_rate: None,
        expires_in_secs: None,
        memo: Some(PaymentMemo {
            kind: PaymentMemoKind::DestinationTag,
            value: "7".into(),
        }),
    }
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
async fn the_signer_list_and_a_disabled_master_key_read_from_either_api_version() {
    for v2 in [false, true] {
        let (service, _server, _, _database) = wallets(v2).await;
        let account = service.multisig_account("p0".into()).await.unwrap();
        // The master key signs for nothing: only the list is a permission.
        let [listed] = account.permissions.as_slice() else {
            panic!("{account:?}");
        };
        assert_eq!(listed.name, "signer list");
        assert_eq!(listed.threshold, 2);
        assert_eq!(
            listed
                .signers
                .iter()
                .map(|signer| (signer.signer.as_str(), signer.weight))
                .collect::<Vec<_>>(),
            [
                (key("p1", "address").as_str(), 1),
                ("rN7n7otQDd6FczFgLdSqtcsAUxDkw6fzRH", 2),
                (key("p2", "address").as_str(), 1),
            ]
        );
        assert_eq!(account.signer_wallet_ids, ["p1", "p2"]);
        assert_eq!(account.warnings.len(), 1, "{v2}");
        assert!(
            account.warnings[0]
                .to_string()
                .contains("master key is disabled")
        );
    }
}

#[tokio::test]
async fn an_ordinary_send_is_refused_before_it_is_built_once_the_master_key_is_disabled() {
    let (service, _server, live, _database) = wallets(false).await;
    let refusal = service
        .build_send(crate::send::SendExecutionRequest {
            token_standard: None,
            chain_id: Chain::Xrp,
            wallet_id: "p0".into(),
            password: None,
            to_address: recipient(),
            amount_str: "1".into(),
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
            fee_priority: None,
        })
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("master key is disabled"), "{refusal}");
    assert!(service.list_sends().await.unwrap().is_empty());
    // An account whose master key still signs passes.
    live.lock().unwrap().flags = 0;
    service
        .validate_xrp_master_key(Chain::Xrp, &key("p0", "address"))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_session_fixes_its_sequence_fee_tag_and_last_ledger_when_built() {
    let (service, _server, _, _database) = wallets(false).await;
    let created = service.create_multisig("p0".into(), spend()).await.unwrap();
    assert_eq!(created.scheme, MultisigScheme::XrplSignerList);
    assert_eq!(created.sequence.as_deref(), Some("9"));
    // One base fee for the transaction and one for each of the list's three
    // signers.
    assert_eq!(created.fee, "40");
    // An hour of ledgers, about four seconds each.
    assert_eq!(created.expires_at_height, Some(94_999_990 + 900));
    let [output] = created.outputs.as_slice() else {
        panic!("{created:?}");
    };
    assert_eq!(output.address, recipient());
    assert_eq!(output.value, "1000000");
    assert_eq!(output.memo.as_deref(), Some("7"));
    assert_eq!((created.threshold, created.signed_weight), (2, 0));
    assert!(!created.complete);
    assert_eq!(
        service.multisig_sessions("p0".into()).await.unwrap(),
        [created]
    );
}

/// The ledger fails a payment that would create its destination with less
/// than the base reserve, and keeps the fee: such a session is not built,
/// and one that delivers the reserve is.
#[tokio::test]
async fn a_session_that_cannot_create_its_destination_is_refused() {
    let (service, _server, live, _database) = wallets(false).await;
    live.lock().unwrap().recipient_absent = true;
    let below = MultisigSpend {
        amount: "0.999999".into(),
        ..spend()
    };
    let error = service
        .create_multisig("p0".into(), below)
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("is not on the network yet"), "{error}");
    assert!(
        service
            .multisig_sessions("p0".into())
            .await
            .unwrap()
            .is_empty()
    );
    service.create_multisig("p0".into(), spend()).await.unwrap();
}

#[tokio::test]
async fn a_submission_short_of_the_quorum_or_counting_a_disabled_signer_is_refused() {
    let (service, _server, live, _database) = wallets(false).await;
    let created = service.create_multisig("p0".into(), spend()).await.unwrap();
    let by_p1 = sign(&service, &created, "p1").await.unwrap();
    assert_eq!(signed(&by_p1), [key("p1", "address")]);
    let refusal = service
        .submit_multisig(created.id.clone(), None, None)
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("do not yet meet"), "{refusal}");
    // A signer whose master key is disabled since it signed no longer counts.
    let complete = sign(&service, &by_p1, "p2").await.unwrap();
    assert!(complete.complete);
    live.lock()
        .unwrap()
        .signer_flags
        .insert(key("p1", "address"), DISABLE_MASTER);
    let refusal = service
        .submit_multisig(created.id.clone(), None, None)
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("disabled since it signed"), "{refusal}");
    assert!(!live.lock().unwrap().methods.iter().any(|m| m == "submit"));
    let stored = service.multisig_session(created.id).await.unwrap();
    assert_eq!(stored.submitted_txid, None);
}

#[tokio::test]
async fn a_signer_whose_own_master_key_is_disabled_cannot_sign() {
    let (service, _server, live, _database) = wallets(false).await;
    let created = service.create_multisig("p0".into(), spend()).await.unwrap();
    live.lock()
        .unwrap()
        .signer_flags
        .insert(key("p2", "address"), DISABLE_MASTER);
    let refusal = sign(&service, &created, "p2")
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("cannot sign as a signer"), "{refusal}");
    let stored = service.multisig_session(created.id).await.unwrap();
    assert!(signed(&stored).is_empty());
}

#[tokio::test]
async fn a_session_is_refused_once_its_list_sequence_or_last_ledger_moved_on() {
    let (service, _server, live, _database) = wallets(false).await;
    let created = service.create_multisig("p0".into(), spend()).await.unwrap();
    type Change = fn(&mut Ledger);
    let changes: [(Change, Change, &str); 3] = [
        (|l| l.quorum = 1, |l| l.quorum = 2, "signer list changed"),
        (|l| l.sequence = 10, |l| l.sequence = 9, "sequence moved on"),
        (
            |l| l.ledger += 1_000,
            |l| l.ledger -= 1_000,
            "last ledger has passed",
        ),
    ];
    for (change, restore, expected) in changes {
        change(&mut live.lock().unwrap());
        let refusal = sign(&service, &created, "p1")
            .await
            .unwrap_err()
            .to_string();
        assert!(refusal.contains(expected), "{refusal}");
        restore(&mut live.lock().unwrap());
    }
    let stored = service.multisig_session(created.id).await.unwrap();
    assert!(signed(&stored).is_empty());
    // Restored, the same session signs.
    sign(&service, &stored, "p1").await.unwrap();
}

/// rippled charges a multi-signed transaction the open ledger's fee once
/// and once more for each signature it carries; a session pays for its
/// whole list, and that total is held to the ceiling a single payment's fee
/// is (before, a per-signature fee under the ceiling was multiplied past it
/// unchecked).
#[tokio::test]
async fn a_session_whose_whole_fee_passes_the_ceiling_is_not_built() {
    let (service, _server, live, _database) = wallets(false).await;
    // The transaction and the list's three signers: four fees, each one
    // under the ceiling.
    live.lock().unwrap().fee = 500_001;
    let refusal = service
        .create_multisig("p0".into(), spend())
        .await
        .unwrap_err()
        .to_string();
    assert!(
        refusal.contains("2000004 drops, above the 2000000 drops"),
        "{refusal}"
    );
    assert!(
        service
            .multisig_sessions("p0".into())
            .await
            .unwrap()
            .is_empty()
    );
    live.lock().unwrap().fee = 500_000;
    let created = service.create_multisig("p0".into(), spend()).await.unwrap();
    assert_eq!(created.fee, "2000000");
}

/// A session pays from the balance and the reserve of one read of the
/// validated ledger (before, the balance came from the open-ledger read of
/// the account's policy, so a balance the validated ledger did not hold
/// could fund it).
#[tokio::test]
async fn a_session_is_funded_from_one_read_of_the_validated_ledger() {
    let (service, _server, live, _database) = wallets(false).await;
    // 1 XRP and its 40-drop fee above the 1.2 XRP reserve (the base and
    // one owned object) is enough; a drop less is not, though the open
    // ledger shows 25 XRP.
    live.lock().unwrap().balance = 2_200_039;
    let refusal = service
        .create_multisig("p0".into(), spend())
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("Insufficient funds"), "{refusal}");
    assert!(
        service
            .multisig_sessions("p0".into())
            .await
            .unwrap()
            .is_empty()
    );
    live.lock().unwrap().balance = 2_200_040;
    service.create_multisig("p0".into(), spend()).await.unwrap();
}

/// The account's funds and the destination are read again before each
/// signature and the submission, as an ordinary send's are before it is
/// signed (before, only when the session was built): a payment the ledger
/// would fail while charging its fee is neither signed nor submitted.
#[tokio::test]
async fn funds_and_the_destination_are_read_again_before_each_signature_and_the_submission() {
    let (service, _server, live, _database) = wallets(false).await;
    let created = service.create_multisig("p0".into(), spend()).await.unwrap();
    live.lock().unwrap().balance = 2_200_039;
    let refusal = sign(&service, &created, "p1")
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("Insufficient funds"), "{refusal}");
    live.lock().unwrap().balance = 2_200_040;
    let by_p1 = sign(&service, &created, "p1").await.unwrap();
    let complete = sign(&service, &by_p1, "p2").await.unwrap();
    assert!(complete.complete);
    live.lock().unwrap().balance = 2_200_039;
    let refusal = service
        .submit_multisig(created.id.clone(), None, None)
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("Insufficient funds"), "{refusal}");
    assert!(!live.lock().unwrap().methods.iter().any(|m| m == "submit"));
    // A payment below the base reserve, whose destination was deleted
    // since the session was built, would not create it.
    live.lock().unwrap().balance = 25_000_000;
    let small = service
        .create_multisig(
            "p0".into(),
            MultisigSpend {
                amount: "0.5".into(),
                ..spend()
            },
        )
        .await
        .unwrap();
    live.lock().unwrap().recipient_absent = true;
    let refusal = sign(&service, &small, "p1").await.unwrap_err().to_string();
    assert!(refusal.contains("is not on the network yet"), "{refusal}");
    assert!(signed(&service.multisig_session(small.id).await.unwrap()).is_empty());
}

/// A blob another signer wrote is held to what a session built here is:
/// its fee to the ceiling and its payment to the funds the ledger holds
/// now, before it is stored, signed or submitted (before, neither was
/// checked).
#[tokio::test]
async fn an_imported_payment_is_held_to_the_fee_ceiling_and_the_funds() {
    let (service, _server, live, _database) = wallets(false).await;
    let created = service.create_multisig("p0".into(), spend()).await.unwrap();
    let (mut payment, _) = xrp::decode(&hex::decode(&created.data).unwrap()).unwrap();
    payment.fee_drops = MAX_FEE_DROPS + 1;
    let inflated = hex::encode_upper(payment.blob(&[]).unwrap());
    let refusal = service
        .import_multisig("p0".into(), inflated.clone())
        .await
        .unwrap_err()
        .to_string();
    assert!(
        refusal.contains("2000001 drops, above the 2000000 drops"),
        "{refusal}"
    );
    // Stored as it is, it is neither signed nor submitted.
    let mut stored = service.multisig_load(&created.id).await.unwrap();
    let SessionBody::Xrp(session) = &mut stored.body else {
        panic!("not an XRP session");
    };
    session.blob = inflated;
    service.multisig_save(&stored).await.unwrap();
    let inflated = service.multisig_session(created.id.clone()).await.unwrap();
    let refusal = sign(&service, &inflated, "p1")
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("above the 2000000 drops"), "{refusal}");
    let refusal = service
        .submit_multisig(created.id.clone(), None, None)
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("above the 2000000 drops"), "{refusal}");
    // A payment the balance no longer covers is not imported.
    service.discard_multisig(created.id).await.unwrap();
    live.lock().unwrap().balance = 2_200_039;
    let refusal = service
        .import_multisig("p0".into(), created.data)
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("Insufficient funds"), "{refusal}");
    assert!(
        service
            .multisig_sessions("p0".into())
            .await
            .unwrap()
            .is_empty()
    );
}
