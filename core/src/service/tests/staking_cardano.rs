//! A Cardano stake key registers when it first delegates, signs every
//! staking transaction beside the payment key, withdraws only once its vote
//! is delegated, and is signed only as it stood at the review.
use super::*;
use crate::send::stages::SendArtifact;
use crate::service::send_stage_support::{Secret, Wallet, node, refusal};
use serde_json::{Value, json};
use std::sync::Mutex;

fn vectors() -> Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/cardano-staking.json")).unwrap()
}

const DEPOSIT: u64 = 2_000_000;
const HELD: u64 = 10_000_000;

/// What Koios says of the stake key, the pool and the DRep.
#[derive(Clone)]
struct Account {
    registered: bool,
    pool: Option<String>,
    drep: Option<String>,
    rewards: u64,
    pool_status: &'static str,
    retiring_epoch: Option<u64>,
    drep_status: &'static str,
}

impl Default for Account {
    fn default() -> Self {
        Self {
            registered: false,
            pool: None,
            drep: None,
            rewards: 0,
            pool_status: "registered",
            retiring_epoch: None,
            drep_status: "registered",
        }
    }
}

struct Staking {
    wallet: Wallet,
    account: Arc<Mutex<Account>>,
    _server: wiremock::MockServer,
}

impl Staking {
    async fn new(account: Account) -> Self {
        let vectors = vectors();
        let account = Arc::new(Mutex::new(account));
        let live = account.clone();
        let stake_address = vectors["stake_address"].as_str().unwrap().to_string();
        let sender = vectors["sender"].as_str().unwrap().to_string();
        let server = node(move |path, body| {
            let chain = live.lock().unwrap().clone();
            Some(match path {
                "/epoch_params" => json!([{"epoch_no": 660, "min_fee_a": 44, "min_fee_b": 155381,
                    "coins_per_utxo_size": "4310", "max_tx_size": 16384, "max_val_size": 5000,
                    "key_deposit": DEPOSIT.to_string()}]),
                "/genesis" => json!([{"networkmagic": "764824073", "networkid": "Mainnet"}]),
                "/tip" => json!([{"abs_slot": 0}]),
                "/account_addresses" => json!([]),
                "/address_utxos" => json!([{"address": sender, "tx_hash": "11".repeat(32),
                    "tx_index": 0, "value": HELD.to_string(), "is_spent": false, "asset_list": []}]),
                "/account_info" => {
                    assert_eq!(body["_stake_addresses"], json!([stake_address]));
                    if !chain.registered {
                        return Some(json!([]));
                    }
                    json!([{"stake_address": stake_address, "status": "registered",
                        "delegated_pool": chain.pool, "delegated_drep": chain.drep,
                        "total_balance": (HELD + chain.rewards).to_string(),
                        "rewards_available": chain.rewards.to_string(),
                        "deposit": DEPOSIT.to_string()}])
                }
                "/pool_info" => json!([{"pool_id_bech32": body["_pool_bech32_ids"][0],
                    "pool_status": chain.pool_status, "retiring_epoch": chain.retiring_epoch}]),
                "/drep_info" => json!([{"drep_id": body["_drep_ids"][0],
                    "drep_status": chain.drep_status}]),
                other => panic!("unexpected Koios request {other}"),
            })
        })
        .await;
        let wallet = Wallet::import(
            crate::registry::Chain::Cardano,
            &server.uri(),
            Secret::Phrase(vectors["phrase"].as_str().unwrap()),
        )
        .await;
        assert_eq!(wallet.address, vectors["sender"]);
        Self {
            wallet,
            account,
            _server: server,
        }
    }

    fn request(&self, action: StakingAction, target: Option<&str>) -> StakingRequest {
        StakingRequest {
            wallet_id: self.wallet.id.clone(),
            chain_id: crate::registry::Chain::Cardano,
            action,
            validator_id: target.map(Into::into),
            position_id: None,
            amount: None,
            lockup_seconds: None,
            registration_wallet_id: None,
        }
    }

    async fn build(
        &self,
        action: StakingAction,
        target: Option<&str>,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        self.wallet
            .service
            .build_staking(self.request(action, target), None)
            .await
    }

    async fn positions(&self) -> Vec<StakingPosition> {
        self.wallet
            .service
            .fetch_staking_positions(
                self.wallet.id.clone(),
                crate::registry::Chain::Cardano,
                vec![],
                None,
            )
            .await
            .unwrap()
    }

