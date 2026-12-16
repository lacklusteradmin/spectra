//! A Filecoin transfer built, signed and broadcast against a mock Lotus node.
use super::*;
use crate::service::send_stage_support::{Secret, Wallet, node_at, refusal};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const SENDER: &str = "f1qode47ievxlxzk6z2viuovedabmn3tq6t57uqhq";
const RECIPIENT: &str = "f12oiips7bvuo3owfeietpqwhb6jf2zlcyoitbvra";
const ETHEREUM: &str = "f410froq7cckvdpkdfabqcjsfvqjw3xle3otsxy5tvsy";
const GENESIS: &str = "bafy2bzacecnamqgqmifpluoeldx7zzglxcljo6oja4vrmtj7432rphldpdmm2";
const GAS_LIMIT: u64 = 1_526_328;
const PREMIUM: u64 = 100_022;

/// What the mock node holds, which a test moves between stages.
struct Node {
    network: &'static str,
    genesis: &'static str,
    /// The sender's balance in attoFIL.
    balance: AtomicU64,
    /// What `MpoolGetNonce` answers: the next nonce, pending messages counted.
    next_nonce: AtomicU64,
    /// What `StateGetActor` answers for the sender: executed messages only.
    executed_nonce: AtomicU64,
    fee_cap: AtomicU64,
    /// Gas an estimate adds for each byte of the message's value, and for
    /// a recipient with no actor yet, which the message creates.
    gas_per_value_byte: AtomicU64,
    new_actor_gas: AtomicU64,
    /// Whether `StateSearchMsg` finds the pushed message mined.
    mined: std::sync::atomic::AtomicBool,
    pushed: Mutex<Vec<Value>>,
}

impl Node {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            network: "mainnet",
            genesis: GENESIS,
            balance: AtomicU64::new(5_000_000_000_000_000_000),
            next_nonce: AtomicU64::new(7),
            executed_nonce: AtomicU64::new(7),
            fee_cap: AtomicU64::new(101_213),
            gas_per_value_byte: AtomicU64::new(0),
            new_actor_gas: AtomicU64::new(0),
            mined: false.into(),
            pushed: Mutex::new(Vec::new()),
        })
    }
}

/// The CID the message Lotus is handed lands under, as a node computes it.
fn pushed_cid(pushed: &Value) -> String {
    let message = &pushed["Message"];
    let digits = |field: &str| message[field].as_str().unwrap().parse::<u128>().unwrap();
    let prepared = crate::send::filecoin::PreparedFilecoinMessage {
        sender: message["From"].as_str().unwrap().into(),
        recipient: message["To"].as_str().unwrap().into(),
        nonce: message["Nonce"].as_u64().unwrap(),
        value: digits("Value"),
        method: message["Method"].as_u64().unwrap(),
        gas_limit: message["GasLimit"].as_u64().unwrap(),
        gas_fee_cap: digits("GasFeeCap"),
        gas_premium: digits("GasPremium"),
    };
    use base64::Engine as _;
    let signature = base64::engine::general_purpose::STANDARD
        .decode(pushed["Signature"]["Data"].as_str().unwrap())
        .unwrap();
    prepared.signed_cid(Chain::Filecoin, &signature).unwrap()
}

/// The gas an estimate answers for `message`: a transfer's, more for each
/// byte its value takes on chain, and more again for creating the actor of
/// a recipient that has none (any but the ones `StateGetActor` answers).
fn estimated_gas(node: &Node, message: &Value) -> u64 {
    let value: u128 = message["Value"].as_str().unwrap().parse().unwrap();
    let value_bytes = match value {
        0 => 0,
        value => 1 + 16 - u64::from(value.leading_zeros() / 8),
    };
    let created = !matches!(
        message["To"].as_str().unwrap(),
        SENDER | "f01234" | "f05678"
    );
    GAS_LIMIT
        + value_bytes * node.gas_per_value_byte.load(Ordering::SeqCst)
        + if created {
            node.new_actor_gas.load(Ordering::SeqCst)
        } else {
            0
        }
}

