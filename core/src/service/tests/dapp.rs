use super::*;
use crate::service::send_stage_support::{Secret, Wallet, node, refusal};
use std::sync::{Arc, Mutex};
use wiremock::{Mock, ResponseTemplate, matchers::path};

const ORIGIN: &str = "https://dapp.example";

fn vectors() -> Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/cardano-dapp.json")).unwrap()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap().to_string()
}

/// The ABANDON wallet on a mock Koios: its own address and its change
/// address at 1/0 hold four outputs between them, and `utxo_info` knows
/// every output the vectors' transactions spend; `spent` marks the
/// wallet's first output spent.
async fn connected_wallet(spent: Arc<Mutex<bool>>) -> (Wallet, wiremock::MockServer) {
    let vectors = vectors();
    let phrase = text(&vectors["phrase"]);
    let rows = vectors["outputs"].as_array().unwrap().clone();
    let (own, second, reward) = (
        text(&vectors["own"]),
        text(&vectors["second"]),
        text(&vectors["reward"]),
    );
    let server = node(move |path, body| {
        let mut rows = rows.clone();
        rows[0]["is_spent"] = json!(*spent.lock().unwrap());
        Some(match path {
            "/genesis" => json!([{"networkmagic": "764824073"}]),
            "/account_addresses" => {
                json!([{"stake_address": reward, "addresses": [own, second]}])
            }
            "/address_utxos" => json!(
                rows.iter()
                    .filter(|row| {
                        row["address"] != json!(text(&vectors["script"]))
                            && row["address"] != json!(text(&vectors["stranger"]))
                            && body["_addresses"]
                                .as_array()
                                .unwrap()
                                .contains(&row["address"])
                            && row["is_spent"] == json!(false)
                    })
                    .collect::<Vec<_>>()
            ),
            "/utxo_info" => json!(
                rows.iter()
                    .filter(|row| {
                        body["_utxo_refs"]
                            .as_array()
                            .unwrap()
                            .contains(&json!(format!(
                                "{}#{}",
                                text(&row["tx_hash"]),
                                row["tx_index"]
                            )))
                    })
                    .collect::<Vec<_>>()
            ),
            "/asset_info" => json!([]),
            other => panic!("unexpected Koios request {other}"),
        })
    })
    .await;
    Mock::given(path("/submittx"))
        .respond_with(ResponseTemplate::new(202).set_body_json("ab".repeat(32)))
        .with_priority(1)
        .mount(&server)
        .await;
    let wallet = Wallet::import(Chain::Cardano, &server.uri(), Secret::Phrase(&phrase)).await;
    (wallet, server)
}

fn request(id: u64, method: &str, params: Value) -> String {
    json!({"id": id, "method": method, "params": params}).to_string()
}

impl Wallet {
    async fn ask(&self, origin: &str, request: &str) -> DappReply {
        self.service
            .dapp_request(self.id.clone(), origin.into(), request.into())
            .await
    }

    /// The page's answer to `request`: what core answered it with.
    async fn answered(&self, request: &str) -> Value {
        match self.ask(ORIGIN, request).await {
            DappReply::Answer { json } => serde_json::from_str(&json).unwrap(),
            DappReply::Approval { approval } => panic!("asked for approval: {approval:?}"),
        }
    }

    async fn approval(&self, request: &str) -> DappApproval {
        match self.ask(ORIGIN, request).await {
            DappReply::Approval { approval } => approval,
            DappReply::Answer { json } => panic!("answered: {json}"),
        }
    }

    async fn approve(&self, request: &str, digest: &str) -> Result<Value, SpectraBridgeError> {
        self.service
            .approve_dapp_request(
                self.id.clone(),
                ORIGIN.into(),
                request.into(),
                digest.into(),
                None,
            )
            .await
            .map(|json| serde_json::from_str(&json).unwrap())
    }

    async fn connect(&self) {
        let enable = request(1, "enable", json!([]));
        let approval = self.approval(&enable).await;
        assert_eq!(approval.request, DappApprovalRequest::Connect);
        assert!(!approval.signs);
        assert_eq!(
            self.approve(&enable, &approval.digest).await.unwrap(),
            json!({"id": 1, "result": true})
        );
    }
}

