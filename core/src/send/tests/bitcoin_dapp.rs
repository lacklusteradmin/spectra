//! A dapp's PSBT, signed against bitcoinjs-lib's
//! (`tests/vectors/generate-bitcoin-psbt-vectors.cjs`).

use super::*;
use bitcoin::consensus::{deserialize, serialize};
use serde_json::Value;

struct Case {
    psbt: Psbt,
    prevouts: Vec<TxOut>,
    signed: Vec<Value>,
    keys: Vec<Vec<u8>>,
}

fn cases() -> Vec<Case> {
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/bitcoin-psbts.json")).unwrap();
    let keys: Vec<Vec<u8>> = vectors["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| hex::decode(key.as_str().unwrap()).unwrap())
        .collect();
    vectors["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| Case {
            psbt: decode(case["psbt"].as_str().unwrap()).unwrap(),
            prevouts: case["prevouts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|prevout| {
                    let tx: Transaction =
                        deserialize(&hex::decode(prevout["hex"].as_str().unwrap()).unwrap())
                            .unwrap();
                    assert_eq!(tx.compute_txid().to_string(), prevout["txid"]);
                    tx.output[prevout["vout"].as_u64().unwrap() as usize].clone()
                })
                .collect(),
            signed: case["signed"].as_array().unwrap().clone(),
            keys: keys.clone(),
        })
        .collect()
}

/// Each script keys 0 and 1, the wallet's, own, and the key that owns it.
fn wallet_key(case: &Case, script: &[u8]) -> Option<Vec<u8>> {
    case.keys[..2].iter().find_map(|key| {
        let (_, public) = public_key(key).unwrap();
        [
            InputKind::P2pkh,
            InputKind::P2wpkh,
            InputKind::NestedP2wpkh,
            InputKind::P2tr,
        ]
        .into_iter()
        .any(|kind| kind.script(&public).as_bytes() == script)
        .then(|| key.clone())
    })
}

fn sign_all(case: &Case, finalize: bool) -> (Psbt, Vec<WalletInput>) {
    let inputs = wallet_inputs(
        &case.psbt,
        &case.prevouts,
        |script| wallet_key(case, script).is_some(),
        None,
    )
    .unwrap();
    let keys: Vec<Vec<u8>> = inputs
        .iter()
        .map(|input| wallet_key(case, case.prevouts[input.index].script_pubkey.as_bytes()).unwrap())
        .collect();
    let mut psbt = case.psbt.clone();
    sign(
        &mut psbt,
        &case.prevouts,
        &inputs,
        &keys.iter().map(Vec::as_slice).collect::<Vec<_>>(),
        finalize,
    )
    .unwrap();
    (psbt, inputs)
}

#[test]
fn a_wallet_signs_and_finalizes_its_own_inputs_as_bitcoinjs_does() {
    for case in cases() {
        let (psbt, inputs) = sign_all(&case, true);
        let indices: Vec<u64> = case
            .signed
            .iter()
            .map(|signed| signed["index"].as_u64().unwrap())
            .collect();
        assert_eq!(
            inputs
                .iter()
                .map(|input| input.index as u64)
                .collect::<Vec<_>>(),
            indices
        );
        for (signed, input) in case.signed.iter().zip(&inputs) {
            let finalized = &psbt.inputs[input.index];
            assert!(finalized.partial_sigs.is_empty() && finalized.sighash_type.is_none());
            if let Some(sighash) = signed["sighash"].as_str() {
                // A Schnorr signature over BIP341's sighash, by the output key.
                let witness = finalized.final_script_witness.as_ref().unwrap();
                let signature = bitcoin::taproot::Signature::from_slice(&witness[0]).unwrap();
                let key = bitcoin::secp256k1::XOnlyPublicKey::from_slice(
                    &hex::decode(signed["outputKey"].as_str().unwrap()).unwrap(),
                )
                .unwrap();
                let digest: [u8; 32] = hex::decode(sighash).unwrap().try_into().unwrap();
                Secp256k1::verification_only()
                    .verify_schnorr(&signature.signature, &Message::from_digest(digest), &key)
                    .unwrap();
                assert_eq!(finalized.final_script_sig, None);
                continue;
            }
            assert_eq!(
                finalized
                    .final_script_sig
                    .as_ref()
                    .map(|script| hex::encode(script.as_bytes()))
                    .unwrap_or_default(),
                signed["finalScriptSig"]
            );
            assert_eq!(
                finalized
                    .final_script_witness
                    .as_ref()
                    .map(|witness| hex::encode(serialize(witness)))
                    .unwrap_or_default(),
                signed["finalScriptWitness"]
            );
        }
        // Another wallet's input is left as it was, so nothing is broadcast.
        assert!(extract(&psbt).is_err());
    }
}

#[test]
fn unfinalized_a_signature_waits_beside_the_others() {
    let case = cases().remove(0);
    let (psbt, inputs) = sign_all(&case, false);
    for input in &inputs {
        assert_eq!(psbt.inputs[input.index].partial_sigs.len(), 1);
        assert_eq!(psbt.inputs[input.index].final_script_witness, None);
    }
    assert!(psbt.inputs[2].redeem_script.is_some());
}

#[test]
fn an_input_the_wallet_cannot_review_is_never_signed() {
    let case = cases().remove(0);
    let owns = |script: &[u8]| wallet_key(&case, script).is_some();
    let refused = |psbt: &Psbt, requested: Option<&[usize]>| {
        wallet_inputs(psbt, &case.prevouts, owns, requested)
            .unwrap_err()
            .to_string()
    };
    // Another wallet's input, named to sign.
    assert!(refused(&case.psbt, Some(&[1])).contains("not this wallet's"));
    // An amount the network does not give.
    let mut stated = case.psbt.clone();
    stated.inputs[0].witness_utxo.as_mut().unwrap().value = bitcoin::Amount::from_sat(1);
    assert!(refused(&stated, None).contains("states an amount"));
    // A hash that leaves outputs open.
    for asked in [
        EcdsaSighashType::None,
        EcdsaSighashType::SinglePlusAnyoneCanPay,
    ] {
        let mut open = case.psbt.clone();
        open.inputs[0].sighash_type = Some(asked.into());
        assert!(refused(&open, None).contains("SIGHASH_ALL"));
    }
    // Nothing of the wallet's.
    assert!(
        wallet_inputs(&case.psbt, &case.prevouts, |_| false, None)
            .unwrap_err()
            .to_string()
            .contains("no input of this wallet's")
    );
    // A Taproot input with a script tree.
    let taproot = cases().remove(1);
    let mut tree = taproot.psbt.clone();
    tree.inputs[0].tap_merkle_root = Some(bitcoin::TapNodeHash::all_zeros());
    assert!(
        wallet_inputs(
            &tree,
            &taproot.prevouts,
            |script| wallet_key(&taproot, script).is_some(),
            None
        )
        .unwrap_err()
        .to_string()
        .contains("key path")
    );
}

#[test]
fn a_psbt_reads_from_hex_or_base64() {
    let case = cases().remove(0);
    let hex_text = hex::encode(case.psbt.serialize());
    assert_eq!(decode(&hex_text).unwrap(), case.psbt);
    assert!(decode("cHNidP8=").is_err());
}
