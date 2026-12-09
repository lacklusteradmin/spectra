//! Silent payment sends against BIP-352's own test vectors
//! (`silent-payment-sends.json`).

use super::*;
use std::str::FromStr;

fn cases() -> Vec<serde_json::Value> {
    let fixture: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/silent-payment-sends.json"
        ))
        .unwrap(),
    )
    .unwrap();
    fixture["cases"].as_array().unwrap().clone()
}

/// Every case's recipients read as their scan and spend keys, and the
/// outputs derived from its eligible inputs are one of the sets the BIP
/// accepts; where it says sending fails, it is refused.
#[test]
fn every_bip352_send_pays_the_outputs_the_bip_derives() {
    let secp = Secp256k1::new();
    let cases = cases();
    assert_eq!(cases.len(), 28);
    for case in cases {
        let comment = case["comment"].as_str().unwrap();
        let outpoints: Vec<OutPoint> = case["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|input| OutPoint {
                txid: bitcoin::Txid::from_str(input["txid"].as_str().unwrap()).unwrap(),
                vout: input["vout"].as_u64().unwrap() as u32,
            })
            .collect();
        // The inputs the BIP counts: each key whose public key it lists,
        // a Taproot one's by its X coordinate, each listing once.
        let mut eligible: Vec<String> = case["eligibleKeys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|key| key.as_str().unwrap().to_string())
            .collect();
        let keys: Vec<(SecretKey, bool)> = case["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|input| {
                let key = SecretKey::from_str(input["privateKey"].as_str().unwrap()).unwrap();
                let taproot = input["script"].as_str().unwrap().starts_with("5120");
                let public = key.public_key(&secp).serialize();
                let listed = eligible.iter().position(|listed| {
                    let listed = hex::decode(listed).unwrap();
                    if taproot {
                        listed[1..] == public[1..]
                    } else {
                        listed == public
                    }
                })?;
                eligible.remove(listed);
                Some((key, taproot))
            })
            .collect();
        assert!(eligible.is_empty(), "{comment}");
        let mut recipients = Vec::new();
        for recipient in case["recipients"].as_array().unwrap() {
            let address = parse(Chain::Bitcoin, recipient["address"].as_str().unwrap())
                .unwrap_or_else(|| panic!("{comment}"));
            assert_eq!(
                hex::encode(address.scan.serialize()),
                recipient["scanKey"].as_str().unwrap()
            );
            assert_eq!(
                hex::encode(address.spend.serialize()),
                recipient["spendKey"].as_str().unwrap()
            );
            for _ in 0..recipient["count"].as_u64().unwrap() {
                recipients.push(address);
            }
        }
        let accepted: Vec<std::collections::BTreeSet<String>> = case["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|set| {
                set.as_array()
                    .unwrap()
                    .iter()
                    .map(|key| key.as_str().unwrap().to_string())
                    .collect()
            })
            .collect();
        let derived = output_keys(&outpoints, &keys, &recipients);
        if accepted.iter().all(std::collections::BTreeSet::is_empty) {
            assert!(derived.is_err(), "{comment}");
            continue;
        }
        let derived: std::collections::BTreeSet<String> = derived
            .unwrap_or_else(|error| panic!("{comment}: {error}"))
            .iter()
            .map(|key| hex::encode(key.serialize()))
            .collect();
        assert!(accepted.contains(&derived), "{comment}: {derived:?}");
    }
}

