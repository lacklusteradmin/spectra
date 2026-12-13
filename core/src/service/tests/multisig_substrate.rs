//! A pallet-multisig account on Asset Hub, against a node whose
//! `System.Account` and `Multisig.Multisigs` storage, fee quote and
//! finalized block the test sets: each transfer and approval the runtime
//! would refuse is refused before anything is submitted, a review states
//! what the next approval costs, and a transfer is sent only once its
//! block's events (polkadot.js's, `substrate-multisig.json`) show it
//! succeeded.

use super::*;
use crate::derivation::substrate_multisig::SubstrateMultisig;
use crate::secrets::backends::InMemorySecretStore;
use crate::secrets::wallet::store_seed_phrase;
use parity_scale_codec::{Compact, Decode, Encode};
use serde_json::Value;
use std::sync::Mutex;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

const CHAIN: Chain = Chain::Polkadot;
const DOT: u128 = 10_000_000_000;
const PHRASES: [(&str, &str); 4] = [
    (
        "s0",
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    ),
    (
        "s1",
        "legal winner thank year wave sausage worth useful legal winner thank yellow",
    ),
    (
        "s2",
        "letter advice cage absurd amount doctor acoustic avoid letter advice cage above",
    ),
    (
        "outsider",
        "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong",
    ),
];
/// `twox128("System") ++ twox128("Account")`.
const SYSTEM_ACCOUNT: &str = "26aa394eea5630e07c48ae0c9558cef7b99d880ec681799c0cf30e8886371da9";
/// `twox128("System") ++ twox128("Events")`.
const SYSTEM_EVENTS: &str = "26aa394eea5630e07c48ae0c9558cef780d41e5e16056765bc8461851072c9d7";
/// The transfer the polkadot.js vectors' events execute: 1.23456789 DOT to
/// `0xdd…dd`, approved last by the second signatory, `s1`.
const VECTOR_AMOUNT: &str = "1.23456789";

/// An operation in flight: its timepoint, depositor and approvals.
struct Pending {
    when: (u32, u32),
    depositor: [u8; 32],
    approvals: Vec<[u8; 32]>,
}

/// What the node holds, and the signer and bytes of every extrinsic
/// submitted.
struct Pallet {
    free: HashMap<[u8; 32], u128>,
    pending: Option<Pending>,
    submitted: Vec<[u8; 32]>,
    raw: Vec<String>,
    /// The fee every `payment_queryInfo` quotes.
    fee: u128,
    /// The finalized head's number; its block holds `block`, whose events
    /// are `events`.
    finalized: u64,
    block: Vec<String>,
    events: Option<String>,
}

fn block_hash() -> String {
    format!("0x{}", "11".repeat(32))
}

