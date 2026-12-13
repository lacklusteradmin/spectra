//! A Substrate multisig account's sessions (`pallet-multisig`, on Polkadot
//! Asset Hub and Bittensor): a transfer the account makes once its
//! signatories approve it on chain. Approvals are transactions here, not
//! signatures gathered as data: each signatory signs as a wallet of its
//! own, which submits its approval and pays its fee, and the first reserves
//! the pallet's deposit until the operation ends; a session's review states
//! both for its next approval, and an approval that would cost more is
//! refused. The approval that meets the threshold carries the transfer, and
//! the runtime executes it, so a session has nothing left to submit; it is
//! sent once that approval's block shows the transfer succeeded. What
//! travels between signatories is the transfer's call; who approved it is
//! read from the network before every approval.
use super::*;
use super::{
    MultisigAccount, MultisigOutput, MultisigPermission, MultisigScheme, MultisigSigner,
    MultisigSpend, SessionBody, SessionReview, StoredSession,
};
use crate::api::substrate_json_rpc::PolkadotContext;
use crate::api::substrate_json_rpc::multisig::{
    ApprovalOutcome, MultisigSnapshot, PendingMultisig,
};
use crate::derivation::substrate_multisig::SubstrateMultisig;
use crate::send::polkadot::PreparedPolkadotTransaction;
use crate::send::substrate_multisig::{self as substrate, MultisigTransfer, Timepoint};
use crate::store::state::WalletState;

/// How many finalized blocks one look for an executing approval reads.
const OUTCOME_BLOCKS: u64 = 64;

/// A session's content: the transfer, what the network last showed of its
/// approvals, and what the next one costs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SubstrateSession {
    /// The transfer the account makes, hex, as its runtime encodes it.
    pub call: String,
    /// The runtime's `Balances` pallet and `transfer_keep_alive` indices the
    /// call was encoded under.
    pub indices: (u8, u8),
    /// The operation's timepoint, once its first approval is on chain.
    pub timepoint: Option<Timepoint>,
    /// The signatories whose approvals are on chain, or were submitted from
    /// this device since it last looked; addresses.
    pub approvals: Vec<String>,
    /// What the next approval costs the signatory that submits it, as last
    /// quoted; nothing once the approval that executes is out.
    pub cost: ApprovalCost,
    /// The approval that executes the transfer, once submitted, until its
    /// block shows what came of it.
    pub execution: Option<Execution>,
}

/// What an approval costs its signatory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ApprovalCost {
    /// Its fee, quoted at the largest nonce so that no signatory's is higher.
    #[serde(with = "crate::amount::units_u128")]
    pub fee: u128,
    /// What it reserves until the operation ends: the pallet's deposit, on
    /// the first approval only.
    #[serde(with = "crate::amount::units_u128")]
    pub deposit: u128,
}

/// The approval that executes the transfer, submitted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Execution {
    /// Its extrinsic hash.
    pub extrinsic: String,
    /// The signatory that submitted it, an address.
    pub signatory: String,
    /// The last finalized block read without finding it.
    pub through: u64,
}

fn policy(wallet: &WalletState) -> Result<SubstrateMultisig, SpectraBridgeError> {
    Ok(SubstrateMultisig::parse(
        wallet.chain_id,
        wallet.multisig_policy.as_deref().ok_or_else(|| {
            SpectraBridgeError::invalid("This wallet is not a Substrate multisig account.")
        })?,
    )?)
}

fn members(policy: &SubstrateMultisig, approvals: &[String]) -> Vec<MultisigSigner> {
    policy
        .signatories
        .iter()
        .map(|key| {
            let address = policy.address_of(key);
            MultisigSigner {
                signed: approvals.contains(&address),
                signer: address,
                weight: 1,
                wallet_id: None,
            }
        })
        .collect()
}

fn decode_call(text: &str) -> Result<Vec<u8>, SpectraBridgeError> {
    hex::decode(text.trim().trim_start_matches("0x"))
        .map_err(|_| SpectraBridgeError::invalid("Not a Substrate call."))
}