/// A page reads nothing until the user connects it; connecting asks once,
/// and core keeps the connection until the user disconnects it. A declined
/// connection is CIP-30's `Refused`.
#[tokio::test]
async fn a_page_reads_the_wallet_only_once_connected() {
    let (wallet, _server) = connected_wallet(Default::default()).await;
    assert_eq!(
        wallet.answered(&request(7, "isEnabled", json!([]))).await,
        json!({"id": 7, "result": false})
    );
    let balance = request(8, "getBalance", json!([]));
    assert_eq!(wallet.answered(&balance).await["error"]["code"], json!(-3));
    let enable = request(9, "enable", json!([{"extensions": []}]));
    let approval = wallet.approval(&enable).await;
    assert_eq!(
        serde_json::from_str::<Value>(&decline_dapp_request(enable.clone())).unwrap(),
        json!({"id": 9, "error": {"code": -3, "info": "The user declined to connect"}})
    );
    assert!(refusal(wallet.approve(&enable, &"00".repeat(32)).await).contains("changed"));
    assert!(wallet.approve(&enable, &approval.digest).await.is_ok());
    assert_eq!(
        wallet
            .service
            .dapp_connections(wallet.id.clone())
            .await
            .unwrap()[0]
            .origin,
        ORIGIN
    );
    assert_eq!(
        wallet.answered(&request(10, "enable", json!([]))).await,
        json!({"id": 10, "result": true})
    );
    assert!(wallet.answered(&balance).await["result"].is_string());
    // The origin is the platform's, in one spelling; only https connects.
    assert!(matches!(
        wallet.ask("https://DAPP.example:443/", &balance).await,
        DappReply::Answer { json } if json.contains("result")
    ));
    assert!(matches!(
        wallet.ask("https://other.example", &balance).await,
        DappReply::Answer { json } if json.contains("-3")
    ));
    let http = match wallet.ask("http://dapp.example", &balance).await {
        DappReply::Answer { json } => serde_json::from_str::<Value>(&json).unwrap(),
        DappReply::Approval { approval } => panic!("asked for approval: {approval:?}"),
    };
    assert_eq!(http["error"]["code"], json!(-3));
    assert!(http["error"]["info"].as_str().unwrap().contains("https"));
    wallet
        .service
        .disconnect_dapp(wallet.id.clone(), ORIGIN.into())
        .await
        .unwrap();
    assert_eq!(wallet.answered(&balance).await["error"]["code"], json!(-3));
}

/// A connected page reads the wallet's network, addresses, unspent outputs
/// and balance, CIP-30's encoding of each, paginated where it asks.
#[tokio::test]
async fn a_connected_page_reads_addresses_outputs_and_the_balance() {
    let vectors = vectors();
    let (wallet, _server) = connected_wallet(Default::default()).await;
    wallet.connect().await;
    let result = |answer: Value| answer["result"].clone();
    let decode = |bech32: &Value| {
        hex::encode(
            crate::derivation::cardano::decode_cardano_addr_bytes(bech32.as_str().unwrap())
                .unwrap(),
        )
    };
    assert_eq!(
        result(
            wallet
                .answered(&request(1, "getNetworkId", json!([])))
                .await
        ),
        json!(1)
    );
    assert_eq!(
        result(
            wallet
                .answered(&request(1, "getExtensions", json!([])))
                .await
        ),
        json!([])
    );
    assert_eq!(
        result(
            wallet
                .answered(&request(1, "getChangeAddress", json!([])))
                .await
        ),
        vectors["own_hex"]
    );
    assert_eq!(
        result(
            wallet
                .answered(&request(1, "getRewardAddresses", json!([])))
                .await
        ),
        json!([vectors["reward_hex"]])
    );
    assert_eq!(
        result(
            wallet
                .answered(&request(1, "getUsedAddresses", json!([])))
                .await
        ),
        json!([decode(&vectors["own"]), decode(&vectors["second"])])
    );
    assert_eq!(
        result(
            wallet
                .answered(&request(
                    1,
                    "getUsedAddresses",
                    json!([{"page": 1, "limit": 1}])
                ))
                .await
        ),
        json!([decode(&vectors["second"])])
    );
    assert_eq!(
        wallet
            .answered(&request(
                1,
                "getUsedAddresses",
                json!([{"page": 2, "limit": 1}])
            ))
            .await["error"],
        json!({"maxSize": 2})
    );
    assert_eq!(
        result(
            wallet
                .answered(&request(1, "getUnusedAddresses", json!([])))
                .await
        ),
        json!([])
    );
    let utxos = result(wallet.answered(&request(1, "getUtxos", json!([]))).await);
    assert_eq!(utxos.as_array().unwrap().len(), 3);
    assert!(
        utxos
            .as_array()
            .unwrap()
            .contains(&vectors["unspent_output"]["cbor"])
    );
    // An amount: the outputs that reach it, or none.
    let wanted = request(1, "getUtxos", json!([vectors["balance"]]));
    assert_eq!(
        result(wallet.answered(&wanted).await),
        json!([vectors["unspent_output"]["cbor"]])
    );
    let too_much = request(1, "getUtxos", json!(["1b000000e8d4a51000"]));
    assert_eq!(result(wallet.answered(&too_much).await), Value::Null);
    // 20 ADA and the 100 tokens: [20000000, {policy: {name: 100}}].
    let balance = text(&result(
        wallet.answered(&request(1, "getBalance", json!([]))).await,
    ));
    let (lovelace, assets) = crate::send::cardano_dapp::parse_value(&balance).unwrap();
    assert_eq!(
        (lovelace, assets.values().copied().collect::<Vec<_>>()),
        (20_000_000, vec![100])
    );
    // Collateral: a pure-ADA output reaching the amount, at most 5 ADA.
    let collateral = result(
        wallet
            .answered(&request(
                1,
                "getCollateral",
                json!([{"amount": "1a004c4b40"}]),
            ))
            .await,
    );
    assert_eq!(collateral.as_array().unwrap().len(), 1);
    assert_eq!(
        wallet
            .answered(&request(1, "getCollateral", json!([{"amount": 6_000_000}])))
            .await["error"]["code"],
        json!(-1)
    );
    assert_eq!(
        wallet.answered(&request(1, "getNothing", json!([]))).await["error"]["code"],
        json!(-1)
    );
}

