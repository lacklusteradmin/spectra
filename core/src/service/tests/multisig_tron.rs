//! A Tron account whose permissions need two keys (`tron-multisig.json`,
//! TronWeb's), through the service against a loopback node: its owner
//! permission is 2 of 3, its active one 2 of 2 over keys 1 and 2. The
//! account is read again before each signature and broadcast; what the
//! node says is changed between them.

use super::*;
use crate::derivation::import::{WalletImportCommit, WalletImportKind, WalletImportRequest};
use crate::secrets::backends::InMemorySecretStore;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

fn fixture() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/tron-multisig.json")).unwrap()
}

/// What the node says of the account, its resources and a token transfer's
/// call, which accounts it does not hold, the multi-signature fee and
/// bandwidth price it states, and what was broadcast to it.
struct Node {
    account: serde_json::Value,
    resources: serde_json::Value,
    call: serde_json::Value,
    absent: Vec<String>,
    multi_sign_fee: u64,
    bandwidth_price: u64,
    broadcasts: Vec<serde_json::Value>,
}

type Shared = Arc<std::sync::Mutex<Node>>;

/// Mainnet's prices, but 210 sun an energy unit: 1,000 sun a bandwidth
/// point, 0.1 TRX burned for creating an account's bandwidth, 1 TRX to
/// activate it, and 1 TRX for a transaction several keys sign.
const MULTI_SIGN_FEE: u64 = 1_000_000;
const BANDWIDTH_PRICE: u64 = 1_000;
const ENERGY_PRICE: u64 = 210;
const CREATE_ACCOUNT_FEE: u64 = 100_000;
const ACTIVATION_FEE: u64 = 1_000_000;

/// The account's free bandwidth: unspent, it pays for any of these
/// transactions; spent, every point is burned.
fn free_bandwidth(used: u64) -> serde_json::Value {
    json!({"freeNetLimit": 600, "freeNetUsed": used})
}

/// A token transfer's constant call that completes using `energy`.
fn call_using(energy: u64) -> serde_json::Value {
    json!({"constant_result": ["00"], "result": {"result": true},
        "energy_used": energy, "transaction": {"ret": [{}]}})
}

async fn node() -> (MockServer, Shared) {
    let fixture = fixture();
    let node = Arc::new(std::sync::Mutex::new(Node {
        account: fixture["getaccount"].clone(),
        resources: free_bandwidth(0),
        call: call_using(64_285),
        absent: Vec::new(),
        multi_sign_fee: MULTI_SIGN_FEE,
        bandwidth_price: BANDWIDTH_PRICE,
        broadcasts: Vec::new(),
    }));
    let server = MockServer::start().await;
    let answering = node.clone();
    Mock::given(any())
        .respond_with(move |request: &Request| {
            let body: serde_json::Value =
                serde_json::from_slice(&request.body).unwrap_or(json!({}));
            let mut node = answering.lock().unwrap();
            let answer = match request.url.path() {
                "/wallet/getblockbynum" => {
                    json!({"blockID": Chain::Tron.tron_genesis_block_id().unwrap()})
                }
                "/wallet/getnowblock" => json!({
                    "blockID": fixture["block"]["id"],
                    "block_header": {"raw_data": {"number": fixture["block"]["number"]}},
                }),
                "/wallet/getaccount" if body["address"] == fixture["account"] => {
                    node.account.clone()
                }
                "/wallet/getaccount"
                    if node
                        .absent
                        .iter()
                        .any(|absent| body["address"] == absent.as_str()) =>
                {
                    json!({})
                }
                "/wallet/getaccount" => json!({"address": body["address"], "balance": 10_000_000}),
                "/wallet/getaccountresource" => node.resources.clone(),
                "/wallet/triggerconstantcontract" => node.call.clone(),
                "/wallet/getassetissuebyid" => json!({"id": body["value"],
                    "name": hex::encode("Token"), "abbr": hex::encode("TKN")}),
                "/wallet/getchainparameters" => json!({"chainParameter": [
                    {"key": "getMultiSignFee", "value": node.multi_sign_fee},
                    {"key": "getTransactionFee", "value": node.bandwidth_price},
                    {"key": "getEnergyFee", "value": ENERGY_PRICE},
                    {"key": "getCreateAccountFee", "value": CREATE_ACCOUNT_FEE},
                    {"key": "getCreateNewAccountBandwidthRate", "value": 1},
                    {"key": "getCreateNewAccountFeeInSystemContract", "value": ACTIVATION_FEE},
                ]}),
                "/wallet/broadcasthex" => {
                    let signed = hex::decode(body["transaction"].as_str().unwrap()).unwrap();
                    let (raw, signatures) = crate::send::tron::split_signed(&signed);
                    assert_eq!(signatures.len(), 2, "both signers' signatures");
                    let txid = hex::encode(crate::send::tron_multisig::transaction_id(&raw));
                    node.broadcasts.push(body);
                    json!({"result": true, "txid": txid})
                }
                _ => return ResponseTemplate::new(404),
            };
            ResponseTemplate::new(200).set_body_json(answer)
        })
        .mount(&server)
        .await;
    (server, node)
}

