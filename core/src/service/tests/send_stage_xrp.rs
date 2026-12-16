//! An XRP payment the ledger would reject, keeping its fee, is refused
//! before it is built and again before it is signed: one that creates its
//! destination with less than the base reserve, and one that leaves the
//! sender less than its reserve. The preview's spendable balance and maximum
//! keep that reserve, read from the validated ledger.
use super::*;
use crate::api::xrpl_json_rpc::{XrpPaymentState, XrpReserveState};
use crate::send::stages::SendStage;
use crate::service::send_stage_support::{Secret, Wallet, node, refusal};
use serde_json::{Value, json};
use std::sync::Mutex;

/// The base reserve and the owner reserve the mock ledger charges, in drops.
const BASE_RESERVE: u64 = 1_000_000;
const OWNER_RESERVE: u64 = 200_000;
/// The open ledger's fee, in drops.
const FEE: u64 = 12;

/// What the mock ledger holds, which a test changes between stages.
struct Ledger {
    balance: u64,
    owner_count: u64,
    destination_exists: bool,
}

fn vectors() -> Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/payment-memos.json")).unwrap()
}

fn destination() -> String {
    vectors()["xrpl"]["payments"][0]["transaction"]["Destination"]
        .as_str()
        .unwrap()
        .to_string()
}

/// An XRPL node on mainnet holding the sender as `ledger` says, and the
/// destination while it exists.
async fn xrpl(ledger: Arc<Mutex<Ledger>>) -> wiremock::MockServer {
    let destination = destination();
    node(move |_, body| {
        let ledger = ledger.lock().unwrap();
        let account = body["params"][0]["account"].as_str().unwrap_or_default();
        let result = match body["method"].as_str().unwrap() {
            "server_info" => json!({"info": {"network_id": 0}}),
            "fee" => json!({"drops": {"open_ledger_fee": FEE.to_string()}}),
            "server_state" => json!({"state": {"validated_ledger": {"seq": 1_000,
                "reserve_base": BASE_RESERVE, "reserve_inc": OWNER_RESERVE}}}),
            "account_info" if account == destination => {
                if ledger.destination_exists {
                    json!({"account_data":
                        {"Balance": "50000000", "Sequence": 5, "OwnerCount": 0, "Flags": 0}})
                } else {
                    json!({"error": "actNotFound", "status": "error"})
                }
            }
            "account_info" => json!({"account_data": {"Balance": ledger.balance.to_string(),
                "Sequence": 7, "OwnerCount": ledger.owner_count, "Flags": 0},
                "ledger_current_index": 1_001}),
            other => panic!("unexpected XRPL request {other}"),
        };
        Some(json!({"result": result}))
    })
    .await
}

async fn sender(ledger: Ledger) -> (Wallet, wiremock::MockServer, Arc<Mutex<Ledger>>) {
    let ledger = Arc::new(Mutex::new(ledger));
    let server = xrpl(ledger.clone()).await;
    let wallet = Wallet::import(
        Chain::Xrp,
        &server.uri(),
        Secret::Key(vectors()["xrpl"]["key"].as_str().unwrap()),
    )
    .await;
    (wallet, server, ledger)
}

/// 25 XRP and three owned objects: a reserve of 1.6 XRP, so 23.4 XRP
/// spendable.
fn funded(destination_exists: bool) -> Ledger {
    Ledger {
        balance: 25_000_000,
        owner_count: 3,
        destination_exists,
    }
}

