//! Zcash transparent send: build + sign V5 (ZIP-225) transactions.
//!
//! Only transparent-only transactions are supported (empty Sapling and
//! Orchard bundles). Signing follows ZIP-244 (txid digest = personalised
//! BLAKE2b over header / transparent / sapling / orchard sub-digests).
//!
//! Consensus branch is read from the backend, checked against the registry,
//! and frozen in the reviewed artifact. See https://zips.z.cash/zip-0244.

use crate::send::error::SendError;

use super::bitcoin_wire::{p2pkh_script, varint};
use crate::api::utxo::UtxoInput;

// ── Network upgrade descriptor ────────────────────────────────────────────

/// Zcash consensus rule set for V5 transaction construction.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct ZcashNetworkUpgrade {
    pub version_group_id: u32,
    pub consensus_branch_id: u32,
}

impl ZcashNetworkUpgrade {
    /// NU5 fixture; production obtains the branch from verified backend status.
    #[cfg(test)]
    pub const NU5: Self = Self {
        version_group_id: 0x26A7_270A,
        consensus_branch_id: 0xC2D6_D0B4,
    };
}

// ── Network constants ─────────────────────────────────────────────────────

const TX_VERSION_V5: u32 = 5;
/// `nVersionGroupId` overwintered bit set on the version field.
const TX_VERSION_OVERWINTERED: u32 = 1 << 31;

const SIGHASH_ALL: u32 = 1;

const BLAKE2B_PERSONALIZED_LEN: usize = 32;

// ── Encoding helpers ──────────────────────────────────────────────────────

/// Personalised BLAKE2b-256. Personalisation is exactly 16 bytes (right-padded
/// with zero bytes if shorter) — this is how every ZIP-244 sub-digest is keyed.
fn blake2b_personalized(personalization: &[u8], data: &[u8]) -> [u8; BLAKE2B_PERSONALIZED_LEN] {
    let mut personal = [0u8; 16];
    let copy_len = personalization.len().min(16);
    personal[..copy_len].copy_from_slice(&personalization[..copy_len]);
    let hash = blake2b_simd::Params::new()
        .hash_length(BLAKE2B_PERSONALIZED_LEN)
        .personal(&personal)
        .hash(data);
    let mut out = [0u8; BLAKE2B_PERSONALIZED_LEN];
    out.copy_from_slice(hash.as_bytes());
    out
}

// ── ZIP-244 sub-digest constants ──────────────────────────────────────────

const PERSONAL_TX_HEADERS: &[u8] = b"ZTxIdHeadersHash";
const PERSONAL_TX_TRANSPARENT: &[u8] = b"ZTxIdTranspaHash";
const PERSONAL_TX_TRANSPARENT_OUTPUTS: &[u8] = b"ZTxIdOutputsHash";
const PERSONAL_TX_SAPLING: &[u8] = b"ZTxIdSaplingHash";
const PERSONAL_TX_ORCHARD: &[u8] = b"ZTxIdOrchardHash";
const PERSONAL_TX_TXID_BASE: &[u8] = b"ZcashTxHash_";
const PERSONAL_TX_PER_INPUT_AMOUNTS: &[u8] = b"ZTxTrAmountsHash";
const PERSONAL_TX_PER_INPUT_SCRIPTS: &[u8] = b"ZTxTrScriptsHash";
const PERSONAL_TX_PREVOUTS: &[u8] = b"ZTxIdPrevoutHash";
const PERSONAL_TX_SEQUENCE: &[u8] = b"ZTxIdSequencHash";
const PERSONAL_TX_SIG_DIGEST: &[u8] = b"Zcash___TxInHash";

