use super::*;
use parity_scale_codec::Compact;
use std::sync::{Arc, Mutex};
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::method};

#[derive(Clone)]
pub(crate) struct NodeState {
    pub genesis: String,
    pub member: bool,
    pub member_migration: bool,
    pub pool_migration: bool,
    pub pending_slash: u128,
    pub fee: u128,
    pub nonce: u32,
    pub free: u128,
    /// Pool 7's depositor, state (`PoolState`'s index), member count and
    /// points, written over the fixture's `BondedPools` value.
    pub depositor: [u8; 32],
    pub pool_state: u8,
    pub member_counter: u32,
    pub pool_points: u128,
    /// `NominationPools::MinCreateBond` and `Staking::MinNominatorBond`;
    /// `None` is an empty item.
    pub min_create_bond: Option<u128>,
    pub min_nominator_bond: Option<u128>,
    /// The member's active points, written over the fixture's.
    pub member_points: Option<u128>,
    /// The member's unbonding entries as (era, points), written over the
    /// fixture's; `None` keeps the fixture's eras 5 and 20.
    pub unbonding_eras: Option<Vec<(u32, u128)>>,
    /// Pool 7's unbonding pools as (era, points, balance), written over the
    /// fixture's `with_era`; `None` keeps its pool for era 20.
    pub era_pools: Option<Vec<(u32, u128, u128)>>,
    /// Pool 7's bonded account: its ledger's active stake, and whether it
    /// nominates (`Staking::Nominators` holds it).
    pub pool_active: u128,
    pub pool_nominating: bool,
    /// Pool 7's reward account's free and frozen balance, and the member's
    /// pending rewards.
    pub reward_free: u128,
    pub reward_frozen: u128,
    pub pending_rewards: u128,
}

/// Storage keys computed apart from core's metadata (twox128 of pallet and
/// item, checked against Polkadot Asset Hub on 2026-12-15).
const MIN_CREATE_BOND_KEY: &str =
    "0x7a6d38deaa01cb6e76ee69889f16962749d67997de33812a1cc37310f765b82e";
const MIN_NOMINATOR_BOND_KEY: &str =
    "0x5f3e4907f716ac89b6347d15ececedcaed441ceb81326c56263efbb60c95c2e4";
/// Pool 7's bonded and reward accounts, and their `Staking::Ledger`,
/// `Staking::Nominators` and `System::Account` keys, computed apart from
/// core (the same layout read pool 1's from Polkadot Asset Hub on
/// 2026-12-16).
const POOL_BONDED: &str = "0x6d6f646c70792f6e6f706c730007000000000000000000000000000000000000";
const POOL_REWARD: &str = "0x6d6f646c70792f6e6f706c730107000000000000000000000000000000000000";
const POOL_LEDGER_KEY: &str = "0x5f3e4907f716ac89b6347d15ececedca422adb579f1dbf4f3886c5cfa3bb8cc461579a853c8598eb4c72efdaeed5180f6d6f646c70792f6e6f706c730007000000000000000000000000000000000000";
const POOL_NOMINATORS_KEY: &str = "0x5f3e4907f716ac89b6347d15ececedca9c6a637f62ae2af1c7e31eed7e96be041c1eb700fcd499f56d6f646c70792f6e6f706c730007000000000000000000000000000000000000";
const POOL_REWARD_ACCOUNT_KEY: &str = "0x26aa394eea5630e07c48ae0c9558cef7b99d880ec681799c0cf30e8886371da903a6c878917dd36832ff879623e205446d6f646c70792f6e6f706c730107000000000000000000000000000000000000";

fn account(hex: &str) -> [u8; 32] {
    decode_hex(hex).unwrap().try_into().unwrap()
}

/// The fixture's `PoolMembers` value for the member, with `state`'s points
/// and unbonding entries in place of its own.
fn pool_member(fixture: &Value, state: &NodeState) -> Value {
    // Pool id, points and reward counter, then the unbonding map, which
    // SCALE lays out as a sequence of pairs in key order.
    let mut bytes = decode_hex(fixture["state"]["member"]["hex"].as_str().unwrap()).unwrap();
    if let Some(points) = state.member_points {
        bytes[4..20].copy_from_slice(&points.to_le_bytes());
    }
    if let Some(eras) = &state.unbonding_eras {
        bytes.truncate(36);
        let mut eras = eras.clone();
        eras.sort();
        bytes.extend(eras.encode());
    }
    json!(format!("0x{}", hex::encode(bytes)))
}

