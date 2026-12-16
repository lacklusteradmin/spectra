//! Nomination Pools requests, pinned to one verified Asset Hub state.
use super::*;
use parity_scale_codec::{Decode, Encode};
use std::sync::Arc;

/// Runtime facts needed by the local nomination-pool call builder.
#[derive(Clone)]
pub struct PoolCallMetadata {
    pub types: scale_info::PortableRegistry,
    pub pool_pallet: u8,
    pub pool_call_type: u32,
    pub utility_pallet: u8,
    pub batch_all_call: u8,
}
#[derive(Debug, Clone)]
pub struct NominationPool {
    pub id: u32,
    pub name: String,
    pub is_open: bool,
    pub commission: Option<f64>,
    pub active_balance: u128,
    pub needs_migration: bool,
    pub minimum_join: u128,
}
#[derive(Debug, Clone)]
pub struct PoolMember {
    pub pool_id: u32,
    pub points: u128,
    pub active_balance: u128,
    pub pending_rewards: u128,
    pub unbonding_balance: u128,
    pub withdrawable_balance: u128,
    pub next_unlock_era: Option<u32>,
    /// The eras its unbonding entries unlock at, withdrawable ones included.
    pub unbonding_eras: Vec<u32>,
    /// Whether an unbonding entry has unlocked at the active era:
    /// `withdraw_unbonded` clears every such entry, whatever it is still
    /// worth, and fails with `CannotWithdrawAny` without one.
    pub unlocked_entry: bool,
    pub needs_migration: bool,
    pub pool_needs_migration: bool,
    pub pending_slash: u128,
}
/// How far `unbond` lets a member unbond its own points, as
/// pallet-nomination-pools' `ok_to_unbond_with` decides for the member
/// signing for itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnbondLimit {
    /// The least balance a partial unbond may leave bonded: `MinJoinBond`,
    /// or the depositor's minimum bond for the pool's depositor.
    pub minimum_remaining: u128,
    /// Whether every point may be unbonded: always for an ordinary member,
    /// and for the depositor only from a destroying pool it is the only
    /// member of.
    pub full_unbond: bool,
    /// Whether the member holds fewer than `MaxUnbonding` unbonding entries,
    /// unlocked ones counted until withdrawn. `PoolMember::try_unbond` adds
    /// to the entry for the active era at inclusion plus the bonding
    /// duration, and a new entry fails with `MaxUnbondingLimit` once there
    /// are `MaxUnbonding` of them. The extrinsic is immortal, so it may land
    /// in any later era: an existing entry for the current unbond era is not
    /// room.
    pub room: bool,
    /// The pool's active stake: its bonded account's `Staking::Ledger`
    /// `active`, which `unbond` lowers by the balance the points stand for.
    pub pool_active: u128,
    /// The least a partial unbond may leave the pool's stake at: staking's
    /// minimum nominator bond (`MinNominatorBond`, at least the existential
    /// deposit) while the pool nominates, nothing while it is chilled.
    pub pool_minimum: u128,
}

impl UnbondLimit {
    /// Whether staking's `unbond` takes `balance` out of the pool's stake:
    /// unbonding all of it chills the pool, and a partial unbond that leaves
    /// less than `pool_minimum` fails with `InsufficientBond`.
    pub fn pool_allows(&self, balance: u128) -> bool {
        balance >= self.pool_active || self.pool_active - balance >= self.pool_minimum
    }
}

/// `AccountType::Bonded` and `AccountType::Reward`, the first byte after the
/// pallet id in a pool's accounts.
const BONDED_ACCOUNT: u8 = 0;
const REWARD_ACCOUNT: u8 = 1;

/// Pool `id`'s account of `kind`, as `PalletId::into_sub_account_truncating`
/// derives it from `(kind, id)`: `modl`, the pallet id, the SCALE-encoded
/// pair, then zeros to 32 bytes.
fn pool_account(pallet_id: [u8; 8], kind: u8, id: u32) -> [u8; 32] {
    let mut account = [0; 32];
    account[..4].copy_from_slice(b"modl");
    account[4..12].copy_from_slice(&pallet_id);
    account[12] = kind;
    account[13..17].copy_from_slice(&id.to_le_bytes());
    account
}

