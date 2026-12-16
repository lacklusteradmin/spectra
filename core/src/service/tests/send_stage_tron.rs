//! Transfers against a Tron node: TRC-10 history read page by page through
//! TronGrid's fingerprints, and a TRX, TRC-10 or TRC-20 send refused — at
//! build, at signing and at broadcast — for whatever the network would
//! refuse it for, or burn its fee on, at that moment.
use super::*;
use crate::send::stages::{SendArtifact, SendStage};
use crate::service::HistoryRefreshScope;
use crate::service::send_stage_support::{Secret, Wallet, node_at, refusal};
use serde_json::{Value, json};
use std::sync::Mutex;

const TOKEN: &str = "1009999";
const TRC20: &str = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
/// The energy a TRC-20 transfer to an address holding none of the token
/// uses beyond one to a holder, as mainnet's USDT does.
const NEW_HOLDER_ENERGY: u64 = 66_000;

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/trc10-send-vectors.json"
    ))
    .unwrap()
}

/// The `41`-prefixed hex of a base58 Tron address.
fn hex_address(address: &str) -> String {
    format!(
        "41{}",
        crate::derivation::tron::tron_base58_to_evm_hex(address).unwrap()
    )
}

/// The ledger the node reads from: the token's precision, what the owner
/// holds of it and of TRX, and what the recipient holds of it; the owner's
/// free bandwidth used today of its 600, its staked bandwidth and its staked
/// energy left; whether the recipient is on the network; and the energy a
/// TRC-20 transfer to it uses, `None` where the contract reverts it.
struct Ledger {
    decimals: u8,
    balance: u64,
    native: u64,
    recipient_balance: u64,
    free_bandwidth_used: u64,
    staked_bandwidth: u64,
    energy: u64,
    recipient_on_network: bool,
    transfer_energy: Option<u64>,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            decimals: 2,
            balance: 22_345,
            native: 10_000_000,
            recipient_balance: 0,
            free_bandwidth_used: 0,
            staked_bandwidth: 0,
            energy: 0,
            recipient_on_network: true,
            transfer_energy: Some(64_285),
        }
    }
}

/// A TRC-20 contract's answer to a constant call of `selector` with
/// `parameter`.
fn trc20_call(ledger: &Ledger, selector: &str, parameter: &str) -> Value {
    let word = |value: u64| format!("{value:064x}");
    let completed =
        |result: String| json!({"result": {"result": true}, "constant_result": [result]});
    match selector {
        "decimals()" => completed(word(6)),
        "symbol()" => completed(format!(
            "{}{}{:0<64}",
            word(32),
            word(4),
            hex::encode("USDT")
        )),
        "balanceOf(address)" => completed(word(ledger.balance)),
        "transfer(address,uint256)" => {
            let new_holder = parameter[24..64]
                == crate::derivation::tron::tron_base58_to_evm_hex(
                    crate::send::tron::NEW_TOKEN_HOLDER,
                )
                .unwrap();
            match ledger.transfer_energy {
                Some(energy) => json!({"result": {"result": true}, "constant_result": [word(1)],
                    "energy_used": energy + if new_holder { NEW_HOLDER_ENERGY } else { 0 },
                    "transaction": {"ret": [{}]}}),
                None => json!({"result": {"result": true, "message": "REVERT opcode executed"},
                    "constant_result": [""], "energy_used": 8_624,
                    "transaction": {"ret": [{"ret": "FAILED"}]}}),
            }
        }
        other => panic!("unexpected TRC-20 call {other}"),
    }
}

/// A TronGrid transfer of `amount` of the token, newest first by `time`.
fn transfer(hash: &str, time: u64, from: &str, to: &str, amount: u64) -> Value {
    json!({"txID": hash.repeat(32), "block_timestamp": time, "ret": [{"contractRet": "SUCCESS"}],
        "raw_data": {"contract": [{"type": "TransferAssetContract", "parameter": {"value": {
            "asset_name": hex::encode(TOKEN), "amount": amount,
            "owner_address": hex_address(from), "to_address": hex_address(to)}}}]}})
}