fn answer(node: &Node, method: &str, params: &Value) -> Value {
    match method {
        "Filecoin.StateNetworkName" => json!(node.network),
        "Filecoin.ChainGetGenesis" => json!({"Cids": [{"/": node.genesis}], "Blocks": []}),
        // A recipient, as the composer's check of it reads it: nothing held.
        "Filecoin.WalletBalance" if params[0] != SENDER => json!("0"),
        "Filecoin.WalletBalance" => json!(node.balance.load(Ordering::SeqCst).to_string()),
        "Filecoin.MpoolGetNonce" => {
            assert_eq!(params[0], SENDER);
            json!(node.next_nonce.load(Ordering::SeqCst))
        }
        "Filecoin.StateGetActor" => match params[0].as_str().unwrap() {
            SENDER => json!({"Nonce": node.executed_nonce.load(Ordering::SeqCst),
                             "Balance": "0", "DelegatedAddress": null}),
            "f01234" => json!({"Nonce": 3, "Balance": "0", "DelegatedAddress": null}),
            "f05678" => json!({"Nonce": 0, "Balance": "0", "DelegatedAddress": ETHEREUM}),
            _ => Value::Null,
        },
        "Filecoin.GasEstimateMessageGas" => {
            assert_eq!(params[1]["MaxFee"], "70000000000000000");
            let mut message = params[0].clone();
            message["GasLimit"] = json!(estimated_gas(node, &message));
            message["GasFeeCap"] = json!(node.fee_cap.load(Ordering::SeqCst).to_string());
            message["GasPremium"] = json!(PREMIUM.to_string());
            message
        }
        "Filecoin.MpoolPush" => {
            let pushed = params[0].clone();
            node.pushed.lock().unwrap().push(pushed.clone());
            json!({"/": pushed_cid(&pushed)})
        }
        "Filecoin.StateSearchMsg" => {
            if !node.mined.load(Ordering::SeqCst) {
                return Value::Null;
            }
            json!({"Message": params[1].clone(), "Receipt": {"ExitCode": 0}, "Height": 9})
        }
        other => panic!("unexpected method {other}"),
    }
}

async fn mock(node: Arc<Node>) -> wiremock::MockServer {
    node_at(move |_, body| {
        let result = answer(&node, body["method"].as_str().unwrap(), &body["params"]);
        Some(json!({"jsonrpc": "2.0", "id": body["id"], "result": result}))
    })
    .await
}

async fn wallet(node: Arc<Node>) -> (Wallet, wiremock::MockServer) {
    let server = mock(node).await;
    let wallet = Wallet::import(Chain::Filecoin, &server.uri(), Secret::Phrase(PHRASE)).await;
    assert_eq!(wallet.address, SENDER);
    (wallet, server)
}

async fn prepared(
    wallet: &Wallet,
    artifact: &SendArtifact,
) -> crate::send::filecoin::PreparedFilecoinMessage {
    let stored = wallet
        .service
        .load_send_artifact(artifact.id.clone())
        .await
        .unwrap();
    let PreparedPayload::Filecoin(prepared) = stored.prepared else {
        panic!("not a Filecoin message");
    };
    prepared
}

#[tokio::test]
async fn a_transfer_is_estimated_signed_and_accepted() {
    let node = Node::new();
    let (wallet, _server) = wallet(node.clone()).await;
    let built = wallet
        .build(wallet.request(RECIPIENT, "1.5"))
        .await
        .unwrap();
    let message = prepared(&wallet, &built).await;
    assert_eq!(message.value, 1_500_000_000_000_000_000);
    assert_eq!(message.nonce, 7);
    assert_eq!(message.method, crate::send::filecoin::METHOD_SEND);
    assert_eq!(
        (message.gas_limit, message.gas_fee_cap, message.gas_premium),
        (GAS_LIMIT, 101_213, u128::from(PREMIUM))
    );
    let stored = wallet
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap();
    assert_eq!(
        stored.request.fee_amount.as_deref(),
        Some(crate::amount::decimal::from_units(u128::from(GAS_LIMIT) * 101_213, 18).as_str())
    );

    let signed = wallet.sign(&built).await.unwrap();
    let cid = signed.transaction_hash.clone().unwrap();
    assert!(crate::derivation::filecoin::is_message_cid(&cid), "{cid}");
    let broadcast = wallet.broadcast(&signed).await.unwrap();
    assert_eq!(broadcast.transaction_hash.as_deref(), Some(cid.as_str()));
    assert!(
        broadcast
            .attempts
            .iter()
            .any(|attempt| attempt.outcome == SubmissionOutcome::Accepted)
    );
    let pushed = node.pushed.lock().unwrap()[0].clone();
    assert_eq!(pushed["Message"]["Nonce"], 7);
    assert_eq!(pushed["Message"]["Value"], "1500000000000000000");
    assert_eq!(pushed["Signature"]["Type"], 1);
}

