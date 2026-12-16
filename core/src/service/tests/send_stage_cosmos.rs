//! A Cosmos Hub transfer built, signed and broadcast against a mock node.
use super::*;
use crate::service::send_stage_support::{Secret, Wallet, node_at, refusal};
use base64::Engine as _;
use serde_json::json;
use sha2::Digest as _;
use std::sync::atomic::{AtomicU64, Ordering};

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const SENDER: &str = "cosmos19rl4cm2hmr8afy4kldpxz3fka4jguq0auqdal4";
const RECIPIENT: &str = "cosmos1tehv5km5e9y706rc2gzk9yyun9dljjjnvyt3u0";

/// What the mock node holds, which a test moves between stages.
struct Chain_ {
    network: &'static str,
    sequence: AtomicU64,
    height: AtomicU64,
    spendable: AtomicU64,
    account: bool,
    /// The `timeout_height` the last simulated transaction carried.
    simulated_timeout: AtomicU64,
    /// The fee market's price in millionths of a uatom, and the gas a
    /// simulation says a transfer uses.
    market_price_micro: AtomicU64,
    gas_used: AtomicU64,
    /// Gas a simulation adds for each byte of the transaction, and for a
    /// recipient with no account yet (any but the sender and `RECIPIENT`),
    /// which the transfer creates.
    gas_per_byte: AtomicU64,
    new_account_gas: AtomicU64,
}

impl Chain_ {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            network: "cosmoshub-4",
            sequence: AtomicU64::new(7),
            height: AtomicU64::new(1_000),
            spendable: AtomicU64::new(5_000_000),
            account: true,
            simulated_timeout: AtomicU64::new(0),
            market_price_micro: AtomicU64::new(10_000),
            gas_used: AtomicU64::new(70_000),
            gas_per_byte: AtomicU64::new(0),
            new_account_gas: AtomicU64::new(0),
        })
    }
}

async fn mock(state: Arc<Chain_>) -> wiremock::MockServer {
    node_at(move |url, body| {
        let path = url.path();
        Some(match path {
            "/cosmos/base/tendermint/v1beta1/blocks/latest" => json!({
                "block": {"header": {
                    "chain_id": state.network,
                    "height": state.height.load(Ordering::SeqCst).to_string(),
                }}
            }),
            "/feemarket/v1/gas_price/uatom" => {
                let micro = state.market_price_micro.load(Ordering::SeqCst);
                json!({"price": {"denom": "uatom",
                    "amount": format!("{}.{:06}000000000000", micro / 1_000_000, micro % 1_000_000)}})
            }
            "/cosmos/tx/v1beta1/simulate" => {
                use prost::Message as _;
                let raw = base64::engine::general_purpose::STANDARD
                    .decode(body["tx_bytes"].as_str().unwrap())
                    .unwrap();
                let tx = crate::send::cosmos::proto::TxRaw::decode(raw.as_slice()).unwrap();
                let tx_body =
                    crate::send::cosmos::proto::TxBody::decode(tx.body_bytes.as_slice()).unwrap();
                state
                    .simulated_timeout
                    .store(tx_body.timeout_height, Ordering::SeqCst);
                let send =
                    crate::send::cosmos::proto::MsgSend::decode(tx_body.messages[0].value.as_slice())
                        .unwrap();
                let created = send.to_address != SENDER && send.to_address != RECIPIENT;
                let used = state.gas_used.load(Ordering::SeqCst)
                    + raw.len() as u64 * state.gas_per_byte.load(Ordering::SeqCst)
                    + if created {
                        state.new_account_gas.load(Ordering::SeqCst)
                    } else {
                        0
                    };
                json!({"gas_info": {"gas_wanted": "0", "gas_used": used.to_string()}})
            }
            "/cosmos/tx/v1beta1/txs" => {
                let raw = base64::engine::general_purpose::STANDARD
                    .decode(body["tx_bytes"].as_str().unwrap())
                    .unwrap();
                assert_eq!(body["mode"], "BROADCAST_MODE_SYNC");
                json!({"tx_response": {
                    "code": 0,
                    "txhash": hex::encode_upper(sha2::Sha256::digest(&raw)),
                }})
            }
            _ if path == format!("/cosmos/auth/v1beta1/accounts/{SENDER}") => {
                if !state.account {
                    return None;
                }
                json!({"account": {
                    "@type": "/cosmos.auth.v1beta1.BaseAccount",
                    "address": SENDER,
                    "account_number": "789012",
                    "sequence": state.sequence.load(Ordering::SeqCst).to_string(),
                }})
            }
            // The recipient, as the composer's check of it reads it.
            _ if path == format!("/cosmos/auth/v1beta1/accounts/{RECIPIENT}") => {
                json!({"account": {
                    "@type": "/cosmos.auth.v1beta1.BaseAccount",
                    "address": RECIPIENT,
                    "account_number": "789013",
                    "sequence": "0",
                }})
            }
            _ if path == format!("/cosmos/bank/v1beta1/balances/{RECIPIENT}/by_denom") => {
                json!({"balance": {"denom": "uatom", "amount": "1"}})
            }
            _ if path == format!("/cosmos/bank/v1beta1/spendable_balances/{SENDER}/by_denom") => {
                assert_eq!(url.query(), Some("denom=uatom"));
                json!({"balance": {
                    "denom": "uatom",
                    "amount": state.spendable.load(Ordering::SeqCst).to_string(),
                }})
            }
            other => panic!("unexpected request {other}"),
        })
    })
    .await
}