/// One data directory holding the account's own key and keys 1 and 2.
struct Wallets {
    service: Arc<WalletService>,
    account: String,
    signers: [String; 2],
    _database: crate::test_support::TempPath,
}

async fn wallets(server: &MockServer) -> Wallets {
    let service = WalletService::serving(vec![ChainEndpoints {
        capabilities: EndpointCapability::ALL.to_vec(),
        chain_id: Chain::Tron,
        endpoints: vec![server.uri()],
    }])
    .unwrap();
    service.set_secret_store(Arc::new(InMemorySecretStore::new()));
    let database = crate::test_support::temp_path("multisig-tron.sqlite");
    service
        .opened(database.to_string_lossy().into_owned())
        .await
        .unwrap();
    let fixture = fixture();
    let key = |index: usize| {
        let service = service.clone();
        let key = fixture["keys"][index]["private_key"]
            .as_str()
            .unwrap()
            .to_string();
        async move {
            service
                .import_wallets(WalletImportCommit {
                    password: None,
                    request: WalletImportRequest {
                        wallet_name: format!("Key{index}"),
                        chain: Chain::Tron,
                        kind: WalletImportKind::PrivateKey,
                    },
                    derivation_path: None,
                    derivation_overrides: Default::default(),
                    seed_phrase: None,
                    private_key: Some(key),
                    restore_height: None,
                    named_account: None,
                    ton_wallet_version: None,
                    upgrade_wallet_id: None,
                    created: false,
                })
                .await
                .unwrap()
                .wallets
                .remove(0)
                .id
        }
    };
    Wallets {
        account: key(0).await,
        signers: [key(1).await, key(2).await],
        service,
        _database: database,
    }
}

impl Wallets {
    async fn create(&self, expires_in_secs: Option<u64>) -> Result<MultisigSession, String> {
        self.service
            .create_multisig(
                self.account.clone(),
                MultisigSpend {
                    to_address: fixture()["recipient"].as_str().unwrap().into(),
                    amount: "1".into(),
                    fee_rate: None,
                    expires_in_secs,
                    memo: None,
                },
            )
            .await
            .map_err(|error| error.to_string())
    }

    async fn sign(
        &self,
        session: &MultisigSession,
        signer: usize,
    ) -> Result<MultisigSession, String> {
        self.service
            .sign_multisig(
                session.id.clone(),
                session.review_digest.clone(),
                Some(self.signers[signer].clone()),
                None,
            )
            .await
            .map_err(|error| error.to_string())
    }

    async fn submit(&self, session: &MultisigSession) -> Result<MultisigSession, String> {
        self.service
            .submit_multisig(session.id.clone(), None, None)
            .await
            .map_err(|error| error.to_string())
    }

