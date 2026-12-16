//! The EVM JSON-RPC adapter, for every EVM chain: balances, nonces, fee
//! history, gas estimates, ERC-20 reads through `eth_call`, receipts and raw
//! transaction broadcast. Address history is not a node method; that is
//! `blockscout`.

use crate::api::error::{ApiError, OrDecode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::api::endpoint::EndpointApi;
use crate::api::http::{HttpClient, RetryProfile, race};
use crate::api::json_rpc::decode_hex;
use crate::registry::NftStandard;

/// The ERC-165 calls that ask whether `contract` is an NFT collection: does
/// it implement ERC-721, ERC-1155, and ERC-165's own invalid interface.
fn nft_interface_calls(contract: &str) -> Vec<(&'static str, Value)> {
    [
        crate::api::evm_nft::ERC721_INTERFACE,
        crate::api::evm_nft::ERC1155_INTERFACE,
        crate::api::evm_nft::INVALID_INTERFACE,
    ]
    .into_iter()
    .map(|interface| {
        let data = crate::api::evm_nft::supports_interface_call(interface);
        (
            "eth_call",
            json!([{"to": contract, "data": format!("0x{}", hex::encode(data))}, "latest"]),
        )
    })
    .collect()
}

/// What the three answers to [`nft_interface_calls`] claim: ERC-721 and
/// ERC-1155. A revert, an error or anything but a single true word claims
/// nothing, and a contract that claims the invalid interface claims every
/// one, so none.
fn nft_claims(answers: &[Result<Value, ApiError>]) -> (bool, bool) {
    let claimed = |answer: &Result<Value, ApiError>| {
        answer
            .as_ref()
            .ok()
            .and_then(Value::as_str)
            .and_then(|hex| decode_hex(hex).ok())
            .is_some_and(|word| crate::api::evm_nft::is_abi_true(&word))
    };
    if claimed(&answers[2]) {
        return (false, false);
    }
    (claimed(&answers[0]), claimed(&answers[1]))
}

/// The refusal for reading an NFT collection as a fungible token.
fn not_fungible() -> ApiError {
    ApiError::invalid("This contract is an NFT collection, not a fungible token")
}

// ── ERC-20 4-byte function selectors  (keccak256(signature)[..4])
pub(crate) const SEL_BALANCE_OF: [u8; 4] = [0x70, 0xa0, 0x82, 0x31]; // balanceOf(address)
pub(crate) const SEL_DECIMALS: [u8; 4] = [0x31, 0x3c, 0xe5, 0x67]; // decimals()
pub(crate) const SEL_SYMBOL: [u8; 4] = [0x95, 0xd8, 0x9b, 0x41]; // symbol()
const SEL_NAME: [u8; 4] = [0x06, 0xfd, 0xde, 0x03]; // name()
pub(crate) const SEL_TRANSFER: [u8; 4] = [0xa9, 0x05, 0x9c, 0xbb]; // transfer(address,uint256)
pub(crate) const SEL_APPROVE: [u8; 4] = [0x09, 0x5e, 0xa7, 0xb3]; // approve(address,uint256)
pub(crate) const SEL_ALLOWANCE: [u8; 4] = [0xdd, 0x62, 0xed, 0x3e]; // allowance(address,address)

// ── ENS: the registry and the resolver methods a primary name is read with
const ENS_REGISTRY: &str = "0x00000000000c2e074ec69a0dfb2997ba6c7d2e1e";
const SEL_ENS_RESOLVER: [u8; 4] = [0x01, 0x78, 0xb8, 0xbf]; // resolver(bytes32)
const SEL_ENS_NAME: [u8; 4] = [0x69, 0x1f, 0x34, 0x31]; // name(bytes32)
const SEL_ENS_ADDR: [u8; 4] = [0x3b, 0x3b, 0x57, 0xde]; // addr(bytes32)

// ── Internal helpers shared by derive/fetch/send

/// Parse a `0x`-prefixed hex integer (as returned by JSON-RPC) into u128.
pub(crate) fn parse_hex_u128(s: &str) -> Result<u128, ApiError> {
    let stripped = s.strip_prefix("0x").unwrap_or(s);
    u128::from_str_radix(stripped, 16).map_err(|e| ApiError::Decode(format!("hex u128 parse: {e}")))
}

/// One uint256 ABI word, as `eth_call` (or Tron's constant call) returns
/// it: exactly 32 bytes of hex, with nothing in the half above a u128, the
/// widest amount core holds. A JSON-RPC quantity is read by
/// [`parse_hex_u128`] instead.
pub(crate) fn abi_u128(word: &str) -> Result<u128, ApiError> {
    let word = word.strip_prefix("0x").unwrap_or(word);
    if word.len() != 64 || !word.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ApiError::Decode(
            "ABI integer: expected one 32-byte hex word".into(),
        ));
    }
    if !word[..32].bytes().all(|b| b == b'0') {
        return Err(ApiError::Decode("ABI integer exceeds u128 range".into()));
    }
    u128::from_str_radix(&word[32..], 16).map_err(|e| ApiError::Decode(format!("ABI integer: {e}")))
}

/// Parse a `0x`-prefixed hex integer into u64.
pub(crate) fn parse_hex_u64(s: &str) -> Result<u64, ApiError> {
    let stripped = s.strip_prefix("0x").unwrap_or(s);
    u64::from_str_radix(stripped, 16).map_err(|e| ApiError::Decode(format!("hex u64 parse: {e}")))
}

// ── Public result types

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvmBalance {
    /// Native token balance in the chain's smallest unit (wei for ETH).
    pub balance_wei: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvmFeeEstimate {
    /// Suggested priority fee / miner tip (wei).
    pub priority_fee_wei: u128,
    /// Max total fee per gas to set on the transaction.
    pub max_fee_per_gas_wei: u128,
}

/// What a submitted transaction committed to: its nonce and the fees it
/// offered.
#[derive(Debug, Clone)]
pub struct SubmittedEvmTransaction {
    pub nonce: u64,
    pub fees: EvmFeeEstimate,
}

/// Lightweight ERC-20 metadata (symbol + decimals).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Erc20Metadata {
    pub symbol: String,
    pub decimals: u8,
}

/// Transaction receipt returned by `eth_getTransactionReceipt`.
#[derive(Debug, Clone)]
pub struct EvmReceipt {
    /// Block number where the transaction was included, or `None` if still pending.
    pub block_number: Option<u64>,
    /// Actual gas consumed (decimal string).
    pub gas_used: Option<String>,
    /// Effective gas price in wei (decimal string).
    pub effective_gas_price_wei: Option<String>,
    /// Actual L1 data charge, read from the receipt rather than an estimate.
    pub l1_fee_wei: Option<String>,
    /// Actual operator charge at the receipt's historical block. Missing is unknown.
    pub operator_fee_wei: Option<String>,
    /// `true` when the transaction has been included in a block.
    pub is_confirmed: bool,
    /// `true` when status == "0x0" (execution failed / reverted).
    pub is_failed: bool,
}

// ── EVM client

pub struct EvmClient {
    pub(crate) endpoints: std::sync::Arc<Vec<String>>,
    pub(crate) chain_id: u64,
    pub(crate) client: std::sync::Arc<HttpClient>,
}

impl EvmClient {
    pub fn new(endpoints: std::sync::Arc<Vec<String>>, chain_id: u64) -> Self {
        Self {
            endpoints,
            chain_id,
            client: HttpClient::shared(),
        }
    }

    pub(in crate::api) async fn call(
        &self,
        method: &str,
        params: Value,
    ) -> Result<Value, ApiError> {
        crate::api::json_rpc::call(
            EndpointApi::EvmJsonRpc,
            &self.client,
            &self.endpoints,
            method,
            params,
        )
        .await
    }

    /// A JSON-RPC 2.0 batch whose requests answer independently, in the
    /// order of `requests` however the server orders its answer: the outer
    /// error is the batch's (transport, shape), the inner ones each request's
    /// own (a revert, an RPC error object). At most [`MAX_BATCH_CALLS`].
    pub(crate) async fn call_batch_each(
        &self,
        requests: Vec<(&str, Value)>,
    ) -> Result<Vec<Result<Value, ApiError>>, ApiError> {
        let n = requests.len();
        if n == 0 {
            return Ok(vec![]);
        }
        if n > MAX_BATCH_CALLS {
            return Err(ApiError::invalid(format!(
                "batch of {n} calls is over the {MAX_BATCH_CALLS} nodes take"
            )));
        }
        let batch: Value = Value::Array(
            requests
                .into_iter()
                .enumerate()
                .map(|(i, (method, params))| {
                    json!({
                        "jsonrpc": "2.0",
                        "id": (i + 1) as u64,
                        "method": method,
                        "params": params,
                    })
                })
                .collect(),
        );
        let body = std::sync::Arc::new(batch);
        race(&self.endpoints, |url| {
            let client = self.client.clone();
            let body = std::sync::Arc::clone(&body);
            async move {
                let resp: Value = client
                    .post_json(&url, &*body, RetryProfile::ChainRead)
                    .await?;
                let arr = resp
                    .as_array()
                    .or_decode("batch: expected array response")?;
                // JSON-RPC 2.0 allows out-of-order batch responses; re-order by id.
                let mut indexed: Vec<(usize, Value)> = arr
                    .iter()
                    .map(|v| {
                        let id = v["id"].as_u64().unwrap_or(0) as usize;
                        (id, v.clone())
                    })
                    .collect();
                indexed.sort_unstable_by_key(|(id, _)| *id);
                if indexed.len() != n {
                    return Err(ApiError::Decode(format!(
                        "batch: expected {n} responses, got {}",
                        indexed.len()
                    )));
                }
                Ok(indexed
                    .into_iter()
                    .map(|(_, v)| {
                        if let Some(err) = v.get("error") {
                            return Err(ApiError::Rejected(format!("rpc error: {err}")));
                        }
                        v.get("result")
                            .cloned()
                            .or_decode("batch: missing result field")
                    })
                    .collect())
            }
        })
        .await
    }
}