fn memo(value: &str) -> Option<crate::send::payment_memo::PaymentMemo> {
    Some(crate::send::payment_memo::PaymentMemo {
        kind: crate::registry::PaymentMemoKind::MemoText,
        value: value.into(),
    })
}

#[tokio::test]
async fn a_transfer_is_priced_by_simulation_signed_and_accepted() {
    let state = Chain_::new();
    let server = mock(state.clone()).await;
    let wallet = Wallet::import(Chain::CosmosHub, &server.uri(), Secret::Phrase(PHRASE)).await;
    assert_eq!(wallet.address, SENDER);
    let mut request = wallet.request(RECIPIENT, "1.5");
    request.memo = memo("104857600");
    let built = wallet.build(request).await.unwrap();
    // 70,000 gas used, 98,000 with the headroom, at the fee market's 0.01
    // uatom and a fifth more: above the network's 0.01 floor.
    let stored = wallet
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap();
    let PreparedPayload::Cosmos(prepared) = &stored.prepared else {
        panic!("not a Cosmos transfer");
    };
    assert_eq!(prepared.gas_limit, 98_000);
    assert_eq!(prepared.fee, 1_176);
    assert_eq!(prepared.amount, 1_500_000);
    assert_eq!(prepared.sequence, 7);
    assert_eq!(prepared.account_number, 789_012);
    assert_eq!(prepared.memo, "104857600");
    // Ten minutes of 5.6-second blocks.
    assert_eq!(prepared.timeout_height, 1_000 + 107);
    assert_eq!(stored.request.fee_amount.as_deref(), Some("0.001176"));

    let signed = wallet.sign(&built).await.unwrap();
    let hash = signed.transaction_hash.clone().unwrap();
    let broadcast = wallet.broadcast(&signed).await.unwrap();
    assert_eq!(broadcast.transaction_hash.as_deref(), Some(hash.as_str()));
    assert!(
        broadcast
            .attempts
            .iter()
            .any(|attempt| attempt.outcome == SubmissionOutcome::Accepted)
    );
}