/// A Tron node, with its TronGrid account API under `/v1/accounts`.
async fn tron(ledger: Arc<Mutex<Ledger>>) -> wiremock::MockServer {
    let fixture = fixture();
    let owner = fixture["owner"].as_str().unwrap().to_string();
    let receiver = fixture["receiver"].as_str().unwrap().to_string();
    node_at(move |url, body| {
        let ledger = ledger.lock().unwrap();
        Some(match url.path() {
            "/wallet/getblockbynum" => {
                json!({"blockID": Chain::Tron.tron_genesis_block_id().unwrap()})
            }
            "/wallet/getnowblock" => json!({"blockID": fixture["block"]["id"],
                "block_header": {"raw_data": {"number": fixture["block"]["number"]}}}),
            "/wallet/getassetissuebyid" => json!({"id": TOKEN, "name": hex::encode("LegacyTest"),
                "abbr": hex::encode("T10"), "precision": ledger.decimals}),
            "/wallet/getaccount" if body["address"] == owner.as_str() => json!({"address": owner,
                "balance": ledger.native, "assetV2": [{"key": TOKEN, "value": ledger.balance}]}),
            "/wallet/getaccount" if !ledger.recipient_on_network => json!({}),
            "/wallet/getaccount" => json!({"address": body["address"], "balance": 1,
                "assetV2": [{"key": TOKEN, "value": ledger.recipient_balance}]}),
            "/wallet/getaccountresource" if body["address"] == owner.as_str() => {
                json!({"freeNetLimit": 600, "freeNetUsed": ledger.free_bandwidth_used,
                    "NetLimit": ledger.staked_bandwidth, "EnergyLimit": ledger.energy})
            }
            "/wallet/getchainparameters" => json!({"chainParameter": [
                {"key": "getTransactionFee", "value": 1000},
                {"key": "getEnergyFee", "value": 100},
                {"key": "getCreateAccountFee", "value": 100_000},
                {"key": "getCreateNewAccountBandwidthRate", "value": 1},
                {"key": "getCreateNewAccountFeeInSystemContract", "value": 1_000_000}]}),
            "/wallet/triggerconstantcontract" if body["contract_address"] == TRC20 => trc20_call(
                &ledger,
                body["function_selector"].as_str().unwrap(),
                body["parameter"].as_str().unwrap_or_default(),
            ),
            "/wallet/broadcasthex" => json!({"result": true}),
            path if path == format!("/v1/accounts/{owner}/transactions/trc20") => {
                json!({"data": []})
            }
            // The newest transfer first; the one before it behind the
            // fingerprint the first page names, and nothing after that.
            path if path == format!("/v1/accounts/{owner}/transactions") => {
                if url
                    .query_pairs()
                    .any(|(key, value)| key == "fingerprint" && value == "older")
                {
                    json!({"data": [transfer("aa", 1_700_000_000_000, &owner, &receiver, 123)]})
                } else {
                    json!({"data": [transfer("bb", 1_700_000_001_000, &receiver, &owner, 250)],
                        "meta": {"fingerprint": "older"}})
                }
            }
            // Another account's history, which a review reads: none.
            path if path.starts_with("/v1/accounts/") => json!({"data": []}),
            other => panic!("unexpected Tron request {other}"),
        })
    })
    .await
}

async fn wallet() -> (Wallet, wiremock::MockServer, Arc<Mutex<Ledger>>) {
    let ledger = Arc::new(Mutex::new(Ledger::default()));
    let server = tron(ledger.clone()).await;
    let wallet = Wallet::import(
        Chain::Tron,
        &server.uri(),
        Secret::Key(fixture()["key"].as_str().unwrap()),
    )
    .await;
    wallet
        .add_endpoint("trongrid-v1", &format!("{}/v1/accounts", server.uri()))
        .await;
    (wallet, server, ledger)
}