/// Sign a transparent V5 transaction spending `utxos`, each with the key of
/// the same index in `private_keys`, whose P2PKH script it must pay.
pub(crate) fn sign_transaction(
    utxos: &[UtxoInput],
    private_keys: &[&[u8]],
    outputs: &[(Vec<u8>, u64)],
    expiry_height: u32,
    network_upgrade: ZcashNetworkUpgrade,
) -> Result<(Vec<u8>, String), SendError> {
    use secp256k1::{Message, Secp256k1, SecretKey};
    let secp = Secp256k1::new();
    if utxos.is_empty() || utxos.len() != private_keys.len() {
        return Err(SendError::Invalid(
            "Zcash input does not belong to the signing key".into(),
        ));
    }
    let mut keys = Vec::with_capacity(utxos.len());
    for (utxo, private_key) in utxos.iter().zip(private_keys) {
        let key = SecretKey::from_slice(private_key).map_err(SendError::invalid)?;
        let pubkey_bytes = secp256k1::PublicKey::from_secret_key(&secp, &key).serialize();
        if utxo.script_pubkey != p2pkh_script(&crate::derivation::bitcoin::hash160(&pubkey_bytes)) {
            return Err(SendError::Invalid(
                "Zcash input does not belong to the signing key".into(),
            ));
        }
        keys.push((key, pubkey_bytes));
    }
    // Per-tx digests that are constant across all inputs.
    let prevouts_digest = compute_prevouts_digest(utxos);
    let amounts_digest = compute_amounts_digest(utxos);
    let scripts_digest = compute_scripts_digest(utxos);
    let sequence_digest = compute_sequence_digest(utxos.len());
    let outputs_digest = compute_outputs_digest(outputs);
    let header_digest = compute_header_digest(expiry_height, network_upgrade);
    let sapling_digest = compute_empty_sapling_digest();
    let orchard_digest = compute_empty_orchard_digest();

    let mut signed_inputs: Vec<Vec<u8>> = Vec::with_capacity(utxos.len());
    for (utxo, (secret_key, pubkey_bytes)) in utxos.iter().zip(&keys) {
        let txin_sig_digest = compute_txin_sig_digest(utxo);
        let transparent_digest = compute_transparent_sig_digest(
            &prevouts_digest,
            &amounts_digest,
            &scripts_digest,
            &sequence_digest,
            &outputs_digest,
            &txin_sig_digest,
        );
        let sighash = compute_zip244_txid_digest(
            &header_digest,
            &transparent_digest,
            &sapling_digest,
            &orchard_digest,
            network_upgrade,
        );

        let msg = Message::from_digest_slice(&sighash).map_err(SendError::invalid)?;
        let sig = secp.sign_ecdsa(&msg, secret_key);
        let mut der = sig.serialize_der().to_vec();
        der.push(SIGHASH_ALL as u8);

        // P2PKH script_sig: <sig+sighash> <pubkey>.
        let mut script_sig = Vec::with_capacity(2 + der.len() + pubkey_bytes.len());
        script_sig.push(der.len() as u8);
        script_sig.extend_from_slice(&der);
        script_sig.push(pubkey_bytes.len() as u8);
        script_sig.extend_from_slice(pubkey_bytes);

        let mut inp = Vec::new();
        inp.extend_from_slice(&utxo.txid.wire_bytes());
        inp.extend_from_slice(&utxo.vout.to_le_bytes());
        inp.extend_from_slice(&varint(script_sig.len()));
        inp.extend_from_slice(&script_sig);
        inp.extend_from_slice(&0xffff_ffffu32.to_le_bytes());
        signed_inputs.push(inp);
    }

    // Final V5 transaction encoding.
    let mut raw = Vec::new();
    let header = TX_VERSION_V5 | TX_VERSION_OVERWINTERED;
    raw.extend_from_slice(&header.to_le_bytes());
    raw.extend_from_slice(&network_upgrade.version_group_id.to_le_bytes());
    raw.extend_from_slice(&network_upgrade.consensus_branch_id.to_le_bytes());
    raw.extend_from_slice(&0u32.to_le_bytes()); // nLockTime
    raw.extend_from_slice(&expiry_height.to_le_bytes());

    // Transparent bundle.
    raw.extend_from_slice(&varint(signed_inputs.len()));
    for inp in &signed_inputs {
        raw.extend_from_slice(inp);
    }
    raw.extend_from_slice(&varint(outputs.len()));
    for (s, val) in outputs {
        raw.extend_from_slice(&val.to_le_bytes());
        raw.extend_from_slice(&varint(s.len()));
        raw.extend_from_slice(s);
    }

    // Empty Sapling bundle: 0 spends + 0 outputs.
    raw.push(0x00);
    raw.push(0x00);

    // Empty Orchard bundle: 0 actions.
    raw.push(0x00);

    let transparent =
        compute_transparent_txid_digest(&prevouts_digest, &sequence_digest, &outputs_digest);
    let mut txid = compute_zip244_txid_digest(
        &header_digest,
        &transparent,
        &sapling_digest,
        &orchard_digest,
        network_upgrade,
    );
    txid.reverse();
    Ok((raw, hex::encode(txid)))
}

