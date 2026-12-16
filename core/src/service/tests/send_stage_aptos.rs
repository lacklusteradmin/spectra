//! Aptos transfers built from a node's simulation of them, against a mock
//! node: the gas each is signed for, the gas unit price's ceiling, the APT
//! that pays the amount and the gas, the simulation run again before
//! signing, and the quote whose maximum builds.
use super::*;
use crate::send::aptos::DecodedAptosTransaction;
use crate::send::stages::{SendArtifact, SendStage};
use crate::service::send_stage_support::{Secret, Wallet, refusal};
use serde_json::{Value, json};
use std::sync::Mutex;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

const KEY: &str = "0101010101010101010101010101010101010101010101010101010101010101";
/// `KEY`'s account (the Aptos sender of `token-send-vectors.json`).
const SENDER: &str = "0x7df415e5b21bdaa8b2946e8f1f4278b39904e51a69627494cd3e6f2996732fbd";
const APT_TYPE: &str = "0x1::aptos_coin::AptosCoin";
const OCTAS: u64 = 100_000_000;

/// An address holding APT and every token here: a transfer to it opens no
/// store.
fn recipient() -> String {
    format!("0x{}", "22".repeat(32))
}

/// An address holding nothing: a transfer to it opens its store.
fn fresh() -> String {
    format!("0x{}", "33".repeat(32))
}

/// What the mock node holds and answers, which a test changes between
/// stages, and what it was asked to simulate and submit.
struct Ledger {
    price: u64,
    apt: u64,
    token: u64,
    sequence: u64,
    /// Gas a transfer uses to [`recipient`], and to any other address,
    /// whose store it opens.
    used: u64,
    opening: u64,
    /// Why every transaction fails, when one does.
    abort: Option<&'static str>,
    simulated: Vec<Vec<u8>>,
    submitted: Vec<Vec<u8>>,
    /// The hash the node answers a submission with.
    accepted: Option<String>,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            price: 100,
            apt: 10 * OCTAS,
            token: 223_456_789,
            sequence: 7,
            used: 107,
            opening: 5_458,
            abort: None,
            simulated: Vec::new(),
            submitted: Vec::new(),
            accepted: None,
        }
    }
}

/// A simulation as a node runs one: a fee payer of `0x0` pays no gas, a
/// sender paying its own must hold the most it may cost before it runs,
/// and a transfer runs out of gas, or of what it moves.
fn simulate(ledger: &mut Ledger, body: &[u8]) -> Value {
    let tx = crate::send::aptos::decode(body);
    ledger.simulated.push(body.to_vec());
    assert_eq!(format!("0x{}", hex::encode(tx.sender)), SENDER);
    assert_eq!(tx.sequence, ledger.sequence);
    assert_eq!(tx.authenticator, None, "simulated without the sender's key");
    let pays = match tx.fee_payer {
        Some(payer) => {
            assert_eq!(payer, [0; 32]);
            false
        }
        None => true,
    };
    let [.., to, amount] = &tx.arguments[..] else {
        panic!("a transfer's recipient and amount")
    };
    let amount = u128::from(u64::from_le_bytes(amount[..].try_into().unwrap()));
    let used = if to[..] == [0x22; 32] {
        ledger.used
    } else {
        ledger.opening
    };
    let (max, price) = (tx.max_gas, tx.gas_price);
    let fee = |gas: u64| {
        if pays {
            u128::from(gas) * u128::from(price)
        } else {
            0
        }
    };
    let held = |native: bool| {
        if native {
            u128::from(ledger.apt)
        } else {
            u128::from(ledger.token)
        }
    };
    let native = tx.type_arguments == [APT_TYPE];
    let (success, status, gas) = if pays && u128::from(ledger.apt) < fee(max) {
        (false, "INSUFFICIENT_BALANCE_FOR_TRANSACTION_FEE", 0)
    } else if let Some(reason) = ledger.abort {
        (false, reason, used.min(max))
    } else if used > max {
        (false, "Out of gas", max)
    } else if amount + if native { fee(used) } else { 0 } > held(native) {
        (
            false,
            "Move abort in 0x1::fungible_asset: EINSUFFICIENT_BALANCE(0x10004): Insufficient balance to withdraw or transfer.",
            82,
        )
    } else {
        (true, "Executed successfully", used)
    };
    json!([{"success": success, "vm_status": status, "gas_used": gas.to_string(),
        "max_gas_amount": max.to_string(), "gas_unit_price": price.to_string()}])
}

