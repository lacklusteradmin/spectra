//! A Bitcoin stake through Babylon Genesis, against one mock serving
//! Esplora, the Ordinals indexer and a Babylon Genesis node: registered by
//! the user's Babylon Genesis wallet before its staking transaction reaches
//! Bitcoin, which waits for the covenant committee; unbonded with the
//! committee's signatures, then withdrawn once the unbonding has passed.
//! What either network would refuse is refused before anything is signed.
use super::*;
use crate::api::cosmos_rest::staking_params;
use crate::derivation::import::{WalletImportCommit, WalletImportKind, WalletImportRequest};
use crate::send::stages::SendArtifact;
use crate::service::send_stage_support::refusal;
use crate::staking::babylon::registration::proto::MsgCreateBtcDelegation;
use bitcoin::consensus::encode::deserialize;
use serde_json::{Value, json};
use std::sync::Mutex;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// What the wallet holds, in one plain coin, and what it stakes.
const HELD: u64 = 1_000_000;
const STAKED: &str = "0.005";
const STAKE: u64 = 500_000;
const UNBONDING_BLOCKS: u64 = 20;
const UNBONDING_FEE: u64 = 2_000;
const STAKING_BLOCKS: u64 = 1_000;

fn key(byte: u8) -> bitcoin::secp256k1::SecretKey {
    bitcoin::secp256k1::SecretKey::from_slice(&[byte; 32]).unwrap()
}

fn x_only(secret: &bitcoin::secp256k1::SecretKey) -> [u8; 32] {
    secret
        .x_only_public_key(&bitcoin::secp256k1::Secp256k1::signing_only())
        .0
        .serialize()
}

/// The covenant committee: three members, two of whom sign.
fn committee() -> Vec<bitcoin::secp256k1::SecretKey> {
    vec![key(1), key(2), key(3)]
}

fn script_of(address: &str) -> Vec<u8> {
    bitcoin::Address::from_str(address)
        .unwrap()
        .assume_checked()
        .script_pubkey()
        .to_bytes()
}

fn provider() -> [u8; 32] {
    x_only(&key(9))
}

fn params() -> Value {
    use base64::Engine as _;
    json!({
        "covenant_pks": committee().iter().map(|k| hex::encode(x_only(k))).collect::<Vec<_>>(),
        "covenant_quorum": 2,
        "min_staking_value_sat": "100000",
        "max_staking_value_sat": "100000000",
        "min_staking_time_blocks": 100,
        "max_staking_time_blocks": STAKING_BLOCKS,
        "slashing_pk_script": base64::engine::general_purpose::STANDARD.decode("agdiYWJ5bG9u")
            .map(|script| base64::engine::general_purpose::STANDARD.encode(script)).unwrap(),
        "min_slashing_tx_fee_sat": "1000",
        "slashing_rate": "0.100000000000000000",
        "unbonding_time_blocks": UNBONDING_BLOCKS,
        "unbonding_fee_sat": UNBONDING_FEE.to_string(),
        "delegation_creation_base_gas_fee": "1000",
        "allow_list_expiration_height": "10",
        "btc_activation_height": 0,
    })
}

#[derive(Clone)]
struct Coin {
    txid: String,
    vout: u32,
    value: u64,
    script: Vec<u8>,
    height: Option<u64>,
}

