//! Owned Polkadot nomination-pool intents use the normal persisted send stages.
use super::*;
use crate::api::substrate_json_rpc::{SubstrateClient, pools::PoolMember};
use crate::send::polkadot_pools::{PoolCall, encode_pool_call};
use crate::send::stages::{PreparedPayload, StoredSend};
use crate::staking::{StakingAction, StakingPosition, StakingPositionStatus, StakingRequest};

fn position_id(pool: u32) -> String {
    format!("polkadot:pool:{pool}")
}
fn refusal(message: &str) -> SpectraBridgeError {
    SpectraBridgeError::invalid(message)
}
fn action_amount(request: &StakingRequest) -> Result<u128, SpectraBridgeError> {
    let value = crate::amount::input::parse_raw_amount(
        request
            .amount
            .as_deref()
            .ok_or_else(|| refusal("Staking amount is required"))?,
        10,
    )?;
    if value == 0 {
        return Err(refusal("Staking amount must be positive"));
    }
    Ok(value)
}
fn owned_member<'a>(
    request: &StakingRequest,
    member: Option<&'a PoolMember>,
) -> Result<&'a PoolMember, SpectraBridgeError> {
    let member = member.ok_or_else(|| refusal("Wallet has no nomination pool position"))?;
    if request.position_id.as_deref() != Some(position_id(member.pool_id).as_str()) {
        return Err(refusal(
            "Nomination pool position does not belong to this wallet",
        ));
    }
    Ok(member)
}
/// Whether `withdraw_unbonded` succeeds for `member`: it needs an unlocked
/// entry, and clears one whatever it is still worth, so an entry slashed to
/// nothing makes room too. A member whose pool balance is all gone has no
/// delegation left to release from, and the call fails.
fn withdrawable(member: &PoolMember) -> bool {
    member.unlocked_entry
        && (member.active_balance > 0
            || member.unbonding_balance > 0
            || member.withdrawable_balance > 0)
}