/// `signTx` shows what the transaction does to the wallet and signs only
/// once the user approves that review: the wallet's witnesses are the
/// SDK's. A transaction needing another key's signature is refused unless
/// the page asked for a partial signature; one whose input was spent since
/// the review is not signed.
#[tokio::test]
async fn a_dapps_transaction_is_reviewed_then_signed() {
    let vectors = vectors();
    let spent = Arc::new(Mutex::new(false));
    let (wallet, _server) = connected_wallet(spent.clone()).await;
    wallet.connect().await;
    let sign = request(3, "signTx", json!([vectors["dapp"]["transaction"], false]));
    let approval = wallet.approval(&sign).await;
    assert!(approval.signs);
    let DappApprovalRequest::SignTransaction { review } = &approval.request else {
        panic!("{approval:?}");
    };
    assert_eq!(review.transaction_id, text(&vectors["dapp"]["id"]));
    // The stake key's 1.5 ADA of rewards count with the inputs.
    assert_eq!(review.ada_change, "-3.7");
    assert_eq!(review.asset_changes.len(), 1);
    assert_eq!(review.asset_changes[0].amount, "-40");
    assert_eq!(review.asset_changes[0].name.as_deref(), Some("MIN"));
    assert_eq!(review.fee, "0.2");
    assert_eq!(review.outputs.len(), 1);
    assert!(review.outputs[0].is_script);
    assert_eq!(review.outputs[0].address, text(&vectors["script"]));
    assert_eq!(review.outputs[0].ada, "3");
    assert_eq!(review.collateral.as_deref(), Some("0.3"));
    assert_eq!(review.mint[0].name.as_deref(), Some("Spectra"));
    assert_eq!(review.mint[0].amount, "1");
    assert_eq!(
        review.stake_actions,
        [
            DappStakeAction::DelegateVote {
                drep: "drep_always_abstain".into()
            },
            DappStakeAction::Withdraw {
                amount: "1.5".into()
            }
        ]
    );
    assert_eq!(review.message.as_deref(), Some("Swap via a dApp"));
    assert!(review.runs_scripts && !review.others_sign);
    assert_eq!(review.signs_with.len(), 3);
    assert!(review.signs_with.contains(&text(&vectors["reward"])));

    assert_eq!(
        serde_json::from_str::<Value>(&decline_dapp_request(sign.clone())).unwrap()["error"]["code"],
        json!(2)
    );
    let signed = wallet.approve(&sign, &approval.digest).await.unwrap();
    let ours = hex::decode(text(&signed["result"])).unwrap();
    let theirs = hex::decode(text(&vectors["dapp"]["witness_set"])).unwrap();
    let pairs = |set: &[u8]| {
        let value: ciborium::Value = ciborium::from_reader(set).unwrap();
        let mut pairs = format!("{value:?}")
            .split("Array([Bytes(")
            .map(str::to_owned)
            .collect::<Vec<_>>();
        pairs.sort();
        pairs
    };
    assert_eq!(pairs(&ours), pairs(&theirs), "the SDK's witnesses");

    // Another key's input: refused whole, reviewed when partial.
    let stranger = &vectors["with_stranger"]["transaction"];
    let whole = request(4, "signTx", json!([stranger]));
    assert_eq!(wallet.answered(&whole).await["error"]["code"], json!(1));
    let partial = request(4, "signTx", json!([stranger, true]));
    let DappApprovalRequest::SignTransaction { review } = wallet.approval(&partial).await.request
    else {
        panic!();
    };
    assert!(review.others_sign);

    // An input spent since the review.
    *spent.lock().unwrap() = true;
    assert!(refusal(wallet.approve(&sign, &approval.digest).await).contains("already spent"));
}