/// What the two networks hold.
struct Ledger {
    tip: u64,
    coins: Vec<Coin>,
    /// Every transaction Bitcoin took, the coins each spent, and the
    /// height each confirmed at.
    sent: Vec<bitcoin::Transaction>,
    spent: HashMap<String, Vec<Coin>>,
    confirmed: HashMap<String, u64>,
    babylon_height: u64,
    sequence: u64,
    balance: u128,
    provider_jailed: bool,
    /// The gas a simulated registration uses.
    gas_used: u64,
    registrations: usize,
    /// The registered stake, where it stands and whether the committee
    /// has signed it.
    delegation: Option<(MsgCreateBtcDelegation, &'static str, bool)>,
}

impl Ledger {
    fn delegation(&self) -> Option<Value> {
        use base64::Engine as _;
        let (message, status, signed) = self.delegation.as_ref()?;
        let signatures: Vec<Value> = if *signed {
            let terms = crate::staking::babylon::terms(
                &staking_params(&params(), 1).unwrap(),
                message.btc_pk.clone().try_into().unwrap(),
                vec![provider()],
                message.staking_time,
            )
            .unwrap();
            let staking: bitcoin::Transaction = deserialize(&message.staking_tx).unwrap();
            let digest = terms
                .unbonding(
                    bitcoin::OutPoint {
                        txid: staking.compute_txid(),
                        vout: 0,
                    },
                    message.staking_value as u64,
                )
                .unwrap()
                .sighash()
                .unwrap();
            committee()[..2]
                .iter()
                .map(|member| {
                    json!({"pk": hex::encode(x_only(member)), "sig": base64::engine::general_purpose::STANDARD
                        .encode(crate::staking::babylon::tx::sign(member, digest))})
                })
                .collect()
        } else {
            Vec::new()
        };
        Some(json!({
            "staker_addr": message.staker_addr,
            "btc_pk": hex::encode(&message.btc_pk),
            "fp_btc_pk_list": message.fp_btc_pk_list.iter().map(hex::encode).collect::<Vec<_>>(),
            "staking_time": message.staking_time,
            "unbonding_time": message.unbonding_time,
            "total_sat": message.staking_value.to_string(),
            "staking_tx_hex": hex::encode(&message.staking_tx),
            "staking_output_idx": 0,
            "status_desc": status,
            "params_version": 1,
            "covenant_sigs": signatures,
            "undelegation_response": {"covenant_unbonding_sig_list": signatures},
        }))
    }

    /// Bitcoin takes `raw`: its inputs are spent, its outputs held
    /// unconfirmed.
    fn take(&mut self, raw: &str) -> String {
        let transaction: bitcoin::Transaction = deserialize(&hex::decode(raw).unwrap()).unwrap();
        let txid = transaction.compute_txid().to_string();
        for input in &transaction.input {
            let outpoint = (
                input.previous_output.txid.to_string(),
                input.previous_output.vout,
            );
            let (spent, kept) = std::mem::take(&mut self.coins)
                .into_iter()
                .partition(|coin| (coin.txid.clone(), coin.vout) == outpoint);
            self.coins = kept;
            self.spent
                .entry(txid.clone())
                .or_default()
                .extend::<Vec<Coin>>(spent);
        }
        for (vout, output) in transaction.output.iter().enumerate() {
            self.coins.push(Coin {
                txid: txid.clone(),
                vout: vout as u32,
                value: output.value.to_sat(),
                script: output.script_pubkey.to_bytes(),
                height: None,
            });
        }
        self.sent.push(transaction);
        txid
    }

    /// The next block confirms everything Bitcoin holds unconfirmed.
    fn mine(&mut self) {
        self.tip += 1;
        for coin in &mut self.coins {
            if coin.height.is_none() {
                coin.height = Some(self.tip);
                self.confirmed.insert(coin.txid.clone(), self.tip);
            }
        }
    }

    /// Esplora's history of `address`: every transaction Bitcoin took that
    /// pays or spends it, the newest first.
    fn history(&self, address: &str) -> Value {
        let script = script_of(address);
        let named = |script: &[u8], value: u64| {
            json!({"scriptpubkey_address": bitcoin::Address::from_script(
                bitcoin::Script::from_bytes(script), bitcoin::Network::Bitcoin).ok()
                .map(|address| address.to_string()), "value": value})
        };
        json!(
            self.sent
                .iter()
                .rev()
                .filter_map(|transaction| {
                    let txid = transaction.compute_txid().to_string();
                    let spent = self.spent.get(&txid).cloned().unwrap_or_default();
                    let touches = spent.iter().any(|coin| coin.script == script)
                        || transaction.output.iter().any(|output| output.script_pubkey.as_bytes() == script);
                    let height = self.confirmed.get(&txid);
                    touches.then(|| json!({
                        "txid": txid,
                        "status": {"confirmed": height.is_some(), "block_height": height,
                            "block_time": height.map(|height| 1_700_000_000 + height * 600)},
                        "vin": spent.iter().map(|coin| json!({"prevout": named(&coin.script, coin.value)}))
                            .collect::<Vec<_>>(),
                        "vout": transaction.output.iter()
                            .map(|output| named(output.script_pubkey.as_bytes(), output.value.to_sat()))
                            .collect::<Vec<_>>(),
                        "fee": 1000,
                    }))
                })
                .collect::<Vec<_>>()
        )
    }

    fn held_by(&self, address: &str) -> Vec<&Coin> {
        let script = script_of(address);
        self.coins
            .iter()
            .filter(|coin| coin.script == script)
            .collect()
    }

