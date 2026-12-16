//! SOL transfers against a Solana node: the sender's SOL and the recipient
//! read before a transfer is built and again before it is signed.
use super::*;
use crate::send::stages::SendStage;
use crate::service::send_stage_support::{Secret, Wallet, node, refusal};
use serde_json::{Value, json};
use std::sync::Mutex;

/// The key of the token fixture's owner, `AKnL4NNf3DGWZJS6cPknBuEGnVsV4A4m5tgebLHaRSZ9`.
const KEY: &str = "0101010101010101010101010101010101010101010101010101010101010101";
/// A wallet address on the curve: the token fixture's recipient.
const RECIPIENT: &str = "3JF3sEqM796hk5WFqA6EtmEwJQ9quALszsfJyvXNQKy3";
/// An empty account's rent exemption the node answers.
const KEPT: u64 = 890_880;
const FEE: u64 = 5_000;

/// What the node holds: the sender's lamports, and whether the recipient's
/// account exists.
struct Ledger {
    sol: u64,
    recipient: bool,
}

async fn sol_wallet(ledger: Arc<Mutex<Ledger>>) -> (Wallet, wiremock::MockServer) {
    let server = node(move |_, body| {
        let ledger = ledger.lock().unwrap();
        let params = &body["params"];
        let result = match body["method"].as_str().unwrap() {
            "getGenesisHash" => json!(Chain::Solana.solana_genesis_hash().unwrap()),
            "getAccountInfo" => {
                assert_eq!(params[0], RECIPIENT);
                let value = if ledger.recipient {
                    json!({"owner": "11111111111111111111111111111111", "data": ["", "base64"]})
                } else {
                    Value::Null
                };
                json!({"context": {"slot": 1}, "value": value})
            }
            "getBalance" => json!({"context": {"slot": 1}, "value": ledger.sol}),
            "getMinimumBalanceForRentExemption" => {
                assert_eq!(params[0], 0);
                json!(KEPT)
            }
            "getLatestBlockhash" => {
                json!({"value": {"blockhash": bs58::encode([5u8; 32]).into_string(),
                "lastValidBlockHeight": 100}})
            }
            "isBlockhashValid" => json!({"value": true}),
            other => panic!("unexpected Solana request {other}"),
        };
        Some(json!({"jsonrpc": "2.0", "id": body["id"], "result": result}))
    })
    .await;
    let wallet = Wallet::import(Chain::Solana, &server.uri(), Secret::Key(KEY)).await;
    (wallet, server)
}

/// A SOL transfer reviewed while the sender's SOL paid it and the recipient
/// took it is signed only while both still hold: a balance that no longer
/// pays the amount and fee, or would be left below an empty account's rent
/// exemption, and a recipient account closed since with the amount below
/// what opens it, each refuse signing.
#[tokio::test]
async fn a_sol_transfer_is_signed_only_while_it_can_still_land() {
    let ledger = Arc::new(Mutex::new(Ledger {
        sol: 1_000_000_000,
        recipient: true,
    }));
    let (wallet, _server) = sol_wallet(ledger.clone()).await;
    let built = wallet
        .build(wallet.request(RECIPIENT, "0.0005"))
        .await
        .unwrap();
    let changes: [(fn(&mut Ledger), &str); 3] = [
        (
            |ledger| ledger.sol = 500_000 + FEE - 1,
            "Insufficient SOL for the amount plus the network fee (requires 0.000505 SOL).",
        ),
        (
            |ledger| ledger.sol = 500_000 + FEE + 1,
            "Insufficient SOL to leave the 0.00089088 SOL the account must keep after this send (requires 0.00139588 SOL).",
        ),
        (
            |ledger| ledger.recipient = false,
            "3JF3sEqM796hk5WFqA6EtmEwJQ9quALszsfJyvXNQKy3 is not on the network yet: a payment of at least 0.00089088 SOL creates it.",
        ),
    ];
    for (change, words) in changes {
        *ledger.lock().unwrap() = Ledger {
            sol: 1_000_000_000,
            recipient: true,
        };
        change(&mut ledger.lock().unwrap());
        assert_eq!(refusal(wallet.sign(&built).await), words);
        assert_eq!(wallet.stored(&built).await.stage, SendStage::Prepared);
    }
    *ledger.lock().unwrap() = Ledger {
        sol: 1_000_000_000,
        recipient: true,
    };
    assert_eq!(wallet.sign(&built).await.unwrap().stage, SendStage::Signed);
}

/// A balance the fee alone would leave below an empty account's rent
/// exemption sends nothing, all of it included, and nothing is built.
#[tokio::test]
async fn a_sol_transfer_the_fee_strands_is_not_built() {
    let ledger = Arc::new(Mutex::new(Ledger {
        sol: FEE + KEPT - 1,
        recipient: true,
    }));
    let (wallet, _server) = sol_wallet(ledger).await;
    for amount in ["0.000890879", "0.000000001"] {
        let error = refusal(wallet.build(wallet.request(RECIPIENT, amount)).await);
        assert!(
            error.contains("must keep after this send"),
            "{amount}: {error}"
        );
    }
    assert!(wallet.built_nothing().await);
}