    async fn signed_weight(&self, session: &MultisigSession) -> u64 {
        self.service
            .multisig_session(session.id.clone())
            .await
            .unwrap()
            .signed_weight
    }
}

/// The account's own key holds weight 1 of its owner permission's 2, so an
/// ordinary send from it is refused when it is built, saying why, before
/// anything is signed or broadcast; the account warns of it.
#[tokio::test]
async fn an_ordinary_send_the_accounts_key_cannot_make_alone_is_refused_when_built() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    let warnings: Vec<String> = wallets
        .service
        .multisig_account(wallets.account.clone())
        .await
        .unwrap()
        .warnings
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        warnings,
        [
            "This wallet's key alone no longer meets any permission that can send TRX from the account."
        ]
    );
    let refused = wallets
        .service
        .build_send(crate::send::SendExecutionRequest {
            token_standard: None,
            chain_id: Chain::Tron,
            wallet_id: wallets.account.clone(),
            password: None,
            to_address: fixture()["recipient"].as_str().unwrap().into(),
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
    assert_eq!(
        refused,
        "This wallet's key cannot send from the account alone: its owner permission needs weight 2 and the key holds 1. Spend from it through its signers' Multisig page."
    );
    assert!(node.lock().unwrap().broadcasts.is_empty());
}

/// A session's transaction expires within a day of being built: a longer
/// or empty lifetime is refused before the network is read, and nothing is
/// kept; a day exactly is built.
#[tokio::test]
async fn a_session_expires_within_a_day_of_being_built() {
    let (server, _) = node().await;
    let wallets = wallets(&server).await;
    let read = server.received_requests().await.unwrap().len();
    for lifetime in [24 * 60 * 60 + 1, 0] {
        assert_eq!(
            wallets.create(Some(lifetime)).await.unwrap_err(),
            "A Tron transaction expires within a day of being built."
        );
    }
    assert_eq!(server.received_requests().await.unwrap().len(), read);
    let sessions = wallets.service.multisig_sessions(wallets.account.clone());
    assert!(sessions.await.unwrap().is_empty());
    let day = wallets.create(Some(24 * 60 * 60)).await.unwrap();
    let left = day.expires_at.unwrap() as f64 - crate::store::now_unix();
    assert!(
        (24.0 * 60.0 * 60.0 - 60.0..=24.0 * 60.0 * 60.0).contains(&left),
        "{left}"
    );
}

/// The transaction is broadcast only once its signers' weights meet the
/// permission's threshold: one of the active permission's two keys is
/// refused, and nothing reaches the node; both are broadcast once.
#[tokio::test]
async fn a_broadcast_short_of_the_threshold_is_refused() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    let session = wallets.create(None).await.unwrap();
    wallets.sign(&session, 0).await.unwrap();
    assert_eq!(
        wallets.submit(&session).await.unwrap_err(),
        "The signers' weights do not yet meet the permission's threshold."
    );
    assert!(node.lock().unwrap().broadcasts.is_empty());
    assert!(wallets.sign(&session, 1).await.unwrap().complete);
    let sent = wallets.submit(&session).await.unwrap();
    assert_eq!(sent.submitted_txid, Some(session.transaction_id));
    assert_eq!(node.lock().unwrap().broadcasts.len(), 1);
}

/// A session is built under the permission the account held then: after
/// it changed, no key signs the session and it is not broadcast, and the
/// session keeps only what it had.
#[tokio::test]
async fn a_changed_permission_stops_signing_and_broadcasting() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    let session = wallets.create(None).await.unwrap();
    wallets.sign(&session, 0).await.unwrap();
    node.lock().unwrap().account["active_permission"][0]["threshold"] = json!(1);
    let changed = "The account's permission changed since this session was built; build it again.";
    assert_eq!(wallets.sign(&session, 1).await.unwrap_err(), changed);
    assert_eq!(wallets.submit(&session).await.unwrap_err(), changed);
    assert_eq!(wallets.signed_weight(&session).await, 1);
    assert!(node.lock().unwrap().broadcasts.is_empty());
}