    fn answer(&mut self, request: &Request) -> ResponseTemplate {
        let path = request.url.path().to_string();
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        let json = |value: Value| ResponseTemplate::new(200).set_body_json(value);
        let text = |value: String| ResponseTemplate::new(200).set_body_string(value);
        match parts.as_slice() {
            ["blocks", "tip", "height"] => text(self.tip.to_string()),
            ["block-height", height] => {
                let (identity, hash) = Chain::Bitcoin.identity_block().unwrap();
                assert_eq!(height.parse::<u64>().unwrap(), identity);
                text(hash)
            }
            ["fee-estimates"] => json(json!({"1": 2.0, "6": 2.0, "144": 1.0})),
            ["address", address, "utxo"] => json(json!(
                self.held_by(address)
                    .iter()
                    .map(|coin| json!({"txid": coin.txid, "vout": coin.vout, "value": coin.value,
                        "status": {"confirmed": coin.height.is_some(), "block_height": coin.height}}))
                    .collect::<Vec<_>>()
            )),
            ["address", address] => {
                let count = self.history(address).as_array().map_or(0, Vec::len)
                    + usize::from(!self.held_by(address).is_empty());
                let held: u64 = self.held_by(address).iter().map(|coin| coin.value).sum();
                json(json!({"address": address,
                    "chain_stats": {"funded_txo_sum": held, "spent_txo_sum": 0, "tx_count": count},
                    "mempool_stats": {"funded_txo_sum": 0, "spent_txo_sum": 0, "tx_count": 0}}))
            }
            ["address", address, "txs"] => json(self.history(address)),
            ["address", _, "txs", "chain", _] => json(json!([])),
            ["tx", txid, "status"] => json(match self.confirmed.get(*txid) {
                Some(height) => json!({"confirmed": true, "block_height": height}),
                None => json!({"confirmed": false}),
            }),
            ["tx"] => {
                let raw = String::from_utf8(request.body.clone()).unwrap();
                text(self.take(&raw))
            }
            ["ordinals", "v1", "indexer", "height", _, "block"] => {
                let (identity, hash) = Chain::Bitcoin.identity_block().unwrap();
                json(json!({"code": 0, "msg": "ok", "data": {"id": hash, "height": identity}}))
            }
            ["ordinals", "v1", "indexer", "address", address, "available-utxo-data"] => {
                let held: Vec<(String, u32, u64)> = self
                    .held_by(address)
                    .iter()
                    .filter(|coin| coin.height.is_some())
                    .map(|coin| (coin.txid.clone(), coin.vout, coin.value))
                    .collect();
                json(crate::api::unisat_open_api::available_answer(
                    Chain::Bitcoin,
                    address,
                    &held,
                ))
            }
            ["babylon", rest @ ..] => self.babylon(rest, request),
            _ => ResponseTemplate::new(404).set_body_string(format!("unexpected {path}")),
        }
    }

