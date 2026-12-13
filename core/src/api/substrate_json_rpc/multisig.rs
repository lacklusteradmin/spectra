//! A multisig account's state on one verified node, pinned to one block:
//! the runtime's Multisig pallet, the operation in flight on a call hash, and
//! the account's balance; the weight a call dispatches with, which the
//! approval that executes it caps; and, from a finalized block's events,
//! what that approval came to.
use super::*;

/// The runtime's Multisig pallet: where its calls sit, and what an
/// operation's first approval reserves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultisigPallet {
    pub index: u8,
    pub as_multi: u8,
    pub approve_as_multi: u8,
    pub deposit_base: u128,
    pub deposit_factor: u128,
    pub max_signatories: u32,
}

impl MultisigPallet {
    /// What the first approval of an operation reserves from its signer:
    /// `DepositBase + DepositFactor × threshold`.
    pub fn deposit(&self, threshold: u16) -> Option<u128> {
        self.deposit_factor
            .checked_mul(u128::from(threshold))?
            .checked_add(self.deposit_base)
    }
}

/// An operation in flight: where its first approval landed, who reserved
/// its deposit, and the signatories who approved it, sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingMultisig {
    pub height: u32,
    pub index: u32,
    pub deposit: u128,
    pub depositor: [u8; 32],
    pub approvals: Vec<[u8; 32]>,
}

pub struct MultisigSnapshot {
    pub context: PolkadotContext,
    pub pallet: MultisigPallet,
    pub pending: Option<PendingMultisig>,
    pub balance: SubstrateBalance,
}

/// What an approval that was to execute an operation came to, as its
/// block's events tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalOutcome {
    /// The approval failed: nothing it did stands.
    Failed,
    /// It was recorded, and executed nothing.
    Approved,
    /// The operation ended and its call was dispatched: `true` if the call
    /// succeeded (`MultisigExecuted.result` is `Ok`).
    Executed(bool),
}

impl SubstrateClient {
    /// `account`'s operation on `call_hash` and its balance, at the block
    /// the runtime contract was read at.
    pub async fn multisig_snapshot(
        &self,
        chain: Chain,
        account: &[u8; 32],
        call_hash: &[u8; 32],
    ) -> Result<MultisigSnapshot, ApiError> {
        let (context, metadata) = self.pinned_runtime(chain).await?;
        let pallet = metadata.multisig_pallet(chain)?;
        let stored = self
            .rpc_call(
                "state_getStorage",
                json!([
                    metadata.multisigs_key(account, call_hash)?,
                    context.block_hash
                ]),
            )
            .await?;
        let pending = match stored {
            Value::Null => None,
            Value::String(hex) => Some(metadata::decode_pending(
                &decode_hex(&hex)?,
                chain
                    .substrate_balance_bytes()
                    .or_decode("Unsupported Substrate balance layout")?,
            )?),
            _ => {
                return Err(ApiError::Decode(
                    "Invalid Multisig.Multisigs storage".into(),
                ));
            }
        };
        let balance = self
            .fetch_balance_at(chain, account, &context.block_hash)
            .await?;
        Ok(MultisigSnapshot {
            context,
            pallet,
            pending,
            balance,
        })
    }

    /// The weight `extrinsic`'s call dispatches with, as
    /// `payment_queryInfo` reports it: `ref_time` and `proof_size`.
    pub async fn query_weight(
        &self,
        extrinsic: &[u8],
        block_hash: &str,
    ) -> Result<(u64, u64), ApiError> {
        let value = self
            .rpc_call(
                "payment_queryInfo",
                json!([format!("0x{}", hex::encode(extrinsic)), block_hash]),
            )
            .await?;
        let part = |camel: &str, snake: &str| {
            let field = &value["weight"][camel];
            let field = if field.is_null() {
                &value["weight"][snake]
            } else {
                field
            };
            field
                .as_u64()
                .or_else(|| field.as_str().and_then(|text| text.parse().ok()))
                .or_decode("Missing Substrate call weight")
        };
        Ok((
            part("refTime", "ref_time")?,
            part("proofSize", "proof_size")?,
        ))
    }

    /// What became of `extrinsic` (its hash), an approval by `approving` of
    /// `account`'s operation on `call_hash`: looked for in the finalized
    /// blocks after `after`, at most `limit` of them, and read from its
    /// block's `System.Events` under the runtime that executed the block.
    /// `None` while no block scanned holds it; the second value is the last
    /// block scanned, safe to resume after.
    #[allow(clippy::too_many_arguments)]
    pub async fn approval_outcome(
        &self,
        chain: Chain,
        extrinsic: &str,
        account: &[u8; 32],
        call_hash: &[u8; 32],
        approving: &[u8; 32],
        after: u64,
        limit: u64,
    ) -> Result<(Option<ApprovalOutcome>, u64), ApiError> {
        self.verify_substrate_genesis(chain).await?;
        let expected = decode_hash(&Value::String(extrinsic.to_string()))?;
        let (_, finalized) = self.finalized_head().await?;
        let end = finalized.min(after.saturating_add(limit));
        for number in after + 1..=end {
            let hash = decode_hash(&self.rpc_call("chain_getBlockHash", json!([number])).await?)?;
            let block = self.rpc_call("chain_getBlock", json!([hash])).await?;
            if parse_block_number(&block["block"]["header"]["number"])? != number {
                return Err(ApiError::Decode(
                    "Finalized block number does not match request".into(),
                ));
            }
            let mut found = None;
            for (index, held) in block["block"]["extrinsics"]
                .as_array()
                .or_decode("Missing finalized extrinsics")?
                .iter()
                .enumerate()
            {
                let bytes = decode_hex(held.as_str().or_decode("Invalid finalized extrinsic")?)?;
                if blake2_hash(&bytes) == expected {
                    found = Some(u32::try_from(index).map_err(ApiError::decode)?);
                    break;
                }
            }
            let Some(index) = found else {
                continue;
            };
            // The parent's runtime executed the block.
            let parent = decode_hash(&block["block"]["header"]["parentHash"])?;
            let metadata = self.metadata_at(&parent).await?;
            let events = self
                .rpc_call("state_getStorage", json!([SYSTEM_EVENTS_KEY, hash]))
                .await?;
            let outcome = metadata.approval_outcome(
                &decode_hex(
                    events
                        .as_str()
                        .or_decode("Missing finalized dispatch events")?,
                )?,
                index,
                account,
                call_hash,
                approving,
            )?;
            return Ok((Some(outcome), number));
        }
        Ok((None, end))
    }
}