fn compute_transparent_txid_digest(
    prevouts: &[u8; 32],
    sequence: &[u8; 32],
    outputs: &[u8; 32],
) -> [u8; 32] {
    let mut transparent = Vec::with_capacity(96);
    transparent.extend(prevouts);
    transparent.extend(sequence);
    transparent.extend(outputs);
    blake2b_personalized(PERSONAL_TX_TRANSPARENT, &transparent)
}

// ── Sub-digests ───────────────────────────────────────────────────────────

fn compute_header_digest(expiry_height: u32, nu: ZcashNetworkUpgrade) -> [u8; 32] {
    let mut buf = Vec::with_capacity(20);
    let header = TX_VERSION_V5 | TX_VERSION_OVERWINTERED;
    buf.extend_from_slice(&header.to_le_bytes());
    buf.extend_from_slice(&nu.version_group_id.to_le_bytes());
    buf.extend_from_slice(&nu.consensus_branch_id.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes()); // nLockTime
    buf.extend_from_slice(&expiry_height.to_le_bytes());
    blake2b_personalized(PERSONAL_TX_HEADERS, &buf)
}

fn compute_prevouts_digest(utxos: &[UtxoInput]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(36 * utxos.len());
    for utxo in utxos {
        buf.extend_from_slice(&utxo.txid.wire_bytes());
        buf.extend_from_slice(&utxo.vout.to_le_bytes());
    }
    blake2b_personalized(PERSONAL_TX_PREVOUTS, &buf)
}

fn compute_amounts_digest(utxos: &[UtxoInput]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(8 * utxos.len());
    for utxo in utxos {
        buf.extend_from_slice(&utxo.value.to_le_bytes());
    }
    blake2b_personalized(PERSONAL_TX_PER_INPUT_AMOUNTS, &buf)
}

fn compute_scripts_digest(utxos: &[UtxoInput]) -> [u8; 32] {
    let mut buf = Vec::new();
    for utxo in utxos {
        buf.extend_from_slice(&varint(utxo.script_pubkey.len()));
        buf.extend_from_slice(&utxo.script_pubkey);
    }
    blake2b_personalized(PERSONAL_TX_PER_INPUT_SCRIPTS, &buf)
}

fn compute_sequence_digest(n_inputs: usize) -> [u8; 32] {
    let mut buf = Vec::with_capacity(4 * n_inputs);
    for _ in 0..n_inputs {
        buf.extend_from_slice(&0xffff_ffffu32.to_le_bytes());
    }
    blake2b_personalized(PERSONAL_TX_SEQUENCE, &buf)
}

fn compute_outputs_digest(outputs: &[(Vec<u8>, u64)]) -> [u8; 32] {
    let mut buf = Vec::new();
    for (script, value) in outputs {
        buf.extend_from_slice(&value.to_le_bytes());
        buf.extend_from_slice(&varint(script.len()));
        buf.extend_from_slice(script);
    }
    blake2b_personalized(PERSONAL_TX_TRANSPARENT_OUTPUTS, &buf)
}

fn compute_txin_sig_digest(utxo: &UtxoInput) -> [u8; 32] {
    // ZIP-244 txin_sig_digest preimage:
    //   prevout (36) || value (8) || script_pubkey (with varint length) ||
    //   nSequence (4). Hash type belongs only in transparent_sig_digest.
    let mut buf = Vec::new();
    buf.extend_from_slice(&utxo.txid.wire_bytes());
    buf.extend_from_slice(&utxo.vout.to_le_bytes());
    buf.extend_from_slice(&utxo.value.to_le_bytes());
    buf.extend_from_slice(&varint(utxo.script_pubkey.len()));
    buf.extend_from_slice(&utxo.script_pubkey);
    buf.extend_from_slice(&0xffff_ffffu32.to_le_bytes()); // nSequence
    blake2b_personalized(PERSONAL_TX_SIG_DIGEST, &buf)
}