#[tokio::test]
async fn an_ethereum_style_recipient_is_paid_through_invoke_evm() {
    let node = Node::new();
    let (wallet, _server) = wallet(node).await;
    for (recipient, method) in [
        (ETHEREUM, crate::send::filecoin::METHOD_INVOKE_EVM),
        // An ID whose actor has an f410f address, and one whose has none.
        ("f05678", crate::send::filecoin::METHOD_INVOKE_EVM),
        ("f01234", crate::send::filecoin::METHOD_SEND),
    ] {
        let built = wallet.build(wallet.request(recipient, "1")).await.unwrap();
        assert_eq!(
            prepared(&wallet, &built).await.method,
            method,
            "{recipient}"
        );
    }
    // Nothing creates an actor at an ID.
    assert!(refusal(wallet.build(wallet.request("f09999", "1")).await).contains("No actor"));
}

#[tokio::test]
async fn what_the_network_would_refuse_is_refused_before_signing() {
    let node = Node::new();
    let (wallet, _server) = wallet(node.clone()).await;

    // More than the balance, all of it with no FIL left for gas, a token,
    // another network's address.
    assert!(refusal(wallet.build(wallet.request(RECIPIENT, "6")).await).contains("Insufficient"));
    assert!(refusal(wallet.build(wallet.request(RECIPIENT, "5")).await).contains("Insufficient"));
    let token = wallet.token_request(
        RECIPIENT,
        "1",
        "f410froq7cckvdpkdfabqcjsfvqjw3xle3otsxy5tvsy",
        18,
    );
    assert!(wallet.build(token).await.is_err());
    assert!(
        wallet
            .build(wallet.request("t12oiips7bvuo3owfeietpqwhb6jf2zlcyoitbvra", "1"))
            .await
            .is_err()
    );
    // Gas that would cost more than the 0.07 FIL a message may pay.
    node.fee_cap.store(100_000_000_000, Ordering::SeqCst);
    assert!(refusal(wallet.build(wallet.request(RECIPIENT, "1")).await).contains("0.07 FIL"));
    node.fee_cap.store(101_213, Ordering::SeqCst);
    assert!(wallet.built_nothing().await);

    // Another message from the account takes the nonce between review and
    // signing, or spends the FIL.
    let built = wallet.build(wallet.request(RECIPIENT, "1")).await.unwrap();
    node.next_nonce.store(8, Ordering::SeqCst);
    assert!(refusal(wallet.sign(&built).await).contains("nonce"));
    node.next_nonce.store(7, Ordering::SeqCst);
    node.balance
        .store(1_000_000_000_000_000_000, Ordering::SeqCst);
    assert!(refusal(wallet.sign(&built).await).contains("Insufficient"));
}

#[tokio::test]
async fn a_node_on_another_network_is_refused() {
    for node in [
        Arc::new(Node {
            network: "calibrationnet",
            ..Arc::try_unwrap(Node::new()).ok().unwrap()
        }),
        Arc::new(Node {
            genesis: "bafy2bzacecyaggy24wol5ruvs6qm73gjibs2l2iyhcqmvi7r7a4ph7zx3yqd4",
            ..Arc::try_unwrap(Node::new()).ok().unwrap()
        }),
    ] {
        let (wallet, _server) = wallet(node).await;
        wallet.service.network_checks.forget();
        assert!(wallet.build(wallet.request(RECIPIENT, "1")).await.is_err());
        assert!(wallet.built_nothing().await);
    }
}