/// A token transfer read from another signer states the most it costs: the
/// node's 1 TRX multi-signature fee, its bandwidth at full price though free
/// bandwidth pays for it now, and its whole `fee_limit`, TronWeb's 100 TRX.
/// The same transfer allowed to burn one sun more than an ordinary token
/// transfer is refused, and nothing of it is kept.
#[tokio::test]
async fn a_token_transfer_states_its_fee_limit_and_is_held_to_an_ordinary_ones() {
    let (server, _) = node().await;
    let wallets = wallets(&server).await;
    let vector = &fixture()["transactions"][2];
    assert_eq!(vector["name"], "trc20_active");
    let import = |raw: String| {
        wallets.service.import_multisig(
            wallets.account.clone(),
            json!({ "raw_data_hex": raw }).to_string(),
        )
    };
    let raw = vector["raw_data_hex"].as_str().unwrap();
    let session = import(raw.into()).await.unwrap();
    assert_eq!(
        session.fee,
        (101_000_000 + bandwidth(&session, 2) * BANDWIDTH_PRICE).to_string()
    );
    let mut over = crate::send::tron_multisig::decode(&hex::decode(raw).unwrap()).unwrap();
    let crate::send::tron_multisig::TronPayment::Trc20 { fee_limit, .. } = &mut over.payment else {
        panic!("a token transfer");
    };
    *fee_limit = crate::send::tron::TRC20_FEE_LIMIT_SUN + 1;
    let over = hex::encode(over.prepared().unwrap().0.raw);
    assert_eq!(
        import(over).await.unwrap_err().to_string(),
        "The transaction lets its contract burn up to 100.000001 TRX for energy, more than the 100 TRX a token transfer may burn."
    );
    let kept = wallets.service.multisig_sessions(wallets.account.clone());
    assert_eq!(kept.await.unwrap(), [session]);
}

/// A session held with a `fee_limit` above an ordinary token transfer's,
/// unexpired and under the permission as the node states it, is neither
/// signed nor broadcast.
#[tokio::test]
async fn a_held_session_above_the_fee_limit_is_neither_signed_nor_broadcast() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    let fixture = fixture();
    let raw = hex::decode(fixture["transactions"][2]["raw_data_hex"].as_str().unwrap()).unwrap();
    let mut over = crate::send::tron_multisig::decode(&raw).unwrap();
    let crate::send::tron_multisig::TronPayment::Trc20 { fee_limit, .. } = &mut over.payment else {
        panic!("a token transfer");
    };
    *fee_limit = 5_000_000_000;
    let now = (crate::store::now_unix() * 1000.0) as u64;
    (over.reference.timestamp, over.reference.expiration) = (now, now + 60 * 60 * 1000);
    let raw = over.prepared().unwrap().0.raw;
    let permissions = crate::api::tron_http::account_permissions(
        &fixture["getaccount"],
        fixture["account"].as_str().unwrap(),
    )
    .unwrap();
    let account = wallets
        .service
        .stored_wallet(&wallets.account)
        .await
        .unwrap();
    let stored = StoredSession::new(
        &account,
        SessionBody::Tron(TronSession {
            permission: permissions.by_id(2).unwrap().clone(),
            fee_sun: 5_001_000_000,
            raw: hex::encode(&raw),
            signatures: Vec::new(),
        }),
    );
    wallets.service.multisig_save(&stored).await.unwrap();
    let refused = "The transaction lets its contract burn up to 5000 TRX for energy, more than the 100 TRX a token transfer may burn.";
    let signed = wallets.service.sign_multisig(
        stored.id.clone(),
        hex::encode(crate::send::tron_multisig::transaction_id(&raw)),
        Some(wallets.signers[0].clone()),
        None,
    );
    assert_eq!(signed.await.unwrap_err().to_string(), refused);
    let submitted = wallets
        .service
        .submit_multisig(stored.id.clone(), None, None);
    assert_eq!(submitted.await.unwrap_err().to_string(), refused);
    assert!(node.lock().unwrap().broadcasts.is_empty());
}