/// The fixture's `SubPoolsStorage` value for pool 7, with `state`'s era
/// pools in place of its own.
fn sub_pools(fixture: &Value, state: &NodeState) -> Value {
    let value = &fixture["state"]["subpools"]["hex"];
    let Some(pools) = &state.era_pools else {
        return value.clone();
    };
    // The era-less pool's points and balance, then the era pools in key
    // order.
    let mut bytes = decode_hex(value.as_str().unwrap()).unwrap();
    bytes.truncate(32);
    let mut pools: Vec<_> = pools
        .iter()
        .map(|(era, points, balance)| (*era, (*points, *balance)))
        .collect();
    pools.sort();
    bytes.extend(pools.encode());
    json!(format!("0x{}", hex::encode(bytes)))
}

/// The fixture's `BondedPools` value for pool 7, with `state`'s pool fields
/// in place of its own.
fn bonded_pool(fixture: &Value, state: &NodeState) -> Value {
    let mut bytes = decode_hex(fixture["state"]["pool"]["hex"].as_str().unwrap()).unwrap();
    // Laid out as polkadot-js encodes it: commission (45 bytes), member
    // counter, points, depositor, three empty roles, state.
    assert_eq!(bytes.len(), 101);
    assert_eq!(&bytes[65..97], &[7; 32]);
    bytes[45..49].copy_from_slice(&state.member_counter.to_le_bytes());
    bytes[49..65].copy_from_slice(&state.pool_points.to_le_bytes());
    bytes[65..97].copy_from_slice(&state.depositor);
    bytes[100] = state.pool_state;
    json!(format!("0x{}", hex::encode(bytes)))
}
pub(crate) async fn node() -> (SubstrateClient, Arc<Mutex<NodeState>>, MockServer) {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/polkadot-staking-vectors.json"
    ))
    .unwrap();
    let state = Arc::new(Mutex::new(NodeState {
        genesis: Chain::Polkadot.substrate_genesis_hash().unwrap().into(),
        member: true,
        member_migration: false,
        pool_migration: false,
        pending_slash: 0,
        fee: 1_000_000,
        nonce: 7,
        free: 1_000_000_000_000_000,
        depositor: [9; 32],
        pool_state: 0,
        member_counter: 2,
        pool_points: 2_000_000_000_000,
        min_create_bond: Some(500_000_000_000),
        min_nominator_bond: Some(250_000_000_000),
        member_points: None,
        unbonding_eras: None,
        era_pools: None,
        // What `NominationPoolsApi_points_to_balance` answers for the pool.
        pool_active: 1_800_000_000_000,
        pool_nominating: true,
        // The member's 3 DOT of pending rewards above a 1 DOT freeze.
        reward_free: 40_000_000_000,
        reward_frozen: 10_000_000_000,
        pending_rewards: 30_000_000_000,
    }));
    let server = MockServer::start().await;
    let live = state.clone();
    Mock::given(method("POST"))
        .respond_with(move |request: &Request| {
            let body: Value = serde_json::from_slice(&request.body).unwrap();
            let state = live.lock().unwrap();
            let result = match body["method"].as_str().unwrap() {
                "chain_getBlockHash" if body["params"][0] == 0 => json!(state.genesis),
                "chain_getBlockHash" | "chain_getFinalizedHead" => {
                    json!(format!("0x{}", "11".repeat(32)))
                }
                "chain_getHeader" => json!({"number":"0x64"}),
                "state_getRuntimeVersion" => {
                    crate::api::substrate_json_rpc::tests::runtime_version_result(Chain::Polkadot)
                }
                "state_call" if crate::api::substrate_json_rpc::tests::asks_for_metadata(&body) => {
                    crate::api::substrate_json_rpc::tests::metadata_result(Chain::Polkadot)
                }
                "state_getKeysPaged" => json!([fixture["state"]["pool"]["key"]]),
                "state_getStorage" => {
                    let key = body["params"][0].as_str().unwrap();
                    if key == POOL_REWARD_ACCOUNT_KEY {
                        let mut bytes = vec![0; 16];
                        bytes.extend(state.reward_free.to_le_bytes());
                        bytes.extend([0; 16]);
                        bytes.extend(state.reward_frozen.to_le_bytes());
                        bytes.extend([0; 16]);
                        json!(format!("0x{}", hex::encode(bytes)))
                    } else if key == POOL_LEDGER_KEY {
                        let active = Compact(state.pool_active);
                        let unlocking = Vec::<(Compact<u128>, Compact<u32>)>::new();
                        json!(format!(
                            "0x{}",
                            hex::encode((account(POOL_BONDED), active, active, unlocking).encode())
                        ))
                    } else if key == POOL_NOMINATORS_KEY {
                        if state.pool_nominating {
                            // Targets, the era submitted in, not suppressed.
                            let nominations = (vec![[1u8; 32]], 10u32, false);
                            json!(format!("0x{}", hex::encode(nominations.encode())))
                        } else {
                            Value::Null
                        }
                    } else if key.starts_with("0x26aa394eea5630e07c48ae0c9558cef7b99d") {
                        let mut bytes = vec![0; 16];
                        bytes.extend(state.free.to_le_bytes());
                        bytes.extend(vec![0; 48]);
                        json!(format!("0x{}", hex::encode(bytes)))
                    } else if key == MIN_CREATE_BOND_KEY || key == MIN_NOMINATOR_BOND_KEY {
                        let value = if key == MIN_CREATE_BOND_KEY {
                            state.min_create_bond
                        } else {
                            state.min_nominator_bond
                        };
                        value.map_or(Value::Null, |value| {
                            json!(format!("0x{}", hex::encode(value.encode())))
                        })
                    } else if key == fixture["state"]["pool"]["key"] {
                        bonded_pool(&fixture, &state)
                    } else {
                        let item = fixture["state"]
                            .as_object()
                            .unwrap()
                            .iter()
                            .find(|(_, row)| row["key"] == key)
                            .unwrap_or_else(|| panic!("unexpected storage key {key}"));
                        match item.0.as_str() {
                            "member" if !state.member => Value::Null,
                            "member" => pool_member(&fixture, &state),
                            "subpools" => sub_pools(&fixture, &state),
                            _ => item.1["hex"].clone(),
                        }
                    }
                }
                "state_call" => {
                    let input = decode_hex(body["params"][1].as_str().unwrap()).unwrap();
                    let bytes = match body["params"][0].as_str().unwrap() {
                        "NominationPoolsApi_points_to_balance" => {
                            let (_, points) = <(u32, u128)>::decode(&mut input.as_slice()).unwrap();
                            ratio(points, 1_800_000_000_000, 2_000_000_000_000)
                                .unwrap()
                                .encode()
                        }
                        "NominationPoolsApi_balance_to_points" => {
                            let (_, amount) = <(u32, u128)>::decode(&mut input.as_slice()).unwrap();
                            (amount * 10 / 9).encode()
                        }
                        "NominationPoolsApi_pending_rewards" => state.pending_rewards.encode(),
                        "NominationPoolsApi_member_needs_delegate_migration" => {
                            state.member_migration.encode()
                        }
                        "NominationPoolsApi_pool_needs_delegate_migration" => {
                            state.pool_migration.encode()
                        }
                        "NominationPoolsApi_member_pending_slash" => state.pending_slash.encode(),
                        method => panic!("unexpected state_call {method}"),
                    };
                    json!(format!("0x{}", hex::encode(bytes)))
                }
                "system_accountNextIndex" => json!(state.nonce),
                "payment_queryInfo" => json!({"partialFee":state.fee.to_string()}),
                name => panic!("unexpected RPC {name}"),
            };
            ResponseTemplate::new(200)
                .set_body_json(json!({"jsonrpc":"2.0","id":1,"result":result}))
        })
        .mount(&server)
        .await;
    (
        SubstrateClient::new(Arc::new(vec![server.uri()])),
        state,
        server,
    )
}