    fn babylon(&mut self, parts: &[&str], request: &Request) -> ResponseTemplate {
        let json = |value: Value| ResponseTemplate::new(200).set_body_json(value);
        let provider_json = || {
            json!({"btc_pk": hex::encode(provider()), "description": {"moniker": "Finality"},
                "commission": "0.050000000000000000", "slashed_babylon_height": "0",
                "slashed_btc_height": 0, "jailed": self.provider_jailed, "soft_deleted": false})
        };
        match parts {
            [
                "cosmos",
                "base",
                "tendermint",
                "v1beta1",
                "blocks",
                "latest",
            ] => json(
                json!({"block": {"header": {"chain_id": "bbn-1", "height": self.babylon_height.to_string()}}}),
            ),
            ["babylon", "btcstaking", "v1", "params", "btc_height", _] => {
                json(json!({"params": params(), "version": 1}))
            }
            ["babylon", "btcstaking", "v1", "params", "1"] => json(json!({"params": params()})),
            ["babylon", "btclightclient", "v1", "tip"] => {
                json(json!({"header": {"height": self.tip}}))
            }
            ["babylon", "btcstaking", "v1", "finality_providers"] => json(
                json!({"finality_providers": [provider_json()], "pagination": {"next_key": null}}),
            ),
            [
                "babylon",
                "btcstaking",
                "v1",
                "finality_providers",
                key,
                "finality_provider",
            ] => {
                if *key == hex::encode(provider()) {
                    json(json!({"finality_provider": provider_json()}))
                } else {
                    ResponseTemplate::new(404)
                        .set_body_json(json!({"code": 5, "message": "not found"}))
                }
            }
            ["babylon", "finality", "v1", "finality_providers", _] => json(json!({
                "finality_providers": [{"btc_pk_hex": hex::encode(provider()),
                    "voting_power": "1000", "jailed": self.provider_jailed}]
            })),
            ["babylon", "btcstaking", "v1", "btc_delegation", _] => match self.delegation() {
                Some(delegation) => json(json!({"btc_delegation": delegation})),
                None => ResponseTemplate::new(500).set_body_json(json!({"code": 2,
                    "message": "codespace btcstaking code 1102: the BTC delegation is not found"})),
            },
            ["cosmos", "auth", "v1beta1", "accounts", address] => json(json!({"account": {
                "@type": "/cosmos.auth.v1beta1.BaseAccount", "address": address,
                "account_number": "42", "sequence": self.sequence.to_string()}})),
            ["cosmos", "bank", "v1beta1", _, _, "by_denom"] => {
                json(json!({"balance": {"denom": "ubbn", "amount": self.balance.to_string()}}))
            }
            ["cosmos", "tx", "v1beta1", "simulate"] => json(
                json!({"gas_info": {"gas_wanted": "0", "gas_used": self.gas_used.to_string()}}),
            ),
            ["cosmos", "tx", "v1beta1", "txs"] => {
                use base64::Engine as _;
                use prost::Message as _;
                let body: Value = serde_json::from_slice(&request.body).unwrap();
                let raw = base64::engine::general_purpose::STANDARD
                    .decode(body["tx_bytes"].as_str().unwrap())
                    .unwrap();
                let tx = crate::send::cosmos::proto::TxRaw::decode(raw.as_slice()).unwrap();
                let tx_body =
                    crate::send::cosmos::proto::TxBody::decode(tx.body_bytes.as_slice()).unwrap();
                let message =
                    MsgCreateBtcDelegation::decode(tx_body.messages[0].value.as_slice()).unwrap();
                self.registrations += 1;
                self.sequence += 1;
                self.delegation = Some((message, "PENDING", false));
                json(json!({"tx_response": {"code": 0, "txhash": "AB".repeat(32)}}))
            }
            _ => ResponseTemplate::new(404).set_body_string(format!("unexpected {parts:?}")),
        }
    }
}

/// A wallet on `chain` imported from the phrase, unsealed: its id and
/// address.
async fn import(service: &WalletService, chain: Chain) -> (String, String) {
    import_sealed(service, chain, PHRASE, None).await
}

/// A wallet on `chain` imported from `phrase`, sealed with `password` when
/// one is given: its id and address.
async fn import_sealed(
    service: &WalletService,
    chain: Chain,
    phrase: &str,
    password: Option<&str>,
) -> (String, String) {
    let wallet = service
        .import_wallets(WalletImportCommit {
            password: password.map(str::to_owned),
            request: WalletImportRequest {
                wallet_name: chain.str_id().into(),
                chain,
                kind: WalletImportKind::Phrase,
            },
            derivation_path: None,
            derivation_overrides: Default::default(),
            seed_phrase: Some(phrase.into()),
            private_key: None,
            restore_height: None,
            named_account: None,
            ton_wallet_version: None,
            upgrade_wallet_id: None,
            created: false,
        })
        .await
        .unwrap()
        .wallets
        .remove(0);
    (wallet.id, wallet.address.unwrap())
}

struct Staking {
    service: Arc<WalletService>,
    bitcoin: String,
    babylon: String,
    owner: String,
    ledger: Arc<Mutex<Ledger>>,
    _server: MockServer,
    _database: crate::test_support::TempPath,
}

impl Staking {
    async fn new() -> Self {
        let ledger = Arc::new(Mutex::new(Ledger {
            tip: 900,
            coins: Vec::new(),
            sent: Vec::new(),
            spent: HashMap::new(),
            confirmed: HashMap::new(),
            babylon_height: 100,
            sequence: 3,
            balance: 1_000_000,
            provider_jailed: false,
            gas_used: 1_000_000,
            registrations: 0,
            delegation: None,
        }));
        let reads = ledger.clone();
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(move |request: &Request| reads.lock().unwrap().answer(request))
            .mount(&server)
            .await;
        let service = WalletService::serving(vec![
            ChainEndpoints {
                chain_id: Chain::Bitcoin,
                endpoints: vec![server.uri()],
                capabilities: EndpointCapability::ALL.to_vec(),
            },
            ChainEndpoints {
                chain_id: Chain::Babylon,
                endpoints: vec![format!("{}/babylon", server.uri())],
                capabilities: EndpointCapability::ALL.to_vec(),
            },
        ])
        .unwrap();
        service.set_secret_store(Arc::new(
            crate::secrets::backends::InMemorySecretStore::new(),
        ));
        let database = crate::test_support::temp_path("babylon-staking.sqlite");
        service
            .opened(database.to_string_lossy().into())
            .await
            .unwrap();
        let (bitcoin, owner) = import(&service, Chain::Bitcoin).await;
        let (babylon, _) = import(&service, Chain::Babylon).await;
        let script = script_of(&owner);
        ledger.lock().unwrap().coins.push(Coin {
            txid: "aa".repeat(32),
            vout: 0,
            value: HELD,
            script,
            height: Some(800),
        });
        Self {
            service,
            bitcoin,
            babylon,
            owner,
            ledger,
            _server: server,
            _database: database,
        }
    }