fn trx(sun: u64) -> String {
    crate::amount::decimal::from_units(u128::from(sun), 6)
}

fn set_balance(node: &Shared, sun: u64) {
    node.lock().unwrap().account["balance"] = json!(sun);
}

/// The bandwidth `session`'s transaction takes carrying `signatures`
/// signatures, counted as java-tron counts it: the signed transaction (its
/// raw data, then each 65-byte signature, each a protobuf field of its own)
/// and 64 points for its result.
fn bandwidth(session: &MultisigSession, signatures: u64) -> u64 {
    let data: serde_json::Value = serde_json::from_str(&session.data).unwrap();
    let raw = data["raw_data_hex"].as_str().unwrap().len() as u64 / 2;
    let length = if raw < 128 { 1 } else { 2 };
    1 + length + raw + signatures * (1 + 1 + 65) + 64
}

/// The fixture's reference, an hour's lifetime from now, under permission
/// `permission_id`.
fn fresh_reference(permission_id: u8) -> crate::send::tron::RawReference {
    let fixture = fixture();
    let now = (crate::store::now_unix() * 1000.0) as u64;
    crate::send::tron::RawReference {
        ref_bytes: hex::decode(fixture["reference"]["ref_block_bytes"].as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap(),
        ref_hash: hex::decode(fixture["reference"]["ref_block_hash"].as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap(),
        expiration: now + 60 * 60 * 1000,
        timestamp: now,
        permission_id,
    }
}

impl Wallets {
    async fn import(&self, raw: &str) -> Result<MultisigSession, String> {
        self.service
            .import_multisig(
                self.account.clone(),
                json!({ "raw_data_hex": raw }).to_string(),
            )
            .await
            .map_err(|error| error.to_string())
    }
}

/// A session is built only when the account's TRX pays its amount and all
/// it burns once each key of its permission signs: the multi-signature fee
/// and, its free bandwidth spent, every bandwidth point of the transaction
/// with both signatures; to a recipient not on the network, the fees for
/// creating that account in place of the bandwidth. Its review states the
/// fee, and one sun short is refused with nothing kept.
#[tokio::test]
async fn a_session_is_built_only_when_the_account_pays_all_it_burns() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    node.lock().unwrap().resources = free_bandwidth(600);
    let probe = wallets.create(None).await.unwrap();
    let fee = MULTI_SIGN_FEE + bandwidth(&probe, 2) * BANDWIDTH_PRICE;
    assert_eq!(probe.fee, fee.to_string());
    wallets.service.discard_multisig(probe.id).await.unwrap();
    let new_recipient = MULTI_SIGN_FEE + CREATE_ACCOUNT_FEE + ACTIVATION_FEE;
    for (absent, fee) in [(false, fee), (true, new_recipient)] {
        if absent {
            let recipient = fixture()["recipient"].as_str().unwrap().to_string();
            node.lock().unwrap().absent.push(recipient);
        }
        set_balance(&node, 1_000_000 + fee - 1);
        assert_eq!(
            wallets.create(None).await.unwrap_err(),
            format!(
                "Insufficient TRX for the amount plus the network fee (requires {} TRX).",
                trx(1_000_000 + fee)
            )
        );
        let sessions = wallets.service.multisig_sessions(wallets.account.clone());
        assert!(sessions.await.unwrap().is_empty());
        set_balance(&node, 1_000_000 + fee);
        let session = wallets.create(None).await.unwrap();
        assert_eq!(session.fee, fee.to_string());
        wallets.service.discard_multisig(session.id).await.unwrap();
    }
}

/// What the account holds is read again before each signature and the
/// broadcast: a balance spent below the amount and the session's fee since
/// it was built stops both, and nothing is signed or broadcast.
#[tokio::test]
async fn a_balance_spent_since_the_session_was_built_stops_signing_and_broadcasting() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    let session = wallets.create(None).await.unwrap();
    // Its review counts its bandwidth at full price; free bandwidth pays for
    // it now, so the multi-signature fee is all it burns.
    assert_eq!(
        session.fee,
        (MULTI_SIGN_FEE + bandwidth(&session, 2) * BANDWIDTH_PRICE).to_string()
    );
    let short = format!(
        "Insufficient TRX for the amount plus the network fee (requires {} TRX).",
        trx(1_000_000 + MULTI_SIGN_FEE)
    );
    set_balance(&node, 1_000_000 + MULTI_SIGN_FEE - 1);
    assert_eq!(wallets.sign(&session, 0).await.unwrap_err(), short);
    assert_eq!(wallets.signed_weight(&session).await, 0);
    set_balance(&node, 50_000_000);
    wallets.sign(&session, 0).await.unwrap();
    assert!(wallets.sign(&session, 1).await.unwrap().complete);
    set_balance(&node, 1_000_000 + MULTI_SIGN_FEE - 1);
    assert_eq!(wallets.submit(&session).await.unwrap_err(), short);
    assert!(node.lock().unwrap().broadcasts.is_empty());
    set_balance(&node, 1_000_000 + MULTI_SIGN_FEE);
    wallets.submit(&session).await.unwrap();
    assert_eq!(node.lock().unwrap().broadcasts.len(), 1);
}