/// An address reads only on its own network, in bech32m, at version 0 with
/// exactly its two keys; a later version reads its first 66 bytes, and
/// version 31 none.
#[test]
fn a_silent_payment_address_reads_only_on_its_network_and_version() {
    use bech32::primitives::iter::{ByteIterExt, Fe32IterExt};
    use bech32::{Bech32, Bech32m, Fe32, Hrp};
    let address = cases()[0]["recipients"][0]["address"]
        .as_str()
        .unwrap()
        .to_string();
    let keys = parse(Chain::Bitcoin, &address).unwrap();
    assert_eq!(parse(Chain::Bitcoin, &address.to_uppercase()), Some(keys));
    assert_eq!(parse(Chain::BitcoinTestnet, &address), None);
    assert_eq!(parse(Chain::Litecoin, &address), None);
    let mut payload = keys.scan.serialize().to_vec();
    payload.extend(keys.spend.serialize());
    let encode = |hrp: &str, version: u8, payload: &[u8], bech32m: bool| -> String {
        let hrp = Hrp::parse(hrp).unwrap();
        let version = Fe32::try_from(version).unwrap();
        let fes = payload.iter().copied().bytes_to_fes();
        if bech32m {
            fes.with_checksum::<Bech32m>(&hrp)
                .with_witness_version(version)
                .chars()
                .collect()
        } else {
            fes.with_checksum::<Bech32>(&hrp)
                .with_witness_version(version)
                .chars()
                .collect()
        }
    };
    assert_eq!(encode("sp", 0, &payload, true), address);
    let mut longer = payload.clone();
    longer.push(7);
    assert_eq!(parse(Chain::Bitcoin, &encode("sp", 0, &longer, true)), None);
    assert_eq!(
        parse(Chain::Bitcoin, &encode("sp", 0, &payload[..65], true)),
        None
    );
    assert_eq!(
        parse(Chain::Bitcoin, &encode("sp", 1, &longer, true)),
        Some(keys)
    );
    assert_eq!(
        parse(Chain::Bitcoin, &encode("sp", 31, &payload, true)),
        None
    );
    assert_eq!(
        parse(Chain::Bitcoin, &encode("sp", 0, &payload, false)),
        None
    );
    let testnet = encode("tsp", 0, &payload, true);
    for chain in [
        Chain::BitcoinTestnet,
        Chain::BitcoinTestnet4,
        Chain::BitcoinSignet,
    ] {
        assert_eq!(parse(chain, &testnet), Some(keys), "{chain}");
    }
    assert_eq!(parse(Chain::Bitcoin, &testnet), None);
}

