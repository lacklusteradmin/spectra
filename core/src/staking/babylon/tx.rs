//! The Bitcoin transactions of one delegation: the staking transaction, the
//! unbonding transaction and the two slashing transactions the staker
//! pre-signs, the three withdrawals, and the script-path signatures and
//! witnesses that spend them.

use bitcoin::hashes::Hash as _;
use bitcoin::secp256k1::{Keypair, Message, Secp256k1, SecretKey, schnorr};
use bitcoin::sighash::{Prevouts, SighashCache, TapSighashType};
use bitcoin::transaction::Version;
use bitcoin::{
    Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Txid, Witness, absolute,
};

use super::script::{DelegationKeys, DelegationOutput, DelegationScripts, leaf_hash, x_only};
use crate::send::error::SendError;

/// The smallest change a slashing transaction leaves, as btc-staking-ts
/// holds it: Bitcoin's common dust limit.
const SLASHING_CHANGE_DUST: u64 = 546;

/// The terms of one delegation that its pre-signed transactions follow.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DelegationTerms {
    pub keys: DelegationKeys,
    pub slashing_script: Vec<u8>,
    pub slashing_rate: f64,
    pub min_slashing_fee: u64,
    pub unbonding_fee: u64,
}

/// A slashing transaction's slashed share of `value`: the chain's
/// `btcutil.Amount(value).MulF64(rate)`, rounded half up.
pub(crate) fn slashed_amount(value: u64, rate: f64) -> Result<u64, SendError> {
    let amount = (value as f64) * rate + 0.5;
    if !rate.is_finite() || rate <= 0.0 || rate >= 1.0 || amount >= value as f64 {
        return Err(SendError::invalid("Invalid slashing rate"));
    }
    Ok(amount as u64)
}

fn input(previous_output: OutPoint, sequence: Sequence) -> TxIn {
    TxIn {
        previous_output,
        script_sig: ScriptBuf::new(),
        sequence,
        witness: Witness::new(),
    }
}

fn output(script_pubkey: ScriptBuf, value: u64) -> TxOut {
    TxOut {
        value: Amount::from_sat(value),
        script_pubkey,
    }
}

/// A version-2 transaction with no lock time, as every delegation
/// transaction is.
fn transaction(inputs: Vec<TxIn>, outputs: Vec<TxOut>) -> Transaction {
    Transaction {
        version: Version::TWO,
        lock_time: absolute::LockTime::ZERO,
        input: inputs,
        output: outputs,
    }
}

/// The staking transaction: `inputs` with no replace-by-fee, the staking
/// output first and the change, if any, after it.
pub(crate) fn staking_transaction(
    inputs: &[OutPoint],
    staking: TxOut,
    change: Option<TxOut>,
) -> Result<Transaction, SendError> {
    if inputs.is_empty() {
        return Err(SendError::invalid("A staking transaction spends coins"));
    }
    Ok(transaction(
        inputs
            .iter()
            .map(|outpoint| input(*outpoint, Sequence::MAX))
            .collect(),
        std::iter::once(staking).chain(change).collect(),
    ))
}

/// Which output a withdrawal spends, and so which script and lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum WithdrawalPath {
    /// The unbonding output, after the unbonding time.
    Unbonded,
    /// The staking output, after the staking time.
    Expired,
    /// A slashing transaction's change, after the unbonding time.
    Slashed,
}

/// A transaction spending one delegation output by one of its scripts:
/// what its signature commits to and where the witness goes.
pub(crate) struct ScriptSpend {
    pub transaction: Transaction,
    pub prevout: TxOut,
    pub script: ScriptBuf,
    pub control_block: Vec<u8>,
}

impl ScriptSpend {
    /// The BIP-341 script-path signature hash, `SIGHASH_DEFAULT`.
    pub(crate) fn sighash(&self) -> Result<[u8; 32], SendError> {
        Ok(SighashCache::new(&self.transaction)
            .taproot_script_spend_signature_hash(
                0,
                &Prevouts::All(std::slice::from_ref(&self.prevout)),
                leaf_hash(&self.script),
                TapSighashType::Default,
            )
            .map_err(SendError::invalid)?
            .to_byte_array())
    }