async fn node(ledger: Arc<Mutex<Ledger>>) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(move |request: &Request| {
            let mut ledger = ledger.lock().unwrap();
            let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
            let answer = match request.url.path() {
                "/" => json!({"chain_id": 1, "ledger_version": "1"}),
                "/estimate_gas_price" => json!({"gas_estimate": ledger.price}),
                "/view" if body["function"].as_str().unwrap().ends_with("::decimals") => {
                    json!([6])
                }
                "/view" if body["type_arguments"] == json!([APT_TYPE]) => {
                    json!([ledger.apt.to_string()])
                }
                "/view" => json!([ledger.token.to_string()]),
                "/transactions/simulate" => simulate(&mut ledger, &request.body),
                "/transactions" => {
                    ledger.submitted.push(request.body.clone());
                    json!({"hash": ledger.accepted.clone().unwrap()})
                }
                path if path.starts_with("/transactions/by_hash/") => {
                    json!({"hash": ledger.accepted.clone().unwrap(), "type": "pending_transaction"})
                }
                path if path == format!("/accounts/{SENDER}") => {
                    json!({"sequence_number": ledger.sequence.to_string(),
                        "authentication_key": SENDER})
                }
                other => panic!("unexpected request {other}"),
            };
            ResponseTemplate::new(200).set_body_json(answer)
        })
        .mount(&server)
        .await;
    server
}

async fn imported(ledger: &Arc<Mutex<Ledger>>) -> (Wallet, MockServer) {
    let server = node(Arc::clone(ledger)).await;
    let wallet = Wallet::import(Chain::Aptos, &server.uri(), Secret::Key(KEY)).await;
    assert_eq!(wallet.address, SENDER);
    (wallet, server)
}

async fn prepared(wallet: &Wallet, built: &SendArtifact) -> PreparedAptosTransfer {
    match wallet.service.prepared_payload(built).await {
        PreparedPayload::Aptos(prepared) => prepared,
        _ => panic!("not an Aptos transfer"),
    }
}

/// The simulations run since the last call, decoded.
fn simulations(ledger: &Mutex<Ledger>) -> Vec<(Vec<u8>, DecodedAptosTransaction)> {
    std::mem::take(&mut ledger.lock().unwrap().simulated)
        .into_iter()
        .map(|body| {
            let decoded = crate::send::aptos::decode(&body);
            (body, decoded)
        })
        .collect()
}

/// `body` is the transaction `transfer` signs, simulated without its key.
fn is_unsigned(body: &[u8], transfer: &PreparedAptosTransfer) -> bool {
    body[..body.len() - 2] == transfer.message[32..] && body[body.len() - 2..] == [4, 4]
}

/// The quote for the wallet's APT.
async fn quote(
    wallet: &Wallet,
) -> Result<crate::send::preview_types::SendPreview, SpectraBridgeError> {
    wallet
        .service
        .fetch_shared_send_preview(Chain::Aptos, SENDER.into())
        .await
}