#[tokio::test]
async fn what_the_network_would_refuse_is_refused_before_signing() {
    let state = Chain_::new();
    let server = mock(state.clone()).await;
    let wallet = Wallet::import(Chain::CosmosHub, &server.uri(), Secret::Phrase(PHRASE)).await;

    // A memo over the Hub's 512 bytes, a token, more than can be spent.
    let mut long = wallet.request(RECIPIENT, "1");
    long.memo = memo(&"9".repeat(513));
    assert!(wallet.build(long).await.is_err());
    let token = wallet.token_request(
        RECIPIENT,
        "1",
        "ibc/27394FB092D2ECCD56123C74F36E4C1F926001CEADA9CA97EA622B25F41E5EB2",
        6,
    );
    assert!(wallet.build(token).await.is_err());
    assert!(refusal(wallet.build(wallet.request(RECIPIENT, "5")).await).contains("Insufficient"));
    // Another network's address.
    let osmosis = "osmo1tehv5km5e9y706rc2gzk9yyun9dljjjnylcp2a";
    assert!(wallet.build(wallet.request(osmosis, "1")).await.is_err());
    assert!(wallet.built_nothing().await);

    // The sequence moves on between review and signing: another
    // transaction from this account landed first.
    let built = wallet.build(wallet.request(RECIPIENT, "1")).await.unwrap();
    state.sequence.store(8, Ordering::SeqCst);
    assert!(refusal(wallet.sign(&built).await).contains("sequence"));
    state.sequence.store(7, Ordering::SeqCst);

    // The chain passes the timeout height before signing.
    state.height.store(1_000 + 107, Ordering::SeqCst);
    assert!(refusal(wallet.sign(&built).await).contains("timed out"));
}

#[tokio::test]
async fn an_account_the_chain_does_not_have_or_another_network_is_refused() {
    let state = Arc::new(Chain_ {
        account: false,
        ..Arc::try_unwrap(Chain_::new()).ok().unwrap()
    });
    let server = mock(state).await;
    let wallet = Wallet::import(Chain::CosmosHub, &server.uri(), Secret::Phrase(PHRASE)).await;
    assert!(refusal(wallet.build(wallet.request(RECIPIENT, "1")).await).contains("no account"));

    let state = Arc::new(Chain_ {
        network: "theta-testnet-001",
        ..Arc::try_unwrap(Chain_::new()).ok().unwrap()
    });
    let server = mock(state).await;
    let wallet = Wallet::import(Chain::CosmosHub, &server.uri(), Secret::Phrase(PHRASE)).await;
    wallet.service.network_checks.forget();
    assert!(
        refusal(wallet.build(wallet.request(RECIPIENT, "1")).await).contains("theta-testnet-001")
    );
    assert!(wallet.built_nothing().await);
}

/// A quote simulates the transfer within the window the send itself gets: a
/// single block's margin expires inside the simulation on a fast network,
/// as BandChain's node refused one on 2026-11-26.
#[tokio::test]
async fn a_quote_simulates_within_the_sends_timeout() {
    let state = Chain_::new();
    let server = mock(state.clone()).await;
    let wallet = Wallet::import(Chain::CosmosHub, &server.uri(), Secret::Phrase(PHRASE)).await;
    let preview = wallet
        .service
        .preview_cosmos_send(Chain::CosmosHub, SENDER, Some(RECIPIENT), None)
        .await
        .unwrap();
    assert_eq!(preview.estimated_network_fee, "0.001176");
    assert_eq!(state.simulated_timeout.load(Ordering::SeqCst), 1_000 + 107);
}