#[tokio::test]
async fn pool_snapshot_proves_network_and_keeps_slashed_chunks_and_rewards_exact() {
    let (client, state, server) = node().await;
    let snapshot = client.nomination_pool_snapshot(&[7; 32]).await.unwrap();
    assert_eq!(snapshot.minimum_join, 10_000_000_000);
    let member = snapshot.member.unwrap();
    assert_eq!(member.active_balance, 900_000_000_000);
    assert_eq!(member.pending_rewards, 30_000_000_000);
    assert_eq!(member.withdrawable_balance, 90_000_000_000);
    assert_eq!(member.unbonding_balance, 45_000_000_000);
    assert_eq!(member.next_unlock_era, Some(20));
    assert!(member.unlocked_entry);
    assert_eq!(member.pool_id, 7);
    let pools = client.fetch_nomination_pools().await.unwrap();
    assert_eq!(pools[0].name, "Spectra Pool");
    assert_eq!(pools[0].commission, Some(0.1));
    assert_eq!(pools[0].active_balance, 1_800_000_000_000);
    let before = server.received_requests().await.unwrap().len();
    state.lock().unwrap().genesis = format!("0x{}", "ff".repeat(32));
    assert!(client.nomination_pool_snapshot(&[7; 32]).await.is_err());
    let requests = server.received_requests().await.unwrap();
    assert!(requests[before..].iter().all(|request| {
        serde_json::from_slice::<Value>(&request.body).unwrap()["method"] == "chain_getBlockHash"
    }));
}
#[tokio::test]
async fn missing_membership_is_an_empty_position_after_network_proof() {
    let (client, state, _server) = node().await;
    state.lock().unwrap().member = false;
    assert!(
        client
            .nomination_pool_snapshot(&[7; 32])
            .await
            .unwrap()
            .member
            .is_none()
    );
}

