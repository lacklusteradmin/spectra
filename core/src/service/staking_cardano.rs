//! Cardano staking: the stake key the wallet's address names. Registered for
//! a deposit, it delegates everything its addresses hold to a pool and its
//! vote to a DRep; it withdraws its rewards whole, and deregistering refunds
//! the deposit. CIP-1694 lets a key withdraw only once its vote is
//! delegated, so a withdrawal waits on a vote delegation.
use super::*;
use crate::api::koios::{CardanoStakeAccount, KoiosClient};
use crate::send::cardano::{
    CardanoCertificate, CardanoDrep, CardanoStaking, PreparedCardanoTransaction, pool_key_hash,
};
use crate::send::stages::{PreparedPayload, StoredSend};
use crate::staking::{StakingAction, StakingPosition, StakingPositionStatus, StakingRequest};

/// How many slots past the tip a staking transaction lives, as a transfer
/// does.
const TTL_SLOTS: u64 = 7200;

/// The stake key a wallet's address names: its hash and its reward address.
struct StakeKey {
    hash: [u8; 28],
    address: String,
}

impl StakeKey {
    fn of(owner: &str) -> Result<Self, SpectraBridgeError> {
        let none = || SpectraBridgeError::invalid("This Cardano address names no stake key");
        Ok(Self {
            hash: crate::derivation::cardano::cardano_stake_key_hash(owner)?.ok_or_else(none)?,
            address: crate::derivation::cardano::cardano_stake_address(owner)?.ok_or_else(none)?,
        })
    }
}

/// The stake key as a position, once registered: what it stakes, its
/// rewards, its pool and its DRep, and what it can do now.
fn position(owner: &str, key: &StakeKey, account: &CardanoStakeAccount) -> Option<StakingPosition> {
    if !account.registered {
        return None;
    }
    let votes = account.delegated_drep.is_some();
    let rewards = account.rewards_available;
    let mut actions = vec![StakingAction::Stake, StakingAction::DelegateVote];
    if rewards > 0 && votes {
        actions.push(StakingAction::ClaimRewards);
    }
    // Deregistering withdraws the rewards with it.
    if rewards == 0 || votes {
        actions.push(StakingAction::Unstake);
    }
    Some(StakingPosition {
        id: key.address.clone(),
        owner: owner.to_string(),
        validator_identifier: account.delegated_pool.clone().unwrap_or_default(),
        vote_delegate_identifier: account.delegated_drep.clone(),
        status: if account.delegated_pool.is_some() {
            StakingPositionStatus::Active
        } else {
            StakingPositionStatus::Inactive
        },
        staked_amount_smallest_unit: account.total_balance.to_string(),
        unbonding_amount_smallest_unit: "0".into(),
        withdrawable_amount_smallest_unit: "0".into(),
        claimable_rewards_smallest_unit: Some(rewards.to_string()),
        pending_rewards_smallest_unit: None,
        rewards_unlock_time_unix: None,
        unlock_epoch: None,
        unlock_time_unix: None,
        available_actions: actions,
    })
}

/// The certificates and withdrawal `request` makes of the stake key, as
/// `account` stands: a key not yet registered is registered first for the
/// current deposit.
async fn plan(
    client: &KoiosClient,
    chain: Chain,
    request: &StakingRequest,
    key: &StakeKey,
    account: &CardanoStakeAccount,
) -> Result<CardanoStaking, SpectraBridgeError> {
    let refused = SpectraBridgeError::invalid;
    if request.amount.is_some() {
        return Err(refused(
            "A Cardano stake key stakes everything its addresses hold; give no amount",
        ));
    }
    if request
        .position_id
        .as_deref()
        .is_some_and(|id| id != key.address)
    {
        return Err(refused("Not this wallet's stake key"));
    }
    let registered = || {
        if account.registered {
            Ok(())
        } else {
            Err(refused("The stake key is not registered"))
        }
    };
    let votes = || {
        if account.delegated_drep.is_some() {
            Ok(())
        } else {
            Err(refused(
                "Delegate the stake key's vote to a DRep before withdrawing its rewards",
            ))
        }
    };
    let validator = || {
        request
            .validator_id
            .as_deref()
            .ok_or_else(|| refused("Choose where to delegate"))
    };
    let mut certificates = Vec::new();
    let mut withdrawal = 0;
    match request.action {
        StakingAction::Stake => {
            let pool = validator()?;
            let hash = pool_key_hash(pool)?;
            if account.delegated_pool.as_deref() == Some(pool) {
                return Err(refused("The stake key already delegates to this pool"));
            }
            if !client.pool_takes_delegation(pool).await? {
                return Err(refused("This stake pool is not registered or is retiring"));
            }
            if !account.registered {
                certificates.push(CardanoCertificate::Register {
                    deposit: client.fetch_stake_key_deposit().await?,
                });
            }
            certificates.push(CardanoCertificate::DelegateStake { pool: hash });
        }
        StakingAction::DelegateVote => {
            let drep = CardanoDrep::parse(validator()?)?;
            if account
                .delegated_drep
                .as_deref()
                .map(CardanoDrep::parse)
                .transpose()?
                .as_ref()
                == Some(&drep)
            {
                return Err(refused(
                    "The stake key already delegates its vote to this DRep",
                ));
            }
            if !client.drep_registered(&drep.id()?).await? {
                return Err(refused("This DRep is not registered"));
            }
            if !account.registered {
                certificates.push(CardanoCertificate::Register {
                    deposit: client.fetch_stake_key_deposit().await?,
                });
            }
            certificates.push(CardanoCertificate::DelegateVote { drep });
        }
        StakingAction::ClaimRewards => {
            registered()?;
            if account.rewards_available == 0 {
                return Err(refused("The stake key has no rewards to withdraw"));
            }
            votes()?;
            withdrawal = account.rewards_available;
        }
        StakingAction::Unstake => {
            registered()?;
            if account.rewards_available > 0 {
                votes()?;
            }
            certificates.push(CardanoCertificate::Deregister {
                refund: account.deposit,
            });
            withdrawal = account.rewards_available;
        }
        StakingAction::Withdraw => {
            return Err(refused(
                "A Cardano stake key holds nothing back: deregistering refunds its deposit at once",
            ));
        }
    }
    Ok(CardanoStaking {
        stake_key_hash: hex::encode(key.hash),
        is_mainnet: !chain.is_testnet(),
        certificates,
        withdrawal,
    })
}