/// The most calls one JSON-RPC batch carries: proxyd, the OP Stack's RPC
/// gateway, refuses more than 10, as Optimism's, Unichain's, X Layer's and
/// Scroll's public nodes did on 2026-11-26.
pub(crate) const MAX_BATCH_CALLS: usize = 10;

// EVM fetch paths: native balance, nonce, fee estimate, gas estimate, code,
// receipts, tx nonce by hash, ENS resolution, ERC-20 balance + metadata,
// Keyless explorer history + token transfers.

/// What a fee history says a transaction pays a gas: the next block's base
/// fee, and the tip Spectra suggests from the blocks it covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SuggestedFees {
    base_fee_wei: u128,
    priority_fee_wei: u128,
}

/// The next block's base fee is the last entry of `baseFeePerGas`. The tip
/// is the median of the blocks' rewards at the first requested percentile,
/// the lower middle one of an even count, as MetaMask's fee-history estimate
/// took it, so one block's odd reward does not set it.
/// `min_priority_fee_wei` is the network's floor on the tip: a median below
/// it, zero included, is raised to it rather than priced into a transaction
/// the network's nodes would not include.
fn parse_fee_history(
    result: &Value,
    min_priority_fee_wei: u128,
) -> Result<SuggestedFees, ApiError> {
    let base_fees = result
        .get("baseFeePerGas")
        .and_then(|v| v.as_array())
        .or_decode("feeHistory: missing baseFeePerGas")?;
    let base_fee_hex = base_fees
        .last()
        .and_then(|v| v.as_str())
        .or_decode("feeHistory: empty baseFeePerGas")?;
    let base_fee_wei = parse_hex_u128(base_fee_hex)?;

    // Two different things look alike here and only one of them is a failure.
    // A node that answers without a `reward` entry for any block did not
    // answer the question this call asked — the request always names
    // percentiles — and there is nothing to infer from that, so it is an
    // error. A node that answers with an *empty* sample list for a block did
    // answer: no transaction in it paid a priority fee, which is the normal
    // state of a quiet L2 or testnet. That block's reward is zero, not a
    // number picked to stand in for one: `max_fee` still covers the base fee,
    // so the transaction lands, and a fabricated gwei would only overpay.
    let blocks = result
        .get("reward")
        .and_then(|r| r.as_array())
        .filter(|blocks| !blocks.is_empty())
        .or_decode("feeHistory: missing reward")?;
    let mut rewards = blocks
        .iter()
        .map(|block| {
            let samples = block
                .as_array()
                .or_decode("feeHistory: a block's reward is not a list")?;
            match samples.first() {
                Some(sample) => parse_hex_u128(
                    sample
                        .as_str()
                        .or_decode("feeHistory: reward sample is not a hex string")?,
                ),
                None => Ok(0),
            }
        })
        .collect::<Result<Vec<u128>, ApiError>>()?;
    rewards.sort_unstable();
    let priority_fee_wei = rewards[(rewards.len() - 1) / 2].max(min_priority_fee_wei);

    Ok(SuggestedFees {
        base_fee_wei,
        priority_fee_wei,
    })
}

/// The fees to sign from what a server suggests: its tip, or on a legacy
/// network its one gas price (`base_fee_wei` none), refused above the
/// network's tip ceiling ([`crate::registry::Chain::evm_max_priority_fee_wei`]),
/// and its base fee refused above the network's base-fee ceiling
/// ([`crate::registry::Chain::evm_max_base_fee_wei`]); the max fee is then
/// twice the base fee and the tip. Fees a caller sets are not read here.
fn within_ceiling(
    chain: crate::registry::Chain,
    base_fee_wei: Option<u128>,
    priority_fee_wei: u128,
) -> Result<EvmFeeEstimate, ApiError> {
    let gwei = |wei| crate::amount::decimal::from_units(wei, 9);
    let name = chain.chain_display_name();
    let ceiling = chain.evm_max_priority_fee_wei();
    if priority_fee_wei > ceiling {
        let (fee, most) = (gwei(priority_fee_wei), gwei(ceiling));
        return Err(ApiError::Rejected(if chain.evm_legacy_transactions() {
            format!(
                "{name} asks a gas price of {fee} gwei, above the {most} gwei Spectra pays at most"
            )
        } else {
            format!(
                "{name} asks a priority fee of {fee} gwei a gas, above the {most} gwei Spectra tips at most"
            )
        }));
    }
    let Some(base_fee_wei) = base_fee_wei else {
        return Ok(EvmFeeEstimate {
            priority_fee_wei,
            max_fee_per_gas_wei: priority_fee_wei,
        });
    };
    let ceiling = chain.evm_max_base_fee_wei();
    if base_fee_wei > ceiling {
        let (fee, most) = (gwei(base_fee_wei), gwei(ceiling));
        return Err(ApiError::Rejected(format!(
            "{name} asks a base fee of {fee} gwei a gas, above the {most} gwei Spectra pays at most"
        )));
    }
    // maxFeePerGas = 2 * baseFee + priorityFee (EIP-1559 recommended).
    let max_fee_per_gas_wei = base_fee_wei
        .checked_mul(2)
        .and_then(|base| base.checked_add(priority_fee_wei))
        .or_decode("feeHistory: fee exceeds u128")?;
    Ok(EvmFeeEstimate {
        priority_fee_wei,
        max_fee_per_gas_wei,
    })
}

impl EvmClient {
    pub(crate) fn chain(&self) -> Result<crate::registry::Chain, ApiError> {
        crate::registry::Chain::from_evm_chain_id(self.chain_id)
            .ok_or_else(|| ApiError::invalid("unknown EVM network"))
    }

    /// Estimate the complete reviewed transaction, including fee fields and access list.
    pub(crate) async fn estimate_transaction_gas(
        &self,
        transaction: Value,
    ) -> Result<u64, ApiError> {
        let result = self.call("eth_estimateGas", json!([transaction])).await?;
        let gas = parse_hex_u64(
            result
                .as_str()
                .or_decode("eth_estimateGas: expected string")?,
        )?;
        if gas == 0 {
            return Err(ApiError::Decode("gas estimate must be positive".into()));
        }
        Ok(gas)
    }

    /// A rollup's charge for the data it posts, priced by its oracle apart
    /// from execution gas: OP Stack's upper bound includes the signature,
    /// and the operator fee uses the reviewed gas limit; Mantle charges its
    /// bound at the oracle's `tokenRatio`; Scroll's `getL1Fee` is asked
    /// about the payload padded to a signed transaction's length, which it
    /// charges at or below.
    pub(crate) async fn fetch_rollup_fee(
        &self,
        unsigned_transaction: &[u8],
        gas: u64,
    ) -> Result<u128, ApiError> {
        use crate::registry::RollupFeeModel;
        let Some(model) = self.chain()?.evm_rollup_fee_model() else {
            return Ok(0);
        };
        let oracle = model.oracle();
        let read = async |data: String| {
            let result = self
                .call(
                    "eth_call",
                    json!([{
                "to": oracle, "data": data,
            }, "latest"]),
                )
                .await?;
            let bytes = decode_hex(result.as_str().or_decode("gas oracle: expected hex")?)?;
            if bytes.len() != 32 || bytes[..16].iter().any(|byte| *byte != 0) {
                return Err(ApiError::Decode(
                    "gas oracle fee is not a u128 ABI word".into(),
                ));
            }
            Ok(u128::from_be_bytes(
                bytes[16..].try_into().expect("ABI word"),
            ))
        };
        let size = unsigned_transaction.len();
        let upper_bound = format!("0xf1c7a58b{size:064x}");
        let operator_fee = format!("0x275aedd2{gas:064x}");
        let overflow = || ApiError::Decode("rollup fee overflow".into());
        // `getL1Fee(bytes)` over `data`.
        let l1_fee = |data: &[u8]| {
            let padded = data.len().div_ceil(32) * 64;
            format!(
                "0x49948e0e{:064x}{:064x}{:0<padded$}",
                32,
                data.len(),
                hex::encode(data)
            )
        };
        match model {
            RollupFeeModel::FjordWithOperator => {
                let (data, operator) = tokio::try_join!(read(upper_bound), read(operator_fee))?;
                data.checked_add(operator).ok_or_else(overflow)
            }
            RollupFeeModel::Fjord => read(upper_bound).await,
            RollupFeeModel::Bedrock => read(l1_fee(unsigned_transaction)).await,
            RollupFeeModel::MantleArsia => {
                let (data, ratio, operator) = tokio::try_join!(
                    read(upper_bound),
                    read("0x06f837d3".into()),
                    read(operator_fee)
                )?;
                data.checked_mul(ratio)
                    .and_then(|data| data.checked_add(operator))
                    .ok_or_else(overflow)
            }
            RollupFeeModel::Scroll => {
                // A signature adds at most 68 bytes to the RLP; nonzero bytes
                // cost the most under every formula the oracle has had.
                let signed = [unsigned_transaction, &[0xff; 68]].concat();
                read(l1_fee(&signed)).await
            }
        }
    }