/// A send of 123.45 of the token, at its two places.
fn send(wallet: &Wallet) -> crate::send::SendExecutionRequest {
    wallet.token_request(fixture()["receiver"].as_str().unwrap(), "123.45", TOKEN, 2)
}

/// Each page saves what it read and keeps TronGrid's fingerprint for the
/// next; the page with none is the last.
#[tokio::test]
async fn trc10_history_is_read_through_each_fingerprint_until_none_is_left() {
    let (wallet, _server, _) = wallet().await;
    let page = |load_more| {
        let service = wallet.service.clone();
        let id = wallet.id.clone();
        async move {
            service
                .refresh_history(
                    HistoryRefreshScope::Wallets {
                        wallet_ids: vec![id],
                    },
                    load_more,
                    Some(50),
                    0.0,
                )
                .await
                .unwrap()
                .remove(0)
                .outcome
                .unwrap()
        }
    };
    let first = page(false).await;
    assert_eq!((first.added, first.exhausted), (1, false));
    let second = page(true).await;
    assert_eq!((second.added, second.exhausted), (1, true));
    let mut amounts: Vec<_> = wallet
        .service
        .fetch_all_history_records()
        .await
        .unwrap()
        .into_iter()
        .map(|row| (row.transaction_hash.unwrap(), row.amount))
        .collect();
    amounts.sort();
    assert_eq!(
        amounts,
        [
            ("aa".repeat(32), "1.23".to_string()),
            ("bb".repeat(32), "2.5".to_string())
        ]
    );
}

/// A token whose precision is not the reviewed one, a balance short of the
/// amount, TRX short of the bandwidth and activation budget, or a recipient
/// the amount would carry past int64: each is refused before anything is
/// stored.
#[tokio::test]
async fn a_trc10_send_the_network_would_refuse_is_never_built() {
    let (wallet, _server, ledger) = wallet().await;
    type Change = fn(&mut Ledger);
    let cases: [(Change, &str); 4] = [
        (|l| l.decimals = 3, "decimals changed"),
        (|l| l.balance = 0, "Insufficient TRC-10 token balance"),
        (
            |l| l.native = 0,
            "Insufficient TRX for the TRC-10 bandwidth and account activation budget",
        ),
        (
            |l| l.recipient_balance = i64::MAX as u64,
            "TRC-10 recipient balance would exceed the protocol range",
        ),
    ];
    for (change, words) in cases {
        *ledger.lock().unwrap() = Ledger::default();
        change(&mut ledger.lock().unwrap());
        let error = refusal(wallet.build(send(&wallet)).await);
        assert!(error.contains(words), "{words}: {error}");
        assert!(wallet.built_nothing().await, "{words}");
    }
}

/// What was true at review is read again: at signing the precision and the
/// balance, at the first broadcast the TRX that pays for it.
#[tokio::test]
async fn a_reviewed_trc10_send_is_refused_when_its_funds_change_before_signing_or_broadcast() {
    let (wallet, server, ledger) = wallet().await;
    let built = wallet.build(send(&wallet)).await.unwrap();
    type Change = fn(&mut Ledger);
    let cases: [(Change, &str); 2] = [
        (|l| l.decimals = 3, "TRC-10 precision changed"),
        (|l| l.balance = 0, "Insufficient TRC-10 token balance"),
    ];
    for (change, words) in cases {
        *ledger.lock().unwrap() = Ledger::default();
        change(&mut ledger.lock().unwrap());
        let error = refusal(wallet.sign(&built).await);
        assert!(error.contains(words), "{words}: {error}");
        assert_eq!(wallet.stored(&built).await.stage, SendStage::Prepared);
    }
    *ledger.lock().unwrap() = Ledger::default();
    let signed = wallet.sign(&built).await.unwrap();
    ledger.lock().unwrap().native = 0;
    let error = refusal(wallet.broadcast(&signed).await);
    assert!(error.contains("Insufficient TRX"), "{error}");
    assert!(
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .all(|request| request.url.path() != "/wallet/broadcasthex")
    );
    assert!(wallet.stored(&signed).await.attempts.is_empty());
}

