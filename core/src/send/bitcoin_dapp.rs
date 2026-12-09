//! A PSBT (BIP-174) a dapp asks a Bitcoin wallet to sign. The dapp builds
//! the transaction; the wallet signs only the inputs that spend its own
//! single-key outputs, with its own keys, and judges every input by the
//! output it spends as the network gives it (the caller reads each previous
//! transaction, checked against its txid), never by what the PSBT states.
//!
//! A signed input commits to every output: SIGHASH_ALL, Taproot's default,
//! or ALL|ANYONECANPAY, which lets others add inputs. SIGHASH_NONE and
//! SIGHASH_SINGLE, which leave outputs open, are refused, as is a Taproot
//! script path: the wallet spends its key path alone.

use bitcoin::hashes::Hash as _;
use bitcoin::key::TapTweak;
use bitcoin::psbt::{Input, Psbt, PsbtSighashType};
use bitcoin::script::{Builder, PushBytesBuf};
use bitcoin::secp256k1::{Message, Secp256k1};
use bitcoin::sighash::{EcdsaSighashType, Prevouts, SighashCache, TapSighashType};
use bitcoin::{ScriptBuf, Transaction, TxOut, Witness};

use super::bitcoin::{InputKind, public_key};
use crate::send::error::SendError;

/// The most inputs a dapp's PSBT spends: each is read from the network.
pub(crate) const MOST_INPUTS: usize = 100;

/// A PSBT as hex or base64, the two spellings dapps hand one in.
pub(crate) fn decode(text: &str) -> Result<Psbt, SendError> {
    let text: String = text.split_whitespace().collect();
    let psbt = match hex::decode(&text) {
        Ok(bytes) if text.starts_with("70736274ff") => {
            Psbt::deserialize(&bytes).map_err(|_| SendError::invalid("Not a PSBT."))?
        }
        _ => super::psbt::decode(&text)?,
    };
    let inputs = psbt.unsigned_tx.input.len();
    if inputs == 0 || psbt.unsigned_tx.output.is_empty() {
        return Err(SendError::invalid(
            "A PSBT spends at least one input to at least one output.",
        ));
    }
    if inputs > MOST_INPUTS {
        return Err(SendError::invalid("The PSBT spends more than 100 inputs."));
    }
    Ok(psbt)
}

/// One input the wallet signs: its index, its script's kind and the hash
/// type its signature commits with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WalletInput {
    pub index: usize,
    pub kind: InputKind,
    pub hash_type: SignatureHash,
}

/// What a signature commits to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SignatureHash {
    /// Every input and output (SIGHASH_ALL, or Taproot's default).
    All,
    /// Every output and this input alone: others may add inputs.
    AllAnyoneCanPay,
}