/// A transfer's gas is measured by a simulation that nobody pays for, at
/// the 20,000-unit ceiling, and it is signed for half as much again; the
/// transaction as signed is simulated before it is stored and again before
/// it is signed. APT and both token standards alike.
#[tokio::test]
async fn a_transfer_is_signed_for_half_again_the_gas_its_simulation_used() {
    let ledger = Arc::new(Mutex::new(Ledger::default()));
    let (wallet, _server) = imported(&ledger).await;
    let coin = format!("0x{}::coins::USD", "44".repeat(32));
    let asset = format!("0x{}", "44".repeat(32));
    for (request, opening, gas) in [
        (wallet.request(&recipient(), "1.5"), 5_458, 160),
        // A transfer that opens the recipient's store.
        (wallet.request(&fresh(), "1.5"), 5_458, 8_187),
        // Half again what it used is past the ceiling.
        (wallet.request(&fresh(), "1.5"), 13_334, 20_000),
        (
            wallet.token_request(&recipient(), "123.456789", &coin, 6),
            5_458,
            160,
        ),
        (
            wallet.token_request(&fresh(), "123.456789", &asset, 6),
            5_458,
            8_187,
        ),
    ] {
        ledger.lock().unwrap().opening = opening;
        let built = wallet.build(request).await.unwrap();
        let transfer = prepared(&wallet, &built).await;
        assert_eq!((transfer.max_gas, transfer.gas_price), (gas, 100));
        let stored = wallet
            .service
            .load_send_artifact(built.id.clone())
            .await
            .unwrap();
        assert_eq!(
            stored.request.fee_amount,
            Some(crate::amount::decimal::from_units(u128::from(gas) * 100, 8))
        );
        let ran = simulations(&ledger);
        assert_eq!(ran.len(), 2);
        let (measuring, signed) = (&ran[0].1, &ran[1].1);
        assert_eq!(measuring.fee_payer, Some([0; 32]));
        assert_eq!(measuring.max_gas, 20_000);
        assert_eq!(
            (measuring.arguments.clone(), measuring.expiration),
            (signed.arguments.clone(), transfer.expiration)
        );
        assert!(is_unsigned(&ran[1].0, &transfer));
        assert_eq!(wallet.sign(&built).await.unwrap().stage, SendStage::Signed);
        let ran = simulations(&ledger);
        assert_eq!(ran.len(), 1);
        assert!(is_unsigned(&ran[0].0, &transfer));
        ledger.lock().unwrap().sequence += 1;
    }

    // Broadcast carries the key and the gas reviewed.
    ledger.lock().unwrap().opening = 5_458;
    let built = wallet.build(wallet.request(&fresh(), "2")).await.unwrap();
    let signed = wallet.sign(&built).await.unwrap();
    ledger.lock().unwrap().accepted = signed.transaction_hash.clone();
    wallet.broadcast(&signed).await.unwrap();
    let submitted = std::mem::take(&mut ledger.lock().unwrap().submitted);
    assert_eq!(submitted.len(), 1);
    let submitted = crate::send::aptos::decode(&submitted[0]);
    assert_eq!(
        hex::encode(submitted.authenticator.unwrap().0),
        hex::encode(
            crate::send::keys::Ed25519Seed::from_hex(KEY)
                .unwrap()
                .public_key()
        )
    );
    assert_eq!((submitted.max_gas, submitted.gas_price), (8_187, 100));
}

/// A transfer a node's simulation does not execute is refused with the
/// node's reason when it is built and when it is signed: one that aborts,
/// and one that would use more than the ceiling.
#[tokio::test]
async fn a_transfer_whose_simulation_fails_is_refused_before_signing() {
    const FROZEN: &str = "Move abort in 0x1::primary_fungible_store: EFROZEN(0x50003)";
    let ledger = Arc::new(Mutex::new(Ledger::default()));
    let (wallet, _server) = imported(&ledger).await;

    ledger.lock().unwrap().abort = Some(FROZEN);
    assert!(
        refusal(wallet.build(wallet.request(&recipient(), "1")).await).contains(&format!(
            "The node's simulation of this transfer failed: {FROZEN}"
        ))
    );
    ledger.lock().unwrap().abort = None;
    ledger.lock().unwrap().opening = 20_001;
    assert!(
        refusal(wallet.build(wallet.request(&fresh(), "1")).await)
            .contains("The node's simulation of this transfer failed: Out of gas")
    );
    assert!(wallet.built_nothing().await);

    ledger.lock().unwrap().opening = 5_458;
    let built = wallet.build(wallet.request(&fresh(), "1")).await.unwrap();
    // State that changed after the review: the recipient's store costs
    // more than the gas signed for, or the transfer aborts.
    ledger.lock().unwrap().opening = 8_188;
    assert!(refusal(wallet.sign(&built).await).contains("failed: Out of gas"));
    ledger.lock().unwrap().opening = 5_458;
    ledger.lock().unwrap().abort = Some(FROZEN);
    assert!(refusal(wallet.sign(&built).await).contains(FROZEN));
    assert_eq!(wallet.stored(&built).await.stage, SendStage::Prepared);
    ledger.lock().unwrap().abort = None;
    assert_eq!(wallet.sign(&built).await.unwrap().stage, SendStage::Signed);
}

/// A gas unit price is signed up to 10,000 octas, a hundred times the
/// network's minimum; a node's estimate above it, or of zero, is refused
/// when a transfer is built and when it is quoted.
#[tokio::test]
async fn a_gas_unit_price_above_its_ceiling_is_refused() {
    let ledger = Arc::new(Mutex::new(Ledger::default()));
    let (wallet, _server) = imported(&ledger).await;

    ledger.lock().unwrap().price = 10_000;
    let built = wallet
        .build(wallet.request(&recipient(), "1"))
        .await
        .unwrap();
    assert_eq!(prepared(&wallet, &built).await.gas_price, 10_000);
    // 8,187 units, for a transfer that opens a store, at the ceiling.
    assert_eq!(
        quote(&wallet).await.unwrap().estimated_network_fee,
        "0.8187"
    );

    for (price, words) in [
        (
            10_001,
            "Aptos asks a gas unit price of 10001 octas, above the 10000 octas Spectra pays at most.",
        ),
        (
            u64::MAX,
            "Aptos asks a gas unit price of 18446744073709551615 octas, above the 10000 octas",
        ),
        (0, "Invalid fee"),
    ] {
        ledger.lock().unwrap().price = price;
        assert!(
            refusal(wallet.build(wallet.request(&recipient(), "1")).await).contains(words),
            "{price}"
        );
        assert!(refusal(quote(&wallet).await).contains(words), "{price}");
    }
    assert_eq!(wallet.service.list_sends().await.unwrap().len(), 1);
}