fn receiver() -> String {
    fixture()["receiver"].as_str().unwrap().to_string()
}

/// The fee a built send's review states: what its transfer burns.
async fn fee(wallet: &Wallet, built: &SendArtifact) -> String {
    wallet
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap()
        .request
        .fee_amount
        .unwrap()
}

/// The owner's preview of `contract`'s token, or of TRX for none.
async fn preview(wallet: &Wallet, symbol: &str, contract: &str) -> (String, String) {
    let preview = wallet
        .service
        .fetch_tron_send_preview(
            Chain::Tron,
            wallet.address.clone(),
            symbol.into(),
            contract.into(),
            None,
        )
        .await
        .unwrap();
    (preview.max_sendable, preview.estimated_network_fee)
}

/// A TRX transfer is built only while the balance pays its amount and what
/// it burns. The preview names no recipient, so its maximum is what can be
/// sent to an account not yet on the network, which costs 1 TRX to activate
/// and 0.1 TRX burned in place of free bandwidth: that maximum builds to
/// such an account and a sun more does not. To an account on the network,
/// free bandwidth pays and the whole balance builds with no burn, until the
/// free bandwidth is spent.
#[tokio::test]
async fn a_trx_send_is_built_only_while_the_balance_pays_its_amount_and_burn() {
    let (wallet, _server, ledger) = wallet().await;
    ledger.lock().unwrap().recipient_on_network = false;
    assert_eq!(
        preview(&wallet, "TRX", "").await,
        ("8.9".to_string(), "1.1".to_string())
    );
    let built = wallet
        .build(wallet.request(&receiver(), "8.9"))
        .await
        .unwrap();
    assert_eq!(fee(&wallet, &built).await, "1.1");
    let error = refusal(wallet.build(wallet.request(&receiver(), "8.900001")).await);
    assert_eq!(
        error,
        "Insufficient TRX for the amount plus the network fee (requires 10.000001 TRX)."
    );

    ledger.lock().unwrap().recipient_on_network = true;
    let built = wallet
        .build(wallet.request(&receiver(), "10"))
        .await
        .unwrap();
    assert_eq!(fee(&wallet, &built).await, "0");
    ledger.lock().unwrap().free_bandwidth_used = 600;
    let error = refusal(wallet.build(wallet.request(&receiver(), "10")).await);
    assert!(
        error.starts_with("Insufficient TRX for the amount plus the network fee"),
        "{error}"
    );
}

/// What a TRX transfer burns is read again at signing: refused once it is
/// more than the review stated, or once the balance no longer pays it with
/// the amount; and the balance again at the first broadcast.
#[tokio::test]
async fn a_reviewed_trx_send_is_refused_when_its_burn_or_funds_change_before_signing_or_broadcast()
{
    let (wallet, server, ledger) = wallet().await;
    let built = wallet
        .build(wallet.request(&receiver(), "1"))
        .await
        .unwrap();
    type Change = fn(&mut Ledger);
    let cases: [(Change, &str); 3] = [
        (
            |l| l.free_bandwidth_used = 600,
            "Network fee changed; build and review again",
        ),
        (
            |l| l.recipient_on_network = false,
            "Network fee changed; build and review again",
        ),
        (|l| l.native = 999_999, "Insufficient TRX"),
    ];
    for (change, words) in cases {
        *ledger.lock().unwrap() = Ledger::default();
        change(&mut ledger.lock().unwrap());
        let error = refusal(wallet.sign(&built).await);
        assert!(error.contains(words), "{words}: {error}");
        assert_eq!(wallet.stored(&built).await.stage, SendStage::Prepared);
    }
    *ledger.lock().unwrap() = Ledger::default();
    let signed = wallet.sign(&built).await.unwrap();
    ledger.lock().unwrap().native = 999_999;
    let error = refusal(wallet.broadcast(&signed).await);
    assert!(error.contains("Insufficient TRX"), "{error}");
    assert!(
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .all(|request| request.url.path() != "/wallet/broadcasthex")
    );
    assert!(wallet.stored(&signed).await.attempts.is_empty());
}