    /// The transaction with `stack` and the script and its control block as
    /// its one input's witness.
    pub(crate) fn witnessed(&self, stack: Vec<Vec<u8>>) -> Transaction {
        let mut transaction = self.transaction.clone();
        let mut witness = Witness::new();
        for item in stack {
            witness.push(item);
        }
        witness.push(self.script.as_bytes());
        witness.push(&self.control_block);
        transaction.input[0].witness = witness;
        transaction
    }
}

/// A BIP-340 signature by `secret` over `digest`, with no auxiliary
/// randomness: the nonce follows from the key and the message alone, so
/// one review signs to the same bytes every time.
pub(crate) fn sign(secret: &SecretKey, digest: [u8; 32]) -> [u8; 64] {
    let secp = Secp256k1::signing_only();
    secp.sign_schnorr_no_aux_rand(
        &Message::from_digest(digest),
        &Keypair::from_secret_key(&secp, secret),
    )
    .serialize()
}

/// Whether `signature` is `key`'s over `digest`.
pub(crate) fn verifies(key: &[u8; 32], signature: &[u8; 64], digest: [u8; 32]) -> bool {
    let (Ok(key), Ok(signature)) = (x_only(key), schnorr::Signature::from_slice(signature)) else {
        return false;
    };
    Secp256k1::verification_only()
        .verify_schnorr(&signature, &Message::from_digest(digest), &key)
        .is_ok()
}

impl DelegationTerms {
    pub(crate) fn scripts(&self) -> Result<DelegationScripts, SendError> {
        self.keys.scripts()
    }

    pub(crate) fn staking_output(&self) -> Result<DelegationOutput, SendError> {
        self.scripts()?.staking_output()
    }

    /// The unbonding transaction of the staking output at `staking` holding
    /// `value`: all of it but the unbonding fee, to the unbonding output.
    pub(crate) fn unbonding_transaction(
        &self,
        staking: OutPoint,
        value: u64,
    ) -> Result<Transaction, SendError> {
        let unbonded = value
            .checked_sub(self.unbonding_fee)
            .filter(|unbonded| *unbonded > 0)
            .ok_or_else(|| SendError::invalid("The stake does not cover the unbonding fee"))?;
        Ok(transaction(
            vec![input(staking, Sequence::MAX)],
            vec![output(
                self.scripts()?.unbonding_output()?.script_pubkey(),
                unbonded,
            )],
        ))
    }

    /// The slashing transaction of the output at `spent` holding `value`:
    /// the slashed share to the slashing script, and the rest less the
    /// slashing fee to the slashing change output.
    pub(crate) fn slashing_transaction(
        &self,
        spent: OutPoint,
        value: u64,
    ) -> Result<Transaction, SendError> {
        let slashed = slashed_amount(value, self.slashing_rate)?;
        let slashing_script = ScriptBuf::from_bytes(self.slashing_script.clone());
        if !slashing_script.is_op_return() && slashed < slashing_script.minimal_non_dust().to_sat()
        {
            return Err(SendError::invalid(
                "The slashed share is below the dust limit",
            ));
        }
        let change = value
            .checked_sub(slashed)
            .and_then(|rest| rest.checked_sub(self.min_slashing_fee))
            .filter(|change| *change > SLASHING_CHANGE_DUST)
            .ok_or_else(|| {
                SendError::invalid("The stake is too small for the slashing transaction's fee")
            })?;
        Ok(transaction(
            vec![input(spent, Sequence::MAX)],
            vec![
                output(slashing_script, slashed),
                output(
                    self.scripts()?.slashing_change_output()?.script_pubkey(),
                    change,
                ),
            ],
        ))
    }

    /// The slashing transaction spending the staking output, as a spend of
    /// its slashing script.
    pub(crate) fn staking_slashing(
        &self,
        staking: OutPoint,
        value: u64,
    ) -> Result<ScriptSpend, SendError> {
        let scripts = self.scripts()?;
        let tree = scripts.staking_output()?;
        Ok(ScriptSpend {
            transaction: self.slashing_transaction(staking, value)?,
            prevout: output(tree.script_pubkey(), value),
            control_block: tree.control_block(&scripts.slashing)?.serialize(),
            script: scripts.slashing,
        })
    }