/// A session is not signed or broadcast while it can cost more than its
/// review states, which a network raising its prices makes it: a higher
/// multi-signature fee stops a signature, a higher bandwidth price the
/// broadcast, and nothing is signed or broadcast past them.
#[tokio::test]
async fn a_session_costing_more_than_its_review_is_neither_signed_nor_broadcast() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    let session = wallets.create(None).await.unwrap();
    wallets.sign(&session, 0).await.unwrap();
    let changed = "Network fee changed; build and review again";
    node.lock().unwrap().multi_sign_fee = MULTI_SIGN_FEE + 1;
    assert_eq!(wallets.sign(&session, 1).await.unwrap_err(), changed);
    assert_eq!(wallets.signed_weight(&session).await, 1);
    node.lock().unwrap().multi_sign_fee = MULTI_SIGN_FEE;
    wallets.sign(&session, 1).await.unwrap();
    node.lock().unwrap().bandwidth_price = BANDWIDTH_PRICE + 1;
    assert_eq!(wallets.submit(&session).await.unwrap_err(), changed);
    assert!(node.lock().unwrap().broadcasts.is_empty());
}

/// A session reviewed while free bandwidth paid for it is still signed and
/// broadcast once that bandwidth is spent, the account's TRX paying for
/// every point: its review counted them at full price.
#[tokio::test]
async fn a_session_is_signed_and_broadcast_after_its_free_bandwidth_is_spent() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    let session = wallets.create(None).await.unwrap();
    wallets.sign(&session, 0).await.unwrap();
    node.lock().unwrap().resources = free_bandwidth(600);
    assert!(wallets.sign(&session, 1).await.unwrap().complete);
    wallets.submit(&session).await.unwrap();
    assert_eq!(node.lock().unwrap().broadcasts.len(), 1);
}