/// The session's policy, call and transfer.
fn read(
    wallet: &WalletState,
    session: &SubstrateSession,
) -> Result<(SubstrateMultisig, Vec<u8>, MultisigTransfer), SpectraBridgeError> {
    let policy = policy(wallet)?;
    let call = decode_call(&session.call)?;
    let transfer = substrate::decode_transfer(&call, session.indices)?;
    Ok((policy, call, transfer))
}

/// The approvals `pending` holds, as addresses.
fn approvals_of(policy: &SubstrateMultisig, pending: &PendingMultisig) -> Vec<String> {
    pending
        .approvals
        .iter()
        .map(|key| policy.address_of(key))
        .collect()
}

/// What a signature is given for: the transfer's call, and what the next
/// approval costs.
fn digest(hash: &[u8; 32], cost: &ApprovalCost) -> String {
    hex::encode(crate::derivation::primitives::blake2b::<32>(&[
        hash.as_slice(),
        &cost.fee.to_le_bytes(),
        &cost.deposit.to_le_bytes(),
    ]))
}

pub(super) fn review(
    wallet: &WalletState,
    session: &SubstrateSession,
) -> Result<SessionReview, SpectraBridgeError> {
    let (policy, call, transfer) = read(wallet, session)?;
    let hash = substrate::call_hash(&call);
    let signers = members(&policy, &session.approvals);
    let approved = signers.iter().filter(|signer| signer.signed).count() as u64;
    Ok(SessionReview {
        transaction_id: format!("0x{}", hex::encode(hash)),
        digest: digest(&hash, &session.cost),
        threshold: u64::from(policy.threshold),
        signers,
        inputs: Vec::new(),
        outputs: vec![MultisigOutput {
            address: policy.address_of(&transfer.recipient),
            value: transfer.amount.to_string(),
            is_change: false,
            data: None,
            asset: None,
            memo: None,
        }],
        // The next approval's own, paid by its signatory.
        fee: session.cost.fee.to_string(),
        sequence: session
            .timepoint
            .map(|(height, index)| format!("{height}-{index}")),
        expires_at: None,
        expires_at_height: None,
        complete: approved >= u64::from(policy.threshold),
        data: format!("0x{}", hex::encode(&call)),
    })
}

/// What the next approval reserves from its signatory until the operation
/// ends, where it reserves anything.
pub(super) fn deposit(session: &SubstrateSession) -> Option<String> {
    (session.cost.deposit > 0).then(|| session.cost.deposit.to_string())
}

pub(super) fn account(wallet: &WalletState) -> Result<MultisigAccount, SpectraBridgeError> {
    let policy = policy(wallet)?;
    Ok(MultisigAccount {
        wallet_id: wallet.id.clone(),
        chain: wallet.chain_id,
        scheme: MultisigScheme::SubstrateMultisig,
        address: policy.address(),
        permissions: vec![MultisigPermission {
            name: "multisig".into(),
            threshold: u64::from(policy.threshold),
            signers: members(&policy, &[]),
            covers: Vec::new(),
        }],
        warnings: Vec::new(),
        submission: MultisigScheme::SubstrateMultisig.submission(),
        signer_wallet_ids: Vec::new(),
    })
}

/// Approvals are transactions: there is no finished transaction to hand
/// over or submit.
pub(super) fn refuse_submission() -> SpectraBridgeError {
    SpectraBridgeError::invalid(
        "Each signatory's approval goes to the network as it signs; the one that meets the threshold executes the transfer.",
    )
}

/// `context`, for an approval built under it.
fn context_of(context: &PolkadotContext) -> PolkadotContext {
    PolkadotContext {
        runtime: context.runtime.clone(),
        block_hash: context.block_hash.clone(),
        finalized_number: context.finalized_number,
    }
}