    pub async fn fetch_balance(&self, address: &str) -> Result<EvmBalance, ApiError> {
        let result = self
            .call("eth_getBalance", json!([address, "latest"]))
            .await?;
        let hex = result
            .as_str()
            .or_decode("eth_getBalance: expected string")?;
        let wei = parse_hex_u128(hex)?;
        Ok(EvmBalance {
            balance_wei: wei.to_string(),
        })
    }

    /// The EIP-155 chain id the node reports.
    pub(crate) async fn fetch_chain_id(&self) -> Result<u64, ApiError> {
        self.fetch_quantity("eth_chainId").await
    }

    /// The node's latest block number.
    pub(crate) async fn fetch_block_number(&self) -> Result<u64, ApiError> {
        self.fetch_quantity("eth_blockNumber").await
    }

    async fn fetch_quantity(&self, method: &str) -> Result<u64, ApiError> {
        let result = self.call(method, json!([])).await?;
        parse_hex_u64(
            result
                .as_str()
                .ok_or_else(|| ApiError::decode(format!("{method}: expected a hex quantity")))?,
        )
    }

    /// Refuses a node whose EIP-155 chain id is not the one this client signs for.
    pub(crate) async fn verify_network(&self) -> Result<(), ApiError> {
        if self.fetch_chain_id().await? != self.chain_id {
            return Err(ApiError::wrong_network("Endpoint is on the wrong network"));
        }
        Ok(())
    }

    /// The next nonce counting only mined transactions, where
    /// [`EvmClient::fetch_nonce`] counts the pool's too.
    pub(crate) async fn fetch_latest_nonce(&self, address: &str) -> Result<u64, ApiError> {
        let result = self
            .call("eth_getTransactionCount", json!([address, "latest"]))
            .await?;
        parse_hex_u64(
            result
                .as_str()
                .or_decode("eth_getTransactionCount: expected string")?,
        )
    }

    pub async fn fetch_nonce(&self, address: &str) -> Result<u64, ApiError> {
        let result = self
            .call("eth_getTransactionCount", json!([address, "pending"]))
            .await?;
        let hex = result
            .as_str()
            .or_decode("eth_getTransactionCount: expected string")?;
        parse_hex_u64(hex)
    }

    /// The fees a transaction on this network is priced at. A legacy-only
    /// network has one gas price, `eth_gasPrice`, which fills both fields;
    /// the rest read the fee history of the last four blocks, its block
    /// count a hex quantity as the method defines it (XDC and Somnia nodes
    /// refuse a JSON number). Each is refused above the network's ceiling.
    pub async fn fetch_fee_estimate(&self) -> Result<EvmFeeEstimate, ApiError> {
        let chain = self.chain()?;
        if chain.evm_legacy_transactions() {
            let result = self.call("eth_gasPrice", json!([])).await?;
            let price =
                parse_hex_u128(result.as_str().or_decode("eth_gasPrice: expected string")?)?;
            if price == 0 {
                return Err(ApiError::Decode("eth_gasPrice: zero gas price".into()));
            }
            return within_ceiling(chain, None, price);
        }
        let result = self
            .call("eth_feeHistory", json!(["0x4", "latest", [25, 75]]))
            .await?;
        let fees = parse_fee_history(&result, chain.evm_min_priority_fee_wei())?;
        within_ceiling(chain, Some(fees.base_fee_wei), fees.priority_fee_wei)
    }

    /// An ERC-20's raw balance and validated decimal count.
    pub async fn fetch_erc20_balance(
        &self,
        contract: &str,
        holder: &str,
    ) -> Result<(u128, u8), ApiError> {
        let raw = self.fetch_erc20_balance_of(contract, holder).await?;
        let metadata = self.fetch_erc20_metadata(contract).await?;
        Ok((raw, metadata.decimals))
    }

    /// `balanceOf(holder)` and `decimals()` for each contract, in input order.
    ///
    /// Every read rides in a JSON-RPC batch, a few contracts per request so a
    /// node's batch limit is not the wallet's token limit, and the requests
    /// run together. Each contract's answer is its own: one that reverts
    /// (a self-destructed token) does not take the others with it.
    ///
    /// A contract that holds something is then asked, through ERC-165,
    /// whether it is an NFT collection: an ERC-721 `balanceOf` is a count of
    /// tokens, never a balance to scale by decimals, so such a contract
    /// answers a refusal. A zero is the same either way and costs no call.
    pub async fn fetch_erc20_balances(
        &self,
        holder: &str,
        contracts: &[String],
    ) -> Vec<Result<(u128, u8), ApiError>> {
        let mut reads = self.fetch_erc20_balance_words(holder, contracts).await;
        let held: Vec<usize> = (0..reads.len())
            .filter(|&index| matches!(reads[index], Ok((raw, _)) if raw > 0))
            .collect();
        /// Contracts per batch: three calls each.
        const CONTRACTS_PER_BATCH: usize = MAX_BATCH_CALLS / 3;
        let checks = held.chunks(CONTRACTS_PER_BATCH).map(|chunk| {
            let requests = chunk
                .iter()
                .flat_map(|&index| nft_interface_calls(&contracts[index]))
                .collect();
            async move { (chunk, self.call_batch_each(requests).await) }
        });
        for (chunk, answers) in futures::future::join_all(checks).await {
            for (position, &index) in chunk.iter().enumerate() {
                match &answers {
                    Ok(answers) => {
                        if nft_claims(&answers[3 * position..3 * position + 3]) != (false, false) {
                            reads[index] = Err(not_fungible());
                        }
                    }
                    // Unchecked is unread: the balance waits for an answer.
                    Err(error) => reads[index] = Err(error.clone()),
                }
            }
        }
        reads
    }

    /// The balance and decimals words of [`Self::fetch_erc20_balances`].
    async fn fetch_erc20_balance_words(
        &self,
        holder: &str,
        contracts: &[String],
    ) -> Vec<Result<(u128, u8), ApiError>> {
        /// Contracts per batch: two calls each.
        const CONTRACTS_PER_BATCH: usize = MAX_BATCH_CALLS / 2;
        let balance_of = match encode_erc20_balance_of(holder) {
            Ok(data) => format!("0x{}", hex::encode(data)),
            Err(error) => return contracts.iter().map(|_| Err(error.clone())).collect(),
        };
        let decimals = format!("0x{}", hex::encode(SEL_DECIMALS));
        let batches = contracts.chunks(CONTRACTS_PER_BATCH).map(|chunk| {
            let requests = chunk
                .iter()
                .flat_map(|contract| {
                    [
                        (
                            "eth_call",
                            json!([{"to": contract, "data": balance_of}, "latest"]),
                        ),
                        (
                            "eth_call",
                            json!([{"to": contract, "data": decimals}, "latest"]),
                        ),
                    ]
                })
                .collect();
            async move {
                match self.call_batch_each(requests).await {
                    Ok(answers) => answers
                        .chunks(2)
                        .map(|pair| {
                            let word = |answer: &Result<Value, ApiError>| {
                                answer.clone().and_then(|value| {
                                    abi_u128(value.as_str().or_decode("eth_call: expected string")?)
                                })
                            };
                            let raw = word(&pair[0])?;
                            let decimals = crate::api::checked_token_decimals(word(&pair[1])?)?;
                            Ok((raw, decimals))
                        })
                        .collect::<Vec<_>>(),
                    Err(error) => chunk.iter().map(|_| Err(error.clone())).collect(),
                }
            }
        });
        futures::future::join_all(batches)
            .await
            .into_iter()
            .flatten()
            .collect()
    }

    /// Raw `balanceOf` call — cheapest way to refresh a known-token balance.
    pub async fn fetch_erc20_balance_of(
        &self,
        contract: &str,
        holder: &str,
    ) -> Result<u128, ApiError> {
        let data = encode_erc20_balance_of(holder)?;
        let result = self
            .call(
                "eth_call",
                json!([
                    {
                        "to": contract,
                        "data": format!("0x{}", hex::encode(&data)),
                    },
                    "latest"
                ]),
            )
            .await?;
        let hex_str = result
            .as_str()
            .or_decode("eth_call balanceOf: expected string")?;
        abi_u128(hex_str)
    }