    async fn staking(&self, artifact: &SendArtifact) -> Value {
        self.wallet.service.prepared_json(artifact).await["Cardano"]["staking"].clone()
    }
}

/// The key hash of each witness of a signed transaction, in order.
fn witness_key_hashes(signed: &SendArtifact) -> Vec<String> {
    let raw = hex::decode(signed.signed_payload.as_deref().unwrap()).unwrap();
    let transaction: ciborium::Value = ciborium::from_reader(raw.as_slice()).unwrap();
    let witnesses = transaction.as_array().unwrap()[1]
        .as_map()
        .unwrap()
        .iter()
        .find(|(key, _)| key.as_integer() == Some(0.into()))
        .map(|(_, value)| value.clone())
        .unwrap();
    let witnesses = match witnesses {
        ciborium::Value::Tag(258, inner) => *inner,
        other => other,
    };
    witnesses
        .as_array()
        .unwrap()
        .iter()
        .map(|witness| {
            let key: [u8; 32] = witness.as_array().unwrap()[0]
                .as_bytes()
                .unwrap()
                .as_slice()
                .try_into()
                .unwrap();
            hex::encode(crate::derivation::cardano::verification_key_hash(&key))
        })
        .collect()
}

/// A key not yet registered pays the deposit, reviewed as refundable, and
/// delegates in the same transaction, which its stake key signs after the
/// payment key; nothing stands as a position until it is registered.
#[tokio::test]
async fn a_first_delegation_registers_the_stake_key_and_signs_with_it() {
    let vectors = vectors();
    let staking = Staking::new(Account::default()).await;
    assert!(staking.positions().await.is_empty());
    let pool = vectors["pool"].as_str().unwrap();
    let built = staking
        .build(StakingAction::Stake, Some(pool))
        .await
        .unwrap();
    assert_eq!(
        staking.staking(&built).await,
        json!({"stake_key_hash": vectors["stake_key_hash"], "is_mainnet": true,
            "certificates": [{"Register": {"deposit": DEPOSIT}},
                {"DelegateStake": {"pool": vectors["pool_key_hash"]}}],
            "withdrawal": 0})
    );
    let review = built.review.staking.clone().unwrap();
    assert_eq!(review.refundable_deposit.as_deref(), Some("2"));
    assert_eq!(built.amount, "10");
    assert_eq!(built.recipient, pool);
    let signed = staking.wallet.sign(&built).await.unwrap();
    let payment =
        crate::derivation::cardano::decode_cardano_addr_bytes(vectors["sender"].as_str().unwrap())
            .unwrap()[1..29]
            .to_vec();
    assert_eq!(
        witness_key_hashes(&signed),
        [
            hex::encode(payment),
            vectors["stake_key_hash"].as_str().unwrap().into()
        ]
    );
}

/// CIP-1694: rewards are withdrawn, and the key deregistered with them,
/// only once its vote is delegated; the predefined DReps count.
#[tokio::test]
async fn rewards_wait_on_a_vote_delegation() {
    let vectors = vectors();
    let staking = Staking::new(Account {
        registered: true,
        pool: vectors["pool"].as_str().map(Into::into),
        rewards: 1_500_000,
        ..Account::default()
    })
    .await;
    let [position] = &staking.positions().await[..] else {
        panic!("one position")
    };
    assert_eq!(position.id, vectors["stake_address"]);
    assert_eq!(position.status, StakingPositionStatus::Active);
    assert_eq!(
        position.claimable_rewards_smallest_unit.as_deref(),
        Some("1500000")
    );
    assert_eq!(position.vote_delegate_identifier, None);
    assert_eq!(
        position.available_actions,
        [StakingAction::Stake, StakingAction::DelegateVote]
    );
    for action in [StakingAction::ClaimRewards, StakingAction::Unstake] {
        let error = refusal(staking.build(action, None).await);
        assert!(error.contains("Delegate the stake key's vote"), "{error}");
    }
    // The vote goes to Always Abstain, the key already registered.
    let built = staking
        .build(StakingAction::DelegateVote, Some("drep_always_abstain"))
        .await
        .unwrap();
    assert_eq!(
        staking.staking(&built).await["certificates"],
        json!([{"DelegateVote": {"drep": "AlwaysAbstain"}}])
    );
    assert_eq!(
        built.review.staking.clone().unwrap().refundable_deposit,
        None
    );
    staking.account.lock().unwrap().drep = Some("drep_always_abstain".into());
    let error = refusal(
        staking
            .build(StakingAction::DelegateVote, Some("drep_always_abstain"))
            .await,
    );
    assert!(error.contains("already delegates its vote"), "{error}");
    let [position] = &staking.positions().await[..] else {
        panic!("one position")
    };
    assert_eq!(
        position.vote_delegate_identifier.as_deref(),
        Some("drep_always_abstain")
    );
    assert_eq!(
        position.available_actions,
        [
            StakingAction::Stake,
            StakingAction::DelegateVote,
            StakingAction::ClaimRewards,
            StakingAction::Unstake
        ]
    );
    let claim = staking
        .build(StakingAction::ClaimRewards, None)
        .await
        .unwrap();
    assert_eq!(claim.amount, "1.5");
    assert_eq!(staking.staking(&claim).await["withdrawal"], 1_500_000);
    let unstake = staking.build(StakingAction::Unstake, None).await.unwrap();
    assert_eq!(
        staking.staking(&unstake).await,
        json!({"stake_key_hash": vectors["stake_key_hash"], "is_mainnet": true,
            "certificates": [{"Deregister": {"refund": DEPOSIT}}], "withdrawal": 1_500_000})
    );
}