async fn node() -> (MockServer, Arc<Mutex<Pallet>>) {
    let live = Arc::new(Mutex::new(Pallet {
        free: HashMap::new(),
        pending: None,
        submitted: Vec::new(),
        raw: Vec::new(),
        fee: 10_000_000,
        finalized: 200,
        block: Vec::new(),
        events: None,
    }));
    let state = live.clone();
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(move |request: &Request| {
            let body: Value = serde_json::from_slice(&request.body).unwrap();
            let mut live = state.lock().unwrap();
            let params = &body["params"];
            let result = match body["method"].as_str().unwrap() {
                "chain_getBlockHash" if params[0] == 0 => {
                    json!(CHAIN.substrate_genesis_hash().unwrap())
                }
                "chain_getBlockHash" | "chain_getFinalizedHead" => json!(block_hash()),
                "chain_getHeader" => json!({"number": format!("{:#x}", live.finalized)}),
                "chain_getBlock" => json!({"block": {
                    "header": {"number": format!("{:#x}", live.finalized), "parentHash": block_hash()},
                    "extrinsics": live.block,
                }}),
                "state_getRuntimeVersion" => {
                    crate::api::substrate_json_rpc::tests::runtime_version_result(CHAIN)
                }
                "state_call" if crate::api::substrate_json_rpc::tests::asks_for_metadata(&body) => {
                    crate::api::substrate_json_rpc::tests::metadata_result(CHAIN)
                }
                "system_accountNextIndex" => json!(0),
                "payment_queryInfo" => json!({"partialFee": live.fee.to_string(),
                    "weight": {"refTime": 1_234_567, "proofSize": 8_910}}),
                "state_getStorage" => {
                    let key =
                        hex::decode(params[0].as_str().unwrap().trim_start_matches("0x")).unwrap();
                    if hex::encode(&key) == SYSTEM_EVENTS {
                        json!(live.events)
                    } else if hex::encode(&key).starts_with(SYSTEM_ACCOUNT) {
                        let account: [u8; 32] = key[key.len() - 32..].try_into().unwrap();
                        let free = live.free.get(&account).copied().unwrap_or(0);
                        let mut record = vec![0; 16];
                        record.extend(free.to_le_bytes());
                        record.extend([0; 48]);
                        json!(format!("0x{}", hex::encode(record)))
                    } else {
                        match &live.pending {
                            None => Value::Null,
                            Some(pending) => {
                                let mut record = pending.when.0.encode();
                                record.extend(pending.when.1.encode());
                                record.extend(2_015_200_000u128.to_le_bytes());
                                record.extend(pending.depositor);
                                record.extend(pending.approvals.encode());
                                json!(format!("0x{}", hex::encode(record)))
                            }
                        }
                    }
                }
                "author_submitExtrinsic" => {
                    let raw =
                        hex::decode(params[0].as_str().unwrap().trim_start_matches("0x")).unwrap();
                    let mut input = raw.as_slice();
                    Compact::<u32>::decode(&mut input).unwrap();
                    assert_eq!(input[..2], [0x84, 0x00]);
                    assert_signs_metadata_hash(input);
                    live.submitted.push(input[2..34].try_into().unwrap());
                    live.raw.push(params[0].as_str().unwrap().to_string());
                    let hash = blake2b_simd::Params::new().hash_length(32).hash(&raw);
                    json!(format!("0x{}", hex::encode(hash.as_bytes())))
                }
                other => panic!("unexpected {other}"),
            };
            ResponseTemplate::new(200)
                .set_body_json(json!({"jsonrpc": "2.0", "id": body["id"], "result": result}))
        })
        .mount(&server)
        .await;
    (server, live)
}

/// An approval's signature verifies over its call under the runtime's
/// metadata hash, as @polkadot-api/merkleize-metadata computes it: what
/// the runtime checks it against.
fn assert_signs_metadata_hash(body: &[u8]) {
    let mut runtime = crate::api::substrate_json_rpc::tests::runtime_fixture(CHAIN);
    runtime.metadata_hash = crate::api::substrate_json_rpc::tests::independent_metadata_hash(CHAIN);
    let mut prepared = crate::send::polkadot::PreparedPolkadotTransaction {
        runtime,
        sender: body[2..34].try_into().unwrap(),
        call_data: Vec::new(),
        nonce: 0,
        amount: 0,
        asset: None,
        fee: 0,
        finalized_number: 0,
    };
    // An extrinsic of no call is the envelope and the extensions alone.
    let mut envelope = prepared.fee_extrinsic().unwrap();
    let length = Compact::<u32>::decode(&mut envelope.as_slice()).unwrap().0 as usize;
    envelope.drain(..envelope.len() - length);
    prepared.call_data = body[envelope.len()..].to_vec();
    let payload = prepared.signing_payload().unwrap();
    let signed = if payload.len() > 256 {
        crate::derivation::primitives::blake2b::<32>(&[&payload]).to_vec()
    } else {
        payload
    };
    schnorrkel::PublicKey::from_bytes(&body[2..34])
        .unwrap()
        .verify_simple(
            b"substrate",
            &signed,
            &schnorrkel::Signature::from_bytes(&body[35..99]).unwrap(),
        )
        .expect("an approval signs its call under the metadata hash");
}

/// The account (2 of s0, s1 and s2), each signatory's wallet and an
/// outsider's, every one of them holding ten DOT.
struct Account {
    service: Arc<WalletService>,
    policy: SubstrateMultisig,
    keys: HashMap<&'static str, [u8; 32]>,
    live: Arc<Mutex<Pallet>>,
    _server: MockServer,
    _database: crate::test_support::TempPath,
}