    fn request(&self, action: StakingAction) -> StakingRequest {
        StakingRequest {
            wallet_id: self.bitcoin.clone(),
            chain_id: Chain::Bitcoin,
            action,
            validator_id: None,
            position_id: None,
            amount: None,
            lockup_seconds: None,
            registration_wallet_id: None,
        }
    }

    fn stake(&self) -> StakingRequest {
        StakingRequest {
            validator_id: Some(hex::encode(provider())),
            amount: Some(STAKED.into()),
            registration_wallet_id: Some(self.babylon.clone()),
            ..self.request(StakingAction::Stake)
        }
    }

    fn on(&self, position: &str, action: StakingAction) -> StakingRequest {
        StakingRequest {
            position_id: Some(position.into()),
            ..self.request(action)
        }
    }

    async fn build(&self, request: StakingRequest) -> Result<SendArtifact, SpectraBridgeError> {
        self.service.build_staking(request, None).await
    }

    async fn sign(&self, artifact: &SendArtifact) -> SendArtifact {
        self.service
            .sign_send(
                artifact.id.clone(),
                artifact.review_digest.clone(),
                None,
                None,
            )
            .await
            .unwrap()
    }

    async fn broadcast(&self, artifact: &SendArtifact) -> Result<SendArtifact, SpectraBridgeError> {
        let endpoints = self
            .service
            .staking_broadcast_endpoints(Chain::Bitcoin)
            .await
            .unwrap();
        self.service
            .broadcast_send(artifact.id.clone(), endpoints)
            .await
    }

    async fn positions(&self) -> Vec<crate::staking::StakingPosition> {
        self.service
            .fetch_staking_positions(self.bitcoin.clone(), Chain::Bitcoin, vec![], None)
            .await
            .unwrap()
    }

    fn sent(&self) -> Vec<bitcoin::Transaction> {
        self.ledger.lock().unwrap().sent.clone()
    }