#[allow(clippy::too_many_arguments)]
fn compute_transparent_sig_digest(
    prevouts_digest: &[u8; 32],
    amounts_digest: &[u8; 32],
    scripts_digest: &[u8; 32],
    sequence_digest: &[u8; 32],
    outputs_digest: &[u8; 32],
    txin_sig_digest: &[u8; 32],
) -> [u8; 32] {
    let mut combined = Vec::with_capacity(6 * 32 + 1);
    combined.push(SIGHASH_ALL as u8);
    combined.extend_from_slice(prevouts_digest);
    combined.extend_from_slice(amounts_digest);
    combined.extend_from_slice(scripts_digest);
    combined.extend_from_slice(sequence_digest);
    combined.extend_from_slice(outputs_digest);
    combined.extend_from_slice(txin_sig_digest);
    blake2b_personalized(PERSONAL_TX_TRANSPARENT, &combined)
}

fn compute_empty_sapling_digest() -> [u8; 32] {
    blake2b_personalized(PERSONAL_TX_SAPLING, &[])
}

fn compute_empty_orchard_digest() -> [u8; 32] {
    blake2b_personalized(PERSONAL_TX_ORCHARD, &[])
}

fn compute_zip244_txid_digest(
    header: &[u8; 32],
    transparent: &[u8; 32],
    sapling: &[u8; 32],
    orchard: &[u8; 32],
    nu: ZcashNetworkUpgrade,
) -> [u8; 32] {
    // Personalisation includes the consensus branch id in the trailing bytes:
    // "ZcashTxHash_" + LE-bytes(branch_id).
    let mut personal = [0u8; 16];
    personal[..PERSONAL_TX_TXID_BASE.len()].copy_from_slice(PERSONAL_TX_TXID_BASE);
    personal[12..16].copy_from_slice(&nu.consensus_branch_id.to_le_bytes());

    let mut buf = Vec::with_capacity(4 * 32);
    buf.extend_from_slice(header);
    buf.extend_from_slice(transparent);
    buf.extend_from_slice(sapling);
    buf.extend_from_slice(orchard);
    blake2b_personalized(&personal, &buf)
}

#[cfg(test)]
mod zip244_tests {
    use super::*;