/// A reward withdrawal must take the whole balance: rewards earned since
/// the review make it another transaction, refused before signing.
#[tokio::test]
async fn a_stake_key_changed_since_review_refuses_signing() {
    let staking = Staking::new(Account {
        registered: true,
        drep: Some("drep_always_no_confidence".into()),
        rewards: 1_500_000,
        ..Account::default()
    })
    .await;
    let built = staking
        .build(StakingAction::ClaimRewards, None)
        .await
        .unwrap();
    staking.account.lock().unwrap().rewards = 2_000_000;
    let error = refusal(staking.wallet.sign(&built).await);
    assert!(error.contains("changed; build and review again"), "{error}");
    assert!(staking.wallet.stored(&built).await.signed_payload.is_none());
}

/// No amount, no withdrawal of an unbonded balance, no pool it already
/// delegates to or that is leaving, and no DRep that is not registered.
#[tokio::test]
async fn a_staking_action_the_key_cannot_take_is_refused_before_anything_is_built() {
    let vectors = vectors();
    let pool = vectors["pool"].as_str().unwrap();
    let staking = Staking::new(Account {
        registered: true,
        pool: Some(pool.into()),
        ..Account::default()
    })
    .await;
    let mut with_amount = staking.request(StakingAction::Stake, Some(pool));
    with_amount.amount = Some("5".into());
    let cases = [
        (
            staking
                .wallet
                .service
                .build_staking(with_amount, None)
                .await,
            "give no amount",
        ),
        (
            staking.build(StakingAction::Withdraw, None).await,
            "holds nothing back",
        ),
        (
            staking.build(StakingAction::Stake, Some(pool)).await,
            "already delegates to this pool",
        ),
        (
            staking.build(StakingAction::ClaimRewards, None).await,
            "no rewards to withdraw",
        ),
        (
            staking.build(StakingAction::Stake, Some("pool1nope")).await,
            "Not a stake pool id",
        ),
    ];
    for (result, words) in cases {
        let error = refusal(result);
        assert!(error.contains(words), "{words}: {error}");
    }
    let other =
        bech32::encode::<bech32::Bech32>(bech32::Hrp::parse("pool").unwrap(), &[7; 28]).unwrap();
    staking.account.lock().unwrap().retiring_epoch = Some(700);
    let error = refusal(staking.build(StakingAction::Stake, Some(&other)).await);
    assert!(error.contains("not registered or is retiring"), "{error}");
    staking.account.lock().unwrap().drep_status = "retired";
    let error = refusal(
        staking
            .build(StakingAction::DelegateVote, vectors["drep"].as_str())
            .await,
    );
    assert!(error.contains("DRep is not registered"), "{error}");
    assert!(staking.wallet.built_nothing().await);
}

/// Only an address naming a stake key of its own stakes: an enterprise
/// address names none.
#[test]
fn only_a_base_address_with_a_key_stake_credential_names_a_stake_key() {
    let vectors = vectors();
    assert_eq!(
        crate::derivation::cardano::cardano_stake_key_hash(vectors["sender"].as_str().unwrap())
            .unwrap()
            .map(hex::encode),
        vectors["stake_key_hash"].as_str().map(Into::into)
    );
    assert_eq!(
        crate::derivation::cardano::cardano_stake_key_hash(
            "addr1vy8ac7qqy0vtulyl7wntmsxc6wex80gvcyjy33qffrhm7ss7lxrqp"
        )
        .unwrap(),
        None
    );
}