impl WalletService {
    async fn cardano_staking_client(
        &self,
        chain: Chain,
    ) -> Result<KoiosClient, SpectraBridgeError> {
        Ok(KoiosClient::new(Arc::new(
            self.staking_endpoints(chain).await?,
        )))
    }

    /// The wallet's stake key, once registered.
    pub(super) async fn fetch_cardano_staking_positions(
        &self,
        chain: Chain,
        owner: &str,
    ) -> Result<Vec<StakingPosition>, SpectraBridgeError> {
        let key = StakeKey::of(owner)?;
        let account = self
            .cardano_staking_client(chain)
            .await?
            .fetch_stake_account(&key.address)
            .await?;
        Ok(position(owner, &key, &account).into_iter().collect())
    }

    /// The transaction `request` makes, paid from the wallet's addresses
    /// with its change to `owner`, and the lovelace it concerns: the
    /// rewards it claims, or what the wallet holds and has earned, which
    /// the key stakes.
    pub(super) async fn prepare_cardano_staking(
        &self,
        request: &StakingRequest,
        owner: &str,
    ) -> Result<(PreparedPayload, u64), SpectraBridgeError> {
        let chain = request.chain_id;
        let key = StakeKey::of(owner)?;
        let client = self.cardano_staking_client(chain).await?;
        let account = client.fetch_stake_account(&key.address).await?;
        let staking = plan(&client, chain, request, &key, &account).await?;
        let utxos = self.cardano_inputs(chain, owner).await?;
        let overflow = || SpectraBridgeError::failure("Cardano balance overflow");
        let amount = match request.action {
            StakingAction::ClaimRewards => account.rewards_available,
            _ => utxos
                .iter()
                .try_fold(account.rewards_available, |sum, utxo| {
                    sum.checked_add(utxo.lovelace)
                })
                .ok_or_else(overflow)?,
        };
        let ttl = client
            .fetch_latest_slot()
            .await?
            .checked_add(TTL_SLOTS)
            .ok_or_else(|| SpectraBridgeError::failure("Slot overflow"))?;
        let prepared = PreparedCardanoTransaction::plan_staking(
            &utxos,
            &client.fetch_protocol_params().await?,
            owner,
            ttl,
            staking,
        )?;
        Ok((PreparedPayload::Cardano(prepared), amount))
    }

    /// The stake key still stands as it did at the review: the same
    /// certificates and withdrawal would be made of it now.
    pub(super) async fn validate_cardano_staking_state(
        &self,
        stored: &StoredSend,
    ) -> Result<(), SpectraBridgeError> {
        let request = stored
            .view
            .staking
            .as_ref()
            .ok_or_else(|| SpectraBridgeError::invalid("Missing staking intent"))?;
        let chain = stored.view.chain_id;
        if request.chain_id != chain || request.wallet_id != stored.view.wallet_id {
            return Err(SpectraBridgeError::invalid(
                "Staking wallet or network differs from the reviewed artifact",
            ));
        }
        let PreparedPayload::Cardano(prepared) = &stored.prepared else {
            return Err(SpectraBridgeError::invalid("Not a Cardano transaction"));
        };
        let key = StakeKey::of(&stored.view.sender)?;
        let client = self.cardano_staking_client(chain).await?;
        let account = client.fetch_stake_account(&key.address).await?;
        let current = plan(&client, chain, request, &key, &account).await?;
        if prepared.staking.as_ref() != Some(&current) {
            return Err(SpectraBridgeError::invalid(
                "The stake key's registration, delegation or rewards changed; build and review again",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/staking_cardano.rs"]
mod tests;