/// A session is reviewed with a signature from every key of its permission
/// and broadcast with those it carries: under the owner's two of three,
/// the review counts three signatures' bandwidth, and two signers' broadcast
/// needs only two's, refused one sun short of it.
#[tokio::test]
async fn a_broadcast_is_priced_on_the_signatures_it_carries() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    node.lock().unwrap().resources = free_bandwidth(600);
    let fixture = fixture();
    let (raw, _) = crate::send::tron::encode_with_json(
        fixture["account"].as_str().unwrap(),
        crate::send::tron::Transfer::Native {
            to: fixture["recipient"].as_str().unwrap(),
            amount: 1_000_000,
        },
        &fresh_reference(0),
    )
    .unwrap();
    let session = wallets.import(&hex::encode(&raw.raw)).await.unwrap();
    assert_eq!(
        session.fee,
        (MULTI_SIGN_FEE + bandwidth(&session, 3) * BANDWIDTH_PRICE).to_string()
    );
    wallets.sign(&session, 0).await.unwrap();
    assert!(wallets.sign(&session, 1).await.unwrap().complete);
    let two = 1_000_000 + MULTI_SIGN_FEE + bandwidth(&session, 2) * BANDWIDTH_PRICE;
    set_balance(&node, two - 1);
    assert_eq!(
        wallets.submit(&session).await.unwrap_err(),
        format!(
            "Insufficient TRX for the amount plus the network fee (requires {} TRX).",
            trx(two)
        )
    );
    set_balance(&node, two);
    wallets.submit(&session).await.unwrap();
    assert_eq!(node.lock().unwrap().broadcasts.len(), 1);
}

/// A token transfer read from another signer is priced by a constant call
/// of it: one that fails, or needs energy worth more than its fee limit, is
/// refused, and so is one whose TRX does not pay the multi-signature fee
/// and the bandwidth and energy it burns; nothing of them is kept. Its
/// review states the most it costs: those fees and its whole fee limit in
/// place of the energy.
#[tokio::test]
async fn a_token_transfer_read_in_is_priced_by_a_call_of_it() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    node.lock().unwrap().resources = free_bandwidth(600);
    let raw = fixture()["transactions"][2]["raw_data_hex"]
        .as_str()
        .unwrap()
        .to_string();
    let probe = wallets.import(&raw).await.unwrap();
    let bandwidth = bandwidth(&probe, 2) * BANDWIDTH_PRICE;
    assert_eq!(
        probe.fee,
        (MULTI_SIGN_FEE + bandwidth + crate::send::tron::TRC20_FEE_LIMIT_SUN).to_string()
    );
    wallets.service.discard_multisig(probe.id).await.unwrap();
    let burn = MULTI_SIGN_FEE + bandwidth + 64_285 * ENERGY_PRICE;
    for (call, balance, refused) in [
        (
            json!({"constant_result": [""], "energy_used": 8_624,
                "result": {"result": true, "message": "REVERT opcode executed"},
                "transaction": {"ret": [{"ret": "FAILED"}]}}),
            50_000_000,
            "The token contract refuses this transfer: sent, it would fail and still burn its fee."
                .to_string(),
        ),
        (
            call_using(crate::send::tron::TRC20_FEE_LIMIT_SUN / ENERGY_PRICE + 1),
            50_000_000,
            "This transfer would use energy worth 100.00011 TRX, more than the 100 TRX a token transfer may burn."
                .to_string(),
        ),
        (
            call_using(64_285),
            burn - 1,
            format!(
                "Insufficient TRX for the {} network fee ({} TRX).",
                Chain::Tron.chain_display_name(),
                trx(burn)
            ),
        ),
    ] {
        node.lock().unwrap().call = call;
        set_balance(&node, balance);
        assert_eq!(wallets.import(&raw).await.unwrap_err(), refused);
    }
    let kept = wallets.service.multisig_sessions(wallets.account.clone());
    assert!(kept.await.unwrap().is_empty());
    set_balance(&node, burn);
    wallets.import(&raw).await.unwrap();
}