/// The inputs of `psbt` the wallet signs: those `requested`, each of which
/// must spend one of the wallet's outputs, or, with none requested, every
/// input that does. `prevouts` are the outputs the inputs spend, as the
/// network gives them, in order; `owns` says whether a script is the
/// wallet's. A PSBT that states an input's output otherwise is refused.
pub(crate) fn wallet_inputs(
    psbt: &Psbt,
    prevouts: &[TxOut],
    owns: impl Fn(&[u8]) -> bool,
    requested: Option<&[usize]>,
) -> Result<Vec<WalletInput>, SendError> {
    let tx = &psbt.unsigned_tx;
    if prevouts.len() != tx.input.len() {
        return Err(SendError::invalid("Every input's output is read"));
    }
    let mut seen = std::collections::HashSet::new();
    for (index, (txin, input)) in tx.input.iter().zip(&psbt.inputs).enumerate() {
        if !seen.insert(txin.previous_output) {
            return Err(SendError::invalid("The PSBT spends an output twice."));
        }
        let stated = match (&input.witness_utxo, &input.non_witness_utxo) {
            (Some(utxo), _) => Some(utxo.clone()),
            (None, Some(previous)) => {
                if previous.compute_txid() != txin.previous_output.txid {
                    return Err(SendError::invalid(
                        "The PSBT names another transaction for an input than the one it spends.",
                    ));
                }
                previous
                    .output
                    .get(txin.previous_output.vout as usize)
                    .cloned()
            }
            (None, None) => None,
        };
        if stated.is_some_and(|stated| stated != prevouts[index]) {
            return Err(SendError::refused(
                "Input %@ of the PSBT states an amount or a script its output does not have.",
                [index.to_string()],
            ));
        }
    }
    let signed: Vec<usize> = match requested {
        Some(requested) => {
            let mut chosen = requested.to_vec();
            chosen.sort_unstable();
            chosen.dedup();
            if chosen.len() != requested.len() {
                return Err(SendError::invalid("An input is named twice."));
            }
            for index in &chosen {
                if prevouts
                    .get(*index)
                    .is_none_or(|prevout| !owns(prevout.script_pubkey.as_bytes()))
                {
                    return Err(SendError::refused(
                        "Input %@ of the PSBT is not this wallet's to sign.",
                        [index.to_string()],
                    ));
                }
            }
            chosen
        }
        None => (0..prevouts.len())
            .filter(|index| owns(prevouts[*index].script_pubkey.as_bytes()))
            .collect(),
    };
    if signed.is_empty() {
        return Err(SendError::invalid(
            "The PSBT has no input of this wallet's to sign.",
        ));
    }
    signed
        .into_iter()
        .map(|index| {
            let input = &psbt.inputs[index];
            if input.final_script_sig.is_some() || input.final_script_witness.is_some() {
                return Err(SendError::refused(
                    "Input %@ of the PSBT is already finalized.",
                    [index.to_string()],
                ));
            }
            let kind = InputKind::from_script(&prevouts[index].script_pubkey)?;
            if kind == InputKind::P2tr
                && (input.tap_merkle_root.is_some() || !input.tap_scripts.is_empty())
            {
                return Err(SendError::invalid(
                    "The wallet signs a Taproot input by its key path alone.",
                ));
            }
            Ok(WalletInput {
                index,
                kind,
                hash_type: hash_type(kind, input.sighash_type)?,
            })
        })
        .collect()
}

/// The hash type an input asks for, where the wallet signs with it.
fn hash_type(kind: InputKind, asked: Option<PsbtSighashType>) -> Result<SignatureHash, SendError> {
    let refused = || {
        SendError::invalid(
            "The wallet signs only a hash of every output: SIGHASH_ALL, Taproot's default, or ALL|ANYONECANPAY.",
        )
    };
    let Some(asked) = asked else {
        return Ok(SignatureHash::All);
    };
    if kind == InputKind::P2tr {
        return match asked.taproot_hash_ty().map_err(|_| refused())? {
            TapSighashType::Default | TapSighashType::All => Ok(SignatureHash::All),
            TapSighashType::AllPlusAnyoneCanPay => Ok(SignatureHash::AllAnyoneCanPay),
            _ => Err(refused()),
        };
    }
    match asked.ecdsa_hash_ty().map_err(|_| refused())? {
        EcdsaSighashType::All => Ok(SignatureHash::All),
        EcdsaSighashType::AllPlusAnyoneCanPay => Ok(SignatureHash::AllAnyoneCanPay),
        _ => Err(refused()),
    }
}

