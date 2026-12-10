//! The scripts a Babylon delegation locks bitcoin with, and the Taproot
//! outputs they form, as `btcstaking` in babylon builds them.
//!
//! Every output's internal key is the unspendable NUMS point, so each is
//! spent by one of its scripts:
//!
//! - `timelock`: the staker alone, once the staking time has passed;
//! - `unbonding`: the staker with a quorum of the covenant committee;
//! - `slashing`: the staker, one finality provider and a covenant quorum;
//! - `unbonding_timelock`: the staker alone, once the unbonding time has
//!   passed.
//!
//! The staking output holds the first three, the unbonding output the
//! slashing and unbonding-timelock scripts, and a slashing transaction's
//! change output the unbonding-timelock script alone.

use bitcoin::ScriptBuf;
use bitcoin::opcodes::all::{
    OP_CHECKSIG, OP_CHECKSIGADD, OP_CHECKSIGVERIFY, OP_CSV, OP_NUMEQUAL, OP_NUMEQUALVERIFY,
};
use bitcoin::script::Builder;
use bitcoin::secp256k1::{Secp256k1, XOnlyPublicKey};
use bitcoin::taproot::{ControlBlock, LeafVersion, TapLeafHash, TaprootBuilder, TaprootSpendInfo};

use crate::send::error::SendError;

/// The internal key no one holds the secret of: BIP-341's NUMS point,
/// `H = lift_x(sha256(G))`.
pub(crate) const UNSPENDABLE_KEY: [u8; 32] = [
    0x50, 0x92, 0x9b, 0x74, 0xc1, 0xa0, 0x49, 0x54, 0xb7, 0x8b, 0x4b, 0x60, 0x35, 0xe9, 0x7a, 0x5e,
    0x07, 0x8a, 0x5a, 0x0f, 0x28, 0xec, 0x96, 0xd5, 0x47, 0xbf, 0xee, 0x9a, 0xce, 0x80, 0x3a, 0xc0,
];

/// The keys and times one delegation's scripts are built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DelegationKeys {
    pub staker: [u8; 32],
    pub finality_providers: Vec<[u8; 32]>,
    pub covenants: Vec<[u8; 32]>,
    pub quorum: u32,
    pub staking_time: u16,
    pub unbonding_time: u16,
}

/// A delegation's four scripts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DelegationScripts {
    pub timelock: ScriptBuf,
    pub unbonding: ScriptBuf,
    pub slashing: ScriptBuf,
    pub unbonding_timelock: ScriptBuf,
}

/// A Taproot output of a delegation: its script and the tree behind it.
pub(crate) struct DelegationOutput {
    pub info: TaprootSpendInfo,
}

impl DelegationOutput {
    pub(crate) fn script_pubkey(&self) -> ScriptBuf {
        ScriptBuf::new_p2tr_tweaked(self.info.output_key())
    }

    /// The control block that spends `script` from this output.
    pub(crate) fn control_block(&self, script: &ScriptBuf) -> Result<ControlBlock, SendError> {
        self.info
            .control_block(&(script.clone(), LeafVersion::TapScript))
            .ok_or_else(|| SendError::invalid("The script is not one of this output's"))
    }
}

/// An x-only key, refused unless it is a point on the curve.
pub(crate) fn x_only(key: &[u8; 32]) -> Result<XOnlyPublicKey, SendError> {
    XOnlyPublicKey::from_slice(key).map_err(|_| SendError::invalid("Not a valid x-only public key"))
}