    fn mine(&self, blocks: u64) {
        let mut ledger = self.ledger.lock().unwrap();
        for _ in 0..blocks {
            ledger.mine();
        }
    }
}

#[tokio::test]
async fn a_stake_registers_first_then_unbonds_and_withdraws() {
    let staking = Staking::new().await;
    let validators = staking
        .service
        .fetch_staking_validators(Chain::Bitcoin, StakingAction::Stake)
        .await
        .unwrap();
    assert_eq!(validators.len(), 1);
    assert_eq!(validators[0].identifier, hex::encode(provider()));

    let built = staking.build(staking.stake()).await.unwrap();
    let terms = built
        .review
        .staking
        .as_ref()
        .unwrap()
        .bitcoin_stake
        .clone()
        .unwrap();
    assert_eq!(terms.staking_blocks as u64, STAKING_BLOCKS);
    assert_eq!(terms.unbonding_blocks as u64, UNBONDING_BLOCKS);
    assert_eq!(terms.unbonding_fee, "0.00002");
    assert_eq!(terms.slashing_rate, "0.1");
    // 1,000,000 gas and 40% headroom at 0.007 ubbn.
    assert_eq!(terms.registration_fee, "0.0098");
    let signed = staking.sign(&built).await;
    assert!(staking.sent().is_empty() && staking.ledger.lock().unwrap().registrations == 0);

    // Babylon takes the registration first; the stake waits for the
    // committee, then goes to Bitcoin as it was registered.
    let registered = refusal(staking.broadcast(&signed).await);
    assert!(
        registered.contains("took the stake's registration"),
        "{registered}"
    );
    assert_eq!(staking.ledger.lock().unwrap().registrations, 1);
    let pending = refusal(staking.broadcast(&signed).await);
    assert!(
        pending.contains("has not signed the stake yet"),
        "{pending}"
    );
    assert_eq!(staking.ledger.lock().unwrap().registrations, 1);
    staking
        .ledger
        .lock()
        .unwrap()
        .delegation
        .as_mut()
        .unwrap()
        .1 = "VERIFIED";
    staking
        .ledger
        .lock()
        .unwrap()
        .delegation
        .as_mut()
        .unwrap()
        .2 = true;
    staking.broadcast(&signed).await.unwrap();
    let [staked] = <[_; 1]>::try_from(staking.sent()).unwrap();
    let txid = staked.compute_txid().to_string();
    assert_eq!(signed.transaction_hash.as_deref(), Some(txid.as_str()));
    let registered = staking.ledger.lock().unwrap().delegation.clone().unwrap().0;
    assert_eq!(registered.staking_tx, {
        let mut unsigned = staked.clone();
        unsigned
            .input
            .iter_mut()
            .for_each(|input| input.witness.clear());
        bitcoin::consensus::encode::serialize(&unsigned)
    });
    assert_eq!(
        registered.staker_addr,
        staking
            .service
            .stored_wallet(&staking.babylon)
            .await
            .unwrap()
            .address
            .unwrap()
    );
    assert_eq!(staked.output[0].value.to_sat(), STAKE);

    // Not yet on Bitcoin, the stake is activating and nothing can be done.
    let [position] = <[_; 1]>::try_from(staking.positions().await).unwrap();
    assert_eq!(position.id, txid);
    assert_eq!(
        position.status,
        crate::staking::StakingPositionStatus::Activating
    );
    staking.mine(1);
    staking
        .ledger
        .lock()
        .unwrap()
        .delegation
        .as_mut()
        .unwrap()
        .1 = "ACTIVE";
    let [position] = <[_; 1]>::try_from(staking.positions().await).unwrap();
    assert_eq!(
        position.status,
        crate::staking::StakingPositionStatus::Active
    );
    assert_eq!(position.available_actions, [StakingAction::Unstake]);
    assert_eq!(position.staked_amount_smallest_unit, STAKE.to_string());
    let early = refusal(
        staking
            .build(staking.on(&txid, StakingAction::Withdraw))
            .await,
    );
    assert!(early.contains("unlocks at block"), "{early}");

    // Unbonded with the committee's quorum, the stake's bitcoin waits out
    // the unbonding and is withdrawn to the wallet.
    let unbond = staking
        .build(staking.on(&txid, StakingAction::Unstake))
        .await
        .unwrap();
    let unbond = staking.sign(&unbond).await;
    staking.broadcast(&unbond).await.unwrap();
    let unbonding = staking.sent().pop().unwrap();
    assert_eq!(unbonding.input[0].previous_output.txid.to_string(), txid);
    assert_eq!(unbonding.output[0].value.to_sat(), STAKE - UNBONDING_FEE);
    // The committee's two signatures, the staker's, the script and the
    // control block.
    let witness: Vec<_> = unbonding.input[0].witness.iter().collect();
    assert_eq!(witness.iter().filter(|item| item.len() == 64).count(), 3);
    staking.mine(1);
    staking
        .ledger
        .lock()
        .unwrap()
        .delegation
        .as_mut()
        .unwrap()
        .1 = "UNBONDED";
    let [position] = <[_; 1]>::try_from(staking.positions().await).unwrap();
    assert_eq!(
        position.status,
        crate::staking::StakingPositionStatus::Unbonding
    );
    assert!(position.available_actions.is_empty());
    assert!(
        refusal(
            staking
                .build(staking.on(&txid, StakingAction::Withdraw))
                .await
        )
        .contains("unlocks at block")
    );
    staking.mine(UNBONDING_BLOCKS);
    let [position] = <[_; 1]>::try_from(staking.positions().await).unwrap();
    assert_eq!(
        position.status,
        crate::staking::StakingPositionStatus::Withdrawable
    );
    assert_eq!(position.available_actions, [StakingAction::Withdraw]);
    let withdraw = staking
        .build(staking.on(&txid, StakingAction::Withdraw))
        .await
        .unwrap();
    let withdraw = staking.sign(&withdraw).await;
    staking.broadcast(&withdraw).await.unwrap();
    let withdrawal = staking.sent().pop().unwrap();
    assert_eq!(
        withdrawal.input[0].previous_output.txid,
        unbonding.compute_txid()
    );
    assert_eq!(withdrawal.input[0].sequence.0 as u64, UNBONDING_BLOCKS);
    let script = bitcoin::Address::from_str(&staking.owner)
        .unwrap()
        .assume_checked()
        .script_pubkey();
    assert_eq!(withdrawal.output[0].script_pubkey, script);
    staking.mine(1);
    assert!(staking.positions().await.is_empty());
}

#[tokio::test]
async fn a_stake_neither_network_would_take_is_refused_before_signing() {
    let staking = Staking::new().await;
    let refused = |words: &'static str| {
        move |result: Result<SendArtifact, SpectraBridgeError>| {
            let text = refusal(result);
            assert!(text.contains(words), "{text} lacks {words}");
        }
    };
    refused("Choose the Babylon Genesis wallet")(
        staking
            .build(StakingRequest {
                registration_wallet_id: None,
                ..staking.stake()
            })
            .await,
    );
    refused("Choose a Babylon Genesis wallet that signs")(
        staking
            .build(StakingRequest {
                registration_wallet_id: Some(staking.bitcoin.clone()),
                ..staking.stake()
            })
            .await,
    );
    refused("Only a new stake names a registering wallet")(
        staking
            .build(StakingRequest {
                registration_wallet_id: Some(staking.babylon.clone()),
                ..staking.on(&"cc".repeat(32), StakingAction::Unstake)
            })
            .await,
    );
    refused("Babylon takes stakes of")(
        staking
            .build(StakingRequest {
                amount: Some("0.0005".into()),
                ..staking.stake()
            })
            .await,
    );
    refused("finality provider is not active")(
        staking
            .build(StakingRequest {
                validator_id: Some("11".repeat(32)),
                ..staking.stake()
            })
            .await,
    );
    staking.ledger.lock().unwrap().provider_jailed = true;
    refused("finality provider is not active")(staking.build(staking.stake()).await);
    staking.ledger.lock().unwrap().provider_jailed = false;
    staking.ledger.lock().unwrap().babylon_height = 5;
    refused("allow list")(staking.build(staking.stake()).await);
    staking.ledger.lock().unwrap().babylon_height = 100;
    staking.ledger.lock().unwrap().balance = 10;
    refused("needs 0.0098 BABY")(staking.build(staking.stake()).await);
    staking.ledger.lock().unwrap().balance = 1_000_000;
    // A simulation that says the registration uses more gas than Spectra
    // pays for: the fee would follow the node's figure.
    staking.ledger.lock().unwrap().gas_used = 10_000_001;
    refused("above the 10000000 Spectra pays for at most")(staking.build(staking.stake()).await);
    staking.ledger.lock().unwrap().gas_used = 1_000_000;
    refused("Babylon holds no such stake")(
        staking
            .build(staking.on(&"cc".repeat(32), StakingAction::Unstake))
            .await,
    );

