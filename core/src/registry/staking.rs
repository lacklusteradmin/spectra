//! Staking programs and their protocol limits.

use super::*;

/// How a network stakes: the shape every staking read, build and check
/// takes on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StakingModel {
    /// The wallet's own account delegates to a validator or pool, with a
    /// transaction it signs as it signs a transfer: Solana, Sui, Aptos and
    /// NEAR.
    Delegation,
    /// Nomination pools, joined and left by extrinsics: Polkadot.
    NominationPool,
    /// A neuron the wallet's principal controls in the NNS governance
    /// canister, funded by a ledger transfer and read with the wallet's key:
    /// ICP.
    Neuron,
    /// The stake key the wallet's address names, registered for a
    /// refundable deposit, delegates everything it stakes to a pool and its
    /// vote to a DRep, and withdraws its rewards: Cardano.
    StakeKey,
    /// Bitcoin locked in a Taproot output only the wallet's key, a covenant
    /// committee and a finality provider can spend, registered on another
    /// network ([`Chain::staking_registration_chain`]) whose wallet pays
    /// the registration and receives the rewards: Bitcoin through Babylon
    /// Genesis.
    BtcDelegation,
}

impl Chain {
    /// How this network stakes; `None` where Spectra does not. Exact: a
    /// testnet never stakes, since every staking client is built against
    /// its mainnet's programs and pools.
    pub(crate) fn staking_model(self) -> Option<StakingModel> {
        match self {
            Chain::Solana | Chain::Sui | Chain::Aptos | Chain::Near => {
                Some(StakingModel::Delegation)
            }
            Chain::Polkadot => Some(StakingModel::NominationPool),
            Chain::Icp => Some(StakingModel::Neuron),
            Chain::Cardano => Some(StakingModel::StakeKey),
            Chain::Bitcoin => Some(StakingModel::BtcDelegation),
            _ => None,
        }
    }

    /// The network a stake on this one is registered on, whose wallet signs
    /// the registration, pays its fee and receives the rewards, and whose
    /// nodes answer every staking read: Babylon Genesis for Bitcoin. `None`
    /// where a stake is the staking network's own transaction.
    pub fn staking_registration_chain(self) -> Option<Chain> {
        (self.staking_model() == Some(StakingModel::BtcDelegation)).then_some(Chain::Babylon)
    }

    /// Whether another network's stakes are registered on this one, so its
    /// nodes serve staking though it stakes nothing of its own.
    pub fn registers_staking(self) -> bool {
        Chain::all().any(|chain| chain.staking_registration_chain() == Some(self))
    }

    pub fn supports_staking(self) -> bool {
        self.staking_model().is_some()
    }

    /// Whether a staking position is the wallet's stake in one pool and is
    /// named by it, so the pools a wallet has staked with are where its
    /// positions are read: Aptos's delegation pools and NEAR's staking
    /// pools. Solana's stake accounts and Sui's staked objects have ids of
    /// their own. Exact, as [`Chain::staking_model`] is.
    pub(crate) fn names_positions_by_pool(self) -> bool {
        matches!(self, Chain::Aptos | Chain::Near)
    }

    pub(crate) fn solana_stake_program(self) -> Result<&'static str, RegistryError> {
        match self.mainnet_counterpart() {
            Self::Solana => Ok("Stake11111111111111111111111111111111111111"),
            _ => Err(RegistryError::NotIn {
                chain: self,
                family: "Solana",
            }),
        }
    }

    pub(crate) fn sui_staking_system(
        self,
    ) -> Result<(&'static str, &'static str, u64), RegistryError> {
        match self.mainnet_counterpart() {
            Self::Sui => Ok(("0x3", "0x5", 1)),
            _ => Err(RegistryError::NotIn {
                chain: self,
                family: "Sui",
            }),
        }
    }

    pub(crate) fn near_staking_whitelist(self) -> Result<&'static str, RegistryError> {
        match self {
            Self::Near => Ok("lockup-whitelist.near"),
            _ => Err(RegistryError::NotIn {
                chain: self,
                family: "NEAR mainnet",
            }),
        }
    }

    /// Whether reading this network's staking positions, or checking a staking
    /// transaction's execution, signs a request with the wallet's key: an ICP
    /// neuron is read through an authenticated `read_state` call.
    pub fn staking_reads_require_authorization(self) -> bool {
        self == Self::Icp
    }

    /// Delegation-pool shares must retain at least 10 APT (framework constant).
    pub fn aptos_delegation_minimum(self) -> Result<u64, RegistryError> {
        match self {
            Self::Aptos => Ok(1_000_000_000),
            _ => Err(self.not_in("Aptos staking")),
        }
    }

    /// Validator-set minimum stake, expressed in MIST.
    pub fn sui_staking_minimum(self) -> Result<u64, RegistryError> {
        match self {
            Self::Sui => Ok(1_000_000_000),
            _ => Err(self.not_in("Sui staking")),
        }
    }

    /// Maximum native payment reviewed for the staking PTB; its simulation must fit it.
    pub fn sui_staking_gas_budget(self) -> Result<u64, RegistryError> {
        match self {
            Self::Sui => Ok(10_000_000),
            _ => Err(self.not_in("Sui staking")),
        }
    }

    /// Attached gas budget for the standard staking-pool entry points.
    pub fn near_staking_gas_limit(self) -> Result<u64, RegistryError> {
        match self {
            Self::Near => Ok(100_000_000_000_000),
            _ => Err(self.not_in("NEAR staking")),
        }
    }
}