    /// `eth_call` at the latest block: the returned bytes, or `None` when
    /// the call reverts.
    async fn call_or_revert(&self, to: &str, data: &[u8]) -> Result<Option<Vec<u8>>, ApiError> {
        match self
            .call(
                "eth_call",
                json!([{"to": to, "data": format!("0x{}", hex::encode(data))}, "latest"]),
            )
            .await
        {
            Ok(result) => Ok(Some(decode_hex(
                result.as_str().or_decode("eth_call: expected string")?,
            )?)),
            // A node's error object for a call is the call reverting.
            Err(ApiError::Rejected(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// The NFT standard `contract` reports through ERC-165, or `None` for a
    /// contract that reports neither, or claims every interface at once.
    /// One that reports both is refused: which transfer it means is not
    /// known.
    pub(crate) async fn fetch_nft_standard(
        &self,
        contract: &str,
    ) -> Result<Option<NftStandard>, ApiError> {
        let answers = self.call_batch_each(nft_interface_calls(contract)).await?;
        match nft_claims(&answers) {
            (false, false) => Ok(None),
            (true, true) => Err(ApiError::rejected(
                "The contract reports both ERC-721 and ERC-1155",
            )),
            (true, false) => Ok(Some(NftStandard::Erc721)),
            (false, true) => Ok(Some(NftStandard::Erc1155)),
        }
    }

    /// The owner of an ERC-721 token, lowercase; `None` when the token does
    /// not exist (the call reverts).
    pub(crate) async fn fetch_erc721_owner(
        &self,
        contract: &str,
        token_id: &str,
    ) -> Result<Option<String>, ApiError> {
        let data = crate::api::evm_nft::owner_of_call(token_id)?;
        let Some(word) = self.call_or_revert(contract, &data).await? else {
            return Ok(None);
        };
        if word.len() != 32 || word[..12] != [0; 12] {
            return Err(ApiError::decode("ownerOf: not an address"));
        }
        Ok(Some(format!("0x{}", hex::encode(&word[12..]))))
    }

    /// How many of an ERC-1155 token id `owner` holds: a whole number, not
    /// an amount.
    pub(crate) async fn fetch_erc1155_balance(
        &self,
        contract: &str,
        owner: &str,
        token_id: &str,
    ) -> Result<num_bigint::BigUint, ApiError> {
        let data = crate::api::evm_nft::balance_of_call(owner, token_id)?;
        let word = self
            .call_or_revert(contract, &data)
            .await?
            .ok_or_else(|| ApiError::rejected("balanceOf reverted"))?;
        if word.len() != 32 {
            return Err(ApiError::decode("balanceOf: not a uint256"));
        }
        Ok(num_bigint::BigUint::from_bytes_be(&word))
    }

    /// A collection's `name()` and `symbol()`, each empty where the contract
    /// has none: both are optional in ERC-721 and absent from ERC-1155.
    pub(crate) async fn fetch_collection_label(
        &self,
        contract: &str,
    ) -> Result<(String, String), ApiError> {
        let answers = self
            .call_batch_each(
                [SEL_NAME, SEL_SYMBOL]
                    .into_iter()
                    .map(|selector| {
                        (
                            "eth_call",
                            json!([{"to": contract, "data": format!("0x{}", hex::encode(selector))}, "latest"]),
                        )
                    })
                    .collect(),
            )
            .await?;
        let text = |answer: &Result<Value, ApiError>| {
            answer
                .as_ref()
                .ok()
                .and_then(Value::as_str)
                .and_then(decode_abi_string_or_bytes32)
                .map(|text| text.trim().to_string())
                .unwrap_or_default()
        };
        Ok((text(&answers[0]), text(&answers[1])))
    }

    /// The Ethereum address an ENS name resolves to, read from the ENS
    /// registry on Ethereum through this client's nodes: the resolver the
    /// registry names for the name, then that resolver's `addr(bytes32)`.
    /// `None` where the name has no resolver of its own or its resolver
    /// names no address. A name outside [`ens_normalized`]'s ASCII form is
    /// refused rather than normalized by a guess; a name served through a
    /// parent's resolver (ENSIP-10) has none of its own, and a resolver
    /// that answers off-chain (EIP-3668) fails its call, so neither
    /// resolves.
    pub async fn resolve_ens(&self, name: &str) -> Result<Option<String>, ApiError> {
        let name = ens_normalized(name.trim()).ok_or_else(|| {
            ApiError::invalid(
                "Only an ENS name of lowercase letters, digits, hyphens, $ and leading underscores resolves here",
            )
        })?;
        self.ens_address(&ens_namehash(&name)).await
    }

    /// Fetch a transaction receipt by hash. Returns `None` when the
    /// transaction is not yet mined (pending). Returns an error only on
    /// RPC failure.
    pub async fn fetch_receipt(&self, tx_hash: &str) -> Result<Option<EvmReceipt>, ApiError> {
        let result = self
            .call("eth_getTransactionReceipt", json!([tx_hash]))
            .await?;
        if result.is_null() {
            return Ok(None);
        }
        let block_number = result
            .get("blockNumber")
            .and_then(|v| v.as_str())
            .filter(|s| *s != "0x" && !s.is_empty())
            .map(parse_hex_u64)
            .transpose()?;
        let status = result.get("status").and_then(|v| v.as_str());
        let gas_used = result
            .get("gasUsed")
            .and_then(|v| v.as_str())
            .map(parse_hex_u128)
            .transpose()?
            .map(|n| n.to_string());
        let effective_gas_price_wei = result
            .get("effectiveGasPrice")
            .and_then(|v| v.as_str())
            .map(parse_hex_u128)
            .transpose()?
            .map(|n| n.to_string());
        let is_confirmed = block_number.is_some();
        let is_failed = status == Some("0x0");
        let l1_fee_wei = result
            .get("l1Fee")
            .and_then(Value::as_str)
            .and_then(|value| parse_hex_u128(value).ok())
            .map(|value| value.to_string());
        let operator_fee_wei = if let (Some(block), Some(gas)) = (block_number, gas_used.as_deref())
        {
            if l1_fee_wei.is_some() {
                self.receipt_operator_fee(block, gas)
                    .await
                    .map(|fee| fee.to_string())
            } else {
                None
            }
        } else {
            None
        };
        Ok(Some(EvmReceipt {
            block_number,
            gas_used,
            effective_gas_price_wei,
            l1_fee_wei,
            operator_fee_wei,
            is_confirmed,
            is_failed,
        }))
    }

    /// Query the deployed oracle at the mined block, so Isthmus, Jovian and
    /// later operator formulas are never inferred from today's deployment.
    async fn receipt_operator_fee(&self, block: u64, gas: &str) -> Option<u128> {
        let chain = self.chain().ok()?;
        let model = chain.evm_rollup_fee_model()?;
        if !model.charges_operator_fee() {
            return Some(0);
        }
        let gas = gas.parse::<u64>().ok()?;
        let block_tag = format!("0x{block:x}");
        let fee = self
            .call(
                "eth_call",
                json!([{
                "to": model.oracle(),
                "data": format!("0x275aedd2{gas:064x}")
            }, block_tag]),
            )
            .await
            .ok()
            .and_then(|value| {
                let bytes = decode_hex(value.as_str()?).ok()?;
                (bytes.len() == 32 && bytes[..16].iter().all(|byte| *byte == 0))
                    .then(|| u128::from_be_bytes(bytes[16..].try_into().expect("ABI word")))
            });
        if fee.is_some() {
            return fee;
        }
        // Before a verified activation timestamp there was no operator fee.
        // A failed oracle request after activation remains unknown.
        let activation = chain.evm_operator_fee_activation()?;
        let header = self
            .call("eth_getBlockByNumber", json!([block_tag, false]))
            .await
            .ok()?;
        if parse_hex_u64(header.get("number")?.as_str()?).ok()? != block {
            return None;
        }
        let timestamp = parse_hex_u64(header.get("timestamp")?.as_str()?).ok()?;
        (timestamp < activation).then_some(0)
    }

    /// Fetch the bytecode deployed at `address` (eth_getCode).
    pub async fn fetch_code(&self, address: &str) -> Result<String, ApiError> {
        let result = self.call("eth_getCode", json!([address, "latest"])).await?;
        result
            .as_str()
            .map(|s| s.to_string())
            .or_decode("eth_getCode: expected string")
    }

    /// The nonce and fees of an already-submitted transaction, by hash: its
    /// `maxFeePerGas` and `maxPriorityFeePerGas`, or a legacy transaction's
    /// `gasPrice` in both.
    pub async fn fetch_submitted_transaction(
        &self,
        tx_hash: &str,
    ) -> Result<SubmittedEvmTransaction, ApiError> {
        let result = self
            .call("eth_getTransactionByHash", json!([tx_hash]))
            .await?;
        let field = |name: &str| result.get(name).and_then(Value::as_str);
        let nonce =
            parse_hex_u64(field("nonce").or_decode("eth_getTransactionByHash: missing nonce")?)?;
        let fees = match (field("maxFeePerGas"), field("maxPriorityFeePerGas")) {
            (Some(max_fee), Some(priority_fee)) => EvmFeeEstimate {
                priority_fee_wei: parse_hex_u128(priority_fee)?,
                max_fee_per_gas_wei: parse_hex_u128(max_fee)?,
            },
            _ => {
                let price = parse_hex_u128(
                    field("gasPrice").or_decode("eth_getTransactionByHash: missing gasPrice")?,
                )?;
                EvmFeeEstimate {
                    priority_fee_wei: price,
                    max_fee_per_gas_wei: price,
                }
            }
        };
        Ok(SubmittedEvmTransaction { nonce, fees })
    }

    /// Fetch token metadata (symbol + decimals) in a single batch request.
    ///
    /// A contract that reports an NFT standard through ERC-165 is refused,
    /// whatever `decimals()` answers: its token ids and quantities are not a
    /// balance to scale, and every fungible read and send comes through here.
    pub async fn fetch_erc20_metadata(&self, contract: &str) -> Result<Erc20Metadata, ApiError> {
        let call = |data: Vec<u8>| {
            (
                "eth_call",
                json!([{"to": contract, "data": format!("0x{}", hex::encode(data))}, "latest"]),
            )
        };
        let mut requests = vec![call(SEL_DECIMALS.to_vec()), call(SEL_SYMBOL.to_vec())];
        requests.extend(nft_interface_calls(contract));
        let mut results = self.call_batch_each(requests).await?;
        if nft_claims(&results[2..]) != (false, false) {
            return Err(not_fungible());
        }
        results.truncate(2);
        let results = results
            .into_iter()
            .collect::<Result<Vec<Value>, ApiError>>()?;
        let decimals = crate::api::checked_token_decimals(abi_u128(
            results[0]
                .as_str()
                .or_decode("eth_call decimals: expected string")?,
        )?)?;
        let symbol = results[1]
            .as_str()
            .and_then(decode_abi_string_or_bytes32)
            .unwrap_or_default();
        Ok(Erc20Metadata { symbol, decimals })
    }
}

impl EvmClient {
    /// What `owner` lets each `(token, spender)` pair move, live: one
    /// `allowance` call per pair, batched, each answering on its own.
    pub async fn fetch_erc20_allowances(
        &self,
        owner: &str,
        pairs: &[(String, String)],
    ) -> Result<Vec<Result<num_bigint::BigUint, ApiError>>, ApiError> {
        let word = |address: &str| {
            format!(
                "{:0>64}",
                address.trim_start_matches("0x").to_ascii_lowercase()
            )
        };
        let mut answers = Vec::with_capacity(pairs.len());
        for chunk in pairs.chunks(MAX_BATCH_CALLS) {
            let requests = chunk
                .iter()
                .map(|(token, spender)| {
                    (
                        "eth_call",
                        json!([{
                            "to": token,
                            "data": format!("0x{}{}{}", hex::encode(SEL_ALLOWANCE), word(owner), word(spender)),
                        }, "latest"]),
                    )
                })
                .collect();
            for answer in self.call_batch_each(requests).await? {
                answers.push(answer.and_then(|value| {
                    let bytes = decode_hex(value.as_str().or_decode("allowance: expected hex")?)?;
                    if bytes.len() != 32 {
                        return Err(ApiError::Decode("allowance: not one word".into()));
                    }
                    Ok(num_bigint::BigUint::from_bytes_be(&bytes))
                }));
            }
        }
        Ok(answers)
    }

    /// Each token's symbol and decimals, batched, `None` for a contract that
    /// does not answer as an ERC-20.
    pub async fn fetch_erc20_metadata_many(
        &self,
        contracts: &[String],
    ) -> Result<Vec<Option<Erc20Metadata>>, ApiError> {
        let mut answers = Vec::with_capacity(contracts.len());
        for chunk in contracts.chunks(MAX_BATCH_CALLS / 2) {
            let requests = chunk
                .iter()
                .flat_map(|contract| {
                    [SEL_DECIMALS, SEL_SYMBOL].map(|selector| {
                        (
                            "eth_call",
                            json!([{"to": contract, "data": format!("0x{}", hex::encode(selector))}, "latest"]),
                        )
                    })
                })
                .collect();
            let replies = self.call_batch_each(requests).await?;
            for pair in replies.chunks(2) {
                let decimals = pair[0]
                    .as_ref()
                    .ok()
                    .and_then(|value| value.as_str())
                    .and_then(|hex| abi_u128(hex).ok())
                    .and_then(|raw| crate::api::checked_token_decimals(raw).ok());
                let symbol = pair[1]
                    .as_ref()
                    .ok()
                    .and_then(|value| value.as_str())
                    .and_then(decode_abi_string_or_bytes32)
                    .unwrap_or_default();
                answers.push(decimals.map(|decimals| Erc20Metadata { symbol, decimals }));
            }
        }
        Ok(answers)
    }

    /// The ENS primary name `address` claims, shown only when that name
    /// resolves back to `address`: the reverse record alone is anyone's to
    /// set. Read from the registry on Ethereum, through this client's nodes.
    /// `None` where there is no name, it does not resolve back, or it is not
    /// already a normalized ASCII name.
    pub async fn fetch_ens_primary_name(&self, address: &str) -> Result<Option<String>, ApiError> {
        let address = address.trim_start_matches("0x").to_ascii_lowercase();
        let reverse = ens_namehash(&format!("{address}.addr.reverse"));
        let Some(resolver) = self.ens_resolver(&reverse).await? else {
            return Ok(None);
        };
        let name = self
            .call(
                "eth_call",
                json!([{"to": resolver, "data": format!("0x{}{}", hex::encode(SEL_ENS_NAME), hex::encode(reverse))}, "latest"]),
            )
            .await?;
        let Some(name) = name.as_str().and_then(decode_abi_string_or_bytes32) else {
            return Ok(None);
        };
        if !name.contains('.') || ens_normalized(&name).as_deref() != Some(name.as_str()) {
            return Ok(None);
        }
        let resolved = self.ens_address(&ens_namehash(&name)).await?;
        Ok((resolved == Some(format!("0x{address}"))).then_some(name))
    }

    /// The address the resolver of `node` names, lowercase: `None` where the
    /// registry names no resolver, or the resolver answers nothing or the
    /// zero address. An answer that is not one address word is refused.
    async fn ens_address(&self, node: &[u8; 32]) -> Result<Option<String>, ApiError> {
        let Some(resolver) = self.ens_resolver(node).await? else {
            return Ok(None);
        };
        let answer = self
            .call(
                "eth_call",
                json!([{"to": resolver, "data": format!("0x{}{}", hex::encode(SEL_ENS_ADDR), hex::encode(node))}, "latest"]),
            )
            .await?;
        let word = decode_hex(answer.as_str().or_decode("addr: expected hex")?)?;
        if word.is_empty() {
            return Ok(None);
        }
        if word.len() != 32 || word[..12].iter().any(|b| *b != 0) {
            return Err(ApiError::decode("ENS resolver answered no address"));
        }
        if word[12..].iter().all(|b| *b == 0) {
            return Ok(None);
        }
        Ok(Some(format!("0x{}", hex::encode(&word[12..]))))
    }

    /// The resolver the ENS registry names for `node`, or `None` for none.
    async fn ens_resolver(&self, node: &[u8; 32]) -> Result<Option<String>, ApiError> {
        let answer = self
            .call(
                "eth_call",
                json!([{"to": ENS_REGISTRY, "data": format!("0x{}{}", hex::encode(SEL_ENS_RESOLVER), hex::encode(node))}, "latest"]),
            )
            .await?;
        let bytes = decode_hex(answer.as_str().or_decode("resolver: expected hex")?)?;
        if bytes.len() != 32 || bytes[12..].iter().all(|b| *b == 0) {
            return Ok(None);
        }
        Ok(Some(format!("0x{}", hex::encode(&bytes[12..]))))
    }
}

/// `name` as ENSIP-15 normalizes it, where that leaves it ASCII: capitals
/// lowered, and every label lowercase letters, digits, hyphens and `$`
/// after any leading underscores, with no `--` as its third and fourth
/// characters (a label extension such as `xn--`). `None` for anything else,
/// which includes every name normalization would map to or keep in another
/// script, emoji and the apostrophe (mapped to U+2019) among them: Spectra
/// carries no ENSIP-15 tables and does not guess.
pub(crate) fn ens_normalized(name: &str) -> Option<String> {
    let name = name.to_ascii_lowercase();
    let normalized = name.is_ascii()
        && name.split('.').all(|label| {
            !label.is_empty()
                && label
                    .trim_start_matches('_')
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'$')
                && label.get(2..4) != Some("--")
        });
    normalized.then_some(name)
}

/// EIP-137's namehash: from the root, each label's hash folded in, last
/// label first.
pub(crate) fn ens_namehash(name: &str) -> [u8; 32] {
    use sha3::{Digest, Keccak256};
    name.rsplit('.')
        .filter(|label| !label.is_empty())
        .fold([0u8; 32], |node, label| {
            let mut hasher = Keccak256::new();
            hasher.update(node);
            hasher.update(Keccak256::digest(label.as_bytes()));
            hasher.finalize().into()
        })
}

/// Encode a `balanceOf(address)` call.
pub fn encode_erc20_balance_of(holder: &str) -> Result<Vec<u8>, ApiError> {
    let holder_bytes = decode_hex(holder)?;
    if holder_bytes.len() != 20 {
        return Err(ApiError::InvalidInput(format!(
            "invalid EVM holder length: {}",
            holder_bytes.len()
        )));
    }
    let mut out = Vec::with_capacity(4 + 32);
    out.extend_from_slice(&SEL_BALANCE_OF);
    out.extend_from_slice(&[0u8; 12]); // left-pad 20-byte address to 32 bytes
    out.extend_from_slice(&holder_bytes);
    Ok(out)
}

/// Decode an ABI-encoded `string` return value, or fall back to a
/// `bytes32`-style null-terminated ASCII name (MKR, DAI-era tokens).
pub fn decode_abi_string_or_bytes32(hex_str: &str) -> Option<String> {
    let stripped = hex_str.strip_prefix("0x").unwrap_or(hex_str);
    let bytes = hex::decode(stripped).ok()?;
    if bytes.is_empty() {
        return None;
    }

    // ABI `string` layout: offset (32) | length (32) | data
    if bytes.len() >= 64 {
        let offset = u64::from_be_bytes(bytes[24..32].try_into().ok()?) as usize;
        if offset == 32 && bytes.len() >= offset + 32 {
            let len_start = offset;
            let len_end = offset + 32;
            let len = u64::from_be_bytes(bytes[len_start + 24..len_end].try_into().ok()?) as usize;
            let data_start = len_end;
            let data_end = data_start.checked_add(len)?;
            if bytes.len() >= data_end {
                let slice = &bytes[data_start..data_end];
                if let Ok(s) = std::str::from_utf8(slice) {
                    let trimmed = s.trim_end_matches(char::from(0));
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
    }

    // Fallback: treat as bytes32, trim trailing null bytes.
    let trimmed: Vec<u8> = bytes
        .iter()
        .take(32)
        .copied()
        .take_while(|&b| b != 0)
        .collect();
    let s = String::from_utf8(trimmed).ok()?;
    if s.is_empty() { None } else { Some(s) }
}

impl EvmClient {
    /// Broadcast a pre-signed raw transaction hex (0x-prefixed).
    pub async fn broadcast_raw(&self, hex_tx: &str) -> Result<String, ApiError> {
        let result = self.call("eth_sendRawTransaction", json!([hex_tx])).await?;
        let txid = result
            .as_str()
            .or_decode("eth_sendRawTransaction: expected string")?
            .to_string();
        Ok(txid)
    }
}

#[cfg(test)]
mod fee_history_tests {
    use super::*;

    /// The reward array is per block, and each block's entry is one sample per
    /// requested percentile. The tip is the median of the blocks' 25th
    /// percentiles, the lower middle one of four, so one block whose few
    /// transactions tipped high does not set it; the base fee is the next
    /// block's, the last entry. (The newest block's sample alone was the tip.)
    #[test]
    fn the_tip_is_the_median_of_the_blocks_lowest_percentile() {
        let history = |rewards: [&str; 4]| {
            json!({
                "baseFeePerGas": ["0x1", "0x2", "0x3", "0x4", "0x77359400"],
                "reward": rewards.map(|tip| [tip, "0xffffffffff"]),
            })
        };
        let fees = parse_fee_history(&history(["0x5", "0x7", "0x6", "0xe8d4a51000"]), 0).unwrap();
        assert_eq!(
            fees,
            SuggestedFees {
                base_fee_wei: 0x7735_9400,
                priority_fee_wei: 6
            }
        );
        // Two high blocks of four still do not; the median is the lower of
        // the middle two.
        let fees =
            parse_fee_history(&history(["0xe8d4a51000", "0x5", "0xe8d4a51000", "0x7"]), 0).unwrap();
        assert_eq!(fees.priority_fee_wei, 7);
        // A node that serves fewer blocks is read the same way.
        let fees = parse_fee_history(
            &json!({"baseFeePerGas": ["0x1", "0x2", "0x3"], "reward": [["0x9"], ["0x4"]]}),
            0,
        )
        .unwrap();
        assert_eq!(fees.priority_fee_wei, 4);
    }

    /// A block nobody transacted in reports no sample, and the honest
    /// reward for it is zero — `max_fee` still covers the base fee, so the
    /// transaction lands. Refusing this case left the send screen unable to
    /// quote a fee at all on a quiet L2 or testnet.
    #[test]
    fn an_empty_reward_sample_is_a_zero_priority_fee() {
        let fees = parse_fee_history(
            &json!({
                "baseFeePerGas": ["0x3b9aca00"],
                "reward": [[]],
            }),
            0,
        )
        .unwrap();
        assert_eq!(fees.priority_fee_wei, 0);
        assert_eq!(fees.base_fee_wei, 0x3b9a_ca00);
        let fees = parse_fee_history(
            &json!({"baseFeePerGas": ["0x1"], "reward": [[], ["0x5"], [], ["0x6"]]}),
            0,
        )
        .unwrap();
        assert_eq!(fees.priority_fee_wei, 0);
    }

    /// A network's tip floor lifts a zero or low median; one above the floor
    /// is kept.
    #[test]
    fn a_tip_below_the_networks_floor_is_raised_to_it() {
        let gwei = 1_000_000_000;
        for (sample, tip) in [("0x0", gwei), ("0x3b9aca01", gwei + 1)] {
            let fees = parse_fee_history(
                &json!({"baseFeePerGas": ["0x246139ca800"], "reward": [[sample]]}),
                gwei,
            )
            .unwrap();
            assert_eq!(fees.priority_fee_wei, tip);
            assert_eq!(fees.base_fee_wei, 2_500 * gwei);
        }
        assert_eq!(
            crate::registry::Chain::Chiliz.evm_min_priority_fee_wei(),
            gwei
        );
        assert_eq!(
            crate::registry::Chain::ZeroG.evm_min_priority_fee_wei(),
            4 * gwei
        );
        assert_eq!(
            crate::registry::Chain::Ethereum.evm_min_priority_fee_wei(),
            0
        );
    }

    /// The block count goes out as a hex quantity, which every node reads;
    /// XDC and Somnia refuse a JSON number.
    #[tokio::test]
    async fn the_fee_history_block_count_is_a_hex_quantity() {
        use wiremock::{Mock, MockServer, ResponseTemplate, matchers::body_partial_json};
        let server = MockServer::start().await;
        Mock::given(body_partial_json(json!({
            "method": "eth_feeHistory", "params": ["0x4", "latest", [25, 75]]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "jsonrpc": "2.0", "id": 1,
            "result": {"baseFeePerGas": ["0x2e90edd00"], "reward": [["0x0"]]}
        })))
        .expect(1)
        .mount(&server)
        .await;
        let fees = EvmClient::new(std::sync::Arc::new(vec![server.uri()]), 50)
            .fetch_fee_estimate()
            .await
            .unwrap();
        assert_eq!(fees.max_fee_per_gas_wei, 2 * 12_500_000_000);
    }

    /// A legacy-only network is priced at `eth_gasPrice` alone, the same in
    /// both fields; a zero price is refused rather than signed.
    #[tokio::test]
    async fn a_legacy_network_is_priced_at_its_gas_price() {
        use wiremock::{Mock, MockServer, ResponseTemplate, matchers::body_partial_json};
        for (price, expected) in [("0x5b8d80", Some(6_000_000)), ("0x0", None)] {
            let server = MockServer::start().await;
            Mock::given(body_partial_json(json!({"method": "eth_gasPrice"})))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "jsonrpc": "2.0", "id": 1, "result": price
                })))
                .expect(1)
                .mount(&server)
                .await;
            let fees = EvmClient::new(std::sync::Arc::new(vec![server.uri()]), 4200)
                .fetch_fee_estimate()
                .await;
            match expected {
                Some(wei) => {
                    let fees = fees.unwrap();
                    assert_eq!(
                        (fees.max_fee_per_gas_wei, fees.priority_fee_wei),
                        (wei, wei)
                    );
                }
                None => assert!(fees.is_err()),
            }
        }
    }

    /// A node answering `method` with `result` once.
    async fn fee_node(method: &str, result: Value) -> wiremock::MockServer {
        use wiremock::{Mock, MockServer, ResponseTemplate, matchers::body_partial_json};
        let server = MockServer::start().await;
        Mock::given(body_partial_json(json!({"method": method})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "jsonrpc": "2.0", "id": 1, "result": result
            })))
            .expect(1)
            .mount(&server)
            .await;
        server
    }