async fn unbond_limit(client: &SubstrateClient) -> UnbondLimit {
    let snapshot = client.nomination_pool_snapshot(&[7; 32]).await.unwrap();
    client.pool_unbond_limit(&snapshot, &[7; 32]).await.unwrap()
}
#[tokio::test]
async fn unbond_limit_is_min_join_bond_for_a_member_and_the_depositor_minimum_for_the_depositor() {
    let (client, state, _server) = node().await;
    let member = UnbondLimit {
        minimum_remaining: 10_000_000_000,
        full_unbond: true,
        room: true,
        pool_active: 1_800_000_000_000,
        pool_minimum: 250_000_000_000,
    };
    assert_eq!(unbond_limit(&client).await, member);
    state.lock().unwrap().depositor = [7; 32];
    assert_eq!(
        unbond_limit(&client).await,
        UnbondLimit {
            minimum_remaining: 500_000_000_000,
            full_unbond: false,
            ..member
        }
    );
    state.lock().unwrap().min_nominator_bond = Some(600_000_000_000);
    assert_eq!(
        unbond_limit(&client).await.minimum_remaining,
        600_000_000_000
    );
    // Empty items read as the runtime's declared default, zero.
    {
        let mut state = state.lock().unwrap();
        state.min_create_bond = None;
        state.min_nominator_bond = None;
    }
    assert_eq!(
        unbond_limit(&client).await.minimum_remaining,
        10_000_000_000
    );
    // Only a destroying pool whose points are all the depositor's, with no
    // other member, lets the depositor leave.
    {
        let mut state = state.lock().unwrap();
        state.pool_state = 2;
        state.member_counter = 1;
        state.pool_points = 1_000_000_000_000;
    }
    assert!(unbond_limit(&client).await.full_unbond);
    let changes: [fn(&mut NodeState); 3] = [
        |state| state.pool_state = 1,
        |state| state.member_counter = 2,
        |state| state.pool_points = 2_000_000_000_000,
    ];
    for change in changes {
        let saved = state.lock().unwrap().clone();
        change(&mut state.lock().unwrap());
        assert!(!unbond_limit(&client).await.full_unbond);
        *state.lock().unwrap() = saved;
    }
}

/// Unbonding entries at `eras`, a DOT of points each.
fn entries(eras: impl IntoIterator<Item = u32>) -> Option<Vec<(u32, u128)>> {
    Some(eras.into_iter().map(|era| (era, 10_000_000_000)).collect())
}
/// `MaxUnbonding` is 32 and the active era 10; an unbond now goes to era
/// 12. Only a free entry is room: the extrinsic is immortal, so an era that
/// turns before it lands moves the unbond to an era with no entry.
#[tokio::test]
async fn unbond_room_is_a_free_entry_below_max_unbonding() {
    let (client, state, _server) = node().await;
    let room = async |eras: Option<Vec<(u32, u128)>>| {
        state.lock().unwrap().unbonding_eras = eras;
        unbond_limit(&client).await.room
    };
    assert!(room(entries(100..131)).await);
    assert!(room(entries((100..130).chain([12]))).await);
    assert!(!room(entries(100..132)).await);
    // Unlocked entries hold their place until they are withdrawn.
    assert!(!room(entries((1..=10).chain(100..122))).await);
    // An entry for era 12 is not room.
    assert!(!room(entries((100..131).chain([12]))).await);
}