async fn account() -> Account {
    let (server, live) = node().await;
    let service = WalletService::serving(vec![ChainEndpoints {
        capabilities: EndpointCapability::ALL.to_vec(),
        chain_id: CHAIN,
        endpoints: vec![server.uri()],
    }])
    .unwrap();
    let db = crate::test_support::temp_path("substrate-multisig.sqlite");
    service.opened(db.to_string_lossy().into()).await.unwrap();
    let secrets = Arc::new(InMemorySecretStore::new());
    service.set_secret_store(secrets.clone());
    let path = crate::derivation::path::default_path_from_catalog(CHAIN).unwrap();
    let mut addresses = HashMap::new();
    for (id, phrase) in PHRASES {
        let address = crate::derivation::dispatch::derive_for_chain(
            CHAIN,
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
        service
            .upsert_wallet(WalletState::single_address(
                id,
                id,
                CHAIN,
                address.clone(),
                Some(path.clone()),
                false,
            ))
            .await
            .unwrap();
        store_seed_phrase(&*secrets, id, phrase, &Default::default(), None).unwrap();
        addresses.insert(id, address);
    }
    let text =
        json!({"threshold": 2, "signatories": [addresses["s2"], addresses["s0"], addresses["s1"]]})
            .to_string();
    let policy = SubstrateMultisig::parse(CHAIN, &text).unwrap();
    let mut vault =
        WalletState::single_address("vault", "Vault", CHAIN, policy.address(), None, true);
    vault.multisig_policy = Some(text);
    service.upsert_wallet(vault).await.unwrap();
    let keys: HashMap<_, _> = addresses
        .iter()
        .map(|(id, address)| {
            let (_, key) =
                crate::derivation::primitives::decode_ss58(address, CHAIN.ss58_prefix()).unwrap();
            (*id, key)
        })
        .collect();
    {
        let mut live = live.lock().unwrap();
        live.free.insert(policy.account_id(), 10 * DOT);
        for key in keys.values() {
            live.free.insert(*key, 10 * DOT);
        }
    }
    Account {
        service,
        policy,
        keys,
        live,
        _server: server,
        _database: db,
    }
}

impl Account {
    fn spend(&self, amount: &str) -> MultisigSpend {
        MultisigSpend {
            to_address: self.policy.address_of(&[0xdd; 32]),
            amount: amount.into(),
            fee_rate: None,
            expires_in_secs: None,
            memo: None,
        }
    }

    async fn sign(
        &self,
        session: &MultisigSession,
        signer: &str,
    ) -> Result<MultisigSession, String> {
        self.service
            .sign_multisig(
                session.id.clone(),
                session.review_digest.clone(),
                Some(signer.into()),
                None,
            )
            .await
            .map_err(|error| error.to_string())
    }

    /// The session as stored now.
    async fn session(&self, session: &MultisigSession) -> MultisigSession {
        self.service
            .multisig_session(session.id.clone())
            .await
            .unwrap()
    }

    fn submitted(&self) -> Vec<[u8; 32]> {
        self.live.lock().unwrap().submitted.clone()
    }

    /// A session for the vectors' transfer, approved first by `s0` and on
    /// chain, then by `s1`, whose approval executes it.
    async fn executing(&self) -> MultisigSession {
        let created = self
            .service
            .create_multisig("vault".into(), self.spend(VECTOR_AMOUNT))
            .await
            .unwrap();
        self.sign(&created, "s0").await.unwrap();
        self.live.lock().unwrap().pending = Some(Pending {
            when: (123, 2),
            depositor: self.keys["s0"],
            approvals: vec![self.keys["s0"]],
        });
        let read = self
            .service
            .import_multisig("vault".into(), created.data.clone())
            .await
            .unwrap();
        self.sign(&read, "s1").await.unwrap()
    }

    /// Finalize a block whose extrinsic 1 is the last one submitted, with
    /// the vectors' events `name`.
    fn finalize(&self, name: &str) {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/substrate-multisig.json"
        ))
        .unwrap();
        let events = &fixture["runtimes"]["polkadot-asset-hub"]["events"];
        assert_eq!(events["extrinsic_index"], 1);
        let mut live = self.live.lock().unwrap();
        live.finalized += 1;
        live.block = vec!["0x00".into(), live.raw.last().unwrap().clone()];
        live.events = Some(events["blocks"][name]["hex"].as_str().unwrap().into());
    }
}

/// `DepositBase + DepositFactor × 2` as polkadot.js reads Asset Hub's
/// constants.
fn deposit() -> u128 {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/substrate-multisig.json"
    ))
    .unwrap();
    let multisig = &fixture["runtimes"]["polkadot-asset-hub"]["multisig"];
    let number = |value: &Value| value.as_str().unwrap().parse::<u128>().unwrap();
    number(&multisig["deposit_base"]) + 2 * number(&multisig["deposit_factor"])
}

