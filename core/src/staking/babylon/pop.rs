//! The staker's proof of possession: a BIP-322 simple signature by the
//! staker's address over the Babylon address that registers the stake,
//! which Babylon reads as `ProofOfPossessionBTC` of type `BIP322`.
//!
//! Only a native SegWit or Taproot address stakes (see
//! [`super::stakes_from`]), so only those two witnesses are written here.

use bitcoin::hashes::{Hash as _, HashEngine as _, sha256};
use bitcoin::key::TapTweak as _;
use bitcoin::opcodes::all::OP_RETURN;
use bitcoin::script::Builder;
use bitcoin::secp256k1::{Keypair, Message, PublicKey, Secp256k1, SecretKey};
use bitcoin::sighash::{EcdsaSighashType, Prevouts, SighashCache, TapSighashType};
use bitcoin::transaction::Version;
use bitcoin::{
    Amount, CompressedPublicKey, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Txid,
    Witness, absolute,
};

use crate::send::error::SendError;

/// `ProofOfPossessionBTC.btc_sig_type`'s `BIP322`.
pub(crate) const BIP322: i32 = 1;

/// BIP-322's tagged hash of `message`.
fn message_hash(message: &[u8]) -> [u8; 32] {
    let tag = sha256::Hash::hash(b"BIP0322-signed-message");
    let mut engine = sha256::Hash::engine();
    engine.input(tag.as_ref());
    engine.input(tag.as_ref());
    engine.input(message);
    sha256::Hash::from_engine(engine).to_byte_array()
}

/// BIP-322's `to_spend` and the unsigned `to_sign` for `message` by the
/// address of `script`.
pub(crate) fn virtual_transactions(
    script: &ScriptBuf,
    message: &[u8],
) -> (Transaction, Transaction) {
    let to_spend = Transaction {
        version: Version(0),
        lock_time: absolute::LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint {
                txid: Txid::all_zeros(),
                vout: u32::MAX,
            },
            script_sig: Builder::new()
                .push_int(0)
                .push_slice(message_hash(message))
                .into_script(),
            sequence: Sequence::ZERO,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::ZERO,
            script_pubkey: script.clone(),
        }],
    };
    let to_sign = Transaction {
        version: Version(0),
        lock_time: absolute::LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint {
                txid: to_spend.compute_txid(),
                vout: 0,
            },
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ZERO,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::ZERO,
            script_pubkey: Builder::new().push_opcode(OP_RETURN).into_script(),
        }],
    };
    (to_spend, to_sign)
}

/// The digest a P2WPKH key signs for `message`: `SIGHASH_ALL` over
/// `to_sign`.
pub(crate) fn p2wpkh_digest(
    key: &CompressedPublicKey,
    message: &[u8],
) -> Result<[u8; 32], SendError> {
    let script = ScriptBuf::new_p2wpkh(&key.wpubkey_hash());
    let (_, to_sign) = virtual_transactions(&script, message);
    Ok(SighashCache::new(&to_sign)
        .p2wpkh_signature_hash(0, &script, Amount::ZERO, EcdsaSighashType::All)
        .map_err(SendError::invalid)?
        .to_byte_array())
}

/// The digest a Taproot key-path signature for `message` by the address
/// of `script` commits to under `sighash`.
pub(crate) fn p2tr_digest(
    script: &ScriptBuf,
    message: &[u8],
    sighash: TapSighashType,
) -> Result<[u8; 32], SendError> {
    let (to_spend, to_sign) = virtual_transactions(script, message);
    Ok(SighashCache::new(&to_sign)
        .taproot_key_spend_signature_hash(0, &Prevouts::All(&to_spend.output), sighash)
        .map_err(SendError::invalid)?
        .to_byte_array())
}

/// A witness as BIP-322's simple encoding writes it: the consensus
/// encoding of its stack.
fn encoded(witness: &Witness) -> Vec<u8> {
    bitcoin::consensus::encode::serialize(witness)
}

/// The BIP-322 simple signature by `secret`'s native SegWit (`taproot`
/// false) or BIP-86 Taproot address over `message`.
pub(crate) fn sign(
    secret: &SecretKey,
    taproot: bool,
    message: &[u8],
) -> Result<Vec<u8>, SendError> {
    let secp = Secp256k1::new();
    let public = CompressedPublicKey(PublicKey::from_secret_key(&secp, secret));
    let mut witness = Witness::new();
    if taproot {
        let script = ScriptBuf::new_p2tr(&secp, public.0.x_only_public_key().0, None);
        let digest = p2tr_digest(&script, message, TapSighashType::Default)?;
        let tweaked = Keypair::from_secret_key(&secp, secret)
            .tap_tweak(&secp, None)
            .to_keypair();
        witness.push(
            secp.sign_schnorr_no_aux_rand(&Message::from_digest(digest), &tweaked)
                .serialize(),
        );
    } else {
        let digest = p2wpkh_digest(&public, message)?;
        let mut signature = secp
            .sign_ecdsa(&Message::from_digest(digest), secret)
            .serialize_der()
            .to_vec();
        signature.push(EcdsaSighashType::All as u8);
        witness.push(signature);
        witness.push(public.to_bytes());
    }
    Ok(encoded(&witness))
}
