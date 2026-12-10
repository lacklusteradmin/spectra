//! Shared staking query results and errors.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum StakingAction {
    Stake,
    Unstake,
    Withdraw,
    ClaimRewards,
    /// Delegating a Cardano stake key's vote to a DRep.
    DelegateVote,
}

impl StakingAction {
    pub fn transaction_kind(self) -> crate::store::wallet_domain::TransactionKind {
        use crate::store::wallet_domain::TransactionKind as K;
        match self {
            Self::Stake => K::Stake,
            Self::Unstake => K::Unstake,
            Self::Withdraw => K::Withdraw,
            Self::ClaimRewards => K::ClaimRewards,
            Self::DelegateVote => K::DelegateVote,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct StakingReview {
    /// Governance disbursement fees reduce the reviewed principal payout.
    pub fee_is_deducted_from_amount: bool,
    /// Recovery completes management steps for an already funded neuron.
    pub funding_already_completed: bool,
    pub refundable_deposit: Option<String>,
    pub lockup_seconds: Option<u64>,
    /// ICP maturity is queued for a delayed payout and modulated by governance.
    pub reward_payout_is_delayed: bool,
    /// A Bitcoin stake's terms: its locks, what a slashing takes and the
    /// registration on Babylon Genesis. `None` for every other action.
    #[uniffi(default = None)]
    pub bitcoin_stake: Option<BitcoinStakeTerms>,
}

/// What a Bitcoin stake through Babylon Genesis commits to, as its review
/// shows it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, uniffi::Record)]
pub struct BitcoinStakeTerms {
    /// The blocks the bitcoin stays locked unless unbonded early.
    pub staking_blocks: u32,
    /// The blocks an unbonding waits before its bitcoin is withdrawable.
    pub unbonding_blocks: u32,
    /// What the unbonding transaction pays, in BTC.
    pub unbonding_fee: String,
    /// The share of the stake a slashing takes, as a decimal fraction.
    pub slashing_rate: String,
    /// The Babylon Genesis address that registers the stake and receives
    /// its rewards.
    pub registration_address: String,
    /// What the registration pays Babylon Genesis, in BABY.
    pub registration_fee: String,
}

/// An intent resolved against the wallet's owned identity and current chain state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, uniffi::Record)]
pub struct StakingRequest {
    pub wallet_id: String,
    pub chain_id: crate::registry::Chain,
    pub action: StakingAction,
    pub validator_id: Option<String>,
    pub position_id: Option<String>,
    pub amount: Option<String>,
    /// Explicit ICP neuron dissolve delay. It is part of the signed review.
    pub lockup_seconds: Option<u64>,
    /// The wallet on the network a stake is registered on
    /// ([`StakingInputRules::registration_wallet_chain`]) that signs the
    /// registration, pays its fee and receives the rewards: a Babylon
    /// Genesis wallet for a Bitcoin stake.
    #[uniffi(default = None)]
    pub registration_wallet_id: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum StakingPositionStatus {
    Active,
    Activating,
    Unbonding,
    Withdrawable,
    Inactive,
}

/// Exact on-chain balances, with unknown rewards distinguished from zero.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct StakingPosition {
    pub id: String,
    pub owner: String,
    pub validator_identifier: String,
    /// Where its vote goes: a Cardano stake key's DRep, by its id.
    #[uniffi(default = None)]
    pub vote_delegate_identifier: Option<String>,
    pub status: StakingPositionStatus,
    pub staked_amount_smallest_unit: String,
    pub unbonding_amount_smallest_unit: String,
    pub withdrawable_amount_smallest_unit: String,
    pub claimable_rewards_smallest_unit: Option<String>,
    /// Rewards already queued for a protocol-delayed payout.
    pub pending_rewards_smallest_unit: Option<String>,
    pub rewards_unlock_time_unix: Option<u64>,
    pub unlock_epoch: Option<u64>,
    pub unlock_time_unix: Option<u64>,
    /// Core determines which actions are currently valid; the UI renders them.
    pub available_actions: Vec<StakingAction>,
}

/// Form requirements are protocol facts. They guide rendering; builders still
/// resolve authority, balances and valid actions against current chain state.
#[derive(Debug, Clone, uniffi::Record)]
pub struct StakingInputRules {
    pub amount_required: bool,
    pub amount_allowed: bool,
    pub validator_required: bool,
    pub lockup_required: bool,
    pub positions_require_authorization: bool,
    /// The network whose wallet the action needs beside the staking one
    /// ([`StakingRequest::registration_wallet_id`]): Babylon Genesis for a
    /// Bitcoin stake.
    #[uniffi(default = None)]
    pub registration_wallet_chain: Option<crate::registry::Chain>,
}

#[uniffi::export]
pub fn staking_input_rules(
    chain: crate::registry::Chain,
    action: StakingAction,
) -> StakingInputRules {
    use crate::registry::Chain;
    // A Cardano stake key stakes everything it holds: no action takes an
    // amount.
    let amount_required = match chain {
        Chain::Polkadot => matches!(action, StakingAction::Stake | StakingAction::Unstake),
        Chain::Icp | Chain::Bitcoin => action == StakingAction::Stake,
        Chain::Solana | Chain::Sui | Chain::Aptos | Chain::Near => !matches!(
            action,
            StakingAction::ClaimRewards | StakingAction::DelegateVote
        ),
        _ => false,
    };
    StakingInputRules {
        amount_required,
        amount_allowed: amount_required
            || (chain == Chain::Icp && action == StakingAction::Withdraw),
        // A pool to stake with, or a DRep to vote through.
        validator_required: chain.supports_staking()
            && match action {
                StakingAction::Stake => true,
                StakingAction::DelegateVote => chain == Chain::Cardano,
                _ => false,
            },
        lockup_required: chain == Chain::Icp && action == StakingAction::Stake,
        positions_require_authorization: chain.staking_reads_require_authorization(),
        registration_wallet_chain: chain
            .staking_registration_chain()
            .filter(|_| action == StakingAction::Stake),
    }
}

/// Validator / pool / canister metadata as it appears in the picker UI.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct StakingValidator {
    /// Stable on-chain identifier (vote account, pool ID, validator address,
    /// neuron follow target, etc.). Kept opaque to Swift.
    pub identifier: String,
    /// Display name. Falls back to a truncated identifier if the chain has no
    /// validator naming convention.
    pub display_name: String,
    /// Validator commission as a fraction (0.05 == 5%). None if not modeled.
    pub commission: Option<f64>,
    /// Total stake assigned to this validator, in the chain's native smallest
    /// unit, as a decimal string. None if unknown.
    pub total_stake_smallest_unit: Option<String>,
    /// True if this validator is currently active in the active set.
    pub is_active: bool,
    /// Free-form chain-specific tags ("nomination pool", "commission 5%",
    /// "verified", "saturated", etc.) for UI badges.
    pub tags: Vec<String>,
    /// Minimum delegation amount in the chain's native smallest unit.
    /// `None` if the chain imposes no per-validator minimum.
    pub min_delegation_smallest_unit: Option<String>,
    /// Historical uptime percentage (0.0–100.0). `None` if not reported.
    pub uptime_pct: Option<f64>,
    /// Validator's self-reported website URL.
    pub website: Option<String>,
    /// Validator's self-reported description / identity blurb.
    pub description: Option<String>,
}