impl WalletService {
    pub(super) async fn prepare_substrate_staking(
        &self,
        request: &StakingRequest,
        owner: &str,
    ) -> Result<PreparedPayload, SpectraBridgeError> {
        let eps = self
            .endpoints_for(Chain::Polkadot, &[EndpointCapability::Staking])
            .await?;
        crate::api::http::race(&eps, |endpoint| async move {
            prepare_pool_call(
                SubstrateClient::new(Arc::new(vec![endpoint])),
                request,
                owner,
            )
            .await
        })
        .await
    }
    pub(super) async fn fetch_substrate_staking_positions(
        &self,
        owner: &str,
    ) -> Result<Vec<StakingPosition>, SpectraBridgeError> {
        let eps = self
            .endpoints_for(Chain::Polkadot, &[EndpointCapability::Staking])
            .await?;
        crate::api::http::race(&eps, |endpoint| async move {
            let client = SubstrateClient::new(Arc::new(vec![endpoint]));
            let account = crate::derivation::polkadot::decode_ss58(Chain::Polkadot, owner)
                .map_err(SpectraBridgeError::invalid)?;
            let snapshot = client.nomination_pool_snapshot(&account).await?;
            let Some(member) = snapshot.member.as_ref() else {
                return Ok(Vec::new());
            };
            // A top-up, an unbond and a claim each pay out the pending
            // rewards first, and fail when the pool cannot pay them.
            let rewards_payable = client.pool_rewards_payable(&snapshot).await?;
            let mut available_actions = Vec::new();
            if rewards_payable {
                available_actions.push(StakingAction::Stake);
            }
            if member.active_balance > 0 && rewards_payable {
                // Unstake is offered where some unbond can succeed: not to
                // the depositor at or below its minimum bond until it may
                // leave, nor to a member whose unbonding entries are full.
                // A pool whose stake is at the nominator minimum while it
                // nominates takes only an unbond of all of its stake.
                let limit = client.pool_unbond_limit(&snapshot, &account).await?;
                let partial = member.active_balance > limit.minimum_remaining
                    && limit.pool_active > limit.pool_minimum;
                let full = limit.full_unbond && limit.pool_allows(member.active_balance);
                if limit.room && (partial || full) {
                    available_actions.push(StakingAction::Unstake);
                }
            }
            if withdrawable(member) {
                available_actions.push(StakingAction::Withdraw);
            }
            if member.pending_rewards > 0 && rewards_payable {
                available_actions.push(StakingAction::ClaimRewards);
            }
            Ok(vec![StakingPosition {
                id: position_id(member.pool_id),
                owner: owner.into(),
                validator_identifier: member.pool_id.to_string(),
                vote_delegate_identifier: None,
                status: if member.active_balance > 0 {
                    StakingPositionStatus::Active
                } else if member.withdrawable_balance > 0 {
                    StakingPositionStatus::Withdrawable
                } else if member.unbonding_balance > 0 {
                    StakingPositionStatus::Unbonding
                } else {
                    StakingPositionStatus::Inactive
                },
                staked_amount_smallest_unit: member.active_balance.to_string(),
                unbonding_amount_smallest_unit: member.unbonding_balance.to_string(),
                withdrawable_amount_smallest_unit: member.withdrawable_balance.to_string(),
                claimable_rewards_smallest_unit: Some(member.pending_rewards.to_string()),
                pending_rewards_smallest_unit: None,
                rewards_unlock_time_unix: None,
                unlock_epoch: member.next_unlock_era.map(u64::from),
                unlock_time_unix: None,
                available_actions,
            }])
        })
        .await
    }
    pub(super) async fn validate_substrate_staking_state(
        &self,
        stored: &StoredSend,
    ) -> Result<(), SpectraBridgeError> {
        let request = stored
            .view
            .staking
            .as_ref()
            .ok_or_else(|| refusal("Staking intent is missing"))?;
        let PreparedPayload::Substrate(prepared) = &stored.prepared else {
            return Err(refusal("Invalid nomination pool transaction"));
        };
        let PreparedPayload::Substrate(current) = self
            .prepare_substrate_staking(request, &stored.view.sender)
            .await?
        else {
            unreachable!()
        };
        if prepared.runtime != current.runtime
            || prepared.call_data != current.call_data
            || prepared.nonce != current.nonce
            || prepared.amount != current.amount
            || current.fee > prepared.fee
        {
            return Err(refusal(
                "Nomination pool state or fee changed; build and review again",
            ));
        }
        Ok(())
    }
}