/// `<key> OP_CHECKSIG(VERIFY)`, or for several keys each sorted key checked
/// in turn and their count held to `threshold`: babylon's
/// `buildMultiSigScript`.
fn multisig(
    builder: Builder,
    keys: &[[u8; 32]],
    threshold: u32,
    verify: bool,
) -> Result<Builder, SendError> {
    if keys.is_empty() || threshold == 0 || threshold as usize > keys.len() {
        return Err(SendError::invalid(
            "A multisig needs keys and a threshold within them",
        ));
    }
    for key in keys {
        x_only(key)?;
    }
    if keys.len() == 1 {
        let builder = builder.push_slice(keys[0]);
        return Ok(builder.push_opcode(if verify {
            OP_CHECKSIGVERIFY
        } else {
            OP_CHECKSIG
        }));
    }
    let mut sorted = keys.to_vec();
    sorted.sort();
    if sorted.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(SendError::invalid("A multisig names one key twice"));
    }
    let mut builder = builder.push_slice(sorted[0]).push_opcode(OP_CHECKSIG);
    for key in &sorted[1..] {
        builder = builder.push_slice(*key).push_opcode(OP_CHECKSIGADD);
    }
    Ok(builder
        .push_int(i64::from(threshold))
        .push_opcode(if verify {
            OP_NUMEQUALVERIFY
        } else {
            OP_NUMEQUAL
        }))
}

/// `<staker> OP_CHECKSIGVERIFY <blocks> OP_CHECKSEQUENCEVERIFY`.
pub(crate) fn timelock_script(staker: &[u8; 32], blocks: u16) -> Result<ScriptBuf, SendError> {
    x_only(staker)?;
    if blocks == 0 {
        return Err(SendError::invalid("A timelock needs at least one block"));
    }
    Ok(Builder::new()
        .push_slice(*staker)
        .push_opcode(OP_CHECKSIGVERIFY)
        .push_int(i64::from(blocks))
        .push_opcode(OP_CSV)
        .into_script())
}

impl DelegationKeys {
    pub(crate) fn scripts(&self) -> Result<DelegationScripts, SendError> {
        x_only(&self.staker)?;
        if self.finality_providers.is_empty() {
            return Err(SendError::invalid("A delegation names a finality provider"));
        }
        let staker = || {
            Builder::new()
                .push_slice(self.staker)
                .push_opcode(OP_CHECKSIGVERIFY)
        };
        let unbonding = multisig(staker(), &self.covenants, self.quorum, false)?.into_script();
        let slashing = multisig(
            multisig(staker(), &self.finality_providers, 1, true)?,
            &self.covenants,
            self.quorum,
            false,
        )?
        .into_script();
        Ok(DelegationScripts {
            timelock: timelock_script(&self.staker, self.staking_time)?,
            unbonding,
            slashing,
            unbonding_timelock: timelock_script(&self.staker, self.unbonding_time)?,
        })
    }
}

fn finish(builder: TaprootBuilder) -> Result<DelegationOutput, SendError> {
    let internal = x_only(&UNSPENDABLE_KEY)?;
    let info = builder
        .finalize(&Secp256k1::verification_only(), internal)
        .map_err(|_| SendError::invalid("Incomplete script tree"))?;
    Ok(DelegationOutput { info })
}

fn leaf(
    builder: TaprootBuilder,
    depth: u8,
    script: &ScriptBuf,
) -> Result<TaprootBuilder, SendError> {
    builder
        .add_leaf(depth, script.clone())
        .map_err(|_| SendError::invalid("Invalid script tree"))
}

impl DelegationScripts {
    /// The staking output: the slashing script beside a branch of the
    /// unbonding and timelock scripts.
    pub(crate) fn staking_output(&self) -> Result<DelegationOutput, SendError> {
        let builder = leaf(TaprootBuilder::new(), 1, &self.slashing)?;
        let builder = leaf(builder, 2, &self.unbonding)?;
        finish(leaf(builder, 2, &self.timelock)?)
    }

    /// The unbonding output: the slashing and unbonding-timelock scripts.
    pub(crate) fn unbonding_output(&self) -> Result<DelegationOutput, SendError> {
        let builder = leaf(TaprootBuilder::new(), 1, &self.slashing)?;
        finish(leaf(builder, 1, &self.unbonding_timelock)?)
    }

    /// A slashing transaction's change output: the unbonding-timelock
    /// script alone.
    pub(crate) fn slashing_change_output(&self) -> Result<DelegationOutput, SendError> {
        finish(leaf(TaprootBuilder::new(), 0, &self.unbonding_timelock)?)
    }
}

/// The leaf hash a script-path signature commits to.
pub(crate) fn leaf_hash(script: &ScriptBuf) -> TapLeafHash {
    TapLeafHash::from_script(script, LeafVersion::TapScript)
}