    // A registering wallet is a Bitcoin stake's alone, and its password
    // signs nothing else.
    let (solana, _) = import(&staking.service, Chain::Solana).await;
    refused("Only a Bitcoin stake names a registering wallet")(
        staking
            .service
            .build_staking(
                StakingRequest {
                    wallet_id: solana,
                    chain_id: Chain::Solana,
                    registration_wallet_id: Some(staking.babylon.clone()),
                    ..staking.stake()
                },
                None,
            )
            .await,
    );
    let built = staking.build(staking.stake()).await.unwrap();
    let password = refusal(
        staking
            .service
            .sign_send(
                built.id.clone(),
                built.review_digest.clone(),
                None,
                Some("x".into()),
            )
            .await,
    );
    assert!(
        password.contains("Password") || password.contains("password"),
        "{password}"
    );
    assert!(staking.sent().is_empty());
}

/// A registration's gas limit is the simulation's figure and two fifths
/// more only up to the 10,000,000 a node's mempool admits: above about 7.1
/// million simulated, the limit is that cap, not one no node would take.
#[tokio::test]
async fn a_registrations_gas_limit_stops_at_what_a_mempool_admits() {
    let staking = Staking::new().await;
    // At 0.007 ubbn a gas: 7,000,000 × 1.4 is 9,800,000 gas, under the cap;
    // 8,000,000 × 1.4 would be 11,200,000, and 10,000,000 leaves no room.
    for (used, fee) in [
        (7_000_000, "0.0686"),
        (8_000_000, "0.07"),
        (10_000_000, "0.07"),
    ] {
        staking.ledger.lock().unwrap().gas_used = used;
        let built = staking.build(staking.stake()).await.unwrap();
        let terms = built.review.staking.unwrap().bitcoin_stake.unwrap();
        assert_eq!(terms.registration_fee, fee, "{used}");
    }
}