/// A TRC-20 transfer burns the energy its call uses beyond the account's
/// staked energy, at the network's price, and its review says so. The
/// preview names no recipient and prices one holding none of the token,
/// whose call uses more. One the network would fail and still charge for is
/// never built: a call the contract reverts, one needing energy worth more
/// than the 100 TRX fee limit, and one whose TRX does not pay the burn.
#[tokio::test]
async fn a_trc20_send_burns_the_energy_it_lacks_and_one_the_network_would_fail_is_never_built() {
    let (wallet, _server, ledger) = wallet().await;
    let send = || wallet.token_request(&receiver(), "0.01", TRC20, 6);
    assert_eq!(
        preview(&wallet, "USDT", TRC20).await,
        ("0.022345".to_string(), "13.0285".to_string())
    );
    let built = wallet.build(send()).await.unwrap();
    assert_eq!(fee(&wallet, &built).await, "6.4285");
    ledger.lock().unwrap().energy = 60_000;
    let built = wallet.build(send()).await.unwrap();
    assert_eq!(fee(&wallet, &built).await, "0.4285");

    // Each is refused at build, nothing more being stored, and the first two
    // in the preview too, whose call to an address new to the token uses
    // 66,000 energy more. A balance short of the burn is the quote's to
    // refuse, not the preview's.
    type Change = fn(&mut Ledger);
    let reverts =
        "The token contract refuses this transfer: sent, it would fail and still burn its fee.";
    let cases: [(Change, &str, &str); 3] = [
        (|l| l.transfer_energy = None, reverts, reverts),
        (
            |l| l.transfer_energy = Some(1_000_001),
            "This transfer would use energy worth 100.0001 TRX, more than the 100 TRX a token transfer may burn.",
            "This transfer would use energy worth 106.6001 TRX, more than the 100 TRX a token transfer may burn.",
        ),
        (
            |l| l.native = 6_428_499,
            "Insufficient TRX for the TRON network fee (6.7735 TRX).",
            "",
        ),
    ];
    for (change, built, previewed) in cases {
        *ledger.lock().unwrap() = Ledger::default();
        change(&mut ledger.lock().unwrap());
        assert_eq!(refusal(wallet.build(send()).await), built);
        assert_eq!(
            wallet.service.list_sends().await.unwrap().len(),
            2,
            "{built}"
        );
        let preview = wallet
            .service
            .fetch_tron_send_preview(
                Chain::Tron,
                wallet.address.clone(),
                "USDT".into(),
                TRC20.into(),
                None,
            )
            .await;
        if previewed.is_empty() {
            preview.unwrap();
        } else {
            assert_eq!(refusal(preview), previewed);
        }
    }
}

/// A TRC-20 transfer whose bandwidth free bandwidth alone pays for must hold
/// that bandwidth at full price, 0.345 TRX, beside the 6.4285 TRX it burns:
/// once the network's shared pool of free bandwidth is spent, the bandwidth
/// is burned before the call runs, and a balance then short of the energy
/// lands a call that runs out of it. A balance from the burn up to that much
/// more is refused at build, and at signing and broadcast once it falls
/// there; with staked bandwidth paying it builds, as does a balance holding
/// both. Its review states the burn alone.
#[tokio::test]
async fn a_trc20_send_on_free_bandwidth_alone_holds_its_bandwidth_beside_its_burn() {
    let (wallet, server, ledger) = wallet().await;
    let send = || wallet.token_request(&receiver(), "0.01", TRC20, 6);
    let short = "Insufficient TRX for the TRON network fee (6.7735 TRX).";
    for native in [6_428_500, 6_773_499] {
        ledger.lock().unwrap().native = native;
        assert_eq!(refusal(wallet.build(send()).await), short, "{native}");
    }
    ledger.lock().unwrap().staked_bandwidth = 1_000;
    let staked = wallet.build(send()).await.unwrap();
    assert_eq!(fee(&wallet, &staked).await, "6.4285");

    ledger.lock().unwrap().staked_bandwidth = 0;
    ledger.lock().unwrap().native = 6_773_500;
    let built = wallet.build(send()).await.unwrap();
    assert_eq!(fee(&wallet, &built).await, "6.4285");
    ledger.lock().unwrap().native = 6_773_499;
    assert_eq!(refusal(wallet.sign(&built).await), short);
    assert_eq!(wallet.stored(&built).await.stage, SendStage::Prepared);
    ledger.lock().unwrap().native = 6_773_500;
    let signed = wallet.sign(&built).await.unwrap();
    ledger.lock().unwrap().native = 6_773_499;
    assert_eq!(refusal(wallet.broadcast(&signed).await), short);
    assert!(
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .all(|request| request.url.path() != "/wallet/broadcasthex")
    );
}