/// A 32-byte account id as the metadata decoder lays it out.
fn account_id(value: &Value) -> Result<[u8; 32], ApiError> {
    value
        .as_array()
        .and_then(|bytes| {
            bytes
                .iter()
                .map(|v| u8::try_from(number(v).ok()?).ok())
                .collect::<Option<Vec<_>>>()
        })
        .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
        .ok_or_else(invalid)
}
pub struct PoolsSnapshot {
    pub context: PolkadotContext,
    pub minimum_join: u128,
    pub member: Option<PoolMember>,
    /// The metadata `context` pins, whose hash a pool call signs.
    metadata: metadata::Metadata,
}

impl PoolsSnapshot {
    /// The pool and batch calls as the pinned runtime lays them out.
    pub fn call_metadata(&self) -> Result<PoolCallMetadata, ApiError> {
        self.metadata.pool_call_metadata()
    }
    /// The account of `kind` of the member's pool, its pallet id read from
    /// the pinned runtime.
    fn member_pool_account(&self, kind: u8) -> Result<[u8; 32], ApiError> {
        let member = self.member.as_ref().ok_or_else(invalid)?;
        Ok(pool_account(
            self.metadata
                .pallet_id_constant("NominationPools", "PalletId")?,
            kind,
            member.pool_id,
        ))
    }
}

fn invalid() -> ApiError {
    ApiError::Decode("Invalid Nomination Pools state".into())
}
fn number(value: &Value) -> Result<u128, ApiError> {
    value
        .as_str()
        .ok_or_else(invalid)?
        .parse()
        .map_err(ApiError::decode)
}
fn u32_number(value: &Value) -> Result<u32, ApiError> {
    u32::try_from(number(value)?).map_err(ApiError::decode)
}
fn ratio(points: u128, balance: u128, total: u128) -> Result<u128, ApiError> {
    if points == 0 {
        return Ok(0);
    }
    if total == 0 || points > total {
        return Err(invalid());
    }
    ((num_bigint::BigUint::from(points) * num_bigint::BigUint::from(balance))
        / num_bigint::BigUint::from(total))
    .try_into()
    .map_err(ApiError::decode)
}