    /// Three inputs on two keys: each signature is its own key's, over the
    /// ZIP-244 digest of its own input (the digest the reference vector
    /// below pins), and a key that does not own its input signs nothing.
    #[test]
    fn each_input_signs_with_the_key_of_the_address_it_pays() {
        let secp = secp256k1::Secp256k1::new();
        let keys = [[3u8; 32], [4u8; 32]];
        let public: Vec<[u8; 33]> = keys
            .iter()
            .map(|key| {
                secp256k1::PublicKey::from_secret_key(
                    &secp,
                    &secp256k1::SecretKey::from_slice(key).unwrap(),
                )
                .serialize()
            })
            .collect();
        let script =
            |owner: usize| p2pkh_script(&crate::derivation::bitcoin::hash160(&public[owner]));
        let owners = [0usize, 1, 0];
        let inputs: Vec<_> = owners
            .iter()
            .enumerate()
            .map(|(index, owner)| {
                UtxoInput::fixture(
                    &format!("{index:02x}").repeat(32),
                    index as u32,
                    100_000,
                    script(*owner),
                )
            })
            .collect();
        let outputs = vec![(script(1), 150_000), (script(0), 140_000)];
        let signing: Vec<&[u8]> = owners.iter().map(|owner| keys[*owner].as_slice()).collect();
        let upgrade = ZcashNetworkUpgrade::NU5;
        let (raw, _) = sign_transaction(&inputs, &signing, &outputs, 2_000_040, upgrade).unwrap();
        // Header 20 bytes, then the input count.
        let mut at = 21;
        for (index, owner) in owners.iter().enumerate() {
            at += 36;
            let script_len = usize::from(raw[at]);
            let script_sig = &raw[at + 1..at + 1 + script_len];
            let der_len = usize::from(script_sig[0]);
            let der = &script_sig[1..der_len];
            assert_eq!(script_sig[der_len], SIGHASH_ALL as u8);
            assert_eq!(&script_sig[der_len + 2..], public[*owner]);
            let transparent = compute_transparent_sig_digest(
                &compute_prevouts_digest(&inputs),
                &compute_amounts_digest(&inputs),
                &compute_scripts_digest(&inputs),
                &compute_sequence_digest(inputs.len()),
                &compute_outputs_digest(&outputs),
                &compute_txin_sig_digest(&inputs[index]),
            );
            let digest = compute_zip244_txid_digest(
                &compute_header_digest(2_000_040, upgrade),
                &transparent,
                &compute_empty_sapling_digest(),
                &compute_empty_orchard_digest(),
                upgrade,
            );
            secp.verify_ecdsa(
                &secp256k1::Message::from_digest(digest),
                &secp256k1::ecdsa::Signature::from_der(der).unwrap(),
                &secp256k1::PublicKey::from_slice(&public[*owner]).unwrap(),
            )
            .unwrap();
            at += 1 + script_len + 4;
        }
        let swapped: Vec<&[u8]> = owners
            .iter()
            .map(|owner| keys[1 - owner].as_slice())
            .collect();
        assert!(sign_transaction(&inputs, &swapped, &outputs, 2_000_040, upgrade).is_err());
        assert!(sign_transaction(&inputs, &signing[..2], &outputs, 2_000_040, upgrade).is_err());
    }
    #[test]
    fn transparent_signature_and_txid_match_official_python_reference() {
        // Generated with zcash/zcash-test-vectors zip_0244.py signature_digest
        // and txid_digest (NU6.2), not with the Rust implementation under test.
        let mut key = [0; 32];
        key[31] = 1;
        let script = hex::decode("76a914751e76e8199196d454941c45d1b3a323f1433bd688ac").unwrap();
        let inputs = vec![UtxoInput::fixture(
            &"11".repeat(32),
            2,
            1_000_000,
            script.clone(),
        )];
        let outputs = vec![(script.clone(), 100_000), (script, 890_000)];
        let (raw, txid) = sign_transaction(
            &inputs,
            &[&key],
            &outputs,
            3_400_040,
            ZcashNetworkUpgrade {
                version_group_id: 0x26a7_270a,
                consensus_branch_id: 0x5437_f330,
            },
        )
        .unwrap();
        assert_eq!(
            txid,
            "3fabcec39a66c0be46b8b0232a1065d9fbafcd2186afd67428b97fd88c2e316a"
        );
        // Header 20, input count 1, outpoint 36, script length 1, signature push 1.
        let sig_len = usize::from(raw[58]);
        assert_eq!(raw[59 + sig_len - 1], 1);
        let sig = secp256k1::ecdsa::Signature::from_der(&raw[59..59 + sig_len - 1]).unwrap();
        let digest =
            hex::decode("d011c516e0ae1972bf7ba228d4fb783ab71c72008b2080afec2e661babe6d479")
                .unwrap();
        let secp = secp256k1::Secp256k1::new();
        let public = secp256k1::PublicKey::from_secret_key(
            &secp,
            &secp256k1::SecretKey::from_slice(&key).unwrap(),
        );
        secp.verify_ecdsa(
            &secp256k1::Message::from_digest_slice(&digest).unwrap(),
            &sig,
            &public,
        )
        .unwrap();
        assert!(
            sign_transaction(
                &inputs,
                &[&[2; 32]],
                &outputs,
                3_400_040,
                ZcashNetworkUpgrade::NU5
            )
            .is_err()
        );
    }