#[tokio::test]
async fn a_transfer_the_runtime_would_refuse_is_not_built() {
    let account = account().await;
    for (amount, expected) in [
        // All ten DOT would take the account's existential deposit.
        ("10", "keep its existential deposit"),
        // A thousandth of one would leave the recipient below its own.
        ("0.001", "less than the existential deposit"),
    ] {
        let refusal = account
            .service
            .create_multisig("vault".into(), account.spend(amount))
            .await
            .unwrap_err()
            .to_string();
        assert!(refusal.contains(expected), "{refusal}");
    }
    assert!(
        account
            .service
            .multisig_sessions("vault".into())
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn the_same_transfer_is_built_once_while_a_session_holds_it() {
    let account = account().await;
    let created = account
        .service
        .create_multisig("vault".into(), account.spend("1"))
        .await
        .unwrap();
    let refusal = account
        .service
        .create_multisig("vault".into(), account.spend("1"))
        .await
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("already makes this transfer"), "{refusal}");
    assert_eq!(
        account
            .service
            .multisig_sessions("vault".into())
            .await
            .unwrap(),
        std::slice::from_ref(&created)
    );
    // Discarded, it is free to build again.
    account
        .service
        .discard_multisig(created.id.clone())
        .await
        .unwrap();
    let again = account
        .service
        .create_multisig("vault".into(), account.spend("1"))
        .await
        .unwrap();
    assert_eq!(again.transaction_id, created.transaction_id);
}

#[tokio::test]
async fn an_approval_the_pallet_would_refuse_is_never_submitted() {
    let account = account().await;
    let service = &account.service;
    let created = service
        .create_multisig("vault".into(), account.spend("1"))
        .await
        .unwrap();
    let refusal = account.sign(&created, "outsider").await.unwrap_err();
    assert!(
        refusal.contains("not one of the account's signatories"),
        "{refusal}"
    );
    assert!(account.submitted().is_empty());

    // The first approval, by hash, goes out; it is not in a block yet.
    account.sign(&created, "s0").await.unwrap();
    assert_eq!(account.submitted(), [account.keys["s0"]]);
    let approved = service.multisig_session(created.id.clone()).await.unwrap();
    assert_eq!(approved.signed_weight, 1);
    assert!(!approved.complete && approved.submitted_txid.is_none());
    let refusal = account.sign(&approved, "s2").await.unwrap_err();
    assert!(refusal.contains("not in a block yet"), "{refusal}");

    // In a block, it is read back; its signatory cannot approve again.
    account.live.lock().unwrap().pending = Some(Pending {
        when: (200, 1),
        depositor: account.keys["s0"],
        approvals: vec![account.keys["s0"]],
    });
    let read = service
        .import_multisig("vault".into(), created.data.clone())
        .await
        .unwrap();
    assert_eq!(read.id, created.id);
    assert_eq!(read.sequence.as_deref(), Some("200-1"));
    let refusal = account.sign(&read, "s0").await.unwrap_err();
    assert!(refusal.contains("already approved"), "{refusal}");

    // Approvals are the submissions: nothing is left to finalize or submit.
    let refusal = service
        .submit_multisig(created.id.clone(), None, None)
        .await
        .unwrap_err()
        .to_string();
    assert!(
        refusal.contains("goes to the network as it signs"),
        "{refusal}"
    );
    let refusal = service
        .finalize_multisig(created.id.clone())
        .await
        .unwrap_err()
        .to_string();
    assert!(
        refusal.contains("goes to the network as it signs"),
        "{refusal}"
    );

    // Executed elsewhere, the operation is gone; a late approval is refused.
    account.live.lock().unwrap().pending = None;
    let refusal = account.sign(&read, "s2").await.unwrap_err();
    assert!(refusal.contains("executed or cancelled"), "{refusal}");
    assert_eq!(account.submitted(), [account.keys["s0"]]);
}

/// The review states what the next approval costs its signatory: the first
/// pays its fee and reserves the pallet's deposit, the one that executes
/// pays its fee alone, and nothing is left to pay once it is out.
#[tokio::test]
async fn a_review_states_what_the_next_approval_costs() {
    let account = account().await;
    let created = account
        .service
        .create_multisig("vault".into(), account.spend("1"))
        .await
        .unwrap();
    assert_eq!(created.fee, "10000000");
    assert_eq!(created.deposit, Some(deposit().to_string()));

    // The next approval executes, with no deposit.
    let approved = account.sign(&created, "s0").await.unwrap();
    assert_eq!(
        (approved.fee.as_str(), approved.deposit.as_deref()),
        ("10000000", None)
    );
    account.live.lock().unwrap().pending = Some(Pending {
        when: (200, 1),
        depositor: account.keys["s0"],
        approvals: vec![account.keys["s0"]],
    });
    let read = account
        .service
        .import_multisig("vault".into(), created.data.clone())
        .await
        .unwrap();
    assert_eq!(
        (read.fee.as_str(), read.deposit.as_deref()),
        ("10000000", None)
    );
    let executing = account.sign(&read, "s1").await.unwrap();
    assert!(executing.complete);
    assert_eq!(
        (executing.fee.as_str(), executing.deposit.as_deref()),
        ("0", None)
    );
}

/// An approval whose fee rose since the review is not submitted; the session
/// then states the fee it costs now, under another digest.
#[tokio::test]
async fn an_approval_dearer_than_its_review_is_refused() {
    let account = account().await;
    let created = account
        .service
        .create_multisig("vault".into(), account.spend("1"))
        .await
        .unwrap();
    account.live.lock().unwrap().fee = 10_000_001;
    let refusal = account.sign(&created, "s0").await.unwrap_err();
    assert!(refusal.contains("not the one reviewed"), "{refusal}");
    assert!(account.submitted().is_empty());
    let current = account.session(&created).await;
    assert_eq!(current.fee, "10000001");
    assert_eq!(current.deposit, Some(deposit().to_string()));
    assert_ne!(current.review_digest, created.review_digest);
    account.sign(&current, "s0").await.unwrap();
    assert_eq!(account.submitted(), [account.keys["s0"]]);
}

/// The approval that meets the threshold does not mark the transfer sent:
/// its block's events do, once they show the transfer succeeded. Until its
/// block is final, signing reads for it and submits nothing.
#[tokio::test]
async fn a_transfer_is_sent_once_its_block_shows_it_succeeded() {
    let account = account().await;
    let executing = account.executing().await;
    assert!(executing.complete && executing.submitted_txid.is_none());
    assert_eq!(account.submitted().len(), 2);

    let refusal = account.sign(&executing, "s2").await.unwrap_err();
    assert!(
        refusal.contains("not in a finalized block yet"),
        "{refusal}"
    );
    assert_eq!(account.submitted().len(), 2);
    // An import while it is out leaves it as it is.
    let still = account
        .service
        .import_multisig("vault".into(), executing.data.clone())
        .await
        .unwrap();
    assert_eq!(still.review_digest, executing.review_digest);
    assert!(still.complete && still.submitted_txid.is_none());

    account.finalize("executed");
    account.live.lock().unwrap().pending = None;
    let sent = account.sign(&still, "s2").await.unwrap();
    let raw = account.live.lock().unwrap().raw[1].clone();
    let hash = blake2b_simd::Params::new()
        .hash_length(32)
        .hash(&hex::decode(raw.trim_start_matches("0x")).unwrap());
    assert_eq!(
        sent.submitted_txid,
        Some(format!("0x{}", hex::encode(hash.as_bytes())))
    );
    assert_eq!(account.submitted().len(), 2);
}

/// When the pallet executed the transfer and the transfer failed, the
/// session is not sent: the operation ended, and the transfer starts again
/// from a first approval, deposit and all.
#[tokio::test]
async fn a_transfer_that_failed_on_execution_is_not_sent() {
    let account = account().await;
    let executing = account.executing().await;
    account.finalize("refused");
    account.live.lock().unwrap().pending = None;
    let refusal = account.sign(&executing, "s2").await.unwrap_err();
    assert!(refusal.contains("refused the transfer"), "{refusal}");
    let reset = account.session(&executing).await;
    assert!(reset.submitted_txid.is_none() && !reset.complete);
    assert_eq!(reset.signed_weight, 0);
    assert_eq!(reset.deposit, Some(deposit().to_string()));
    // It can be approved again, from the start.
    account.sign(&reset, "s0").await.unwrap();
    assert_eq!(account.submitted().len(), 3);
}

/// When the executing approval itself failed, the operation stands as the
/// network holds it, and the session shows that.
#[tokio::test]
async fn an_executing_approval_that_failed_sends_nothing() {
    let account = account().await;
    let executing = account.executing().await;
    account.finalize("failed");
    let refusal = account.sign(&executing, "s2").await.unwrap_err();
    assert!(refusal.contains("did not execute it"), "{refusal}");
    let current = account.session(&executing).await;
    assert!(current.submitted_txid.is_none() && !current.complete);
    assert_eq!(current.signed_weight, 1);
    assert_eq!(
        (current.fee.as_str(), current.deposit.as_deref()),
        ("10000000", None)
    );
}