    async fn suggested(chain_id: u64, method: &str, result: Value) -> Result<u128, ApiError> {
        let server = fee_node(method, result).await;
        EvmClient::new(std::sync::Arc::new(vec![server.uri()]), chain_id)
            .fetch_fee_estimate()
            .await
            .map(|fees| fees.priority_fee_wei)
    }

    /// A tip the fee history suggests above the network's ceiling is
    /// refused, not priced; one at it is kept, and each network is held to
    /// its own ceiling. (Any tip a server gave was priced.)
    #[tokio::test]
    async fn a_suggested_tip_above_the_networks_ceiling_is_refused() {
        let gwei: u128 = 1_000_000_000;
        let history = |tip: u128| json!({"baseFeePerGas": ["0x3b9aca00"], "reward": [[format!("0x{tip:x}")]]});
        assert_eq!(
            suggested(1, "eth_feeHistory", history(500 * gwei))
                .await
                .unwrap(),
            500 * gwei
        );
        match suggested(1, "eth_feeHistory", history(500 * gwei + 1)).await {
            Err(ApiError::Rejected(message)) => assert_eq!(
                message,
                "Ethereum asks a priority fee of 500.000000001 gwei a gas, above the 500 gwei Spectra tips at most"
            ),
            other => panic!("{other:?}"),
        }
        // Ten times the 2,503 gwei Chiliz's median tip reached, rounded up.
        assert_eq!(
            suggested(88888, "eth_feeHistory", history(50_000 * gwei))
                .await
                .unwrap(),
            50_000 * gwei
        );
        assert!(matches!(
            suggested(88888, "eth_feeHistory", history(50_000 * gwei + 1)).await,
            Err(ApiError::Rejected(_))
        ));
    }