/// The maximum a quote offers builds with any memo the network takes: to
/// the recipient named, with nothing left over at the longest memo, and with
/// none named to any recipient, one the transfer creates included. Gas grows
/// with a transaction's bytes, so a maximum priced on one unit to the
/// sender itself with no memo was refused as insufficient.
#[tokio::test]
async fn the_quoted_maximum_builds() {
    let state = Chain_::new();
    state.gas_per_byte.store(10, Ordering::SeqCst);
    state.new_account_gas.store(9_000, Ordering::SeqCst);
    let server = mock(state.clone()).await;
    let wallet = Wallet::import(Chain::CosmosHub, &server.uri(), Secret::Phrase(PHRASE)).await;
    let named = wallet
        .service
        .preview_cosmos_send(Chain::CosmosHub, SENDER, Some(RECIPIENT), None)
        .await
        .unwrap();
    let unnamed = wallet
        .service
        .fetch_shared_send_preview(Chain::CosmosHub, SENDER.into())
        .await
        .unwrap();
    let encode =
        |bytes: &[u8]| crate::derivation::cosmos::encode_address(Chain::CosmosHub, bytes).unwrap();
    let longest = "9".repeat(512);
    for (quote, recipients) in [
        (&named, vec![RECIPIENT.to_string()]),
        (
            &unnamed,
            vec![RECIPIENT.to_string(), encode(&[7; 20]), encode(&[9; 32])],
        ),
    ] {
        for to in &recipients {
            for text in [None, Some("104857600"), Some(longest.as_str())] {
                let mut request = wallet.request(to, &quote.max_sendable);
                request.memo = text.and_then(memo);
                let built = wallet
                    .build(request)
                    .await
                    .unwrap_or_else(|error| panic!("{to} {text:?}: {error}"));
                let PreparedPayload::Cosmos(prepared) =
                    wallet.service.prepared_payload(&built).await
                else {
                    panic!("not a Cosmos transfer");
                };
                let spent = prepared.amount + prepared.fee;
                assert!(spent <= 5_000_000, "{to} {text:?}");
                // The costliest transfer the quote priced leaves nothing.
                if text == Some(longest.as_str()) && to.len() == recipients.last().unwrap().len() {
                    assert_eq!(spent, 5_000_000, "{to}");
                }
            }
        }
    }
}

/// The composer's quote simulates the transfer to the recipient named, an
/// account that exists, rather than one the transfer would create; with
/// none named it prices that costlier one.
#[tokio::test]
async fn the_composers_quote_prices_the_recipient_named() {
    let state = Chain_::new();
    state.new_account_gas.store(9_000, Ordering::SeqCst);
    let server = mock(state.clone()).await;
    let wallet = Wallet::import(Chain::CosmosHub, &server.uri(), Secret::Phrase(PHRASE)).await;
    let mut held = wallet.service.stored_wallet(&wallet.id).await.unwrap();
    let mut coin = Chain::CosmosHub.native_holding_template();
    coin.amount = "5".into();
    let holding = coin.deployment_id();
    held.holdings = vec![coin];
    wallet.service.upsert_wallet(held).await.unwrap();
    let fee = |destination: &str| {
        let service = wallet.service.clone();
        let (id, holding) = (wallet.id.clone(), holding.clone());
        let destination = destination.to_string();
        async move {
            service
                .preview_owned_send(id, holding, "1".into(), destination, None, None, None)
                .await
                .unwrap()
                .unwrap()
                .preview
                .estimated_network_fee
        }
    };
    // 70,000 gas used, 98,000 with the headroom, at 0.012 uatom.
    assert_eq!(fee(RECIPIENT).await, "0.001176");
    let unnamed = wallet
        .service
        .preview_cosmos_send(Chain::CosmosHub, SENDER, None, None)
        .await
        .unwrap()
        .estimated_network_fee;
    assert_ne!(unnamed, "0.001176");
    assert_eq!(fee("").await, unnamed);
}