    /// The slashing transaction spending the unbonding output of the
    /// unbonding transaction `unbonding`.
    pub(crate) fn unbonding_slashing(
        &self,
        unbonding: &Transaction,
    ) -> Result<ScriptSpend, SendError> {
        let scripts = self.scripts()?;
        let tree = scripts.unbonding_output()?;
        let value = unbonding.output[0].value.to_sat();
        Ok(ScriptSpend {
            transaction: self.slashing_transaction(
                OutPoint {
                    txid: unbonding.compute_txid(),
                    vout: 0,
                },
                value,
            )?,
            prevout: output(tree.script_pubkey(), value),
            control_block: tree.control_block(&scripts.slashing)?.serialize(),
            script: scripts.slashing,
        })
    }

    /// The unbonding transaction, as a spend of the staking output's
    /// unbonding script.
    pub(crate) fn unbonding(
        &self,
        staking: OutPoint,
        value: u64,
    ) -> Result<ScriptSpend, SendError> {
        let scripts = self.scripts()?;
        let tree = scripts.staking_output()?;
        Ok(ScriptSpend {
            transaction: self.unbonding_transaction(staking, value)?,
            prevout: output(tree.script_pubkey(), value),
            control_block: tree.control_block(&scripts.unbonding)?.serialize(),
            script: scripts.unbonding,
        })
    }

    /// The witness stack of an unbonding: a signature for every committee
    /// key, the highest key's first and an empty one where that member has
    /// not signed, then the staker's. `signatures` are `quorum` members'
    /// exactly: one more would fail the script's count.
    pub(crate) fn unbonding_stack(
        &self,
        staker: [u8; 64],
        signatures: &[([u8; 32], [u8; 64])],
    ) -> Result<Vec<Vec<u8>>, SendError> {
        if signatures.len() != self.keys.quorum as usize {
            return Err(SendError::invalid(
                "An unbonding takes exactly a quorum of covenant signatures",
            ));
        }
        let mut keys = self.keys.covenants.clone();
        keys.sort();
        keys.reverse();
        let mut stack = Vec::with_capacity(keys.len() + 1);
        for key in &keys {
            stack.push(
                signatures
                    .iter()
                    .find(|(signer, _)| signer == key)
                    .map(|(_, signature)| signature.to_vec())
                    .unwrap_or_default(),
            );
        }
        if signatures
            .iter()
            .any(|(signer, _)| !self.keys.covenants.contains(signer))
        {
            return Err(SendError::invalid(
                "A covenant signature is not the committee's",
            ));
        }
        stack.push(staker.to_vec());
        Ok(stack)
    }

    /// A withdrawal by `path` of the output at `spent` holding `value`, to
    /// `destination`, paying `fee`.
    pub(crate) fn withdrawal(
        &self,
        path: WithdrawalPath,
        spent: OutPoint,
        value: u64,
        destination: ScriptBuf,
        fee: u64,
    ) -> Result<ScriptSpend, SendError> {
        let scripts = self.scripts()?;
        let (tree, script, blocks) = match path {
            WithdrawalPath::Unbonded => (
                scripts.unbonding_output()?,
                scripts.unbonding_timelock.clone(),
                self.keys.unbonding_time,
            ),
            WithdrawalPath::Expired => (
                scripts.staking_output()?,
                scripts.timelock.clone(),
                self.keys.staking_time,
            ),
            WithdrawalPath::Slashed => (
                scripts.slashing_change_output()?,
                scripts.unbonding_timelock.clone(),
                self.keys.unbonding_time,
            ),
        };
        let paid = value
            .checked_sub(fee)
            .filter(|paid| *paid >= destination.minimal_non_dust().to_sat())
            .ok_or_else(|| SendError::invalid("The withdrawal does not cover its fee"))?;
        Ok(ScriptSpend {
            transaction: transaction(
                vec![input(spent, Sequence::from_height(blocks))],
                vec![output(destination, paid)],
            ),
            prevout: output(tree.script_pubkey(), value),
            control_block: tree.control_block(&script)?.serialize(),
            script,
        })
    }

    /// The virtual size of a withdrawal by `path` once signed, which its
    /// fee is priced at: its one signature is always 64 bytes.
    pub(crate) fn withdrawal_vsize(
        &self,
        path: WithdrawalPath,
        destination: &ScriptBuf,
    ) -> Result<u64, SendError> {
        let spend = self.withdrawal(
            path,
            OutPoint {
                txid: Txid::all_zeros(),
                vout: 0,
            },
            u64::MAX / 2,
            destination.clone(),
            0,
        )?;
        u64::try_from(spend.witnessed(vec![vec![0; 64]]).vsize()).map_err(SendError::invalid)
    }
}