    /// A transparent payment mined under NU7 (`zcash-nu7-transactions.json`):
    /// core's ZIP-244 digests of what its bytes say give the network's txid,
    /// and its signature verifies over core's digest of its input.
    #[test]
    fn a_mainnet_nu7_transfer_hashes_and_verifies_under_core_s_digests() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/zcash-nu7-transactions.json"
        ))
        .unwrap();
        let vector = &fixture["transparent"];
        let raw = hex::decode(vector["hex"].as_str().unwrap()).unwrap();
        let word = |at: usize| u32::from_le_bytes(raw[at..at + 4].try_into().unwrap());
        assert_eq!(word(0), TX_VERSION_V5 | TX_VERSION_OVERWINTERED);
        let upgrade = ZcashNetworkUpgrade {
            version_group_id: word(4),
            consensus_branch_id: word(8),
        };
        assert_eq!(upgrade.version_group_id, 0x26a7_270a);
        assert_eq!(upgrade.consensus_branch_id, 0x7719_0ad9);
        let height = u32::try_from(vector["height"].as_u64().unwrap()).unwrap();
        assert_eq!(
            crate::registry::Chain::Zcash.zcash_consensus_branch(height),
            Ok(upgrade.consensus_branch_id)
        );
        assert_eq!(word(12), 0, "lock time");
        let expiry = word(16);
        assert_eq!(u64::from(expiry), vector["expiry_height"].as_u64().unwrap());
        // Single-byte counts and lengths: what this payment has.
        let spent = vector["spent"].as_array().unwrap();
        assert_eq!(usize::from(raw[20]), spent.len());
        let mut at = 21;
        let mut inputs = Vec::new();
        let mut script_sigs = Vec::new();
        for output in spent {
            let mut txid = raw[at..at + 32].to_vec();
            txid.reverse();
            let vout = word(at + 32);
            let length = usize::from(raw[at + 36]);
            script_sigs.push(raw[at + 37..at + 37 + length].to_vec());
            at += 37 + length;
            assert_eq!(word(at), 0xffff_ffff, "sequence");
            at += 4;
            inputs.push(UtxoInput::fixture(
                &hex::encode(txid),
                vout,
                output["value"].as_u64().unwrap(),
                hex::decode(output["script_pubkey"].as_str().unwrap()).unwrap(),
            ));
        }
        let mut outputs = Vec::new();
        for _ in 0..raw[at] {
            let value = u64::from_le_bytes(raw[at + 1..at + 9].try_into().unwrap());
            let length = usize::from(raw[at + 9]);
            outputs.push((raw[at + 10..at + 10 + length].to_vec(), value));
            at += 9 + length;
        }
        // No Sapling spends or outputs, no Orchard actions.
        assert_eq!(&raw[at + 1..], [0, 0, 0]);

        let header = compute_header_digest(expiry, upgrade);
        let (prevouts, sequence, outputs_digest) = (
            compute_prevouts_digest(&inputs),
            compute_sequence_digest(inputs.len()),
            compute_outputs_digest(&outputs),
        );
        let mut txid = compute_zip244_txid_digest(
            &header,
            &compute_transparent_txid_digest(&prevouts, &sequence, &outputs_digest),
            &compute_empty_sapling_digest(),
            &compute_empty_orchard_digest(),
            upgrade,
        );
        txid.reverse();
        assert_eq!(hex::encode(txid), vector["txid"].as_str().unwrap());

        let secp = secp256k1::Secp256k1::verification_only();
        for (input, script_sig) in inputs.iter().zip(&script_sigs) {
            let signature_length = usize::from(script_sig[0]);
            let (signature, sighash_type) =
                script_sig[1..1 + signature_length].split_at(signature_length - 1);
            assert_eq!(sighash_type, [SIGHASH_ALL as u8]);
            let public = &script_sig[2 + signature_length..];
            let digest = compute_zip244_txid_digest(
                &header,
                &compute_transparent_sig_digest(
                    &prevouts,
                    &compute_amounts_digest(&inputs),
                    &compute_scripts_digest(&inputs),
                    &sequence,
                    &outputs_digest,
                    &compute_txin_sig_digest(input),
                ),
                &compute_empty_sapling_digest(),
                &compute_empty_orchard_digest(),
                upgrade,
            );
            secp.verify_ecdsa(
                &secp256k1::Message::from_digest(digest),
                &secp256k1::ecdsa::Signature::from_der(signature).unwrap(),
                &secp256k1::PublicKey::from_slice(public).unwrap(),
            )
            .unwrap();
        }
    }
}