/// The approval `signatory` submits for the operation on `call` at
/// `timepoint`, and what it reserves: by hash, the first reserving the
/// pallet's deposit, until the one that `executes` carries the call and the
/// weight it dispatches with.
async fn approval(
    client: &SubstrateClient,
    snapshot: &MultisigSnapshot,
    policy: &SubstrateMultisig,
    signatory: &[u8; 32],
    call: &[u8],
    executes: bool,
    timepoint: Option<Timepoint>,
) -> Result<(Vec<u8>, u128), SpectraBridgeError> {
    let others = policy.others(signatory);
    let context = &snapshot.context;
    if executes {
        let dispatch = PreparedPolkadotTransaction {
            runtime: context.runtime.clone(),
            sender: policy.account_id(),
            call_data: call.to_vec(),
            nonce: 0,
            amount: 0,
            asset: None,
            fee: 0,
            finalized_number: context.finalized_number,
        };
        let weight = client
            .query_weight(&dispatch.fee_extrinsic()?, &context.block_hash)
            .await?;
        return Ok((
            substrate::as_multi(
                &snapshot.pallet,
                policy.threshold,
                &others,
                timepoint,
                call,
                weight,
            ),
            0,
        ));
    }
    let deposit = match timepoint {
        None => snapshot
            .pallet
            .deposit(policy.threshold)
            .ok_or_else(|| SpectraBridgeError::failure("Deposit overflow"))?,
        Some(_) => 0,
    };
    Ok((
        substrate::approve_as_multi(
            &snapshot.pallet,
            policy.threshold,
            &others,
            timepoint,
            &substrate::call_hash(call),
        ),
        deposit,
    ))
}

/// What the next approval costs once `approvals` signatories approved at
/// `timepoint`: the fee of the approval any signatory would submit, quoted
/// at the largest nonce, and what it reserves.
async fn quote(
    client: &SubstrateClient,
    snapshot: &MultisigSnapshot,
    policy: &SubstrateMultisig,
    call: &[u8],
    approvals: usize,
    timepoint: Option<Timepoint>,
) -> Result<ApprovalCost, SpectraBridgeError> {
    let signatory = policy.signatories[0];
    // A timepoint is fixed width: one not on chain yet is quoted as any.
    let timepoint = (approvals > 0).then(|| timepoint.unwrap_or((u32::MAX, u32::MAX)));
    let executes = approvals + 1 >= usize::from(policy.threshold);
    let (call_data, deposit) = approval(
        client, snapshot, policy, &signatory, call, executes, timepoint,
    )
    .await?;
    let quoted = PreparedPolkadotTransaction {
        runtime: snapshot.context.runtime.clone(),
        sender: signatory,
        call_data,
        nonce: u32::MAX,
        amount: 0,
        asset: None,
        fee: 0,
        finalized_number: snapshot.context.finalized_number,
    };
    Ok(ApprovalCost {
        fee: client
            .query_fee(&quoted.fee_extrinsic()?, &snapshot.context.block_hash)
            .await?,
        deposit,
    })
}

/// `call`'s session as `snapshot` shows its operation, with `extra`
/// approvals sent from here that are not in a block yet while none is.
async fn observed(
    client: &SubstrateClient,
    snapshot: &MultisigSnapshot,
    policy: &SubstrateMultisig,
    call: &[u8],
    indices: (u8, u8),
    extra: &[String],
) -> Result<SubstrateSession, SpectraBridgeError> {
    let timepoint = snapshot.pending.as_ref().map(|p| (p.height, p.index));
    let mut approvals = match &snapshot.pending {
        Some(pending) => approvals_of(policy, pending),
        None => Vec::new(),
    };
    if snapshot.pending.is_none() {
        for approval in extra {
            if !approvals.contains(approval) {
                approvals.push(approval.clone());
            }
        }
    }
    Ok(SubstrateSession {
        call: format!("0x{}", hex::encode(call)),
        indices,
        cost: quote(client, snapshot, policy, call, approvals.len(), timepoint).await?,
        timepoint,
        approvals,
        execution: None,
    })
}

