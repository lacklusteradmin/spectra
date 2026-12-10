//! Babylon Genesis's Bitcoin staking modules, read through the same REST
//! gateway as its bank and auth: the staking parameters in force at a
//! Bitcoin height, the Bitcoin light client's tip, the finality providers
//! and the active set, and one delegation by its staking transaction.

use serde_json::Value;

use super::{CosmosClient, is_not_found};
use crate::api::error::{ApiError, OrDecode};

/// One version of the staking parameters, as `x/btcstaking` holds it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct BabylonStakingParams {
    pub version: u32,
    /// The covenant committee's x-only keys, in the chain's order.
    pub covenant_keys: Vec<[u8; 32]>,
    pub covenant_quorum: u32,
    pub min_staking_value: u64,
    pub max_staking_value: u64,
    pub min_staking_time: u32,
    pub max_staking_time: u32,
    /// Where a slashing transaction burns or sends the slashed share.
    pub slashing_script: Vec<u8>,
    pub min_slashing_fee: u64,
    /// The share slashed, as the chain writes it (`0.001000000000000000`).
    pub slashing_rate: String,
    pub unbonding_time: u32,
    pub unbonding_fee: u64,
    /// The gas a pre-staking registration pays on top of what it uses.
    pub delegation_creation_base_gas_fee: u64,
    /// The Babylon height until which only allow-listed stakes register.
    pub allow_list_expiration_height: u64,
    /// The Bitcoin height these parameters take effect at.
    pub btc_activation_height: u32,
}

/// A finality provider a delegation may name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FinalityProvider {
    pub btc_key: [u8; 32],
    pub moniker: String,
    pub website: String,
    pub details: String,
    /// Its commission as the chain writes it.
    pub commission: String,
    pub slashed: bool,
    pub jailed: bool,
    pub soft_deleted: bool,
}

/// A finality provider in the active set at a height, with its power.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ActiveFinalityProvider {
    pub btc_key: [u8; 32],
    pub voting_power: u64,
    pub jailed: bool,
}

/// Where a delegation stands on Babylon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DelegationStatus {
    /// Registered, waiting for the covenant committee's signatures.
    Pending,
    /// The committee has signed; the staking transaction is not yet
    /// confirmed deep enough on Bitcoin.
    Verified,
    Active,
    Unbonded,
    Expired,
}

/// A covenant member's signature over the unbonding transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CovenantSignature {
    pub key: [u8; 32],
    pub signature: [u8; 64],
}

/// One BTC delegation, by its staking transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BtcDelegation {
    pub staker_address: String,
    pub staker_key: [u8; 32],
    pub finality_providers: Vec<[u8; 32]>,
    pub staking_time: u32,
    pub unbonding_time: u32,
    pub total: u64,
    pub staking_tx: Vec<u8>,
    pub staking_output_index: u32,
    pub status: DelegationStatus,
    pub params_version: u32,
    /// How many covenant members have signed its slashing transactions.
    pub covenant_signers: usize,
    /// The members' signatures over its unbonding transaction.
    pub unbonding_signatures: Vec<CovenantSignature>,
}

fn key(text: &str) -> Result<[u8; 32], ApiError> {
    hex::decode(text)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .or_decode("Babylon: not a 32-byte key")
}

