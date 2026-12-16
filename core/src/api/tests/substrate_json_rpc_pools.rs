use super::*;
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
    /// `Staking::AreNominatorsSlashable`; `None` is an empty item.
    pub are_nominators_slashable: Option<bool>,
    /// The member's unbonding entries as (era, points), written over the
    /// fixture's; `None` keeps the fixture's eras 5 and 20.
    pub unbonding_eras: Option<Vec<(u32, u128)>>,
}

/// Storage keys computed apart from core's metadata (twox128 of pallet and
/// item, checked against Polkadot Asset Hub on 2026-12-15).
const MIN_CREATE_BOND_KEY: &str =
    "0x7a6d38deaa01cb6e76ee69889f16962749d67997de33812a1cc37310f765b82e";
const MIN_NOMINATOR_BOND_KEY: &str =
    "0x5f3e4907f716ac89b6347d15ececedcaed441ceb81326c56263efbb60c95c2e4";
const ARE_NOMINATORS_SLASHABLE_KEY: &str =
    "0x5f3e4907f716ac89b6347d15ececedca55bc096b69527e2f7b27502046320a37";

/// The fixture's `PoolMembers` value for the member, with `state`'s
/// unbonding entries in place of its own.
fn pool_member(fixture: &Value, state: &NodeState) -> Value {
    let value = &fixture["state"]["member"]["hex"];
    let Some(eras) = &state.unbonding_eras else {
        return value.clone();
    };
    // Pool id, points and reward counter, then the unbonding map, which
    // SCALE lays out as a sequence of pairs in key order.
    let mut bytes = decode_hex(value.as_str().unwrap()).unwrap();
    bytes.truncate(36);
    let mut eras = eras.clone();
    eras.sort();
    bytes.extend(eras.encode());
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
        // Polkadot Asset Hub's value on 2026-12-15.
        are_nominators_slashable: Some(false),
        unbonding_eras: None,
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
                    if key.starts_with("0x26aa394eea5630e07c48ae0c9558cef7b99d") {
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
                    } else if key == ARE_NOMINATORS_SLASHABLE_KEY {
                        state.are_nominators_slashable.map_or(Value::Null, |value| {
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
                        "NominationPoolsApi_pending_rewards" => 30_000_000_000u128.encode(),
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
    assert_eq!(
        unbond_limit(&client).await,
        UnbondLimit {
            minimum_remaining: 10_000_000_000,
            full_unbond: true,
            room: true
        }
    );
    state.lock().unwrap().depositor = [7; 32];
    assert_eq!(
        unbond_limit(&client).await,
        UnbondLimit {
            minimum_remaining: 500_000_000_000,
            full_unbond: false,
            room: true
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
/// The active era is 10 and `MaxUnbonding` 32. An unbond goes to era 12
/// while nominators are not slashable (`NominatorFastUnbondDuration`, 2)
/// and to era 38 while they are (`BondingDuration`, 28, and the item's
/// default when empty).
#[tokio::test]
async fn unbond_room_reuses_the_unbond_eras_entry_and_stops_at_max_unbonding() {
    let (client, state, _server) = node().await;
    let room = async |eras: Option<Vec<(u32, u128)>>, slashable: Option<bool>| {
        {
            let mut state = state.lock().unwrap();
            state.unbonding_eras = eras;
            state.are_nominators_slashable = slashable;
        }
        unbond_limit(&client).await.room
    };
    assert!(room(entries(100..131), Some(false)).await);
    assert!(!room(entries(100..132), Some(false)).await);
    // Unlocked entries hold their place until they are withdrawn.
    assert!(!room(entries((1..=10).chain(100..122)), Some(false)).await);
    let with_fast_era = entries((100..131).chain([12]));
    let with_full_era = entries((100..131).chain([38]));
    assert!(room(with_fast_era.clone(), Some(false)).await);
    assert!(!room(with_fast_era.clone(), Some(true)).await);
    assert!(!room(with_fast_era, None).await);
    assert!(room(with_full_era.clone(), Some(true)).await);
    assert!(room(with_full_era.clone(), None).await);
    assert!(!room(with_full_era, Some(false)).await);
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