/// What signing reads from the network before an approval goes out.
enum Approval {
    /// The approval, built and not yet signed, and the session once it is
    /// out.
    Ready {
        prepared: Box<PreparedPolkadotTransaction>,
        timepoint: Option<Timepoint>,
        approvals: Vec<[u8; 32]>,
        executes: bool,
        next: ApprovalCost,
        finalized: u64,
    },
    /// It would cost more than the review showed: the session as the network
    /// shows it now.
    Dearer(SubstrateSession),
}

impl WalletService {
    async fn substrate_endpoints(
        &self,
        chain: Chain,
    ) -> Result<Arc<Vec<String>>, SpectraBridgeError> {
        self.endpoints_for(chain, &[EndpointCapability::Verification])
            .await
    }

    /// A transfer from the account the runtime would accept now: within
    /// what the account can spend and keep its existential deposit, leaving
    /// the recipient at least that deposit.
    pub(super) async fn create_substrate(
        &self,
        wallet: &WalletState,
        spend: &MultisigSpend,
        open: &[StoredSession],
    ) -> Result<SessionBody, SpectraBridgeError> {
        let chain = wallet.chain_id;
        let policy = policy(wallet)?;
        let to = spend.to_address.trim();
        let recipient = crate::derivation::primitives::decode_ss58(to, chain.ss58_prefix())
            .map(|(_, key)| key)
            .map_err(|_| {
                SpectraBridgeError::refused(
                    "Not an address on %@: %@",
                    [chain.chain_display_name(), to],
                )
            })?;
        let amount = crate::amount::decimal::to_units(
            spend.amount.trim(),
            u32::from(chain.native_decimals()),
        )
        .filter(|units| *units > 0)
        .filter(|units| {
            chain.substrate_balance_bytes() != Some(8) || *units <= u128::from(u64::MAX)
        })
        .ok_or_else(|| SpectraBridgeError::invalid("Invalid amount"))?;
        let account = policy.account_id();
        let (policy, account) = (&policy, &account);
        let body = crate::api::http::race(
            &self.substrate_endpoints(chain).await?,
            |endpoint| async move {
                let client = SubstrateClient::new(Arc::new(vec![endpoint]));
                let indices = {
                    let context = client.polkadot_context(chain).await?;
                    (
                        context.runtime.transfer_pallet,
                        context.runtime.transfer_call,
                    )
                };
                let transfer = MultisigTransfer { recipient, amount };
                let call = substrate::transfer_call(indices, &transfer);
                let snapshot = client
                    .multisig_snapshot(chain, account, &substrate::call_hash(&call))
                    .await?;
                if (
                    snapshot.context.runtime.transfer_pallet,
                    snapshot.context.runtime.transfer_call,
                ) != indices
                {
                    return Err(SpectraBridgeError::invalid(
                        "The runtime changed while the transfer was built; build it again.",
                    ));
                }
                if snapshot.pallet.max_signatories < policy.signatories.len() as u32 {
                    return Err(SpectraBridgeError::invalid(
                        "The runtime takes fewer signatories than this account has.",
                    ));
                }
                let existential = snapshot.context.runtime.existential_deposit;
                if amount > snapshot.balance.keep_alive_spendable(existential) {
                    return Err(SpectraBridgeError::invalid(
                        "The account cannot pay this and keep its existential deposit.",
                    ));
                }
                let destination = client
                    .fetch_balance_at(chain, &recipient, &snapshot.context.block_hash)
                    .await?;
                if destination
                    .free
                    .checked_add(amount)
                    .is_none_or(|total| total < existential)
                {
                    return Err(SpectraBridgeError::invalid(
                        "The recipient would hold less than the existential deposit.",
                    ));
                }
                observed(&client, &snapshot, policy, &call, indices, &[]).await
            },
        )
        .await?;
        if open.iter().any(
            |stored| matches!(&stored.body, SessionBody::Substrate(held) if held.call == body.call),
        ) {
            return Err(SpectraBridgeError::invalid(
                "An open session already makes this transfer.",
            ));
        }
        Ok(SessionBody::Substrate(body))
    }

