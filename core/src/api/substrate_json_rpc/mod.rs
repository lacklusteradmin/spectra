//! The Substrate JSON-RPC adapter, for every Substrate network alike
//! (`Chain::is_substrate`): the `System.Account` balance, what signing needs,
//! and extrinsic submission. A node keeps no account history, and no keyless
//! indexer is configured.

use crate::api::error::{ApiError, OrDecode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::api::endpoint::EndpointApi;
use crate::api::http::HttpClient;
use crate::api::json_rpc::decode_hex;
use crate::registry::Chain;

pub mod assets;
mod metadata;
pub mod multisig;
pub mod pools;
pub use metadata::{AssetTransferCall, PolkadotExtension, PolkadotRuntime};

const SYSTEM_EVENTS_KEY: &str =
    "0x26aa394eea5630e07c48ae0c9558cef780d41e5e16056765bc8461851072c9d7";

#[derive(Debug)]
pub struct PolkadotContext {
    pub runtime: PolkadotRuntime,
    pub block_hash: String,
    pub finalized_number: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SubstrateFinalizedOutcome {
    pub succeeded: bool,
    pub block_number: u64,
}

/// `twox128("System") ++ twox128("Account")`: the storage prefix of every
/// account record, fixed by the pallet and item names.
const SYSTEM_ACCOUNT_PREFIX: [u8; 32] = [
    0x26, 0xaa, 0x39, 0x4e, 0xea, 0x56, 0x30, 0xe0, 0x7c, 0x48, 0xae, 0x0c, 0x95, 0x58, 0xce, 0xf7,
    0xb9, 0x9d, 0x88, 0x0e, 0xc6, 0x81, 0x79, 0x9c, 0x0c, 0xf3, 0x0e, 0x88, 0x86, 0x37, 0x1d, 0xa9,
];

/// An account's `AccountData`, in the chain's smallest unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubstrateBalance {
    pub free: u128,
    pub reserved: u128,
    pub frozen: u128,
}

impl SubstrateBalance {
    /// What the account can move: `free` less the part `frozen` holds beyond
    /// what is already reserved. Staked funds are frozen, so they are not in it.
    pub fn transferable(self) -> u128 {
        self.free
            .saturating_sub(self.frozen.saturating_sub(self.reserved))
    }

    /// `Balances::reducible_balance(Preserve, Polite)`: retain the larger
    /// of the existential deposit and the freeze not covered by reserves.
    pub fn keep_alive_spendable(self, existential_deposit: u128) -> u128 {
        self.free
            .saturating_sub(existential_deposit.max(self.frozen.saturating_sub(self.reserved)))
    }
}

/// `System.Account`'s key for `account`: the prefix, `blake2_128(account)`,
/// then the account itself (`Blake2_128Concat`).
fn system_account_key(account: &[u8; 32]) -> String {
    let mut key = SYSTEM_ACCOUNT_PREFIX.to_vec();
    key.extend_from_slice(&crate::derivation::primitives::blake2b::<16>(&[account]));
    key.extend_from_slice(account);
    format!("0x{}", hex::encode(key))
}

/// `AccountInfo`: four `u32` counters (nonce, consumers, providers,
/// sufficients), then `free`, `reserved` and `frozen` of `balance_bytes` each
/// and a `u128` of flags, all little-endian. Any other length is refused.
fn decode_account_info(bytes: &[u8], balance_bytes: usize) -> Result<SubstrateBalance, ApiError> {
    if balance_bytes > 16 || bytes.len() != 16 + 3 * balance_bytes + 16 {
        return Err(ApiError::Decode(format!(
            "Substrate account record is {} bytes, not the expected layout",
            bytes.len()
        )));
    }
    let read = |index: usize| {
        let start = 16 + index * balance_bytes;
        let mut word = [0u8; 16];
        word[..balance_bytes].copy_from_slice(&bytes[start..start + balance_bytes]);
        u128::from_le_bytes(word)
    };
    Ok(SubstrateBalance {
        free: read(0),
        reserved: read(1),
        frozen: read(2),
    })
}

pub struct SubstrateClient {
    pub(crate) rpc_endpoints: std::sync::Arc<Vec<String>>,
    pub(crate) client: std::sync::Arc<HttpClient>,
}

impl SubstrateClient {
    pub fn new(rpc_endpoints: std::sync::Arc<Vec<String>>) -> Self {
        Self {
            rpc_endpoints,
            client: HttpClient::shared(),
        }
    }

    pub(crate) async fn rpc_call(&self, method: &str, params: Value) -> Result<Value, ApiError> {
        crate::api::json_rpc::call(
            EndpointApi::SubstrateJsonRpc,
            &self.client,
            &self.rpc_endpoints,
            method,
            params,
        )
        .await
    }

    pub async fn fetch_nonce(&self, address: &str) -> Result<u32, ApiError> {
        let result = self
            .rpc_call("system_accountNextIndex", json!([address]))
            .await?;
        let value = result
            .as_u64()
            .or_decode("system_accountNextIndex: expected number")?;
        u32::try_from(value).map_err(ApiError::decode)
    }

    /// Submit a signed extrinsic, fresh or saved for rebroadcast.
    pub async fn submit_extrinsic_hex(&self, hex: &str) -> Result<String, ApiError> {
        let result = self
            .rpc_call("author_submitExtrinsic", json!([hex]))
            .await?;
        let txid = decode_hash(&result)?;
        let expected = blake2_hash(&decode_hex(hex)?);
        if txid != expected {
            return Err(ApiError::Decode(
                "Node returned a different extrinsic hash".into(),
            ));
        }
        Ok(txid)
    }

    pub async fn verify_substrate_genesis(&self, chain: Chain) -> Result<String, ApiError> {
        let expected = chain
            .substrate_genesis_hash()
            .or_decode("Missing Substrate network identity")?;
        let actual = decode_hash(&self.rpc_call("chain_getBlockHash", json!([0])).await?)?;
        if actual != expected {
            return Err(ApiError::wrong_network(
                "Endpoint is on the wrong Substrate network",
            ));
        }
        Ok(actual)
    }

    /// Call on a single endpoint so the metadata, storage and quote share one
    /// network and one explicitly pinned state, even while a runtime upgrades.
    pub async fn polkadot_context(&self, chain: Chain) -> Result<PolkadotContext, ApiError> {
        Ok(self.pinned_runtime(chain).await?.0)
    }

    /// The pinned context and the runtime metadata it was read from: the
    /// metadata every call is built by is the one whose hash it signs.
    async fn pinned_runtime(
        &self,
        chain: Chain,
    ) -> Result<(PolkadotContext, metadata::Metadata), ApiError> {
        let genesis_hash = self.verify_substrate_genesis(chain).await?;
        let block_hash = decode_hash(&self.rpc_call("chain_getBlockHash", json!([])).await?)?;
        let version = self
            .rpc_call("state_getRuntimeVersion", json!([block_hash]))
            .await?;
        let (spec_name, spec_version, transaction_version) = decode_runtime_version(&version)?;
        let metadata = self.metadata_at(&block_hash).await?;
        let (transfer_pallet, transfer_call, existential_deposit, extensions) =
            metadata.contract(chain)?;
        let metadata_hash = metadata.metadata_hash(chain, &spec_name, spec_version)?;
        let (_, finalized_number) = self.finalized_head().await?;
        Ok((
            PolkadotContext {
                runtime: PolkadotRuntime {
                    spec_version,
                    transaction_version,
                    genesis_hash,
                    metadata_hash,
                    transfer_pallet,
                    transfer_call,
                    existential_deposit,
                    extensions,
                },
                block_hash,
                finalized_number,
            },
            metadata,
        ))
    }

    /// The runtime's V15 metadata at block `at`, through the runtime API
    /// (`Metadata_metadata_at_version`, its argument the SCALE `u32` 15).
    async fn metadata_at(&self, at: &str) -> Result<metadata::Metadata, ApiError> {
        let value = self
            .rpc_call(
                "state_call",
                json!(["Metadata_metadata_at_version", "0x0f000000", at]),
            )
            .await?;
        metadata::Metadata::decode_versioned(&decode_hex(
            value.as_str().or_decode("Missing runtime metadata")?,
        )?)
    }

    /// A storage value at block `at`, decoded by the runtime's own type for
    /// it; `None` where the item holds nothing for `key`.
    async fn storage_value(
        &self,
        metadata: &metadata::Metadata,
        pallet: &str,
        item: &str,
        key: &[u8],
        at: &str,
    ) -> Result<Option<Value>, ApiError> {
        let key = metadata.storage_key(pallet, item, key)?;
        let raw = self.rpc_call("state_getStorage", json!([key, at])).await?;
        if raw.is_null() {
            return Ok(None);
        }
        Ok(Some(metadata.decode_storage(
            pallet,
            item,
            &decode_hex(raw.as_str().or_decode("Invalid runtime storage")?)?,
        )?))
    }

    pub async fn fetch_balance_at(
        &self,
        chain: Chain,
        account: &[u8; 32],
        block_hash: &str,
    ) -> Result<SubstrateBalance, ApiError> {
        let value = self
            .rpc_call(
                "state_getStorage",
                json!([system_account_key(account), block_hash]),
            )
            .await?;
        match value {
            Value::Null => Ok(SubstrateBalance {
                free: 0,
                reserved: 0,
                frozen: 0,
            }),
            Value::String(hex) => decode_account_info(
                &decode_hex(&hex)?,
                chain
                    .substrate_balance_bytes()
                    .or_decode("Unsupported Substrate balance layout")?,
            ),
            _ => Err(ApiError::Decode("Invalid System.Account storage".into())),
        }
    }

    /// A verified runtime and storage snapshot from one concrete network.
    pub async fn fetch_balance(
        &self,
        chain: Chain,
        account: &[u8; 32],
    ) -> Result<SubstrateBalance, ApiError> {
        crate::api::http::race(&self.rpc_endpoints, |endpoint| async move {
            let node = Self::new(std::sync::Arc::new(vec![endpoint]));
            let context = node.polkadot_context(chain).await?;
            node.fetch_balance_at(chain, account, &context.block_hash)
                .await
        })
        .await
    }

    pub async fn query_fee(&self, extrinsic: &[u8], block_hash: &str) -> Result<u128, ApiError> {
        let value = self
            .rpc_call(
                "payment_queryInfo",
                json!([format!("0x{}", hex::encode(extrinsic)), block_hash]),
            )
            .await?;
        let fee = value["partialFee"]
            .as_str()
            .or_decode("Missing Asset Hub fee quote")?
            .parse::<u128>()
            .map_err(ApiError::decode)?;
        if fee == 0 {
            return Err(ApiError::Decode("Invalid zero Substrate fee quote".into()));
        }
        Ok(fee)
    }

    pub async fn finalized_head(&self) -> Result<(String, u64), ApiError> {
        let hash = decode_hash(&self.rpc_call("chain_getFinalizedHead", json!([])).await?)?;
        let header = self.rpc_call("chain_getHeader", json!([hash])).await?;
        let number = parse_block_number(&header["number"])?;
        Ok((hash, number))
    }

    /// Scan a bounded contiguous range of finalized blocks. The returned
    /// cursor is safe to persist; an error never skips unverified blocks.
    pub async fn finalized_outcome(
        &self,
        chain: Chain,
        transaction_hash: &str,
        after: u64,
        limit: u64,
    ) -> Result<(Option<SubstrateFinalizedOutcome>, u64), ApiError> {
        self.verify_substrate_genesis(chain).await?;
        let expected = decode_hash(&Value::String(transaction_hash.to_string()))?;
        let (_, finalized) = self.finalized_head().await?;
        let end = finalized.min(after.saturating_add(limit));
        if end <= after {
            return Ok((None, after));
        }
        for number in after + 1..=end {
            let hash = decode_hash(&self.rpc_call("chain_getBlockHash", json!([number])).await?)?;
            let block = self.rpc_call("chain_getBlock", json!([hash])).await?;
            if parse_block_number(&block["block"]["header"]["number"])? != number {
                return Err(ApiError::Decode(
                    "Finalized block number does not match request".into(),
                ));
            }
            let extrinsics = block["block"]["extrinsics"]
                .as_array()
                .or_decode("Missing finalized extrinsics")?;
            let mut found = None;
            for (index, extrinsic) in extrinsics.iter().enumerate() {
                if blake2_hash(&decode_hex(
                    extrinsic
                        .as_str()
                        .or_decode("Invalid finalized extrinsic")?,
                )?) == expected
                {
                    found = Some(u32::try_from(index).map_err(ApiError::decode)?);
                    break;
                }
            }
            if let Some(index) = found {
                // The parent state contains the runtime which executed this
                // block, including a block that installs a runtime upgrade.
                let parent = decode_hash(&block["block"]["header"]["parentHash"])?;
                let metadata = self.metadata_at(&parent).await?;
                let events = self
                    .rpc_call("state_getStorage", json!([SYSTEM_EVENTS_KEY, hash]))
                    .await?;
                let succeeded = metadata.dispatch_outcome(
                    &decode_hex(
                        events
                            .as_str()
                            .or_decode("Missing finalized dispatch events")?,
                    )?,
                    index,
                )?;
                return Ok((
                    Some(SubstrateFinalizedOutcome {
                        succeeded,
                        block_number: number,
                    }),
                    number,
                ));
            }
        }
        Ok((None, end))
    }
}

/// `specName`, `specVersion` and `transactionVersion`: what the metadata
/// hash and the version extensions commit to.
fn decode_runtime_version(value: &Value) -> Result<(String, u32, u32), ApiError> {
    let number = |field| {
        let value = value[field]
            .as_u64()
            .filter(|v| *v != 0)
            .or_decode("Invalid Substrate runtime version")?;
        u32::try_from(value).map_err(ApiError::decode)
    };
    let name = value["specName"]
        .as_str()
        .filter(|name| !name.is_empty())
        .or_decode("Invalid Substrate runtime version")?;
    Ok((
        name.to_string(),
        number("specVersion")?,
        number("transactionVersion")?,
    ))
}

fn decode_hash(value: &Value) -> Result<String, ApiError> {
    let bytes = decode_hex(
        value
            .as_str()
            .or_decode("Missing Substrate block/transaction hash")?,
    )?;
    if bytes.len() != 32 {
        return Err(ApiError::Decode("Invalid Substrate hash length".into()));
    }
    Ok(format!("0x{}", hex::encode(bytes)))
}

fn parse_block_number(value: &Value) -> Result<u64, ApiError> {
    let text = value
        .as_str()
        .and_then(|s| s.strip_prefix("0x"))
        .or_decode("Invalid Substrate block number")?;
    u64::from_str_radix(text, 16).map_err(ApiError::decode)
}

fn blake2_hash(bytes: &[u8]) -> String {
    format!(
        "0x{}",
        hex::encode(crate::derivation::primitives::blake2b::<32>(&[bytes]))
    )
}

#[cfg(test)]
#[path = "../tests/substrate_json_rpc.rs"]
pub(crate) mod tests;