/// `signData` signs bytes with the key the address names, the SDK's
/// COSE structures: a payment address's or the reward address's. A script's
/// address and an address the wallet does not hold are CIP-30's refusals.
#[tokio::test]
async fn a_page_has_data_signed_by_an_address_it_names() {
    let vectors = vectors();
    let (wallet, _server) = connected_wallet(Default::default()).await;
    wallet.connect().await;
    for (case, address, stake_key) in [
        (&vectors["sign_data"][0], vectors["own_hex"].clone(), false),
        (&vectors["sign_data"][2], vectors["reward"].clone(), true),
    ] {
        let sign = request(5, "signData", json!([address, case["payload"]]));
        let approval = wallet.approval(&sign).await;
        let DappApprovalRequest::SignData { review } = &approval.request else {
            panic!("{approval:?}");
        };
        assert_eq!(review.stake_key, stake_key);
        assert_eq!(review.hex, text(&case["payload"]));
        assert_eq!(
            review.text.as_deref(),
            (!stake_key).then_some("Sign in to the dApp")
        );
        let signed = wallet.approve(&sign, &approval.digest).await.unwrap();
        assert_eq!(
            signed["result"],
            json!({"signature": case["signature"], "key": case["key"]})
        );
    }
    let refused = |address: &Value| request(6, "signData", json!([address, "00"]));
    assert_eq!(
        wallet.answered(&refused(&vectors["script"])).await["error"]["code"],
        json!(2)
    );
    assert_eq!(
        wallet.answered(&refused(&vectors["stranger"])).await["error"]["code"],
        json!(1)
    );
    assert_eq!(
        serde_json::from_str::<Value>(&decline_dapp_request(refused(&vectors["own"]))).unwrap()["error"]
            ["code"],
        json!(3)
    );
}

/// `submitTx` sends a signed transaction through the wallet's node and
/// answers its id.
#[tokio::test]
async fn a_page_submits_a_transaction_through_the_wallet() {
    let vectors = vectors();
    let (wallet, _server) = connected_wallet(Default::default()).await;
    wallet.connect().await;
    assert_eq!(
        wallet
            .answered(&request(
                2,
                "submitTx",
                json!([vectors["dapp"]["transaction"]])
            ))
            .await,
        json!({"id": 2, "result": "ab".repeat(32)})
    );
    assert_eq!(
        wallet
            .answered(&request(2, "submitTx", json!(["00"])))
            .await["error"]["code"],
        json!(-1)
    );
}

/// Cardano's and Bitcoin's wallets connect, each through its own provider
/// script, which names the wallet, carries its icon, posts to one handler
/// and defines nothing in a frame; and with Tor off the browser opens.
#[tokio::test]
async fn only_cardano_and_bitcoin_wallets_connect() {
    for (chain, provider, network) in [
        (Chain::Cardano, "window.cardano", None),
        (Chain::Bitcoin, "window.btcwallet", Some("'mainnet'")),
        (Chain::BitcoinSignet, "BitcoinProvider", Some("'signet'")),
    ] {
        let script = dapp_provider_script(chain).unwrap();
        assert!(script.contains("name: 'Spectra'") || script.contains("'Spectra'"));
        assert!(script.contains("data:image/svg+xml;base64,"));
        assert!(!script.contains("__SPECTRA_"));
        assert!(script.contains("if (window.top !== window) return;"));
        assert!(script.contains("messageHandlers.spectraDapp") && script.contains(provider));
        if let Some(network) = network {
            assert!(script.contains(&format!("const NETWORK = {network};")));
        }
    }
    assert_eq!(dapp_provider_script(Chain::Ethereum), None);
    // No test turns Tor on, which is process-wide: with it off, the browser opens.
    assert!(dapp_browser_opens());
}