/// The composer's quote simulates the transfer with the memo entered: a
/// short memo costs less gas than the longest the network takes, which a
/// quote with no memo known prices, and no memo less still. The maximum it
/// offers builds with that memo and leaves nothing over, and the review and
/// the build state and pay the fee for that memo (a quote priced on the
/// longest memo made the build pay that, the higher of the two).
#[tokio::test]
async fn the_composers_quote_is_priced_on_the_memo_entered() {
    let state = Chain_::new();
    state.gas_per_byte.store(10, Ordering::SeqCst);
    let server = mock(state.clone()).await;
    let wallet = Wallet::import(Chain::CosmosHub, &server.uri(), Secret::Phrase(PHRASE)).await;
    let mut held = wallet.service.stored_wallet(&wallet.id).await.unwrap();
    let mut coin = Chain::CosmosHub.native_holding_template();
    coin.amount = "5".into();
    let holding = coin.deployment_id();
    held.holdings = vec![coin];
    wallet.service.upsert_wallet(held).await.unwrap();
    let quote = |text: Option<&str>| {
        let service = wallet.service.clone();
        let (id, holding) = (wallet.id.clone(), holding.clone());
        let memo = text.and_then(memo);
        async move {
            service
                .preview_owned_send(id, holding, "1".into(), RECIPIENT.into(), None, None, memo)
                .await
                .unwrap()
                .unwrap()
                .preview
        }
    };
    let units = |fee: &str| crate::amount::decimal::to_units(fee, 6).unwrap();
    let short = quote(Some("104857600")).await;
    let none = quote(None).await;
    let longest = wallet
        .service
        .preview_cosmos_send(Chain::CosmosHub, SENDER, Some(RECIPIENT), None)
        .await
        .unwrap();
    let fee = units(&short.estimated_network_fee);
    assert!(units(&none.estimated_network_fee) < fee);
    assert!(fee < units(&longest.estimated_network_fee));
    assert_eq!(
        short.fee_basis.unwrap().template,
        "Simulated gas at the network's gas price; vesting coins excluded"
    );
    // A memo the build refuses, past the Hub's 512 bytes, is priced as the
    // longest.
    assert_eq!(
        quote(Some(&"9".repeat(513))).await.estimated_network_fee,
        longest.estimated_network_fee
    );

    let input = crate::service::send_review::SendReviewInput {
        wallet_id: wallet.id.clone(),
        holding_key: holding,
        amount: short.max_sendable.clone(),
        destination: RECIPIENT.into(),
        overrides: None,
        memo: memo("104857600"),
        options: None,
    };
    let review = wallet
        .service
        .review_owned_send(input.clone())
        .await
        .unwrap();
    assert_eq!(
        review.request.fee_amount,
        Some(short.estimated_network_fee.clone())
    );
    let built = wallet.service.build_owned_send(input).await.unwrap();
    assert_eq!(
        built.review.network_fee.as_ref().unwrap().amount,
        short.estimated_network_fee
    );
    let PreparedPayload::Cosmos(prepared) = wallet.service.prepared_payload(&built).await else {
        panic!("not a Cosmos transfer");
    };
    assert_eq!(prepared.memo, "104857600");
    assert_eq!(prepared.fee, fee);
    assert_eq!(prepared.amount + prepared.fee, 5_000_000);
}

/// A Cosmos SDK chain charges the whole fee: a fee market price or a
/// simulated gas far above the network's own, and a reviewed fee past what
/// both allow, are refused and nothing is built.
#[tokio::test]
async fn a_fee_far_above_the_networks_own_is_refused() {
    let state = Chain_::new();
    let server = mock(state.clone()).await;
    let wallet = Wallet::import(Chain::CosmosHub, &server.uri(), Secret::Phrase(PHRASE)).await;
    let build = |fee: Option<&str>| {
        let mut request = wallet.request(RECIPIENT, "1.5");
        request.fee_amount = fee.map(str::to_string);
        wallet.build(request)
    };
    // The market's price and a fifth more is paid up to a hundred times the
    // 0.01 uatom floor, and no further.
    state.market_price_micro.store(833_333, Ordering::SeqCst);
    build(None).await.unwrap();
    state.market_price_micro.store(833_334, Ordering::SeqCst);
    let error = refusal(build(None).await);
    assert!(error.contains("100 times its usual gas price"), "{error}");
    state.market_price_micro.store(10_000, Ordering::SeqCst);

    // Five times the 100,000 gas a transfer is assumed to use, and one more.
    state.gas_used.store(500_000, Ordering::SeqCst);
    build(None).await.unwrap();
    state.gas_used.store(500_001, Ordering::SeqCst);
    let error = refusal(build(None).await);
    assert!(error.contains("500001 gas"), "{error}");
    state.gas_used.store(70_000, Ordering::SeqCst);

    // 98,000 gas at a hundred times the floor is 0.098 ATOM.
    build(Some("0.098")).await.unwrap();
    let error = refusal(build(Some("0.098001")).await);
    assert!(error.contains("above the most Spectra pays"), "{error}");
    assert_eq!(wallet.service.list_sends().await.unwrap().len(), 3);
}