    /// A transfer another signatory sent: its call, read under the runtime
    /// the network runs, with the approvals the network shows. A call an
    /// open session holds joins it, unless that session's executing
    /// approval is out, whose block alone tells what came of it.
    pub(super) async fn import_substrate(
        &self,
        wallet: &WalletState,
        open: Vec<StoredSession>,
        data: &str,
    ) -> Result<StoredSession, SpectraBridgeError> {
        let chain = wallet.chain_id;
        let policy = policy(wallet)?;
        let call = decode_call(data)?;
        let text = format!("0x{}", hex::encode(&call));
        let held = open.into_iter().find(
            |stored| matches!(&stored.body, SessionBody::Substrate(held) if held.call == text),
        );
        let held = match held {
            Some(stored) if matches!(&stored.body, SessionBody::Substrate(held) if held.execution.is_some()) =>
            {
                return Ok(stored);
            }
            held => held,
        };
        // Approvals sent from here may not have reached a block yet.
        let sent = match held.as_ref().map(|stored| &stored.body) {
            Some(SessionBody::Substrate(held)) => held.approvals.clone(),
            _ => Vec::new(),
        };
        let account = policy.account_id();
        let (policy, account, call, sent) = (&policy, &account, &call, &sent);
        let session = crate::api::http::race(
            &self.substrate_endpoints(chain).await?,
            |endpoint| async move {
                let client = SubstrateClient::new(Arc::new(vec![endpoint]));
                let snapshot = client
                    .multisig_snapshot(chain, account, &substrate::call_hash(call))
                    .await?;
                let indices = (
                    snapshot.context.runtime.transfer_pallet,
                    snapshot.context.runtime.transfer_call,
                );
                substrate::decode_transfer(call, indices)?;
                observed(&client, &snapshot, policy, call, indices, sent).await
            },
        )
        .await?;
        Ok(match held {
            Some(mut stored) => {
                stored.body = SessionBody::Substrate(session);
                stored
            }
            None => StoredSession::new(wallet, SessionBody::Substrate(session)),
        })
    }