#[tokio::test]
async fn a_message_whose_nonce_the_chain_used_is_not_sent_again() {
    let node = Node::new();
    let (wallet, _server) = wallet(node.clone()).await;
    let built = wallet.build(wallet.request(RECIPIENT, "1")).await.unwrap();
    let signed = wallet.sign(&built).await.unwrap();
    wallet.broadcast(&signed).await.unwrap();

    // Another message with its nonce executed: this one can never land.
    node.executed_nonce.store(8, Ordering::SeqCst);
    assert!(refusal(wallet.broadcast(&signed).await).contains("expired"));
    // It is the one that executed.
    node.mined.store(true, Ordering::SeqCst);
    assert!(refusal(wallet.broadcast(&signed).await).contains("already confirmed"));
    assert_eq!(node.pushed.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_quote_is_the_most_a_transfer_can_cost_and_what_is_left_after_it() {
    let node = Node::new();
    let (wallet, _server) = wallet(node.clone()).await;
    let units = |amount: u128| crate::amount::decimal::from_units(amount, 18);
    let balance = 5_000_000_000_000_000_000u128;
    let fee = u128::from(GAS_LIMIT) * 101_213;
    let max_fee = crate::send::filecoin::MAX_FEE;
    let preview = wallet
        .service
        .preview_filecoin_send(Chain::Filecoin, SENDER, Some(RECIPIENT))
        .await
        .unwrap();
    assert_eq!(preview.estimated_network_fee, units(fee));
    assert_eq!(preview.spendable_balance, units(balance));
    assert_eq!(preview.max_sendable, units(balance - fee));
    // With no recipient named, what one costs is not known: the quote is
    // the most any message may pay.
    let unnamed = wallet
        .service
        .fetch_shared_send_preview(Chain::Filecoin, SENDER.into())
        .await
        .unwrap();
    assert_eq!(unnamed.estimated_network_fee, units(max_fee));
    assert_eq!(unnamed.max_sendable, units(balance - max_fee));
    // With no FIL there is nothing a node can run.
    node.balance.store(0, Ordering::SeqCst);
    let empty = wallet
        .service
        .preview_filecoin_send(Chain::Filecoin, SENDER, Some(RECIPIENT))
        .await
        .unwrap();
    assert_eq!(empty.estimated_network_fee, units(max_fee));
    assert_eq!(empty.max_sendable, units(0));
}

/// The maximum a quote offers builds: to the recipient named, with nothing
/// left over, and with none named to any recipient. A message's gas grows
/// with its value's bytes and with creating its recipient's actor, so a
/// maximum priced on a transfer of 1 to the sender itself was refused as
/// insufficient.
#[tokio::test]
async fn the_quoted_maximum_builds() {
    let node = Node::new();
    node.gas_per_value_byte.store(1_300, Ordering::SeqCst);
    node.new_actor_gas.store(2_000_000, Ordering::SeqCst);
    let (wallet, _server) = wallet(node.clone()).await;
    let balance = 5_000_000_000_000_000_000u128;
    let unnamed = wallet
        .service
        .fetch_shared_send_preview(Chain::Filecoin, SENDER.into())
        .await
        .unwrap();
    // A key's account and an Ethereum-style one with no actor yet, and
    // actors that exist.
    for to in [RECIPIENT, ETHEREUM, "f01234", "f05678"] {
        let named = wallet
            .service
            .preview_filecoin_send(Chain::Filecoin, SENDER, Some(to))
            .await
            .unwrap();
        for (quote, exact) in [(&named, true), (&unnamed, false)] {
            let built = wallet
                .build(wallet.request(to, &quote.max_sendable))
                .await
                .unwrap_or_else(|error| panic!("{to} {exact}: {error}"));
            let cost = prepared(&wallet, &built).await.maximum_cost().unwrap();
            assert!(cost <= balance, "{to} {exact}");
            if exact {
                assert_eq!(cost, balance, "{to}");
            }
        }
    }
}

/// The composer's quote prices the transfer to the recipient named, as the
/// build does, rather than the most any message may pay; none named, or one
/// the quote cannot price (an ID address with no actor, which the build
/// refuses), leaves that most standing rather than failing the quote, and
/// the quote says which of the two it is (one entered was said to be none).
#[tokio::test]
async fn the_composers_quote_prices_the_recipient_named() {
    let node = Node::new();
    let (wallet, _server) = wallet(node.clone()).await;
    let mut state = wallet.service.stored_wallet(&wallet.id).await.unwrap();
    let mut coin = Chain::Filecoin.native_holding_template();
    coin.amount = "5".into();
    let holding = coin.deployment_id();
    state.holdings = vec![coin];
    wallet.service.upsert_wallet(state).await.unwrap();
    let fee = |destination: &str| {
        let service = wallet.service.clone();
        let (id, holding) = (wallet.id.clone(), holding.clone());
        let destination = destination.to_string();
        async move {
            let preview = service
                .preview_owned_send(id, holding, "1".into(), destination, None, None, None)
                .await
                .unwrap()
                .unwrap()
                .preview;
            (
                preview.estimated_network_fee,
                preview.fee_basis.unwrap().template,
            )
        }
    };
    let units = |amount: u128| crate::amount::decimal::from_units(amount, 18);
    let most = units(crate::send::filecoin::MAX_FEE);
    assert_eq!(
        fee(RECIPIENT).await,
        (
            units(u128::from(GAS_LIMIT) * 101_213),
            "Gas limit at the fee cap: the most a transfer can cost".into()
        )
    );
    assert_eq!(
        fee("").await,
        (
            most.clone(),
            "No recipient yet: the most any message may pay".into()
        )
    );
    assert_eq!(
        fee("f09999").await,
        (
            most,
            "This recipient could not be priced: the most any message may pay".into()
        )
    );
}