/// A token transfer read in whose bandwidth free bandwidth alone pays for
/// must hold that bandwidth at full price beside the multi-signature fee
/// and the energy it burns: once the network's shared pool of free
/// bandwidth is spent, both fees are burned before the call runs. With
/// staked bandwidth paying, it need not.
#[tokio::test]
async fn a_token_transfer_read_in_on_free_bandwidth_alone_holds_its_bandwidth() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    let raw = fixture()["transactions"][2]["raw_data_hex"]
        .as_str()
        .unwrap()
        .to_string();
    set_balance(&node, 50_000_000);
    let probe = wallets.import(&raw).await.unwrap();
    let bandwidth = bandwidth(&probe, 2) * BANDWIDTH_PRICE;
    wallets.service.discard_multisig(probe.id).await.unwrap();
    let held = MULTI_SIGN_FEE + 64_285 * ENERGY_PRICE + bandwidth;
    set_balance(&node, held - 1);
    assert_eq!(
        wallets.import(&raw).await.unwrap_err(),
        format!(
            "Insufficient TRX for the {} network fee ({} TRX).",
            Chain::Tron.chain_display_name(),
            trx(held)
        )
    );
    node.lock().unwrap().resources = json!({"freeNetLimit": 600, "NetLimit": 1_000});
    wallets.import(&raw).await.unwrap();
}

/// A TRC-10 transfer read from another signer is held to what the account
/// holds: less of the token than it sends, or TRX short of the
/// multi-signature fee and its bandwidth at full price, is refused. Its
/// review states those two.
#[tokio::test]
async fn a_trc10_transfer_read_in_is_held_to_the_token_and_trx_it_needs() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    let fixture = fixture();
    let (raw, _) = crate::send::tron::encode_with_json(
        fixture["account"].as_str().unwrap(),
        crate::send::tron::Transfer::Trc10 {
            asset_id: "1002000",
            to: fixture["recipient"].as_str().unwrap(),
            amount: 5,
        },
        &fresh_reference(2),
    )
    .unwrap();
    let raw = hex::encode(&raw.raw);
    node.lock().unwrap().account["assetV2"] = json!([{"key": "1002000", "value": 4}]);
    assert_eq!(
        wallets.import(&raw).await.unwrap_err(),
        "Insufficient TRC-10 token balance"
    );
    node.lock().unwrap().account["assetV2"] = json!([{"key": "1002000", "value": 5}]);
    let session = wallets.import(&raw).await.unwrap();
    // Every bandwidth point at full price, though the account's free
    // bandwidth is unspent: the most it burns.
    let fee = MULTI_SIGN_FEE + bandwidth(&session, 2) * BANDWIDTH_PRICE;
    assert_eq!(session.fee, fee.to_string());
    wallets.service.discard_multisig(session.id).await.unwrap();
    set_balance(&node, fee - 1);
    assert_eq!(
        wallets.import(&raw).await.unwrap_err(),
        format!(
            "Insufficient TRX for the {} network fee ({} TRX).",
            Chain::Tron.chain_display_name(),
            trx(fee)
        )
    );
}

/// Past its deadline a transaction is neither signed nor broadcast: TronWeb's
/// transaction expired in 2025, and read in now it is refused both.
#[tokio::test]
async fn a_session_past_its_deadline_is_neither_signed_nor_broadcast() {
    let (server, node) = node().await;
    let wallets = wallets(&server).await;
    let vector = &fixture()["transactions"][0];
    let session = wallets
        .service
        .import_multisig(
            wallets.account.clone(),
            json!({"raw_data_hex": vector["raw_data_hex"], "txID": vector["txID"]}).to_string(),
        )
        .await
        .unwrap();
    assert!(session.expires_at.unwrap() < crate::store::now_unix() as u64);
    let passed = "The transaction's deadline has passed; build it again.";
    assert_eq!(wallets.sign(&session, 0).await.unwrap_err(), passed);
    assert_eq!(wallets.submit(&session).await.unwrap_err(), passed);
    assert_eq!(wallets.signed_weight(&session).await, 0);
    assert!(node.lock().unwrap().broadcasts.is_empty());
}