/// Sign each of `inputs` with its key (`keys[i]` for `inputs[i]`), each key
/// the one its output's script names. With `finalize`, each signed input is
/// finalized and keeps only its outputs and final fields, as BIP-174's
/// finalizer leaves it; without, its signature is added beside any others.
pub(crate) fn sign(
    psbt: &mut Psbt,
    prevouts: &[TxOut],
    inputs: &[WalletInput],
    keys: &[&[u8]],
    finalize: bool,
) -> Result<(), SendError> {
    if keys.len() != inputs.len() || prevouts.len() != psbt.inputs.len() {
        return Err(SendError::invalid("one key per signed input"));
    }
    let secp = Secp256k1::new();
    let tx = psbt.unsigned_tx.clone();
    let mut cache = SighashCache::new(&tx);
    for (input, private_key) in inputs.iter().zip(keys) {
        let index = input.index;
        let prevout = &prevouts[index];
        let (secret, key) = public_key(private_key)?;
        input.kind.validate_key(&prevout.script_pubkey, &key)?;
        let target = &mut psbt.inputs[index];
        if input.kind == InputKind::P2tr {
            // ALL as the PSBT asks it, or the default it means.
            let asked = target
                .sighash_type
                .and_then(|asked| asked.taproot_hash_ty().ok());
            let hash_type = match (input.hash_type, asked) {
                (SignatureHash::AllAnyoneCanPay, _) => TapSighashType::AllPlusAnyoneCanPay,
                (SignatureHash::All, Some(TapSighashType::All)) => TapSighashType::All,
                (SignatureHash::All, _) => TapSighashType::Default,
            };
            let digest = cache
                .taproot_key_spend_signature_hash(index, &Prevouts::All(prevouts), hash_type)
                .map_err(SendError::invalid)?;
            let keypair = bitcoin::key::Keypair::from_secret_key(&secp, &secret)
                .tap_tweak(&secp, None)
                .to_keypair();
            let signature = bitcoin::taproot::Signature {
                signature: secp.sign_schnorr_with_aux_rand(
                    &Message::from_digest(digest.to_raw_hash().to_byte_array()),
                    &keypair,
                    &[0; 32],
                ),
                sighash_type: hash_type,
            };
            if finalize {
                *target = finalized(target, None, Witness::from_slice(&[signature.to_vec()]));
            } else {
                target.tap_key_sig = Some(signature);
                target.tap_internal_key = Some(key.0.x_only_public_key().0);
            }
            continue;
        }
        let hash_type = match input.hash_type {
            SignatureHash::All => EcdsaSighashType::All,
            SignatureHash::AllAnyoneCanPay => EcdsaSighashType::AllPlusAnyoneCanPay,
        };
        let digest = match input.kind {
            InputKind::P2pkh => cache
                .legacy_signature_hash(index, &prevout.script_pubkey, hash_type.to_u32())
                .map_err(SendError::invalid)?
                .to_byte_array(),
            _ => cache
                .p2wpkh_signature_hash(
                    index,
                    &InputKind::P2wpkh.script(&key),
                    prevout.value,
                    hash_type,
                )
                .map_err(SendError::invalid)?
                .to_byte_array(),
        };
        let signature = bitcoin::ecdsa::Signature {
            signature: secp.sign_ecdsa(&Message::from_digest(digest), &secret),
            sighash_type: hash_type,
        };
        let redeem =
            (input.kind == InputKind::NestedP2wpkh).then(|| InputKind::P2wpkh.script(&key));
        if !finalize {
            target.partial_sigs.insert(key.into(), signature);
            if let Some(redeem) = redeem {
                target.redeem_script = Some(redeem);
            }
            continue;
        }
        let push = |bytes: Vec<u8>| PushBytesBuf::try_from(bytes).map_err(SendError::invalid);
        *target = match input.kind {
            InputKind::P2pkh => finalized(
                target,
                Some(
                    Builder::new()
                        .push_slice(push(signature.to_vec())?)
                        .push_slice(key.to_bytes())
                        .into_script(),
                ),
                Witness::new(),
            ),
            _ => finalized(
                target,
                redeem
                    .map(|redeem| {
                        Ok::<_, SendError>(
                            Builder::new()
                                .push_slice(push(redeem.into_bytes())?)
                                .into_script(),
                        )
                    })
                    .transpose()?,
                Witness::from_slice(&[signature.to_vec(), key.to_bytes().to_vec()]),
            ),
        };
    }
    Ok(())
}

/// `input` finalized: its outputs and unknown fields kept, everything else
/// replaced by the final script and witness.
fn finalized(input: &Input, script_sig: Option<ScriptBuf>, witness: Witness) -> Input {
    Input {
        non_witness_utxo: input.non_witness_utxo.clone(),
        witness_utxo: input.witness_utxo.clone(),
        final_script_sig: script_sig,
        final_script_witness: (!witness.is_empty()).then_some(witness),
        unknown: input.unknown.clone(),
        proprietary: input.proprietary.clone(),
        ..Input::default()
    }
}

/// The transaction of a PSBT whose every input is finalized.
pub(crate) fn extract(psbt: &Psbt) -> Result<Transaction, SendError> {
    if psbt
        .inputs
        .iter()
        .any(|input| input.final_script_sig.is_none() && input.final_script_witness.is_none())
    {
        return Err(SendError::invalid(
            "Only a transaction whose every input is signed is broadcast.",
        ));
    }
    let mut tx = psbt.unsigned_tx.clone();
    for (txin, input) in tx.input.iter_mut().zip(&psbt.inputs) {
        txin.script_sig = input.final_script_sig.clone().unwrap_or_default();
        txin.witness = input.final_script_witness.clone().unwrap_or_default();
    }
    Ok(tx)
}

#[cfg(test)]
#[path = "tests/bitcoin_dapp.rs"]
mod tests;