    /// Approve the session's transfer as `signer_wallet_id`, a wallet at one
    /// of the account's signatories: by its hash while approvals are short
    /// of the threshold, and with the transfer itself, which the runtime
    /// then executes, once this approval meets it. The approval is
    /// submitted from the signer's own account, and refused if it would
    /// cost more than the review showed; the session then shows what it
    /// costs now. Once the executing approval is out, signing reads what
    /// came of it instead.
    pub(super) async fn sign_substrate(
        &self,
        wallet: &WalletState,
        stored: &mut StoredSession,
        signer_wallet_id: Option<String>,
        password: Option<String>,
    ) -> Result<(), SpectraBridgeError> {
        let SessionBody::Substrate(session) = &stored.body else {
            return Err(SpectraBridgeError::failure("not a Substrate session"));
        };
        if session.execution.is_some() {
            return self.settle_substrate(wallet, stored).await;
        }
        let chain = wallet.chain_id;
        let signer_wallet_id = signer_wallet_id
            .ok_or_else(|| SpectraBridgeError::invalid("Name the wallet that signs."))?;
        let signer = self.stored_wallet(&signer_wallet_id).await?;
        let (policy, call, transfer) = read(wallet, session)?;
        let signatory = signer
            .address_on(chain)
            .filter(|_| signer.chain_id == chain && !signer.is_watch_only())
            .and_then(|address| {
                crate::derivation::primitives::decode_ss58(address, chain.ss58_prefix()).ok()
            })
            .map(|(_, key)| key)
            .filter(|key| policy.signatories.contains(key))
            .ok_or_else(|| {
                SpectraBridgeError::refused(
                    "%@ is not one of the account's signatories.",
                    [signer.name.as_str()],
                )
            })?;
        let sender = policy.address_of(&signatory);
        let identity = self
            .resolve_send_identity(chain, &signer_wallet_id, password.as_deref())
            .await?;
        let hash = substrate::call_hash(&call);
        let account = policy.account_id();
        let threshold = usize::from(policy.threshold);
        let (session_ref, policy_ref, call_ref, account_ref, sender_ref) =
            (session, &policy, &call, &account, &sender);
        let plan =
            crate::api::http::race(&self.substrate_endpoints(chain).await?, |endpoint| async move {
                let client = SubstrateClient::new(Arc::new(vec![endpoint]));
                let snapshot = client.multisig_snapshot(chain, account_ref, &hash).await?;
                let context = &snapshot.context;
                if (context.runtime.transfer_pallet, context.runtime.transfer_call)
                    != session_ref.indices
                {
                    return Err(SpectraBridgeError::invalid(
                        "The runtime changed since the transfer was built; build it again.",
                    ));
                }
                if snapshot.pallet.max_signatories < policy_ref.signatories.len() as u32 {
                    return Err(SpectraBridgeError::invalid(
                        "The runtime takes fewer signatories than this account has.",
                    ));
                }
                let (timepoint, approved) = match &snapshot.pending {
                    Some(pending) => (
                        Some((pending.height, pending.index)),
                        pending.approvals.clone(),
                    ),
                    // Approved before, yet nothing pending: the first
                    // approval is not in a block, or the operation ended.
                    None if session_ref.timepoint.is_some() || !session_ref.approvals.is_empty() => {
                        return Err(SpectraBridgeError::invalid(
                            "No approval of this transfer is pending: the first is not in a block yet, or the transfer was executed or cancelled.",
                        ));
                    }
                    None => (None, Vec::new()),
                };
                let already = approved.contains(&signatory);
                if already && approved.len() < threshold {
                    return Err(SpectraBridgeError::invalid(
                        "This signatory already approved the transfer.",
                    ));
                }
                let executes = approved.len() + usize::from(!already) >= threshold;
                if executes
                    && transfer.amount
                        > snapshot
                            .balance
                            .keep_alive_spendable(context.runtime.existential_deposit)
                {
                    return Err(SpectraBridgeError::invalid(
                        "The account cannot pay this and keep its existential deposit.",
                    ));
                }
                let (approval, reserve) = approval(
                    &client, &snapshot, policy_ref, &signatory, call_ref, executes, timepoint,
                )
                .await?;
                let prepared = crate::send::polkadot::prepare_call(
                    &client,
                    chain,
                    sender_ref,
                    context_of(context),
                    approval,
                    reserve,
                )
                .await?;
                if prepared.fee > session_ref.cost.fee || reserve > session_ref.cost.deposit {
                    return Ok(Approval::Dearer(
                        observed(&client, &snapshot, policy_ref, call_ref, session_ref.indices, &[])
                            .await?,
                    ));
                }
                let mut approvals = approved;
                if !already {
                    approvals.push(signatory);
                }
                let next = if executes {
                    ApprovalCost::default()
                } else {
                    quote(&client, &snapshot, policy_ref, call_ref, approvals.len(), timepoint)
                        .await?
                };
                Ok::<_, SpectraBridgeError>(Approval::Ready {
                    prepared: Box::new(prepared),
                    timepoint,
                    approvals,
                    executes,
                    next,
                    finalized: context.finalized_number,
                })
            })
            .await?;
        let (prepared, timepoint, approvals, executes, next, finalized) = match plan {
            Approval::Ready {
                prepared,
                timepoint,
                approvals,
                executes,
                next,
                finalized,
            } => (prepared, timepoint, approvals, executes, next, finalized),
            Approval::Dearer(current) => {
                stored.body = SessionBody::Substrate(current);
                self.multisig_save(stored).await?;
                return Err(SpectraBridgeError::invalid(
                    "The session is not the one reviewed; review it again.",
                ));
            }
        };
        let key = zeroize::Zeroizing::new(hex::decode(identity.private_key_hex.as_str())?);
        let raw = prepared.sign(&key, &signatory)?;
        let sent = SubstrateClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Broadcast])
                .await?,
        )
        .submit_extrinsic_hex(&format!("0x{}", hex::encode(raw)))
        .await?;
        stored.body = SessionBody::Substrate(SubstrateSession {
            call: session.call.clone(),
            indices: session.indices,
            timepoint,
            approvals: approvals.iter().map(|key| policy.address_of(key)).collect(),
            cost: next,
            execution: executes.then_some(Execution {
                extrinsic: sent,
                signatory: sender,
                through: finalized,
            }),
        });
        Ok(())
    }

    /// Read what came of the session's executing approval from the
    /// finalized blocks after the last one read. The transfer is sent once
    /// its block shows the call succeeded; otherwise the session takes the
    /// network's state again, and the refusal says why.
    async fn settle_substrate(
        &self,
        wallet: &WalletState,
        stored: &mut StoredSession,
    ) -> Result<(), SpectraBridgeError> {
        let SessionBody::Substrate(session) = &stored.body else {
            return Err(SpectraBridgeError::failure("not a Substrate session"));
        };
        let Some(execution) = session.execution.clone() else {
            return Ok(());
        };
        let chain = wallet.chain_id;
        let (policy, call, _) = read(wallet, session)?;
        let approving = policy
            .signatories
            .iter()
            .copied()
            .find(|key| policy.address_of(key) == execution.signatory)
            .ok_or_else(|| SpectraBridgeError::failure("Unknown executing signatory"))?;
        let (account, hash) = (policy.account_id(), substrate::call_hash(&call));
        let (outcome, through) = {
            let (execution, account, hash, approving) = (&execution, &account, &hash, &approving);
            crate::api::http::race(
                &self.substrate_endpoints(chain).await?,
                |endpoint| async move {
                    SubstrateClient::new(Arc::new(vec![endpoint]))
                        .approval_outcome(
                            chain,
                            &execution.extrinsic,
                            account,
                            hash,
                            approving,
                            execution.through,
                            OUTCOME_BLOCKS,
                        )
                        .await
                },
            )
            .await?
        };
        let outcome = match outcome {
            Some(ApprovalOutcome::Executed(true)) => {
                stored.body = SessionBody::Substrate(SubstrateSession {
                    execution: None,
                    ..session.clone()
                });
                stored.submitted_txid = Some(execution.extrinsic);
                return Ok(());
            }
            None => {
                stored.body = SessionBody::Substrate(SubstrateSession {
                    execution: Some(Execution {
                        through,
                        ..execution
                    }),
                    ..session.clone()
                });
                self.multisig_save(stored).await?;
                return Err(SpectraBridgeError::invalid(
                    "The approval that executes the transfer is not in a finalized block yet; try again shortly.",
                ));
            }
            Some(outcome) => outcome,
        };
        // A runtime that changed since is refused at the next approval.
        let indices = session.indices;
        let (policy_ref, call_ref) = (&policy, &call);
        let current = crate::api::http::race(
            &self.substrate_endpoints(chain).await?,
            |endpoint| async move {
                let client = SubstrateClient::new(Arc::new(vec![endpoint]));
                let snapshot = client.multisig_snapshot(chain, &account, &hash).await?;
                observed(&client, &snapshot, policy_ref, call_ref, indices, &[]).await
            },
        )
        .await?;
        stored.body = SessionBody::Substrate(current);
        self.multisig_save(stored).await?;
        Err(match outcome {
            // The pallet ended the operation before dispatching its call.
            ApprovalOutcome::Executed(_) => SpectraBridgeError::invalid(
                "The approvals met the threshold, but the network refused the transfer: nothing was sent, and it needs every approval again.",
            ),
            ApprovalOutcome::Failed | ApprovalOutcome::Approved => SpectraBridgeError::invalid(
                "The approval that was to execute the transfer did not execute it; nothing was sent.",
            ),
        })
    }
}

#[cfg(test)]
#[path = "../tests/multisig_substrate.rs"]
mod tests;