/// A reviewed TRC-20 transfer is refused at signing once its call would
/// revert, or would burn more than the review stated.
#[tokio::test]
async fn a_reviewed_trc20_send_is_refused_when_its_call_or_burn_changes_before_signing() {
    let (wallet, _server, ledger) = wallet().await;
    let built = wallet
        .build(wallet.token_request(&receiver(), "0.01", TRC20, 6))
        .await
        .unwrap();
    type Change = fn(&mut Ledger);
    let cases: [(Change, &str); 2] = [
        (|l| l.transfer_energy = None, "refuses this transfer"),
        (
            |l| l.transfer_energy = Some(64_286),
            "Network fee changed; build and review again",
        ),
    ];
    for (change, words) in cases {
        *ledger.lock().unwrap() = Ledger::default();
        change(&mut ledger.lock().unwrap());
        let error = refusal(wallet.sign(&built).await);
        assert!(error.contains(words), "{words}: {error}");
        assert_eq!(wallet.stored(&built).await.stage, SendStage::Prepared);
    }
    *ledger.lock().unwrap() = Ledger::default();
    assert_eq!(wallet.sign(&built).await.unwrap().stage, SendStage::Signed);
}

/// A quote for `amount` of the wallet's `holding` to `destination` (none
/// when empty), as the composer asks for it.
async fn quote(
    wallet: &Wallet,
    holding: &str,
    amount: &str,
    destination: &str,
) -> crate::send::preview_types::SendPreview {
    wallet
        .service
        .preview_owned_send(
            wallet.id.clone(),
            holding.into(),
            amount.into(),
            destination.into(),
            None,
            None,
            None,
        )
        .await
        .unwrap()
        .unwrap()
        .preview
}

/// A TRX quote prices the recipient named, as the build does: to an account
/// on the network, paid for by free bandwidth, it burns nothing and the
/// whole balance can be sent; to one not yet on the network, it burns 1 TRX
/// to activate it and 0.1 TRX in place of the bandwidth. With none named it
/// is the costlier. The whole balance to an account on the network is
/// reviewed and built (quoted at the costlier recipient, it was refused as
/// short of the fee).
#[tokio::test]
async fn a_trx_quote_prices_the_recipient_named() {
    let (wallet, _server, ledger) = wallet().await;
    let mut state = wallet.service.stored_wallet(&wallet.id).await.unwrap();
    let mut coin = Chain::Tron.native_holding_template();
    coin.amount = "10".into();
    let holding_key = coin.deployment_id();
    state.holdings = vec![coin];
    wallet.service.upsert_wallet(state).await.unwrap();
    let priced = |quote: crate::send::preview_types::SendPreview| {
        (quote.estimated_network_fee, quote.max_sendable)
    };
    let on_network = ("0".to_string(), "10".to_string());
    let new_account = ("1.1".to_string(), "8.9".to_string());
    assert_eq!(
        priced(quote(&wallet, &holding_key, "1", &receiver()).await),
        on_network
    );
    assert_eq!(
        priced(quote(&wallet, &holding_key, "1", "").await),
        new_account
    );
    ledger.lock().unwrap().recipient_on_network = false;
    assert_eq!(
        priced(quote(&wallet, &holding_key, "1", &receiver()).await),
        new_account
    );
    ledger.lock().unwrap().recipient_on_network = true;
    let input = crate::service::send_review::SendReviewInput {
        wallet_id: wallet.id.clone(),
        holding_key,
        amount: "10".into(),
        destination: receiver(),
        overrides: None,
        memo: None,
        options: None,
    };
    let review = wallet
        .service
        .review_owned_send(input.clone())
        .await
        .unwrap();
    assert_eq!(review.preview.unwrap().estimated_network_fee, "0");
    let built = wallet.service.build_owned_send(input).await.unwrap();
    assert_eq!(fee(&wallet, &built).await, "0");
    assert_eq!(built.review.network_fee.unwrap().amount, "0");
}