/// A pool's accounts as Polkadot Asset Hub's `NominationPoolsApi_pool_accounts`
/// answered for pool 1 on 2026-12-16: its bonded account, then its reward
/// account.
#[test]
fn pool_accounts_are_derived_as_the_runtime_derives_them() {
    let answer = decode_hex(
        "0x6d6f646c70792f6e6f706c7300010000000000000000000000000000000000006d6f646c70792f6e6f706c730101000000000000000000000000000000000000",
    )
    .unwrap();
    assert_eq!(pool_account(*b"py/nopls", BONDED_ACCOUNT, 1), answer[..32]);
    assert_eq!(pool_account(*b"py/nopls", REWARD_ACCOUNT, 1), answer[32..]);
    assert_eq!(
        pool_account(*b"py/nopls", BONDED_ACCOUNT, 7),
        account(POOL_BONDED)
    );
    assert_eq!(
        pool_account(*b"py/nopls", REWARD_ACCOUNT, 7),
        account(POOL_REWARD)
    );
}

/// Pool 7 stakes 180 DOT and the minimum nominator bond is 25 DOT; the
/// existential deposit is the runtime's.
#[tokio::test]
async fn unbond_limit_reads_the_pools_stake_and_nomination() {
    let (client, state, _server) = node().await;
    let limit = unbond_limit(&client).await;
    assert_eq!(
        (limit.pool_active, limit.pool_minimum),
        (1_800_000_000_000, 250_000_000_000)
    );
    // Unbonding all of the stake chills the pool; otherwise 25 DOT stays.
    assert!(limit.pool_allows(1_550_000_000_000));
    assert!(!limit.pool_allows(1_550_000_000_001));
    assert!(limit.pool_allows(1_800_000_000_000));
    // A chilled pool keeps no minimum.
    state.lock().unwrap().pool_nominating = false;
    let chilled = unbond_limit(&client).await;
    assert_eq!(chilled.pool_minimum, 0);
    assert!(chilled.pool_allows(1_799_999_999_999));
    // An empty minimum is the existential deposit.
    {
        let mut state = state.lock().unwrap();
        state.pool_nominating = true;
        state.min_nominator_bond = None;
    }
    let snapshot = client.nomination_pool_snapshot(&[7; 32]).await.unwrap();
    assert_eq!(
        unbond_limit(&client).await.pool_minimum,
        snapshot.context.runtime.existential_deposit
    );
}

/// The member's 3 DOT of pending rewards are paid from pool 7's reward
/// account only if it keeps its 1 DOT freeze, or without a freeze its
/// existential deposit; nothing pending is no payout.
#[tokio::test]
async fn rewards_are_payable_while_the_reward_account_keeps_its_deposit_and_freeze() {
    let (client, state, _server) = node().await;
    let payable = async |free: u128, frozen: u128| {
        {
            let mut state = state.lock().unwrap();
            state.reward_free = free;
            state.reward_frozen = frozen;
        }
        let snapshot = client.nomination_pool_snapshot(&[7; 32]).await.unwrap();
        client.pool_rewards_payable(&snapshot).await.unwrap()
    };
    assert!(payable(40_000_000_000, 10_000_000_000).await);
    assert!(!payable(39_999_999_999, 10_000_000_000).await);
    // Without a freeze it keeps the existential deposit.
    let snapshot = client.nomination_pool_snapshot(&[7; 32]).await.unwrap();
    let deposit = snapshot.context.runtime.existential_deposit;
    assert!(payable(30_000_000_000 + deposit, 0).await);
    assert!(!payable(30_000_000_000 + deposit - 1, 0).await);
    state.lock().unwrap().pending_rewards = 0;
    assert!(payable(0, 0).await);
}

mod ratio_tests {
    use super::*;
    #[test]
    fn ratio_accounts_for_slashing_without_overflow() {
        assert_eq!(ratio(100, 90, 100).unwrap(), 90);
        assert_eq!(ratio(u128::MAX, u128::MAX, u128::MAX).unwrap(), u128::MAX);
        assert!(ratio(1, 1, 0).is_err());
    }
}