/// The APT a transfer moves and the most its gas may cost are held to the
/// account's balance before the transfer is stored; a token's sender needs
/// APT for the gas alone.
#[tokio::test]
async fn apt_for_the_amount_and_the_gas_signed_for_is_required() {
    let ledger = Arc::new(Mutex::new(Ledger::default()));
    let (wallet, _server) = imported(&ledger).await;
    let coin = format!("0x{}::coins::USD", "44".repeat(32));
    // 160 units at 100 octas.
    ledger.lock().unwrap().apt = OCTAS + 16_000;
    wallet
        .build(wallet.request(&recipient(), "1"))
        .await
        .unwrap();
    ledger.lock().unwrap().apt = OCTAS + 15_999;
    assert_eq!(
        refusal(wallet.build(wallet.request(&recipient(), "1")).await),
        "Insufficient APT for the amount plus the network fee (requires 1.00016 APT)."
    );
    ledger.lock().unwrap().apt = 15_999;
    assert_eq!(
        refusal(
            wallet
                .build(wallet.token_request(&recipient(), "1", &coin, 6))
                .await
        ),
        "Insufficient APT for the amount plus the network fee (requires 0.00016 APT)."
    );
    assert_eq!(wallet.service.list_sends().await.unwrap().len(), 1);
}

/// The quote prices the costliest transfer: all the APT to an address
/// whose store it opens, simulated with nobody paying its gas. The maximum
/// it leaves builds to that address and to one that holds APT. An empty
/// account is quoted the ceiling, with nothing simulated.
#[tokio::test]
async fn the_quoted_apt_maximum_builds() {
    let ledger = Arc::new(Mutex::new(Ledger::default()));
    let (wallet, _server) = imported(&ledger).await;
    let preview = quote(&wallet).await.unwrap();
    assert_eq!(
        preview.fee_basis.map(|note| note.to_string()).as_deref(),
        Some("100 octas/unit")
    );
    // 5,458 units and half as much again, at 100 octas.
    assert_eq!(preview.estimated_network_fee, "0.008187");
    assert_eq!(preview.spendable_balance, "10");
    assert_eq!(preview.max_sendable, "9.991813");
    let ran = simulations(&ledger);
    assert_eq!(ran.len(), 1);
    let costliest = &ran[0].1;
    assert_eq!(costliest.fee_payer, Some([0; 32]));
    assert_eq!(costliest.max_gas, 20_000);
    assert_eq!(costliest.type_arguments, [APT_TYPE]);
    let [to, amount] = &costliest.arguments[..] else {
        panic!("a recipient and an amount")
    };
    assert!(to[..] != [0x22; 32] && hex::encode(to) != SENDER[2..]);
    assert_eq!(amount[..], (10 * OCTAS).to_le_bytes());

    for to in [fresh(), recipient()] {
        let built = wallet
            .build(wallet.request(&to, &preview.max_sendable))
            .await
            .unwrap();
        assert_eq!(wallet.sign(&built).await.unwrap().stage, SendStage::Signed);
        ledger.lock().unwrap().sequence += 1;
    }

    ledger.lock().unwrap().apt = 0;
    simulations(&ledger);
    let empty = quote(&wallet).await.unwrap();
    assert_eq!(
        (
            empty.estimated_network_fee.as_str(),
            empty.max_sendable.as_str()
        ),
        ("0.02", "0")
    );
    assert!(simulations(&ledger).is_empty());
}

/// Half again the gas used, as the Aptos CLI signs, up to the ceiling.
#[test]
fn signed_gas_is_half_again_the_gas_used_up_to_the_ceiling() {
    for (used, gas) in [
        (107, 160),
        (5_458, 8_187),
        (13_333, 19_999),
        (13_334, 20_000),
        (u64::MAX, 20_000),
    ] {
        assert_eq!(signed_gas(used), gas, "{used}");
    }
}