/// A TRC-20 quote prices the call of the transfer to the recipient named,
/// of the amount entered up to the balance: to a holder of the token, the
/// 64,285 energy it uses burn 6.4285 TRX, where with none named the call to
/// an address new to the token is priced, 66,000 energy more.
#[tokio::test]
async fn a_trc20_quote_prices_the_call_to_the_recipient_named() {
    let (wallet, server, _) = wallet().await;
    let holding = wallet.hold_token("TRC-20", TRC20, 6, "0.022345").await;
    let transfers = || async {
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter_map(|request| {
                let body: Value = serde_json::from_slice(&request.body).ok()?;
                (body["function_selector"] == "transfer(address,uint256)")
                    .then(|| body["parameter"].as_str().unwrap().to_string())
            })
            .collect::<Vec<_>>()
    };
    let call = |to: &str, amount: u64| {
        format!(
            "{:0>64}{amount:064x}",
            crate::derivation::tron::tron_base58_to_evm_hex(to).unwrap()
        )
    };
    let named = quote(&wallet, &holding, "0.01", &receiver()).await;
    assert_eq!(named.estimated_network_fee, "6.4285");
    assert_eq!(named.max_sendable, "0.022345");
    assert_eq!(transfers().await, [call(&receiver(), 10_000)]);
    // More than the balance is the quote's to refuse, not the call's.
    quote(&wallet, &holding, "1", &receiver()).await;
    assert_eq!(
        transfers().await.last().unwrap(),
        &call(&receiver(), 22_345)
    );
    let unnamed = quote(&wallet, &holding, "0.01", "").await;
    assert_eq!(unnamed.estimated_network_fee, "13.0285");
}