    /// The fees one fee history prices on the network `chain_id` names.
    async fn priced(chain_id: u64, history: Value) -> Result<EvmFeeEstimate, ApiError> {
        let server = fee_node("eth_feeHistory", history).await;
        EvmClient::new(std::sync::Arc::new(vec![server.uri()]), chain_id)
            .fetch_fee_estimate()
            .await
    }

    /// A base fee the fee history reports above the network's base-fee
    /// ceiling is refused rather than doubled into the max fee; one at it is
    /// priced, and each network is held to its own. (Any base fee a server
    /// gave was priced.)
    #[tokio::test]
    async fn a_reported_base_fee_above_the_networks_ceiling_is_refused() {
        let gwei: u128 = 1_000_000_000;
        let history =
            |base: u128| json!({"baseFeePerGas": [format!("0x{base:x}")], "reward": [["0x1"]]});
        // Ten times the 8,629 gwei Ethereum's base fee reached, rounded up.
        let fees = priced(1, history(100_000 * gwei)).await.unwrap();
        assert_eq!(fees.max_fee_per_gas_wei, 200_000 * gwei + 1);
        match priced(1, history(100_000 * gwei + 1)).await {
            Err(ApiError::Rejected(message)) => assert_eq!(
                message,
                "Ethereum asks a base fee of 100000.000000001 gwei a gas, above the 100000 gwei Spectra pays at most"
            ),
            other => panic!("{other:?}"),
        }
        // Arbitrum One is held to the default.
        assert!(priced(42161, history(500 * gwei)).await.is_ok());
        match priced(42161, history(500 * gwei + 1)).await {
            Err(ApiError::Rejected(message)) => assert_eq!(
                message,
                "Arbitrum One asks a base fee of 500.000000001 gwei a gas, above the 500 gwei Spectra pays at most"
            ),
            other => panic!("{other:?}"),
        }
        // u128's largest base fee was doubled only to fail as an overflow.
        assert!(matches!(
            priced(42161, history(u128::MAX)).await,
            Err(ApiError::Rejected(_))
        ));
    }