#[tokio::test]
async fn a_payment_that_cannot_create_its_destination_is_refused_before_building() {
    let (wallet, _server, _) = sender(funded(false)).await;
    let error = refusal(
        wallet
            .build(wallet.request(&destination(), "0.999999"))
            .await,
    );
    assert_eq!(
        error,
        format!(
            "{} is not on the network yet: a payment of at least 1 XRP creates it.",
            destination()
        )
    );
    assert!(wallet.built_nothing().await);
    // The base reserve itself creates it.
    wallet
        .build(wallet.request(&destination(), "1"))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_payment_into_the_senders_reserve_is_refused_before_building() {
    let (wallet, _server, _) = sender(funded(true)).await;
    let error = refusal(
        wallet
            .build(wallet.request(&destination(), "23.399989"))
            .await,
    );
    assert!(error.contains("Insufficient funds"), "{error}");
    assert!(wallet.built_nothing().await);
    // All that is above the reserve, less the fee.
    wallet
        .build(wallet.request(&destination(), "23.399988"))
        .await
        .unwrap();
}

/// What the ledger says when the payment is signed is what counts: an
/// object owned since the review, or a destination deleted, refuses it.
#[tokio::test]
async fn a_payment_the_ledger_no_longer_admits_is_refused_before_signing() {
    let cases: [(fn(&mut Ledger), &str, &str); 2] = [
        (
            |ledger| ledger.owner_count += 1,
            "23.2",
            "Insufficient funds",
        ),
        (
            |ledger| ledger.destination_exists = false,
            "0.5",
            "is not on the network yet",
        ),
    ];
    for (change, amount, refused) in cases {
        let (wallet, _server, ledger) = sender(funded(true)).await;
        let built = wallet
            .build(wallet.request(&destination(), amount))
            .await
            .unwrap();
        change(&mut ledger.lock().unwrap());
        let error = refusal(wallet.sign(&built).await);
        assert!(error.contains(refused), "{error}");
        let stored = wallet.stored(&built).await;
        assert_eq!(stored.stage, SendStage::Prepared);
        assert!(stored.signed_payload.is_none());
    }
    let (wallet, _server, _) = sender(funded(true)).await;
    let built = wallet
        .build(wallet.request(&destination(), "23.2"))
        .await
        .unwrap();
    wallet.sign(&built).await.unwrap();
}

#[tokio::test]
async fn the_preview_keeps_the_reserve_the_ledger_states() {
    let (wallet, _server, _) = sender(funded(true)).await;
    let preview = wallet
        .service
        .fetch_shared_send_preview(Chain::Xrp, wallet.address.clone())
        .await
        .unwrap();
    assert_eq!(preview.estimated_network_fee, "0.000012");
    assert_eq!(preview.spendable_balance, "23.4");
    assert_eq!(preview.max_sendable, "23.399988");

    // A balance under the reserve, as a raised reserve leaves it, spends
    // nothing.
    let (wallet, _server, _) = sender(Ledger {
        balance: 1_500_000,
        ..funded(true)
    })
    .await;
    let preview = wallet
        .service
        .fetch_shared_send_preview(Chain::Xrp, wallet.address.clone())
        .await
        .unwrap();
    assert_eq!(preview.spendable_balance, "0");
    assert_eq!(preview.max_sendable, "0");
}

/// The rule itself: the fee may not dip into the reserve, and the base
/// reserve is the least that creates an account.
#[test]
fn the_rule_keeps_the_reserve_whole_and_creates_with_the_base_reserve() {
    let state = |balance_drops, destination_exists| XrpPaymentState {
        sender: XrpReserveState {
            exists: true,
            balance_drops,
            owner_count: 2,
            reserve_base: BASE_RESERVE,
            reserve_increment: OWNER_RESERVE,
        },
        destination_exists,
    };
    let check = |balance, exists, amount| {
        validate_xrp_payment(
            Chain::Xrp,
            &state(balance, exists),
            "rDestination",
            amount,
            FEE,
        )
    };
    // A reserve of 1.4 XRP.
    assert!(check(3_400_000, true, 2_000_000 - FEE).is_ok());
    assert!(check(3_400_000, true, 2_000_000 - FEE + 1).is_err());
    assert!(check(3_400_000, false, BASE_RESERVE).is_ok());
    assert!(check(3_400_000, false, BASE_RESERVE - 1).is_err());
}