#[tokio::test]
async fn a_sealed_registering_wallet_signs_only_with_its_own_password() {
    let staking = Staking::new().await;
    let (sealed, _) = import_sealed(
        &staking.service,
        Chain::Babylon,
        "legal winner thank year wave sausage worth useful legal winner thank yellow",
        Some("babylon password"),
    )
    .await;
    let built = staking
        .build(StakingRequest {
            registration_wallet_id: Some(sealed),
            ..staking.stake()
        })
        .await
        .unwrap();
    for password in [None, Some("another password")] {
        let refused = refusal(
            staking
                .service
                .sign_send(
                    built.id.clone(),
                    built.review_digest.clone(),
                    None,
                    password.map(str::to_owned),
                )
                .await,
        );
        assert!(refused.to_lowercase().contains("password"), "{refused}");
    }
    let signed = staking
        .service
        .sign_send(
            built.id.clone(),
            built.review_digest.clone(),
            None,
            Some("babylon password".into()),
        )
        .await
        .unwrap();
    assert!(signed.transaction_hash.is_some());
    assert!(staking.sent().is_empty());
}

#[tokio::test]
async fn a_registration_overtaken_on_babylon_is_refused_and_nothing_reaches_bitcoin() {
    let staking = Staking::new().await;
    let built = staking.build(staking.stake()).await.unwrap();
    // The registering wallet sends something else after the review.
    staking.ledger.lock().unwrap().sequence += 1;
    let stale = refusal(
        staking
            .service
            .sign_send(built.id.clone(), built.review_digest.clone(), None, None)
            .await,
    );
    assert!(stale.contains("sent another transaction"), "{stale}");

    let built = staking.build(staking.stake()).await.unwrap();
    let signed = staking.sign(&built).await;
    staking.ledger.lock().unwrap().sequence += 1;
    let overtaken = refusal(staking.broadcast(&signed).await);
    assert!(
        overtaken.contains("can no longer reach Babylon Genesis"),
        "{overtaken}"
    );
    let ledger = staking.ledger.lock().unwrap();
    assert_eq!(ledger.registrations, 0);
    assert!(ledger.sent.is_empty());
}

#[tokio::test]
async fn a_restored_wallet_finds_its_stake_in_its_bitcoin_history() {
    let staking = Staking::new().await;
    let built = staking.build(staking.stake()).await.unwrap();
    let signed = staking.sign(&built).await;
    let _ = staking.broadcast(&signed).await;
    {
        let mut ledger = staking.ledger.lock().unwrap();
        let delegation = ledger.delegation.as_mut().unwrap();
        delegation.1 = "VERIFIED";
        delegation.2 = true;
    }
    staking.broadcast(&signed).await.unwrap();
    staking.mine(1);
    staking
        .ledger
        .lock()
        .unwrap()
        .delegation
        .as_mut()
        .unwrap()
        .1 = "ACTIVE";
    let txid = signed.transaction_hash.clone().unwrap();

    // Another store holding only the phrase knows nothing of the stake
    // until it reads the wallet's history.
    let fresh = Staking::new().await;
    let moved = std::mem::take(&mut staking.ledger.lock().unwrap().sent);
    {
        let mut ledger = fresh.ledger.lock().unwrap();
        let old = staking.ledger.lock().unwrap();
        ledger.coins = old.coins.clone();
        ledger.spent = old.spent.clone();
        ledger.confirmed = old.confirmed.clone();
        ledger.tip = old.tip;
        ledger.sequence = old.sequence;
        ledger.delegation = old.delegation.clone();
        ledger.sent = moved;
    }
    assert!(fresh.positions().await.is_empty());
    fresh
        .service
        .refresh_history(
            crate::service::HistoryRefreshScope::Wallets {
                wallet_ids: vec![fresh.bitcoin.clone()],
            },
            false,
            None,
            0.0,
        )
        .await
        .unwrap();
    let [position] = <[_; 1]>::try_from(fresh.positions().await).unwrap();
    assert_eq!(position.id, txid);
    assert_eq!(position.available_actions, [StakingAction::Unstake]);
    // A delegation staked by another key is not the wallet's.
    fresh
        .ledger
        .lock()
        .unwrap()
        .delegation
        .as_mut()
        .unwrap()
        .0
        .btc_pk = x_only(&key(7)).to_vec();
    assert!(fresh.positions().await.is_empty());
}