/// A quote whose bandwidth free bandwidth alone pays for says what the
/// transfer burns once the network's shared pool of free bandwidth is
/// spent: its bandwidth points at 1,000 sun, 268 for a TRX transfer and 345
/// for a TRC-20 transfer. Not where staked bandwidth pays, where the free
/// bandwidth is spent and the points are burned anyway, nor for a TRX
/// transfer priced as creating its recipient.
#[tokio::test]
async fn a_quote_resting_on_free_bandwidth_states_its_burn_once_the_shared_pool_is_spent() {
    let (wallet, _server, ledger) = wallet().await;
    let usdt = wallet.hold_token("TRC-20", TRC20, 6, "0.022345").await;
    let mut state = wallet.service.stored_wallet(&wallet.id).await.unwrap();
    let mut coin = Chain::Tron.native_holding_template();
    coin.amount = "10".into();
    let trx = coin.deployment_id();
    state.holdings.push(coin);
    wallet.service.upsert_wallet(state).await.unwrap();
    let told = |quote: crate::send::preview_types::SendPreview| {
        (
            quote.estimated_network_fee,
            quote.fee_basis.unwrap().to_string(),
        )
    };
    let pair = |fee: &str, basis: &str| (fee.to_string(), basis.to_string());
    let trx_lacks = "Bandwidth the account lacks, or activating a recipient not yet on the network";
    let usdt_lacks = "Energy and bandwidth the account lacks for this transfer";

    assert_eq!(
        told(quote(&wallet, &trx, "1", &receiver()).await),
        pair(
            "0",
            "Free bandwidth pays for this transfer; if the network's shared pool of free bandwidth is spent it burns 0.268 TRX, or is not sent where the balance does not pay that too"
        )
    );
    assert_eq!(
        told(quote(&wallet, &usdt, "0.01", &receiver()).await),
        pair(
            "6.4285",
            "Energy the account lacks for this transfer; free bandwidth pays for its bandwidth, which burns 0.345 TRX more if the network's shared pool of free bandwidth is spent"
        )
    );
    assert_eq!(
        told(quote(&wallet, &usdt, "0.01", "").await),
        pair(
            "13.0285",
            "Energy the account lacks, for a recipient new to the token; free bandwidth pays for its bandwidth, which burns 0.345 TRX more if the network's shared pool of free bandwidth is spent"
        )
    );
    // Creating the recipient, named or the costlier with none named.
    assert_eq!(
        told(quote(&wallet, &trx, "1", "").await),
        pair("1.1", trx_lacks)
    );
    ledger.lock().unwrap().recipient_on_network = false;
    assert_eq!(
        told(quote(&wallet, &trx, "1", &receiver()).await),
        pair("1.1", trx_lacks)
    );
    ledger.lock().unwrap().recipient_on_network = true;

    ledger.lock().unwrap().staked_bandwidth = 1_000;
    assert_eq!(
        told(quote(&wallet, &trx, "1", &receiver()).await),
        pair("0", trx_lacks)
    );
    assert_eq!(
        told(quote(&wallet, &usdt, "0.01", &receiver()).await),
        pair("6.4285", usdt_lacks)
    );

    ledger.lock().unwrap().staked_bandwidth = 0;
    ledger.lock().unwrap().free_bandwidth_used = 600;
    assert_eq!(
        told(quote(&wallet, &trx, "1", &receiver()).await),
        pair("0.268", trx_lacks)
    );
    assert_eq!(
        told(quote(&wallet, &usdt, "0.01", &receiver()).await),
        pair("6.7735", usdt_lacks)
    );
}

/// A TRC-10 quote prices the recipient named, as the build does: to an
/// account on the network, its 512 bytes of bandwidth priced as paid, 0.512
/// TRX; to one not yet on the network, or with none named, both activation
/// fees, 1.1 TRX. An account whose TRX pays the bandwidth but not the
/// activation is quoted for a recipient on the network (quoted at the
/// activation fees whatever the recipient, it was refused).
#[tokio::test]
async fn a_trc10_quote_prices_the_recipient_named() {
    let (wallet, _server, ledger) = wallet().await;
    let holding = wallet.hold_token("TRC-10", TOKEN, 2, "223.45").await;
    let priced = |quote: crate::send::preview_types::SendPreview| {
        (
            quote.estimated_network_fee,
            quote.fee_basis.unwrap().template,
        )
    };
    let on_network = (
        "0.512".to_string(),
        "TRC-10 paid bandwidth, or activating a recipient not yet on the network".to_string(),
    );
    assert_eq!(
        priced(quote(&wallet, &holding, "1", &receiver()).await),
        on_network
    );
    assert_eq!(
        priced(quote(&wallet, &holding, "1", "").await),
        (
            "1.1".to_string(),
            "TRC-10 paid bandwidth and account activation upper bound".to_string()
        )
    );
    ledger.lock().unwrap().recipient_on_network = false;
    assert_eq!(
        quote(&wallet, &holding, "1", &receiver())
            .await
            .estimated_network_fee,
        "1.1"
    );
    ledger.lock().unwrap().recipient_on_network = true;
    ledger.lock().unwrap().native = 600_000;
    assert_eq!(
        priced(quote(&wallet, &holding, "1", &receiver()).await),
        on_network
    );
    let unnamed = wallet
        .service
        .preview_owned_send(
            wallet.id.clone(),
            holding,
            "1".into(),
            String::new(),
            None,
            None,
            None,
        )
        .await;
    assert_eq!(
        refusal(unnamed),
        "Insufficient TRX for the TRC-10 bandwidth and account activation budget"
    );
}