    /// A legacy network's gas price is held to the same ceiling.
    #[tokio::test]
    async fn a_suggested_gas_price_above_the_networks_ceiling_is_refused() {
        let gwei: u128 = 1_000_000_000;
        let price = |wei: u128| json!(format!("0x{wei:x}"));
        assert_eq!(
            suggested(4200, "eth_gasPrice", price(500 * gwei))
                .await
                .unwrap(),
            500 * gwei
        );
        match suggested(4200, "eth_gasPrice", price(500 * gwei + 1)).await {
            Err(ApiError::Rejected(message)) => assert_eq!(
                message,
                "Merlin Chain asks a gas price of 500.000000001 gwei, above the 500 gwei Spectra pays at most"
            ),
            other => panic!("{other:?}"),
        }
        // Ten times the 260 gwei Kava EVM's blocks paid.
        assert_eq!(
            suggested(2222, "eth_gasPrice", price(2_600 * gwei))
                .await
                .unwrap(),
            2_600 * gwei
        );
        assert!(matches!(
            suggested(2222, "eth_gasPrice", price(5_000 * gwei + 1)).await,
            Err(ApiError::Rejected(_))
        ));
    }

    /// No `reward` array at all is a node that did not answer what was asked —
    /// the request always names percentiles — so there is nothing to infer.
    #[test]
    fn a_missing_reward_array_is_refused() {
        for body in [
            json!({"baseFeePerGas": ["0x3b9aca00"]}),
            json!({"baseFeePerGas": ["0x3b9aca00"], "reward": []}),
            json!({"baseFeePerGas": ["0x3b9aca00"], "reward": Value::Null}),
            json!({"baseFeePerGas": ["0x3b9aca00"], "reward": ["0x1"]}),
        ] {
            assert!(parse_fee_history(&body, 0).is_err(), "{body}");
        }
    }

    /// A malformed response is still a refusal — the base fee is the estimate
    /// and there is nothing to fall back to.
    #[test]
    fn a_malformed_response_is_refused() {
        for body in [
            json!({}),
            json!({"baseFeePerGas": []}),
            json!({"baseFeePerGas": ["zz"]}),
            json!({"baseFeePerGas": [1]}),
            json!({"baseFeePerGas": ["0x1"], "reward": [["zz"]]}),
            json!({"baseFeePerGas": ["0x1"], "reward": [[7]]}),
            json!({"baseFeePerGas": ["0x1"], "reward": [["0x1"], "nope"]}),
        ] {
            assert!(parse_fee_history(&body, 0).is_err(), "{body}");
        }
    }
}

#[cfg(test)]
mod abi_word_tests {
    use super::abi_u128;

    #[test]
    fn abi_integers_never_truncate_or_accept_malformed_words() {
        assert_eq!(abi_u128(&format!("{:064x}", u128::MAX)).unwrap(), u128::MAX);
        assert_eq!(abi_u128(&format!("0x{}", "0".repeat(64))).unwrap(), 0);
        for bad in [
            "01".into(),
            "0x1".into(),
            "0".repeat(63),
            "0".repeat(65),
            format!("1{}", "0".repeat(63)),
            format!("{}z", "0".repeat(63)),
            format!("{}é", "0".repeat(62)),
        ] {
            assert!(abi_u128(&bad).is_err(), "{bad}");
        }
    }
}

#[cfg(test)]
mod batch_limit_tests {
    use super::*;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate};

    /// A node behind proxyd, as Optimism's was on 2026-11-26: a batch of more
    /// than ten calls is refused whole; within that, `balanceOf` answers 5 and
    /// `decimals` 6 for every contract, and nothing claims ERC-165.
    async fn proxyd_node() -> MockServer {
        let server = MockServer::start().await;
        Mock::given(wiremock::matchers::method("POST"))
            .respond_with(|request: &Request| {
                let calls: Vec<Value> = serde_json::from_slice(&request.body).unwrap();
                if calls.len() > 10 {
                    return ResponseTemplate::new(413).set_body_json(json!({
                        "jsonrpc": "2.0", "id": null,
                        "error": {"code": -32014, "message": "To send batches over 10 items, consider using a dedicated API provider"},
                    }));
                }
                let answers: Vec<Value> = calls
                    .iter()
                    .map(|call| {
                        let data = call["params"][0]["data"].as_str().unwrap();
                        let word = if data.starts_with(&format!("0x{}", hex::encode(SEL_DECIMALS))) {
                            6
                        } else if data.starts_with("0x01ffc9a7") {
                            0
                        } else {
                            5
                        };
                        json!({"jsonrpc": "2.0", "id": call["id"], "result": format!("0x{word:064x}")})
                    })
                    .collect();
                ResponseTemplate::new(200).set_body_json(answers)
            })
            .mount(&server)
            .await;
        server
    }

    /// Twelve tokens' balances, their ERC-165 checks and their metadata are
    /// all read through a node that refuses batches of more than ten calls.
    #[tokio::test]
    async fn token_reads_fit_a_ten_call_batch_limit() {
        let server = proxyd_node().await;
        let client = EvmClient::new(std::sync::Arc::new(vec![server.uri()]), 10);
        let contracts: Vec<String> = (1..=12).map(|n| format!("0x{n:040x}")).collect();
        let balances = client
            .fetch_erc20_balances(&format!("0x{}", "11".repeat(20)), &contracts)
            .await;
        assert!(
            balances.iter().all(|read| matches!(read, Ok((5, 6)))),
            "{balances:?}"
        );
        let metadata = client.fetch_erc20_metadata_many(&contracts).await.unwrap();
        assert!(
            metadata
                .iter()
                .all(|m| m.as_ref().is_some_and(|m| m.decimals == 6))
        );
        assert!(
            server
                .received_requests()
                .await
                .unwrap()
                .iter()
                .all(|r| serde_json::from_slice::<Vec<Value>>(&r.body).unwrap().len() <= 10)
        );
    }
}