fn number(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

fn field(value: &Value, name: &str) -> Result<u64, ApiError> {
    number(&value[name]).or_decode(&format!("Babylon: missing {name}"))
}

fn small(value: &Value, name: &str) -> Result<u32, ApiError> {
    u32::try_from(field(value, name)?)
        .ok()
        .or_decode(&format!("Babylon: {name} out of range"))
}

pub(crate) fn staking_params(
    params: &Value,
    version: u32,
) -> Result<BabylonStakingParams, ApiError> {
    use base64::Engine as _;
    let covenant_keys = params["covenant_pks"]
        .as_array()
        .or_decode("Babylon params: missing covenant keys")?
        .iter()
        .map(|key_text| key(key_text.as_str().unwrap_or_default()))
        .collect::<Result<Vec<_>, _>>()?;
    let slashing_script = base64::engine::general_purpose::STANDARD
        .decode(params["slashing_pk_script"].as_str().unwrap_or_default())
        .ok()
        .filter(|script| !script.is_empty())
        .or_decode("Babylon params: missing slashing script")?;
    let slashing_rate = params["slashing_rate"]
        .as_str()
        .filter(|rate| !rate.is_empty())
        .or_decode("Babylon params: missing slashing rate")?
        .to_string();
    Ok(BabylonStakingParams {
        version,
        covenant_keys,
        covenant_quorum: small(params, "covenant_quorum")?,
        min_staking_value: field(params, "min_staking_value_sat")?,
        max_staking_value: field(params, "max_staking_value_sat")?,
        min_staking_time: small(params, "min_staking_time_blocks")?,
        max_staking_time: small(params, "max_staking_time_blocks")?,
        slashing_script,
        min_slashing_fee: field(params, "min_slashing_tx_fee_sat")?,
        slashing_rate,
        unbonding_time: small(params, "unbonding_time_blocks")?,
        unbonding_fee: field(params, "unbonding_fee_sat")?,
        delegation_creation_base_gas_fee: field(params, "delegation_creation_base_gas_fee")?,
        allow_list_expiration_height: field(params, "allow_list_expiration_height")?,
        btc_activation_height: small(params, "btc_activation_height")?,
    })
}

pub(crate) fn finality_provider(provider: &Value) -> Result<FinalityProvider, ApiError> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let description = &provider["description"];
    Ok(FinalityProvider {
        btc_key: key(provider["btc_pk"].as_str().unwrap_or_default())?,
        moniker: text(&description["moniker"]),
        website: text(&description["website"]),
        details: text(&description["details"]),
        commission: text(&provider["commission"]),
        slashed: number(&provider["slashed_babylon_height"]).unwrap_or(0) > 0
            || number(&provider["slashed_btc_height"]).unwrap_or(0) > 0,
        jailed: provider["jailed"].as_bool().unwrap_or(false),
        soft_deleted: provider["soft_deleted"].as_bool().unwrap_or(false),
    })
}

pub(crate) fn active_finality_provider(
    provider: &Value,
) -> Result<ActiveFinalityProvider, ApiError> {
    Ok(ActiveFinalityProvider {
        btc_key: key(provider["btc_pk_hex"].as_str().unwrap_or_default())?,
        voting_power: field(provider, "voting_power")?,
        jailed: provider["jailed"].as_bool().unwrap_or(false),
    })
}