/// A reviewed transfer signs each silent payment's output as the BIP
/// derives it: from the BIP's own P2PKH inputs to its expected key, and
/// from a Taproot input through the key its BIP-86 tweak gives the output
/// it spends. A pending output no silent payment names, or one on a
/// network whose signer derives none, is refused.
#[test]
fn a_transfer_pays_each_silent_payment_the_key_its_inputs_derive() {
    use crate::api::utxo::UtxoInput;
    use crate::send::account_utxo::{
        AccountProtocol, PreparedAccountTransfer, SilentPaymentOutput,
    };
    use crate::send::stages::{UtxoPreparedInput, UtxoSendSource};
    use zeroize::Zeroizing;
    let input = |txid: &str, vout: u32, script: Vec<u8>| UtxoPreparedInput {
        source: UtxoSendSource {
            address: format!("{txid}:{vout}"),
            derivation_path: None,
            script_pubkey: script.clone(),
        },
        utxo: UtxoInput::fixture(txid, vout, 50_000, script),
    };
    let signed_outputs = |prepared: &PreparedAccountTransfer, keys: &[Zeroizing<Vec<u8>>]| {
        let signed = prepared.sign(Chain::Bitcoin, keys).unwrap();
        let raw = signed.payload.raw_hex().unwrap().to_string();
        let tx: bitcoin::Transaction =
            bitcoin::consensus::deserialize(&hex::decode(raw).unwrap()).unwrap();
        tx.output
            .into_iter()
            .map(|output| output.script_pubkey.to_bytes())
            .collect::<Vec<_>>()
    };

    let case = cases()
        .into_iter()
        .find(|case| case["comment"] == "Simple send: two inputs")
        .unwrap();
    let address = case["recipients"][0]["address"]
        .as_str()
        .unwrap()
        .to_string();
    let inputs: Vec<_> = case["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|vin| {
            input(
                vin["txid"].as_str().unwrap(),
                vin["vout"].as_u64().unwrap() as u32,
                hex::decode(vin["script"].as_str().unwrap()).unwrap(),
            )
        })
        .collect();
    let keys: Vec<_> = case["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|vin| Zeroizing::new(hex::decode(vin["privateKey"].as_str().unwrap()).unwrap()))
        .collect();
    let change = inputs[0].utxo.script_pubkey.clone();
    let prepared = PreparedAccountTransfer {
        inputs,
        outputs: vec![(PENDING_OUTPUT.to_vec(), 60_000), (change.clone(), 39_000)],
        fee: 1_000,
        protocol: AccountProtocol::Bitcoin,
        silent_payments: vec![SilentPaymentOutput {
            output: 0,
            address: address.clone(),
        }],
    };
    let outputs = signed_outputs(&prepared, &keys);
    assert_eq!(
        hex::encode(&outputs[0]),
        format!("5120{}", case["outputs"][0][0].as_str().unwrap())
    );
    assert_eq!(outputs[1], change);

    // A Taproot input's key is its BIP-86 output key's, as its script pays.
    let secp = Secp256k1::new();
    let internal = SecretKey::from_slice(&[0x11; 32]).unwrap();
    let tweaked = {
        use bitcoin::key::TapTweak;
        bitcoin::secp256k1::Keypair::from_secret_key(&secp, &internal)
            .tap_tweak(&secp, None)
            .to_keypair()
            .secret_key()
    };
    let mut taproot_script = vec![0x51, 0x20];
    taproot_script.extend(tweaked.x_only_public_key(&secp).0.serialize());
    let witness = SecretKey::from_slice(&[0x22; 32]).unwrap();
    let wpkh = bitcoin::ScriptBuf::new_p2wpkh(
        &bitcoin::CompressedPublicKey(witness.public_key(&secp)).wpubkey_hash(),
    )
    .to_bytes();
    let taproot_txid = "aa".repeat(32);
    let witness_txid = "bb".repeat(32);
    let mut prepared = PreparedAccountTransfer {
        inputs: vec![
            input(&taproot_txid, 1, taproot_script),
            input(&witness_txid, 0, wpkh),
        ],
        outputs: vec![(change.clone(), 30_000), (PENDING_OUTPUT.to_vec(), 69_000)],
        fee: 1_000,
        protocol: AccountProtocol::Bitcoin,
        silent_payments: vec![SilentPaymentOutput {
            output: 1,
            address: address.clone(),
        }],
    };
    let keys = [
        Zeroizing::new(internal.secret_bytes().to_vec()),
        Zeroizing::new(witness.secret_bytes().to_vec()),
    ];
    let expected = output_keys(
        &[
            OutPoint {
                txid: bitcoin::Txid::from_str(&taproot_txid).unwrap(),
                vout: 1,
            },
            OutPoint {
                txid: bitcoin::Txid::from_str(&witness_txid).unwrap(),
                vout: 0,
            },
        ],
        &[(tweaked, true), (witness, false)],
        &[parse(Chain::Bitcoin, &address).unwrap()],
    )
    .unwrap();
    let outputs = signed_outputs(&prepared, &keys);
    assert_eq!(outputs[1][2..], expected[0].serialize());

    // A pending output the transfer does not name, a named one that is not
    // pending, and a silent payment the legacy signer would send to no key.
    prepared.silent_payments.clear();
    assert!(prepared.validate().is_err());
    prepared.silent_payments = vec![SilentPaymentOutput { output: 0, address }];
    assert!(prepared.validate().is_err());
    prepared.outputs.swap(0, 1);
    prepared.outputs[0].1 = 69_000;
    prepared.outputs[1].1 = 30_000;
    assert!(prepared.validate().is_ok());
    prepared.protocol = AccountProtocol::LegacyP2pkh { fork_id: None };
    assert!(prepared.validate().is_err());
}