impl SubstrateClient {
    async fn pool_runtime<T: Decode>(
        &self,
        name: &str,
        input: &[u8],
        at: &str,
    ) -> Result<T, ApiError> {
        let result = self
            .rpc_call(
                "state_call",
                json!([
                    format!("NominationPoolsApi_{name}"),
                    format!("0x{}", hex::encode(input)),
                    at
                ]),
            )
            .await?;
        let bytes = decode_hex(result.as_str().ok_or_else(invalid)?)?;
        let mut input = bytes.as_slice();
        let result = T::decode(&mut input).map_err(ApiError::decode)?;
        if !input.is_empty() {
            return Err(invalid());
        }
        Ok(result)
    }
    async fn pool_at(
        &self,
        metadata: &metadata::Metadata,
        id: u32,
        at: &str,
    ) -> Result<NominationPool, ApiError> {
        let pool = self
            .storage_value(metadata, "NominationPools", "BondedPools", &id.encode(), at)
            .await?
            .ok_or_else(invalid)?;
        let name = self
            .storage_value(metadata, "NominationPools", "Metadata", &id.encode(), at)
            .await?
            .and_then(|value| value.as_array().cloned())
            .and_then(|bytes| {
                bytes
                    .iter()
                    .map(|v| u8::try_from(number(v).ok()?).ok())
                    .collect::<Option<Vec<_>>>()
            })
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| format!("Pool {id}"));
        let commission = pool
            .pointer("/commission/current")
            .filter(|value| !value.is_null())
            .map(|value| {
                value
                    .as_array()
                    .and_then(|value| value.first())
                    .ok_or_else(invalid)
                    .and_then(number)
            })
            .transpose()?;
        if commission.is_some_and(|commission| commission > 1_000_000_000) {
            return Err(invalid());
        }
        let active_balance = self
            .pool_runtime::<u128>(
                "points_to_balance",
                &(id, number(&pool["points"])?).encode(),
                at,
            )
            .await?;
        let needs_migration = self
            .pool_runtime::<bool>("pool_needs_delegate_migration", &id.encode(), at)
            .await?;
        Ok(NominationPool {
            id,
            name,
            is_open: pool["state"] == "Open",
            commission: commission.map(|c| c as f64 / 1_000_000_000.0),
            active_balance,
            needs_migration,
            minimum_join: number(
                &self
                    .storage_value(metadata, "NominationPools", "MinJoinBond", &[], at)
                    .await?
                    .ok_or_else(invalid)?,
            )?,
        })
    }
    pub async fn fetch_nomination_pools(&self) -> Result<Vec<NominationPool>, ApiError> {
        crate::api::http::race(&self.rpc_endpoints, |endpoint| async move {
            let node = Self::new(Arc::new(vec![endpoint]));
            let (context, metadata) = node.pinned_runtime(Chain::Polkadot).await?;
            let prefix = format!(
                "0x{}",
                hex::encode(metadata.storage_prefix("NominationPools", "BondedPools")?)
            );
            let mut ids = Vec::new();
            let mut start: Option<String> = None;
            loop {
                let keys = node
                    .rpc_call(
                        "state_getKeysPaged",
                        json!([prefix, 100, start, context.block_hash]),
                    )
                    .await?;
                let keys = keys.as_array().ok_or_else(invalid)?;
                if keys.is_empty() {
                    break;
                }
                for key in keys {
                    let key = key.as_str().ok_or_else(invalid)?;
                    let bytes = decode_hex(key)?;
                    if !key.starts_with(&prefix) || bytes.len() < 4 {
                        return Err(invalid());
                    }
                    let id = u32::from_le_bytes(
                        bytes[bytes.len() - 4..]
                            .try_into()
                            .map_err(ApiError::decode)?,
                    );
                    if metadata.storage_key("NominationPools", "BondedPools", &id.encode())? != key
                    {
                        return Err(invalid());
                    }
                    ids.push(id);
                }
                let next = keys
                    .last()
                    .and_then(Value::as_str)
                    .ok_or_else(invalid)?
                    .to_string();
                if start.as_ref() == Some(&next) || ids.len() > 10_000 {
                    return Err(invalid());
                }
                start = Some(next);
                if keys.len() < 100 {
                    break;
                }
            }
            use futures::{StreamExt, TryStreamExt};
            let mut pools: Vec<_> = futures::stream::iter(
                ids.into_iter()
                    .map(|id| node.pool_at(&metadata, id, &context.block_hash)),
            )
            .buffer_unordered(8)
            .try_collect()
            .await?;
            pools.sort_by_key(|pool| pool.id);
            Ok(pools)
        })
        .await
    }
    pub async fn nomination_pool_snapshot(
        &self,
        owner: &[u8; 32],
    ) -> Result<PoolsSnapshot, ApiError> {
        let (context, metadata) = self.pinned_runtime(Chain::Polkadot).await?;
        metadata.require_async_staking()?;
        let at = &context.block_hash;
        let minimum_join = number(
            &self
                .storage_value(&metadata, "NominationPools", "MinJoinBond", &[], at)
                .await?
                .ok_or_else(invalid)?,
        )?;
        let Some(member) = self
            .storage_value(&metadata, "NominationPools", "PoolMembers", owner, at)
            .await?
        else {
            return Ok(PoolsSnapshot {
                context,
                minimum_join,
                member: None,
                metadata,
            });
        };
        let pool_id = u32_number(&member["pool_id"])?;
        let points = number(&member["points"])?;
        let active_balance = self
            .pool_runtime::<u128>("points_to_balance", &(pool_id, points).encode(), at)
            .await?;
        // A `Balance`, zero for an account in no pool (Asset Hub's
        // NominationPoolsApi v1, 2026-11-26).
        let pending_rewards = self
            .pool_runtime::<u128>("pending_rewards", owner, at)
            .await?;
        let needs_migration = self
            .pool_runtime::<bool>("member_needs_delegate_migration", owner, at)
            .await?;
        let pool_needs_migration = self
            .pool_runtime::<bool>("pool_needs_delegate_migration", &pool_id.encode(), at)
            .await?;
        let pending_slash = self
            .pool_runtime::<u128>("member_pending_slash", owner, at)
            .await?;
        let era = self
            .storage_value(&metadata, "Staking", "ActiveEra", &[], at)
            .await?
            .ok_or_else(invalid)?;
        let era = u32_number(&era["index"])?;
        let eras = member["unbonding_eras"].as_array().ok_or_else(invalid)?;
        let mut unbonding_balance = 0u128;
        let mut withdrawable_balance = 0u128;
        let mut next_unlock_era = None;
        let mut unbonding_eras = Vec::with_capacity(eras.len());
        let mut unlocked_entry = false;
        if !eras.is_empty() {
            let subpools = self
                .storage_value(
                    &metadata,
                    "NominationPools",
                    "SubPoolsStorage",
                    &pool_id.encode(),
                    at,
                )
                .await?
                .ok_or_else(invalid)?;
            let with_era = subpools["with_era"].as_array().ok_or_else(invalid)?;
            for pair in eras {
                let pair = pair
                    .as_array()
                    .filter(|pair| pair.len() == 2)
                    .ok_or_else(invalid)?;
                let unlock = u32_number(&pair[0])?;
                unbonding_eras.push(unlock);
                let pool = with_era
                    .iter()
                    .find(|p| {
                        p.as_array()
                            .and_then(|p| p.first())
                            .is_some_and(|p| u32_number(p).ok() == Some(unlock))
                    })
                    .map(|p| p.get(1).ok_or_else(invalid))
                    .transpose()?
                    .unwrap_or(&subpools["no_era"]);
                let value = ratio(
                    number(&pair[1])?,
                    number(&pool["balance"])?,
                    number(&pool["points"])?,
                )?;
                if unlock <= era {
                    unlocked_entry = true;
                    withdrawable_balance = withdrawable_balance
                        .checked_add(value)
                        .ok_or_else(invalid)?;
                } else {
                    unbonding_balance = unbonding_balance.checked_add(value).ok_or_else(invalid)?;
                    next_unlock_era =
                        Some(next_unlock_era.map_or(unlock, |previous: u32| previous.min(unlock)));
                }
            }
        }
        Ok(PoolsSnapshot {
            context,
            minimum_join,
            member: Some(PoolMember {
                pool_id,
                points,
                active_balance,
                pending_rewards,
                unbonding_balance,
                withdrawable_balance,
                next_unlock_era,
                unbonding_eras,
                unlocked_entry,
                needs_migration,
                pool_needs_migration,
                pending_slash,
            }),
            metadata,
        })
    }
    /// Pool `id` at `snapshot`'s block, read by its runtime's types.
    pub async fn pool_in(
        &self,
        snapshot: &PoolsSnapshot,
        id: u32,
    ) -> Result<NominationPool, ApiError> {
        self.pool_at(&snapshot.metadata, id, &snapshot.context.block_hash)
            .await
    }
    pub async fn pool_points_for_balance(
        &self,
        pool: u32,
        amount: u128,
        at: &str,
    ) -> Result<u128, ApiError> {
        self.pool_runtime("balance_to_points", &(pool, amount).encode(), at)
            .await
    }
    /// The balance `points` of pool `pool` stand for at `at`, as the pallet
    /// values a member's active points.
    pub async fn pool_balance_for_points(
        &self,
        pool: u32,
        points: u128,
        at: &str,
    ) -> Result<u128, ApiError> {
        self.pool_runtime("points_to_balance", &(pool, points).encode(), at)
            .await
    }
    /// What `unbond` lets `account`, the member in `snapshot`, unbond from
    /// its pool at `snapshot`'s block, as nomination-pools and staking-async
    /// check it. The depositor's minimum bond is the largest of staking's
    /// minimum nominator bond, `MinCreateBond`, `MinJoinBond` and the
    /// existential deposit (the pallet's `depositor_min_bond`).
    pub async fn pool_unbond_limit(
        &self,
        snapshot: &PoolsSnapshot,
        account: &[u8; 32],
    ) -> Result<UnbondLimit, ApiError> {
        let member = snapshot.member.as_ref().ok_or_else(invalid)?;
        let metadata = &snapshot.metadata;
        let at = &snapshot.context.block_hash;
        let existential_deposit = snapshot.context.runtime.existential_deposit;
        let room = member.unbonding_eras.len()
            < metadata.u32_constant("NominationPools", "MaxUnbonding")? as usize;
        let bonded = snapshot.member_pool_account(BONDED_ACCOUNT)?;
        // staking-async's `min_nominator_bond`.
        let minimum_nominator_bond = number(
            &self
                .plain_value_or_default(metadata, "Staking", "MinNominatorBond", at)
                .await?,
        )?
        .max(existential_deposit);
        // A pool's bonded account is its own controller.
        let ledger = self
            .storage_value(metadata, "Staking", "Ledger", &bonded, at)
            .await?
            .ok_or_else(invalid)?;
        if account_id(&ledger["stash"])? != bonded {
            return Err(invalid());
        }
        let pool_active = number(&ledger["active"])?;
        // A pool's bonded account nominates or is chilled; it never validates.
        let nominating = self
            .storage_value(metadata, "Staking", "Nominators", &bonded, at)
            .await?
            .is_some();
        let limit = UnbondLimit {
            minimum_remaining: snapshot.minimum_join,
            full_unbond: true,
            room,
            pool_active,
            pool_minimum: if nominating {
                minimum_nominator_bond
            } else {
                0
            },
        };
        let pool = self
            .storage_value(
                metadata,
                "NominationPools",
                "BondedPools",
                &member.pool_id.encode(),
                at,
            )
            .await?
            .ok_or_else(invalid)?;
        if account_id(&pool["roles"]["depositor"])? != *account {
            return Ok(limit);
        }
        let state = pool["state"].as_str().ok_or_else(invalid)?;
        let only_member =
            number(&pool["points"])? == member.points && u32_number(&pool["member_counter"])? == 1;
        let minimum_create_bond = number(
            &self
                .plain_value_or_default(metadata, "NominationPools", "MinCreateBond", at)
                .await?,
        )?;
        Ok(UnbondLimit {
            minimum_remaining: snapshot
                .minimum_join
                .max(minimum_nominator_bond)
                .max(minimum_create_bond),
            full_unbond: state == "Destroying" && only_member,
            ..limit
        })
    }
    /// Whether the pool's reward account can pay the member in `snapshot` its
    /// pending rewards, as `do_reward_payout` does in `unbond`, `bond_extra`
    /// and `claim_payout`: a transfer that keeps the account's existential
    /// deposit and freezes (`Preservation::Preserve`). Nothing pending is no
    /// transfer.
    pub async fn pool_rewards_payable(&self, snapshot: &PoolsSnapshot) -> Result<bool, ApiError> {
        let member = snapshot.member.as_ref().ok_or_else(invalid)?;
        if member.pending_rewards == 0 {
            return Ok(true);
        }
        let reward = snapshot.member_pool_account(REWARD_ACCOUNT)?;
        Ok(member.pending_rewards
            <= self
                .fetch_balance_at(Chain::Polkadot, &reward, &snapshot.context.block_hash)
                .await?
                .keep_alive_spendable(snapshot.context.runtime.existential_deposit))
    }
    /// A plain storage value at `at`, or the default the runtime declares
    /// for an item that reads as its default when empty.
    async fn plain_value_or_default(
        &self,
        metadata: &metadata::Metadata,
        pallet: &str,
        item: &str,
        at: &str,
    ) -> Result<Value, ApiError> {
        if let Some(value) = self.storage_value(metadata, pallet, item, &[], at).await? {
            return Ok(value);
        }
        let entry = metadata.named_storage(pallet, item)?;
        if !matches!(
            entry.modifier,
            frame_metadata::v15::StorageEntryModifier::Default
        ) {
            return Err(invalid());
        }
        metadata.decode_storage(pallet, item, &entry.default)
    }
}

#[cfg(test)]
#[path = "../tests/substrate_json_rpc_pools.rs"]
pub(crate) mod tests;