pub(crate) fn btc_delegation(delegation: &Value) -> Result<BtcDelegation, ApiError> {
    use base64::Engine as _;
    let status = match delegation["status_desc"].as_str() {
        Some("PENDING") => DelegationStatus::Pending,
        Some("VERIFIED") => DelegationStatus::Verified,
        Some("ACTIVE") => DelegationStatus::Active,
        Some("UNBONDED") => DelegationStatus::Unbonded,
        Some("EXPIRED") => DelegationStatus::Expired,
        _ => return Err(ApiError::decode("Babylon delegation: unknown status")),
    };
    let unbonding_signatures = delegation["undelegation_response"]["covenant_unbonding_sig_list"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|entry| {
            let signature = base64::engine::general_purpose::STANDARD
                .decode(entry["sig"].as_str().unwrap_or_default())
                .ok()
                .and_then(|bytes| <[u8; 64]>::try_from(bytes).ok())
                .or_decode("Babylon delegation: covenant signature is not 64 bytes")?;
            Ok(CovenantSignature {
                key: key(entry["pk"].as_str().unwrap_or_default())?,
                signature,
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok(BtcDelegation {
        staker_address: delegation["staker_addr"]
            .as_str()
            .or_decode("Babylon delegation: missing staker")?
            .to_string(),
        staker_key: key(delegation["btc_pk"].as_str().unwrap_or_default())?,
        finality_providers: delegation["fp_btc_pk_list"]
            .as_array()
            .or_decode("Babylon delegation: missing finality providers")?
            .iter()
            .map(|provider| key(provider.as_str().unwrap_or_default()))
            .collect::<Result<_, _>>()?,
        staking_time: small(delegation, "staking_time")?,
        unbonding_time: small(delegation, "unbonding_time")?,
        total: field(delegation, "total_sat")?,
        staking_tx: hex::decode(delegation["staking_tx_hex"].as_str().unwrap_or_default())
            .ok()
            .filter(|tx| !tx.is_empty())
            .or_decode("Babylon delegation: missing staking transaction")?,
        staking_output_index: small(delegation, "staking_output_idx").unwrap_or(0),
        status,
        params_version: small(delegation, "params_version")?,
        covenant_signers: delegation["covenant_sigs"].as_array().map_or(0, Vec::len),
        unbonding_signatures,
    })
}

impl CosmosClient {
    /// The staking parameters in force at Bitcoin height `height`.
    pub(crate) async fn fetch_babylon_params_at(
        &self,
        height: u32,
    ) -> Result<BabylonStakingParams, ApiError> {
        let response = self
            .get(&format!(
                "/babylon/btcstaking/v1/params/btc_height/{height}"
            ))
            .await?;
        let version = small(&response, "version")?;
        staking_params(&response["params"], version)
    }

    /// One version of the staking parameters.
    pub(crate) async fn fetch_babylon_params(
        &self,
        version: u32,
    ) -> Result<BabylonStakingParams, ApiError> {
        let response = self
            .get(&format!("/babylon/btcstaking/v1/params/{version}"))
            .await?;
        staking_params(&response["params"], version)
    }

    /// The height of the Bitcoin block Babylon's light client is at.
    pub(crate) async fn fetch_babylon_btc_tip(&self) -> Result<u32, ApiError> {
        let response = self.get("/babylon/btclightclient/v1/tip").await?;
        small(&response["header"], "height")
    }

    /// Every finality provider Babylon knows, page by page.
    pub(crate) async fn fetch_finality_providers(&self) -> Result<Vec<FinalityProvider>, ApiError> {
        let mut providers = Vec::new();
        let mut key: Option<String> = None;
        loop {
            let mut path =
                "/babylon/btcstaking/v1/finality_providers?pagination.limit=500".to_string();
            if let Some(key) = &key {
                path.push_str("&pagination.key=");
                path.push_str(&crate::api::history_page::query_value(key));
            }
            let response = self.get(&path).await?;
            for provider in response["finality_providers"]
                .as_array()
                .or_decode("Babylon: missing finality providers")?
            {
                providers.push(finality_provider(provider)?);
            }
            match response["pagination"]["next_key"].as_str() {
                Some(next) if !next.is_empty() && providers.len() < 10_000 => {
                    key = Some(next.to_string());
                }
                _ => return Ok(providers),
            }
        }
    }

    /// The finality providers with voting power at Babylon height `height`.
    pub(crate) async fn fetch_active_finality_providers(
        &self,
        height: u64,
    ) -> Result<Vec<ActiveFinalityProvider>, ApiError> {
        let response = self
            .get(&format!(
                "/babylon/finality/v1/finality_providers/{height}?pagination.limit=1000"
            ))
            .await?;
        response["finality_providers"]
            .as_array()
            .or_decode("Babylon: missing active finality providers")?
            .iter()
            .map(active_finality_provider)
            .collect()
    }

    /// The finality provider whose Bitcoin key is `key`; `None` for one
    /// Babylon does not hold.
    pub(crate) async fn fetch_finality_provider(
        &self,
        key: &[u8; 32],
    ) -> Result<Option<FinalityProvider>, ApiError> {
        match self
            .get(&format!(
                "/babylon/btcstaking/v1/finality_providers/{}/finality_provider",
                hex::encode(key)
            ))
            .await
        {
            Ok(response) => finality_provider(&response["finality_provider"]).map(Some),
            Err(error) if is_not_found(&error) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// The delegation staked by `staking_txid`; `None` for one Babylon does
    /// not hold.
    pub(crate) async fn fetch_btc_delegation(
        &self,
        staking_txid: &str,
    ) -> Result<Option<BtcDelegation>, ApiError> {
        match self
            .get(&format!(
                "/babylon/btcstaking/v1/btc_delegation/{staking_txid}"
            ))
            .await
        {
            Ok(response) => btc_delegation(&response["btc_delegation"]).map(Some),
            Err(error) if is_not_found(&error) => Ok(None),
            Err(error) => Err(error),
        }
    }
}