/// The nomination-pool call a staking action makes for `owner`, with the
/// migrations and slash its membership needs first, read at one snapshot.
async fn prepare_pool_call(
    client: SubstrateClient,
    request: &StakingRequest,
    owner: &str,
) -> Result<PreparedPayload, SpectraBridgeError> {
    let account = crate::derivation::polkadot::decode_ss58(Chain::Polkadot, owner)
        .map_err(SpectraBridgeError::invalid)?;
    let snapshot = client.nomination_pool_snapshot(&account).await?;
    let at = &snapshot.context.block_hash;
    let mut prerequisites = Vec::new();
    if let Some(member) = snapshot.member.as_ref() {
        if member.pool_needs_migration {
            prerequisites.push(PoolCall::MigratePool {
                pool_id: member.pool_id,
            });
        }
        if member.needs_migration || member.pool_needs_migration {
            let total = member
                .active_balance
                .checked_add(member.unbonding_balance)
                .and_then(|n| n.checked_add(member.withdrawable_balance))
                .ok_or_else(|| refusal("Nomination pool balance overflow"))?;
            if total < snapshot.context.runtime.existential_deposit {
                return Err(refusal(
                    "Nomination pool balance is below the delegation migration deposit",
                ));
            }
            prerequisites.push(PoolCall::MigrateMember { member: account });
        }
        if member.pending_slash >= snapshot.context.runtime.existential_deposit {
            prerequisites.push(PoolCall::ApplySlash { member: account });
        }
    }
    let (call, spend) = match request.action {
        StakingAction::Stake => {
            let amount = action_amount(request)?;
            if let Some(member) = snapshot.member.as_ref() {
                if request
                    .validator_id
                    .as_deref()
                    .is_some_and(|id| id != member.pool_id.to_string())
                {
                    return Err(refusal(
                        "Existing pool membership must be withdrawn before choosing another pool",
                    ));
                }
                if !client.pool_rewards_payable(&snapshot).await? {
                    return Err(refusal(
                        "The nomination pool's reward account cannot pay the pending rewards a top-up claims first",
                    ));
                }
                (PoolCall::BondExtra { amount }, amount)
            } else {
                let id = request
                    .validator_id
                    .as_deref()
                    .ok_or_else(|| refusal("Nomination pool is required"))?;
                let pool = id
                    .parse::<u32>()
                    .ok()
                    .filter(|pool| *pool > 0 && pool.to_string() == id)
                    .ok_or_else(|| refusal("Invalid nomination pool ID"))?;
                let pool = client.pool_in(&snapshot, pool).await?;
                if !pool.is_open {
                    return Err(refusal("Nomination pool is not open"));
                }
                if pool.needs_migration {
                    prerequisites.push(PoolCall::MigratePool { pool_id: pool.id });
                }
                if amount < snapshot.minimum_join {
                    return Err(refusal(
                        "Amount is below the current nomination pool minimum",
                    ));
                }
                (
                    PoolCall::Join {
                        amount,
                        pool_id: pool.id,
                    },
                    amount,
                )
            }
        }
        StakingAction::Unstake => {
            let member = owned_member(request, snapshot.member.as_ref())?;
            let amount = action_amount(request)?;
            if amount > member.active_balance {
                return Err(refusal("Amount exceeds the owned nomination pool stake"));
            }
            let points = if amount == member.active_balance {
                member.points
            } else {
                client
                    .pool_points_for_balance(member.pool_id, amount, at)
                    .await?
            };
            if points == 0 || points > member.points {
                return Err(refusal("Invalid nomination pool unbonding points"));
            }
            // `unbond` compares the balance the remaining points stand for
            // with the member's minimum; a full unbond is a matter of points.
            let limit = client.pool_unbond_limit(&snapshot, &account).await?;
            let below_minimum = points < member.points
                && client
                    .pool_balance_for_points(member.pool_id, member.points - points, at)
                    .await?
                    < limit.minimum_remaining;
            if !limit.full_unbond && (below_minimum || points == member.points) {
                return Err(refusal(
                    "A pool's depositor keeps its minimum bond until the pool is being destroyed and has no other member",
                ));
            }
            if below_minimum {
                return Err(refusal(
                    "Unbond all of it, or leave at least the nomination pool minimum bonded",
                ));
            }
            if !client.pool_rewards_payable(&snapshot).await? {
                return Err(refusal(
                    "The nomination pool's reward account cannot pay the pending rewards an unbond claims first",
                ));
            }
            // Staking unbonds the balance the points stand for from the
            // pool's stake.
            let balance = if points == member.points {
                member.active_balance
            } else {
                client
                    .pool_balance_for_points(member.pool_id, points, at)
                    .await?
            };
            if !limit.pool_allows(balance) {
                return Err(refusal(
                    "This unbond would leave the nomination pool's stake below the minimum nominator bond while it nominates",
                ));
            }
            if !limit.room {
                return Err(refusal(
                    "Nomination pool unbonding requests are at their limit; withdraw unlocked funds before unbonding more",
                ));
            }
            (
                PoolCall::Unbond {
                    member: account,
                    points,
                },
                0,
            )
        }
        StakingAction::Withdraw => {
            let member = owned_member(request, snapshot.member.as_ref())?;
            if !member.unlocked_entry {
                return Err(refusal("Nomination pool funds have not finished unbonding"));
            }
            if !withdrawable(member) {
                return Err(refusal(
                    "Nothing is left in this nomination pool position to withdraw",
                ));
            }
            (
                PoolCall::Withdraw {
                    member: account,
                    slashing_spans: 0,
                },
                0,
            )
        }
        StakingAction::ClaimRewards => {
            let member = owned_member(request, snapshot.member.as_ref())?;
            if member.pending_rewards == 0 {
                return Err(refusal("Nomination pool has no claimable rewards"));
            }
            if !client.pool_rewards_payable(&snapshot).await? {
                return Err(refusal(
                    "The nomination pool's reward account cannot pay the pending rewards",
                ));
            }
            (PoolCall::Claim, 0)
        }
        StakingAction::DelegateVote => {
            return Err(refusal("A nomination pool member does not delegate a vote"));
        }
    };
    let call = if prerequisites.is_empty() {
        call
    } else {
        prerequisites.push(call);
        PoolCall::BatchAll(prerequisites)
    };
    let bytes = encode_pool_call(&snapshot.call_metadata()?, &call)?;
    let prepared = crate::send::polkadot::prepare_call(
        &client,
        Chain::Polkadot,
        owner,
        snapshot.context,
        bytes,
        spend,
    )
    .await?;
    Ok(PreparedPayload::Substrate(prepared))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::substrate_json_rpc::pools::tests::node;
    use crate::service::ChainEndpoints;
    use crate::staking::StakingAction;

    fn request(action: StakingAction, amount: Option<&str>) -> StakingRequest {
        StakingRequest {
            wallet_id: "owned-wallet".into(),
            chain_id: Chain::Polkadot,
            action,
            validator_id: Some("7".into()),
            position_id: Some("polkadot:pool:7".into()),
            amount: amount.map(str::to_string),
            lockup_seconds: None,
            registration_wallet_id: None,
        }
    }
    async fn prepare(
        service: &WalletService,
        request: StakingRequest,
    ) -> crate::send::polkadot::PreparedPolkadotTransaction {
        let owner = crate::derivation::primitives::encode_ss58(&[7; 32], 0);
        let PreparedPayload::Substrate(value) = service
            .prepare_substrate_staking(&request, &owner)
            .await
            .unwrap()
        else {
            panic!("wrong protocol")
        };
        value
    }
    #[tokio::test]
    async fn all_pool_actions_build_reviewed_calls_from_owned_current_state() {
        let (_, state, server) = node().await;
        let service = WalletService::serving(vec![ChainEndpoints {
            chain_id: Chain::Polkadot,
            capabilities: vec![EndpointCapability::Staking],
            endpoints: vec![server.uri()],
        }])
        .unwrap();
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/polkadot-staking-vectors.json"
        ))
        .unwrap();
        state.lock().unwrap().member = false;
        let join = prepare(&service, request(StakingAction::Stake, Some("1"))).await;
        assert_eq!(join.amount, 10_000_000_000);
        assert_eq!(
            format!("0x{}", hex::encode(join.call_data)),
            fixture["calls"]["join"]
        );
        state.lock().unwrap().member = true;
        for (action, amount, key, budget) in [
            (StakingAction::Stake, Some("1"), "bondExtra", 10_000_000_000),
            (StakingAction::Withdraw, None, "withdraw", 0),
            (StakingAction::ClaimRewards, None, "claim", 0),
        ] {
            let prepared = prepare(&service, request(action, amount)).await;
            assert_eq!(prepared.amount, budget);
            assert_eq!(
                format!("0x{}", hex::encode(prepared.call_data)),
                fixture["calls"][key]
            );
        }
        let unbond = prepare(&service, request(StakingAction::Unstake, Some("90"))).await;
        let (client, _state, _server) = node().await;
        let metadata = client
            .nomination_pool_snapshot(&[7; 32])
            .await
            .unwrap()
            .call_metadata()
            .unwrap();
        assert_eq!(
            unbond.call_data,
            encode_pool_call(
                &metadata,
                &PoolCall::Unbond {
                    member: [7; 32],
                    points: 1_000_000_000_000
                }
            )
            .unwrap()
        );
        assert_eq!(unbond.amount, 0);
        {
            let mut state = state.lock().unwrap();
            state.pool_migration = true;
            state.member_migration = true;
            state.pending_slash = join.runtime.existential_deposit;
        }
        let migrated = prepare(&service, request(StakingAction::ClaimRewards, None)).await;
        assert_eq!(
            format!("0x{}", hex::encode(migrated.call_data)),
            fixture["calls"]["batchAll"]
        );
        // A position ID from another pool cannot authorize a withdrawal.
        let mut foreign = request(StakingAction::Withdraw, None);
        foreign.position_id = Some("polkadot:pool:8".into());
        let owner = crate::derivation::primitives::encode_ss58(&[7; 32], 0);
        assert!(
            service
                .prepare_substrate_staking(&foreign, &owner)
                .await
                .unwrap_err()
                .to_string()
                .contains("does not belong")
        );
        state.lock().unwrap().free = 0;
        assert!(
            service
                .prepare_substrate_staking(&request(StakingAction::Stake, Some("1")), &owner)
                .await
                .is_err()
        );
    }

    async fn refused(service: &WalletService, request: StakingRequest) -> String {
        let owner = crate::derivation::primitives::encode_ss58(&[7; 32], 0);
        match service.prepare_substrate_staking(&request, &owner).await {
            Ok(_) => panic!("{:?} {:?} was built", request.action, request.amount),
            Err(error) => error.to_string(),
        }
    }
    fn pool_service(server: &wiremock::MockServer) -> Arc<WalletService> {
        WalletService::serving(vec![ChainEndpoints {
            chain_id: Chain::Polkadot,
            capabilities: vec![EndpointCapability::Staking],
            endpoints: vec![server.uri()],
        }])
        .unwrap()
    }
    const BELOW_MINIMUM: &str =
        "Unbond all of it, or leave at least the nomination pool minimum bonded";
    const DEPOSITOR_BOND: &str = "A pool's depositor keeps its minimum bond";
    const NO_ROOM: &str = "Nomination pool unbonding requests are at their limit";
    const POOL_MINIMUM: &str =
        "This unbond would leave the nomination pool's stake below the minimum nominator bond";
    const UNBOND_UNPAYABLE: &str = "The nomination pool's reward account cannot pay the pending rewards an unbond claims first";
    const TOP_UP_UNPAYABLE: &str =
        "The nomination pool's reward account cannot pay the pending rewards a top-up claims first";
    const CLAIM_UNPAYABLE: &str =
        "The nomination pool's reward account cannot pay the pending rewards";
    const NOT_UNBONDED: &str = "Nomination pool funds have not finished unbonding";
    const NOTHING_LEFT: &str = "Nothing is left in this nomination pool position to withdraw";

    /// Unbonding entries at `eras`, a DOT of points each.
    fn entries(eras: impl IntoIterator<Item = u32>) -> Option<Vec<(u32, u128)>> {
        Some(eras.into_iter().map(|era| (era, 10_000_000_000)).collect())
    }
    async fn actions(service: &WalletService) -> Vec<StakingAction> {
        let owner = crate::derivation::primitives::encode_ss58(&[7; 32], 0);
        let positions = service
            .fetch_substrate_staking_positions(&owner)
            .await
            .unwrap();
        assert_eq!(positions.len(), 1);
        positions[0].available_actions.clone()
    }

    /// `MaxUnbonding` is 32 and an unbond in active era 10 goes to era 12:
    /// with 32 entries and none for era 12 the pallet fails it with
    /// `MaxUnbondingLimit`, unlocked entries included. The extrinsic is
    /// immortal, so an entry for era 12 is no room either: an era that
    /// turns before inclusion moves the unbond to era 13.
    #[tokio::test]
    async fn a_pool_unbond_without_a_free_unbonding_entry_is_refused() {
        let (_, state, server) = node().await;
        let service = pool_service(&server);
        for eras in [
            (1..=10).chain(100..122).collect::<Vec<_>>(),
            (1..=10).chain(100..121).chain([12]).collect(),
        ] {
            state.lock().unwrap().unbonding_eras = entries(eras);
            let error = refused(&service, request(StakingAction::Unstake, Some("1"))).await;
            assert!(error.contains(NO_ROOM), "{error}");
            assert_eq!(
                actions(&service).await,
                [
                    StakingAction::Stake,
                    StakingAction::Withdraw,
                    StakingAction::ClaimRewards
                ]
            );
        }
        state.lock().unwrap().unbonding_eras = entries((1..=10).chain(100..121));
        prepare(&service, request(StakingAction::Unstake, Some("1"))).await;
        assert!(actions(&service).await.contains(&StakingAction::Unstake));
    }

    /// Pool 7 stakes 180 DOT and nominates; with a 100 DOT minimum nominator
    /// bond staking's `unbond` fails with `InsufficientBond` once less than
    /// 100 DOT would stay, unless the pool is chilled.
    #[tokio::test]
    async fn a_pool_unbond_leaving_the_pools_stake_below_the_nominator_minimum_is_refused() {
        let (_, state, server) = node().await;
        let service = pool_service(&server);
        state.lock().unwrap().min_nominator_bond = Some(1_000_000_000_000);
        prepare(&service, request(StakingAction::Unstake, Some("80"))).await;
        for amount in ["80.1", "90"] {
            let error = refused(&service, request(StakingAction::Unstake, Some(amount))).await;
            assert!(error.contains(POOL_MINIMUM), "{amount}: {error}");
        }
        assert!(actions(&service).await.contains(&StakingAction::Unstake));
        // At the minimum the pool takes no unbond short of all its stake.
        state.lock().unwrap().min_nominator_bond = Some(1_800_000_000_000);
        let error = refused(&service, request(StakingAction::Unstake, Some("1"))).await;
        assert!(error.contains(POOL_MINIMUM), "{error}");
        assert!(!actions(&service).await.contains(&StakingAction::Unstake));
        state.lock().unwrap().pool_nominating = false;
        prepare(&service, request(StakingAction::Unstake, Some("90"))).await;
        assert!(actions(&service).await.contains(&StakingAction::Unstake));
    }

    /// `action` pays the member's 3 DOT of pending rewards from the pool's
    /// reward account, which keeps its 1 DOT freeze: a payout it cannot make
    /// fails it, so it is refused at review and again at signing, and not
    /// offered.
    async fn refused_while_rewards_are_unpayable(
        action: StakingAction,
        amount: Option<&str>,
        sentence: &str,
    ) {
        let (_, state, server) = node().await;
        let service = pool_service(&server);
        let owner = crate::derivation::primitives::encode_ss58(&[7; 32], 0);
        let call = request(action, amount);
        let stored = reviewed(call.clone(), prepare(&service, call.clone()).await, &owner);
        assert!(actions(&service).await.contains(&action));
        state.lock().unwrap().reward_free = 39_999_999_999;
        let error = refused(&service, call).await;
        assert!(error.ends_with(sentence), "{error}");
        assert!(!actions(&service).await.contains(&action));
        let error = service
            .validate_substrate_staking_state(&stored)
            .await
            .unwrap_err()
            .to_string();
        assert!(error.ends_with(sentence), "{error}");
        // Nothing pending is no payout.
        state.lock().unwrap().pending_rewards = 0;
        if action != StakingAction::ClaimRewards {
            prepare(&service, request(action, amount)).await;
            assert!(actions(&service).await.contains(&action));
        }
    }
    #[tokio::test]
    async fn a_pool_unbond_whose_reward_payout_would_fail_is_refused() {
        refused_while_rewards_are_unpayable(StakingAction::Unstake, Some("1"), UNBOND_UNPAYABLE)
            .await;
    }
    #[tokio::test]
    async fn a_pool_top_up_whose_reward_payout_would_fail_is_refused() {
        refused_while_rewards_are_unpayable(StakingAction::Stake, Some("1"), TOP_UP_UNPAYABLE)
            .await;
    }
    #[tokio::test]
    async fn a_pool_claim_whose_reward_payout_would_fail_is_refused() {
        refused_while_rewards_are_unpayable(StakingAction::ClaimRewards, None, CLAIM_UNPAYABLE)
            .await;
    }

    /// Era 5 has unlocked at active era 10. `withdraw_unbonded` clears its
    /// entry even when a slash left it worth nothing, which frees room for
    /// an unbond; an entry still unbonding, or a position worth nothing at
    /// all, is refused.
    #[tokio::test]
    async fn a_withdraw_clears_unlocked_entries_slashed_to_nothing() {
        let (client, state, server) = node().await;
        let service = pool_service(&server);
        {
            let mut state = state.lock().unwrap();
            state.unbonding_eras = entries([5]);
            state.era_pools = Some(vec![(5, 10_000_000_000, 0)]);
        }
        let snapshot = client.nomination_pool_snapshot(&[7; 32]).await.unwrap();
        assert_eq!(snapshot.member.as_ref().unwrap().withdrawable_balance, 0);
        let withdraw = prepare(&service, request(StakingAction::Withdraw, None)).await;
        assert_eq!(
            withdraw.call_data,
            encode_pool_call(
                &snapshot.call_metadata().unwrap(),
                &PoolCall::Withdraw {
                    member: [7; 32],
                    slashing_spans: 0
                }
            )
            .unwrap()
        );
        assert!(actions(&service).await.contains(&StakingAction::Withdraw));
        state.lock().unwrap().unbonding_eras = entries([20]);
        let error = refused(&service, request(StakingAction::Withdraw, None)).await;
        assert!(error.contains(NOT_UNBONDED), "{error}");
        assert!(!actions(&service).await.contains(&StakingAction::Withdraw));
        {
            let mut state = state.lock().unwrap();
            state.unbonding_eras = entries([5]);
            state.member_points = Some(0);
        }
        let error = refused(&service, request(StakingAction::Withdraw, None)).await;
        assert!(error.contains(NOTHING_LEFT), "{error}");
        assert!(!actions(&service).await.contains(&StakingAction::Withdraw));
    }

    /// The member holds 90 DOT. As the depositor it is offered Unstake only
    /// above the depositor's minimum bond, or once it may leave a
    /// destroying pool.
    #[tokio::test]
    async fn the_positions_list_offers_unstake_only_to_a_member_who_can_unbond() {
        let (_, state, server) = node().await;
        let service = pool_service(&server);
        let unstake = async || actions(&service).await.contains(&StakingAction::Unstake);
        assert!(unstake().await);
        state.lock().unwrap().depositor = [7; 32];
        assert!(unstake().await);
        for minimum in [900_000_000_000, 1_000_000_000_000] {
            state.lock().unwrap().min_create_bond = Some(minimum);
            assert!(!unstake().await, "{minimum}");
        }
        {
            let mut state = state.lock().unwrap();
            state.pool_state = 2;
            state.member_counter = 1;
            state.pool_points = 1_000_000_000_000;
        }
        assert!(unstake().await);
    }

    /// The member holds 90 DOT in pool 7 and `MinJoinBond` is 1 DOT: an
    /// unbond may leave 1 DOT or nothing, never less than 1 DOT.
    #[tokio::test]
    async fn a_member_unbond_leaving_less_than_min_join_bond_is_refused() {
        let (client, _state, server) = node().await;
        let service = pool_service(&server);
        let leaves_minimum = prepare(&service, request(StakingAction::Unstake, Some("89"))).await;
        let metadata = client
            .nomination_pool_snapshot(&[7; 32])
            .await
            .unwrap()
            .call_metadata()
            .unwrap();
        assert_eq!(
            leaves_minimum.call_data,
            encode_pool_call(
                &metadata,
                &PoolCall::Unbond {
                    member: [7; 32],
                    points: 988_888_888_888
                }
            )
            .unwrap()
        );
        let error = refused(&service, request(StakingAction::Unstake, Some("89.5"))).await;
        assert!(error.contains(BELOW_MINIMUM), "{error}");
        prepare(&service, request(StakingAction::Unstake, Some("90"))).await;
    }

    /// As the pool's depositor the member must leave the depositor's minimum
    /// bond, here `MinCreateBond`'s 50 DOT, and may leave nothing only from a
    /// destroying pool it is alone in.
    #[tokio::test]
    async fn a_depositor_unbond_keeps_the_depositor_minimum_bond() {
        let (_, state, server) = node().await;
        let service = pool_service(&server);
        state.lock().unwrap().depositor = [7; 32];
        prepare(&service, request(StakingAction::Unstake, Some("40"))).await;
        for amount in ["40.1", "90"] {
            let error = refused(&service, request(StakingAction::Unstake, Some(amount))).await;
            assert!(error.contains(DEPOSITOR_BOND), "{amount}: {error}");
        }
        // `Staking::MinNominatorBond` counts when it is the larger.
        state.lock().unwrap().min_nominator_bond = Some(600_000_000_000);
        let error = refused(&service, request(StakingAction::Unstake, Some("40"))).await;
        assert!(error.contains(DEPOSITOR_BOND), "{error}");
        {
            let mut state = state.lock().unwrap();
            state.min_nominator_bond = Some(250_000_000_000);
            state.pool_state = 2;
            state.member_counter = 1;
            state.pool_points = 1_000_000_000_000;
        }
        prepare(&service, request(StakingAction::Unstake, Some("90"))).await;
        let error = refused(&service, request(StakingAction::Unstake, Some("40.1"))).await;
        assert!(error.contains(BELOW_MINIMUM), "{error}");
        // Another member keeps the depositor's minimum in place.
        state.lock().unwrap().member_counter = 2;
        let error = refused(&service, request(StakingAction::Unstake, Some("90"))).await;
        assert!(error.contains(DEPOSITOR_BOND), "{error}");
    }

    /// Signing builds the unbond again: a minimum raised after review
    /// refuses it.
    #[tokio::test]
    async fn a_pool_minimum_raised_after_review_refuses_the_unbond_at_signing() {
        let (_, state, server) = node().await;
        let service = pool_service(&server);
        let owner = crate::derivation::primitives::encode_ss58(&[7; 32], 0);
        state.lock().unwrap().depositor = [7; 32];
        let unbond = request(StakingAction::Unstake, Some("40"));
        let stored = reviewed(unbond.clone(), prepare(&service, unbond).await, &owner);
        state.lock().unwrap().min_create_bond = Some(600_000_000_000);
        let error = service
            .validate_substrate_staking_state(&stored)
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains(DEPOSITOR_BOND), "{error}");
    }

    /// `prepared`, reviewed as a stored staking send from `owner`.
    fn reviewed(
        request: StakingRequest,
        prepared: crate::send::polkadot::PreparedPolkadotTransaction,
        owner: &str,
    ) -> StoredSend {
        use crate::send::stages::{SendArtifact, SendArtifactReview, SendStage};
        StoredSend {
            view: SendArtifact {
                id: "reviewed".into(),
                revision: 0,
                stage: SendStage::Prepared,
                wallet_id: request.wallet_id.clone(),
                chain_id: Chain::Polkadot,
                sender: owner.into(),
                recipient: "7".into(),
                memo: None,
                amount: "1".into(),
                asset: "DOT".into(),
                symbol: "DOT".into(),
                staking: Some(request.clone()),
                operation: None,
                created_at: 0.0,
                review_digest: String::new(),
                review: SendArtifactReview::default(),
                prepared_fields: Vec::new(),
                signing_payload_hex: String::new(),
                signed_payload: None,
                transaction_hash: None,
                attempts: vec![],
                selected_endpoints: vec![],
                additional_payments: Vec::new(),
            },
            request: crate::send::SendExecutionRequest {
                chain_id: Chain::Polkadot,
                wallet_id: request.wallet_id,
                password: None,
                to_address: "7".into(),
                amount_str: "1".into(),
                contract_address: None,
                token_standard: None,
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
            },
            prepared: PreparedPayload::Substrate(prepared),
            submission: None,
            signed_digest: None,
            substrate_verified_through: None,
            icp_staking_receipts: vec![],
        }
    }

    /// Signing builds the pool call again from the chain's current state: a
    /// fee above the reviewed one is refused.
    #[tokio::test]
    async fn a_pool_fee_above_the_reviewed_one_is_refused_at_signing() {
        let (_, state, server) = node().await;
        let service = WalletService::serving(vec![ChainEndpoints {
            chain_id: Chain::Polkadot,
            capabilities: vec![EndpointCapability::Staking],
            endpoints: vec![server.uri()],
        }])
        .unwrap();
        let owner = crate::derivation::primitives::encode_ss58(&[7; 32], 0);
        let stake = request(StakingAction::Stake, Some("1"));
        let stored = reviewed(stake.clone(), prepare(&service, stake).await, &owner);
        service
            .validate_substrate_staking_state(&stored)
            .await
            .unwrap();
        state.lock().unwrap().fee *= 2;
        let error = service
            .validate_substrate_staking_state(&stored)
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("Nomination pool state or fee changed"),
            "{error}"
        );
    }
}