#[cfg(test)]
mod ens_tests {
    use super::*;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate};

    /// ENSIP-15 and EIP-137 as viem and ethers.js apply them
    /// (`ens-names.json`): a name is resolved only as they normalize it and
    /// under their namehash; every ASCII name they leave ASCII is resolved,
    /// and every other name is refused.
    #[test]
    fn names_normalize_and_hash_as_independent_sdks_do() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/ens-names.json")).unwrap();
        let mut accepted = 0;
        for vector in fixture["names"].as_array().unwrap() {
            let input = vector["input"].as_str().unwrap();
            let expected = vector["normalized"].as_str();
            match ens_normalized(input) {
                Some(ours) => {
                    assert_eq!(Some(ours.as_str()), expected, "{input:?}");
                    assert_eq!(
                        format!("0x{}", hex::encode(ens_namehash(&ours))),
                        vector["namehash"].as_str().unwrap(),
                        "{input:?}"
                    );
                    accepted += 1;
                }
                None => assert!(
                    expected
                        .is_none_or(|expected| !expected.is_ascii()
                            || expected != input.to_ascii_lowercase()),
                    "{input:?} is ENSIP-15's {expected:?}"
                ),
            }
        }
        assert!(accepted > 100, "{accepted}");
    }

    const NODE_ADDRESS: &str = "d8da6bf26964af9d7eed9e03e53415d37aa96045";
    const RESOLVER: &str = "231b0ee14048e9dccd1d247744d114a4eb5e8e63";

    /// A node on which the registry names `resolver` for every name and the
    /// resolver answers `addr` with `answer`, an `eth_call` result or a
    /// JSON-RPC error.
    async fn node(resolver: &'static str, answer: Value) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(wiremock::matchers::method("POST"))
            .respond_with(move |request: &Request| {
                let call: Value = serde_json::from_slice(&request.body).unwrap();
                let to = call["params"][0]["to"]
                    .as_str()
                    .unwrap()
                    .to_ascii_lowercase();
                let data = call["params"][0]["data"].as_str().unwrap();
                let node = &data[10..];
                assert_eq!(node, hex::encode(ens_namehash("vitalik.eth")));
                let body = if to == ENS_REGISTRY {
                    assert!(data.starts_with(&format!("0x{}", hex::encode(SEL_ENS_RESOLVER))));
                    json!({"jsonrpc": "2.0", "id": call["id"],
                        "result": format!("0x{resolver:0>64}")})
                } else {
                    assert_eq!(to, format!("0x{RESOLVER}"));
                    assert!(data.starts_with(&format!("0x{}", hex::encode(SEL_ENS_ADDR))));
                    let mut body = json!({"jsonrpc": "2.0", "id": call["id"]});
                    match &answer {
                        Value::String(_) => body["result"] = answer.clone(),
                        error => body["error"] = error.clone(),
                    }
                    body
                };
                ResponseTemplate::new(200).set_body_json(body)
            })
            .mount(&server)
            .await;
        server
    }

    /// A name resolves through the registry's resolver for it and that
    /// resolver's `addr`: no resolver or no address is no answer, and a
    /// resolver that answers off-chain, or with anything but an address
    /// word, fails rather than resolves.
    #[tokio::test]
    async fn a_name_resolves_through_the_registry_and_its_own_resolver() {
        let word = format!("0x{NODE_ADDRESS:0>64}");
        for (resolver, answer, expected) in [
            (RESOLVER, json!(word), Ok(Some(format!("0x{NODE_ADDRESS}")))),
            ("", json!(word), Ok(None)),
            (RESOLVER, json!(format!("0x{}", "0".repeat(64))), Ok(None)),
            (RESOLVER, json!("0x"), Ok(None)),
            (RESOLVER, json!(format!("0x{}", "ff".repeat(32))), Err(())),
            (RESOLVER, json!("0x1234"), Err(())),
            // EIP-3668's OffchainLookup revert.
            (
                RESOLVER,
                json!({"code": 3, "message": "execution reverted", "data": "0x556f1830"}),
                Err(()),
            ),
        ] {
            let server = node(resolver, answer.clone()).await;
            let client = EvmClient::new(std::sync::Arc::new(vec![server.uri()]), 1);
            let resolved = client.resolve_ens("  Vitalik.ETH ").await.map_err(|_| ());
            assert_eq!(resolved, expected, "{resolver:?} {answer}");
        }
    }

    /// A name ENSIP-15 would map into another form, or that it refuses, is
    /// refused before any node is asked.
    #[tokio::test]
    async fn a_name_outside_the_ascii_form_is_refused_unasked() {
        let server = node(RESOLVER, json!("0x")).await;
        let client = EvmClient::new(std::sync::Arc::new(vec![server.uri()]), 1);
        for name in [
            "caf\u{e9}.eth",
            "\u{1f98a}.eth",
            "a'b.eth",
            "a_b.eth",
            "xn--ls8h.eth",
            "a..eth",
        ] {
            assert!(client.resolve_ens(name).await.is_err(), "{name}");
        }
        assert!(server.received_requests().await.unwrap().is_empty());
    }
}

#[cfg(test)]
mod rollup_fee_tests {
    use super::*;
    use crate::registry::Chain;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

    /// A node whose oracle answers `answer(oracle, selector, data)`; every
    /// call is recorded.
    async fn oracle_node(
        answer: impl Fn(&str, &str, &str) -> u128 + Send + Sync + 'static,
    ) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(move |request: &Request| {
                let call: Value = request.body_json().unwrap();
                assert_eq!(call["method"], "eth_call");
                let to = call["params"][0]["to"].as_str().unwrap().to_lowercase();
                let data = call["params"][0]["data"].as_str().unwrap();
                let fee = answer(&to, &data[2..10], &data[10..]);
                ResponseTemplate::new(200).set_body_json(
                    json!({"jsonrpc": "2.0", "id": call["id"], "result": format!("0x{fee:064x}")}),
                )
            })
            .mount(&server)
            .await;
        server
    }

    fn client(server: &MockServer, chain: Chain) -> EvmClient {
        EvmClient::new(
            std::sync::Arc::new(vec![server.uri()]),
            chain.evm_chain_id().unwrap(),
        )
    }

    /// Mantle charges Fjord's bound in MNT at the oracle's `tokenRatio`, and
    /// the operator fee on top. (Mantle had no rollup fee model, so a quote
    /// left out a charge larger than the execution gas.)
    #[tokio::test]
    async fn mantle_quotes_its_bound_at_the_token_ratio_and_the_operator_fee() {
        let server = oracle_node(|to, selector, argument| {
            assert_eq!(to, "0x420000000000000000000000000000000000000f");
            match selector {
                "f1c7a58b" => {
                    assert_eq!(u64::from_str_radix(argument, 16).unwrap(), 3);
                    1_000
                }
                "06f837d3" => 4_244,
                "275aedd2" => {
                    assert_eq!(u64::from_str_radix(argument, 16).unwrap(), 21_000);
                    77
                }
                other => panic!("unexpected selector {other}"),
            }
        })
        .await;
        let fee = client(&server, Chain::Mantle)
            .fetch_rollup_fee(&[2, 0xc0, 0x01], 21_000)
            .await
            .unwrap();
        assert_eq!(fee, 1_000 * 4_244 + 77);
    }

    /// Scroll's own oracle is asked `getL1Fee` about the payload padded by a
    /// signature's 68 bytes, the most a signed transaction adds. (Scroll had
    /// no rollup fee model, and its L1 fee was thousands of times its
    /// execution gas.)
    #[tokio::test]
    async fn scroll_asks_its_oracle_about_a_signed_length() {
        let server = oracle_node(|to, selector, argument| {
            assert_eq!(to, "0x5300000000000000000000000000000000000002");
            assert_eq!(selector, "49948e0e");
            let length = u64::from_str_radix(&argument[64..128], 16).unwrap();
            assert_eq!(length, 3 + 68);
            assert!(argument[128..].starts_with(&format!("02c001{}", "ff".repeat(68))));
            5_000
        })
        .await;
        let fee = client(&server, Chain::Scroll)
            .fetch_rollup_fee(&[2, 0xc0, 0x01], 21_000)
            .await
            .unwrap();
        assert_eq!(fee, 5_000);
    }

    /// A Scroll receipt's cost is its execution and its `l1Fee`, with no
    /// operator fee to ask an oracle for.
    #[tokio::test]
    async fn a_scroll_receipt_costs_its_l1_fee_and_no_operator_fee() {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(|request: &Request| {
                let call: Value = request.body_json().unwrap();
                assert_eq!(call["method"], "eth_getTransactionReceipt");
                ResponseTemplate::new(200).set_body_json(json!({"jsonrpc": "2.0", "id": call["id"],
                    "result": {"blockNumber": "0x7", "status": "0x1", "gasUsed": "0x5208",
                        "effectiveGasPrice": "0x2", "l1Fee": "0x64"}}))
            })
            .mount(&server)
            .await;
        let receipt = client(&server, Chain::Scroll)
            .fetch_receipt("0x11")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(receipt.l1_fee_wei.as_deref(), Some("100"));
        assert_eq!(receipt.operator_fee_wei.as_deref(), Some("0"));
    }
}
