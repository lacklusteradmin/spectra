//! Babylon staking against btc-staking-ts 2.8.6
//! (`tests/vectors/generate-babylon-staking-vectors.cjs`): every script,
//! output, transaction and signature hash byte for byte, the staker's
//! script-path signatures byte for byte (neither side adds auxiliary
//! randomness), and a delegation read from Babylon Genesis rebuilt and its
//! covenant signatures checked.

use bitcoin::consensus::encode::{deserialize, serialize_hex};
use bitcoin::hashes::Hash as _;
use bitcoin::secp256k1::{Secp256k1, SecretKey};
use bitcoin::{OutPoint, ScriptBuf, Transaction};
use serde_json::Value;

use super::script::{DelegationKeys, timelock_script};
use super::tx::{self, DelegationTerms, WithdrawalPath};
use super::{
    PreparedBabylonStake, PreparedRegistration, Staker, covenant_quorum, pop, registration,
    stakes_from, terms,
};
use crate::api::cosmos_rest::{BabylonStakingParams, btc_delegation, staking_params};
use crate::api::utxo::{Txid, UtxoInput};
use crate::send::stages::{UtxoPreparedInput, UtxoSendSource};

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/babylon-staking.json")).unwrap()
}

fn bytes(value: &Value) -> Vec<u8> {
    hex::decode(value.as_str().unwrap()).unwrap()
}

fn key(value: &Value) -> [u8; 32] {
    bytes(value).try_into().unwrap()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

fn params(fixture: &Value, case: &Value) -> BabylonStakingParams {
    let name = text(&case["params"]);
    let version = match name {
        "mainnet_v5" => 5,
        "s1" => 0,
        _ => 1,
    };
    staking_params(&fixture["params"][name], version).unwrap()
}

fn case_terms(fixture: &Value, case: &Value) -> DelegationTerms {
    terms(
        &params(fixture, case),
        key(&case["staker_btc_pk"]),
        case["finality_providers"]
            .as_array()
            .unwrap()
            .iter()
            .map(key)
            .collect(),
        case["staking_time"].as_u64().unwrap() as u32,
    )
    .unwrap()
}

fn secret(fixture: &Value, path: &Value) -> SecretKey {
    crate::derivation::bip32::phrase_key(text(&fixture["phrase"]), None, text(path)).unwrap()
}

fn staking_outpoint(case: &Value) -> OutPoint {
    OutPoint {
        txid: text(&case["staking"]["txid"]).parse().unwrap(),
        vout: 0,
    }
}

fn amount(case: &Value) -> u64 {
    case["amount_sat"].as_u64().unwrap()
}

fn staker_script(case: &Value) -> ScriptBuf {
    let address: bitcoin::Address<bitcoin::address::NetworkUnchecked> =
        text(&case["staker_address"]).parse().unwrap();
    address.assume_checked().script_pubkey()
}

/// The stake a case's review would hold: its selected coins, the staking
/// amount and its change back to the staker's address.
fn prepared(fixture: &Value, case: &Value) -> PreparedBabylonStake {
    let script = staker_script(case).to_bytes();
    let source = UtxoSendSource {
        address: text(&case["staker_address"]).into(),
        derivation_path: Some(text(&case["derivation_path"]).into()),
        script_pubkey: script.clone(),
    };
    let coins = case["staking"]["coins"].as_array().unwrap();
    let inputs: Vec<UtxoPreparedInput> = case["staking"]["selected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|selected| {
            let (txid, vout) = text(selected).split_once(':').unwrap();
            let coin = coins
                .iter()
                .find(|coin| {
                    text(&coin["txid"]) == txid && coin["vout"].as_u64() == vout.parse().ok()
                })
                .unwrap();
            UtxoPreparedInput {
                source: source.clone(),
                utxo: UtxoInput {
                    txid: txid.parse::<Txid>().unwrap(),
                    vout: vout.parse().unwrap(),
                    value: coin["value"].as_u64().unwrap(),
                    script_pubkey: bytes(&coin["script_pubkey"]),
                },
            }
        })
        .collect();
    let total: u64 = inputs.iter().map(|input| input.utxo.value).sum();
    let fee = case["staking"]["fee_sat"].as_u64().unwrap();
    let babylon = &case["babylon"];
    PreparedBabylonStake {
        params: params(fixture, case),
        staker: Staker {
            source,
            key: key(&case["staker_btc_pk"]),
        },
        finality_provider: key(&case["finality_providers"][0]),
        staking_time: case["staking_time"].as_u64().unwrap() as u32,
        amount: amount(case),
        inputs,
        change_script: script,
        change: total - amount(case) - fee,
        fee,
        fee_rate: case["staking"]["fee_rate"].to_string(),
        registration: PreparedRegistration {
            wallet_id: "babylon".into(),
            sender: text(&babylon["address"]).into(),
            chain_id: text(&babylon["chain_id"]).into(),
            account_number: babylon["account_number"].as_u64().unwrap(),
            sequence: babylon["sequence"].as_u64().unwrap(),
            gas_limit: babylon["gas_limit"].as_u64().unwrap(),
            fee: text(&babylon["fee"]).parse().unwrap(),
        },
    }
}

#[test]
fn timelock_scripts_push_minimal_numbers() {
    for entry in fixture()["timelock_scripts"].as_array().unwrap() {
        let script = timelock_script(
            &key(&entry["staker_btc_pk"]),
            entry["blocks"].as_u64().unwrap() as u16,
        )
        .unwrap();
        assert_eq!(
            hex::encode(script.as_bytes()),
            text(&entry["script"]),
            "{entry}"
        );
    }
}

#[test]
fn scripts_outputs_and_control_blocks_match_btc_staking_ts() {
    let fixture = fixture();
    assert_eq!(
        hex::encode(super::script::UNSPENDABLE_KEY),
        text(&fixture["internal_key"])
    );
    for case in fixture["cases"].as_array().unwrap() {
        let name = text(&case["name"]);
        let scripts = case_terms(&fixture, case).scripts().unwrap();
        for (label, script) in [
            ("timelock", &scripts.timelock),
            ("unbonding", &scripts.unbonding),
            ("slashing", &scripts.slashing),
            ("unbonding_timelock", &scripts.unbonding_timelock),
        ] {
            assert_eq!(
                hex::encode(script.as_bytes()),
                text(&case["scripts"][label]),
                "{name}: {label}"
            );
            assert_eq!(
                super::script::leaf_hash(script).to_string(),
                text(&case["leaf_hashes"][label]),
                "{name}: {label} leaf"
            );
        }
        for (label, output, leaves) in [
            (
                "staking_output",
                scripts.staking_output().unwrap(),
                vec![
                    ("timelock", &scripts.timelock),
                    ("unbonding", &scripts.unbonding),
                    ("slashing", &scripts.slashing),
                ],
            ),
            (
                "unbonding_output",
                scripts.unbonding_output().unwrap(),
                vec![
                    ("unbonding_timelock", &scripts.unbonding_timelock),
                    ("slashing", &scripts.slashing),
                ],
            ),
            (
                "slashing_change_output",
                scripts.slashing_change_output().unwrap(),
                vec![("unbonding_timelock", &scripts.unbonding_timelock)],
            ),
        ] {
            assert_eq!(
                hex::encode(output.script_pubkey().as_bytes()),
                text(&case[label]["script_pubkey"]),
                "{name}: {label}"
            );
            for (leaf, script) in leaves {
                assert_eq!(
                    hex::encode(output.control_block(script).unwrap().serialize()),
                    text(&case[label]["control_blocks"][leaf]),
                    "{name}: {label} {leaf}"
                );
            }
        }
    }
}

#[test]
fn staking_transaction_matches_and_keeps_its_id_once_signed() {
    let fixture = fixture();
    for case in fixture["cases"].as_array().unwrap() {
        let name = text(&case["name"]);
        let stake = prepared(&fixture, case);
        stake.validate().unwrap();
        let unsigned = stake.staking_transaction().unwrap();
        assert_eq!(
            serialize_hex(&unsigned),
            text(&case["staking"]["unsigned_tx"]),
            "{name}"
        );
        assert_eq!(
            stake.staking_txid().unwrap().to_string(),
            text(&case["staking"]["txid"]),
            "{name}"
        );

        // Signed by the wallet's own signer, the transaction keeps the id
        // Babylon registered; native SegWit signs to the same bytes.
        let secret = secret(&fixture, &case["derivation_path"]).secret_bytes();
        let outputs: Vec<_> = unsigned
            .output
            .iter()
            .map(|output| (output.script_pubkey.to_bytes(), output.value.to_sat()))
            .collect();
        let signed = crate::send::bitcoin::sign_inputs(
            &stake
                .inputs
                .iter()
                .map(|input| crate::send::bitcoin::SigningInput {
                    utxo: &input.utxo,
                    private_key: &secret,
                })
                .collect::<Vec<_>>(),
            &outputs,
            bitcoin::transaction::Version::TWO,
            bitcoin::Sequence::MAX,
        )
        .unwrap();
        let signed: Transaction = deserialize(&signed).unwrap();
        assert_eq!(signed.compute_txid(), unsigned.compute_txid(), "{name}");
        if text(&case["profile"]) == "nativeSegWit" {
            assert_eq!(
                serialize_hex(&signed),
                text(&case["staking"]["signed_tx"]),
                "{name}"
            );
        }
    }
}

#[test]
fn slashing_and_unbonding_transactions_and_staker_signatures_match() {
    let fixture = fixture();
    for case in fixture["cases"].as_array().unwrap() {
        let name = text(&case["name"]);
        let terms = case_terms(&fixture, case);
        let secret = secret(&fixture, &case["derivation_path"]);
        let staking = staking_outpoint(case);

        let unbonding = terms.unbonding(staking, amount(case)).unwrap();
        assert_eq!(
            serialize_hex(&unbonding.transaction),
            text(&case["unbonding"]["tx"]),
            "{name}"
        );
        assert_eq!(
            unbonding.transaction.compute_txid().to_string(),
            text(&case["unbonding"]["txid"]),
            "{name}"
        );
        let slashing = terms.staking_slashing(staking, amount(case)).unwrap();
        let unbonding_slashing = terms.unbonding_slashing(&unbonding.transaction).unwrap();
        for (label, spend) in [
            ("slashing", &slashing),
            ("unbonding_slashing", &unbonding_slashing),
            ("unbonding", &unbonding),
        ] {
            if label != "unbonding" {
                assert_eq!(
                    serialize_hex(&spend.transaction),
                    text(&case[label]["tx"]),
                    "{name}: {label}"
                );
            }
            let sighash = spend.sighash().unwrap();
            assert_eq!(
                hex::encode(sighash),
                text(&case[label]["sighash"]),
                "{name}: {label}"
            );
            assert_eq!(
                hex::encode(tx::sign(&secret, sighash)),
                text(&case[label]["staker_signature"]),
                "{name}: {label} signature"
            );
        }
    }
}

#[test]
fn unbonding_with_a_covenant_quorum_matches() {
    let fixture = fixture();
    let mut finished = 0;
    for case in fixture["cases"].as_array().unwrap() {
        let Some(signatures) = case["unbonding"]["covenant_signatures"].as_array() else {
            continue;
        };
        let name = text(&case["name"]);
        let params = params(&fixture, case);
        let terms = case_terms(&fixture, case);
        let spend = terms
            .unbonding(staking_outpoint(case), amount(case))
            .unwrap();
        let sighash = spend.sighash().unwrap();
        let listed: Vec<_> = signatures
            .iter()
            .map(|entry| crate::api::cosmos_rest::CovenantSignature {
                key: key(&entry["pk"]),
                signature: bytes(&entry["sig"]).try_into().unwrap(),
            })
            .collect();
        let quorum = covenant_quorum(&params, &listed, sighash).unwrap();
        let staker = tx::sign(&secret(&fixture, &case["derivation_path"]), sighash);
        let stack = terms
            .unbonding_stack(
                staker,
                &quorum
                    .iter()
                    .map(|signature| (signature.key, signature.signature))
                    .collect::<Vec<_>>(),
            )
            .unwrap();
        assert_eq!(
            serialize_hex(&spend.witnessed(stack)),
            text(&case["unbonding"]["signed_tx"]),
            "{name}"
        );
        finished += 1;
    }
    assert_eq!(finished, 2);
}

#[test]
fn withdrawals_match_on_every_path() {
    let fixture = fixture();
    for case in fixture["cases"].as_array().unwrap() {
        let name = text(&case["name"]);
        let terms = case_terms(&fixture, case);
        let secret = secret(&fixture, &case["derivation_path"]);
        let destination = staker_script(case);
        let unbonding = terms
            .unbonding_transaction(staking_outpoint(case), amount(case))
            .unwrap();
        let slashing = terms
            .slashing_transaction(staking_outpoint(case), amount(case))
            .unwrap();
        for (label, path, spent, value) in [
            (
                "early_unbonded",
                WithdrawalPath::Unbonded,
                OutPoint {
                    txid: unbonding.compute_txid(),
                    vout: 0,
                },
                unbonding.output[0].value.to_sat(),
            ),
            (
                "staking_expired",
                WithdrawalPath::Expired,
                staking_outpoint(case),
                amount(case),
            ),
            (
                "slashing",
                WithdrawalPath::Slashed,
                OutPoint {
                    txid: slashing.compute_txid(),
                    vout: 1,
                },
                slashing.output[1].value.to_sat(),
            ),
        ] {
            let expected = &case["withdrawals"][label];
            // btc-staking-ts prices every withdrawal at one fixed size
            // estimate (129 vB, short of an expiry's deeper control block);
            // core prices it at the exact size, checked below against the
            // signed transaction. The fee is the fixture's.
            let vsize = terms.withdrawal_vsize(path, &destination).unwrap();
            let fee = expected["fee_sat"].as_u64().unwrap();
            let spend = terms
                .withdrawal(path, spent, value, destination.clone(), fee)
                .unwrap();
            assert_eq!(
                u64::from(spend.transaction.input[0].sequence.0),
                expected["sequence"].as_u64().unwrap(),
                "{name}: {label}"
            );
            let sighash = spend.sighash().unwrap();
            assert_eq!(
                hex::encode(sighash),
                text(&expected["sighash"]),
                "{name}: {label}"
            );
            let signed = spend.witnessed(vec![tx::sign(&secret, sighash).to_vec()]);
            assert_eq!(
                serialize_hex(&signed),
                text(&expected["signed_tx"]),
                "{name}: {label}"
            );
            assert_eq!(
                signed.compute_txid().to_string(),
                text(&expected["txid"]),
                "{name}: {label}"
            );
            assert_eq!(signed.vsize() as u64, vsize, "{name}: {label} size");
        }
    }
}

#[test]
fn proof_of_possession_is_bip322_by_the_staker() {
    use base64::Engine as _;
    let fixture = fixture();
    for case in fixture["cases"].as_array().unwrap() {
        let name = text(&case["name"]);
        let secret = secret(&fixture, &case["derivation_path"]);
        let message = text(&case["pop"]["message"]).as_bytes();
        let taproot = text(&case["profile"]) == "taproot";
        let theirs = base64::engine::general_purpose::STANDARD
            .decode(text(&case["pop"]["wallet_signature"]))
            .unwrap();
        let ours = pop::sign(&secret, taproot, message).unwrap();
        if taproot {
            // bip322-js signs Taproot with auxiliary randomness and
            // SIGHASH_ALL, core with none and SIGHASH_DEFAULT: each
            // signature verifies over its own digest.
            let script = staker_script(case);
            let output_key: [u8; 32] = script.as_bytes()[2..].try_into().unwrap();
            for (witness, length) in [(&theirs, 65), (&ours, 64)] {
                let stack: bitcoin::Witness = deserialize(witness).unwrap();
                let signature =
                    bitcoin::taproot::Signature::from_slice(stack.nth(0).unwrap()).unwrap();
                assert_eq!(stack.nth(0).unwrap().len(), length, "{name}");
                let digest = pop::p2tr_digest(&script, message, signature.sighash_type).unwrap();
                assert!(
                    tx::verifies(&output_key, &signature.signature.serialize(), digest),
                    "{name}"
                );
            }
        } else {
            assert_eq!(ours, theirs, "{name}");
        }
        let btc_sig = registration::proto::Bip322Sig {
            address: text(&case["staker_address"]).into(),
            sig: theirs,
        };
        assert_eq!(
            hex::encode(prost::Message::encode_to_vec(&btc_sig)),
            text(&case["pop"]["btc_sig"]),
            "{name}"
        );
    }
}

#[test]
fn registration_and_its_babylon_transaction_match_cosmjs() {
    use base64::Engine as _;
    let fixture = fixture();
    for case in fixture["cases"].as_array().unwrap() {
        let name = text(&case["name"]);
        let terms = case_terms(&fixture, case);
        let secret = secret(&fixture, &case["derivation_path"]);
        let staking = staking_outpoint(case);
        let unbonding = terms.unbonding_transaction(staking, amount(case)).unwrap();
        let slashing = terms.staking_slashing(staking, amount(case)).unwrap();
        let unbonding_slashing = terms.unbonding_slashing(&unbonding).unwrap();
        let babylon = &case["babylon"];
        assert_eq!(
            unbonding.output[0].value.to_sat(),
            babylon["unbonding_value"].as_u64().unwrap(),
            "{name}"
        );
        let finality_providers: Vec<[u8; 32]> = case["finality_providers"]
            .as_array()
            .unwrap()
            .iter()
            .map(key)
            .collect();
        let message = registration::Registration {
            staker_address: text(&babylon["address"]),
            pop_address: text(&case["staker_address"]),
            pop_signature: base64::engine::general_purpose::STANDARD
                .decode(text(&case["pop"]["wallet_signature"]))
                .unwrap(),
            staker_key: key(&case["staker_btc_pk"]),
            finality_providers: &finality_providers,
            staking_time: case["staking_time"].as_u64().unwrap() as u32,
            staking_value: amount(case),
            staking_tx: bytes(&case["staking"]["unsigned_tx"]),
            slashing_tx: bitcoin::consensus::encode::serialize(&slashing.transaction),
            slashing_signature: tx::sign(&secret, slashing.sighash().unwrap()),
            unbonding_time: terms.keys.unbonding_time.into(),
            unbonding_tx: bitcoin::consensus::encode::serialize(&unbonding),
            unbonding_value: unbonding.output[0].value.to_sat(),
            unbonding_slashing_tx: bitcoin::consensus::encode::serialize(
                &unbonding_slashing.transaction,
            ),
            unbonding_slashing_signature: tx::sign(&secret, unbonding_slashing.sighash().unwrap()),
        }
        .encode()
        .unwrap();
        assert_eq!(hex::encode(&message), text(&babylon["msg"]), "{name}");
        assert_eq!(
            text(&babylon["type_url"]),
            registration::MSG_CREATE_BTC_DELEGATION
        );

        let transaction = crate::send::cosmos::CosmosTransaction {
            chain_id: text(&babylon["chain_id"]),
            denom: "ubbn",
            sender: text(&babylon["address"]),
            messages: vec![crate::send::cosmos::proto::Any {
                type_url: registration::MSG_CREATE_BTC_DELEGATION.into(),
                value: message,
            }],
            memo: text(&babylon["memo"]),
            timeout_height: 0,
            account_number: babylon["account_number"].as_u64().unwrap(),
            sequence: babylon["sequence"].as_u64().unwrap(),
            gas_limit: babylon["gas_limit"].as_u64().unwrap(),
            fee: text(&babylon["fee"]).parse().unwrap(),
        };
        assert_eq!(
            hex::encode(transaction.body_bytes()),
            text(&babylon["body_bytes"]),
            "{name}"
        );
        let (raw, hash) = transaction
            .sign(
                crate::registry::Chain::Babylon,
                &secret_at(&fixture, &babylon["derivation_path"]),
            )
            .unwrap();
        assert_eq!(hex::encode(raw), text(&babylon["tx_raw"]), "{name}");
        assert_eq!(hash, text(&babylon["tx_hash"]), "{name}");
    }
}

#[test]
fn a_reviewed_stake_registers_itself_as_btc_staking_ts_does() {
    let fixture = fixture();
    for case in fixture["cases"].as_array().unwrap() {
        let name = text(&case["name"]);
        let babylon = &case["babylon"];
        let stake = prepared(&fixture, case);
        let secret = secret(&fixture, &case["derivation_path"]);
        let message = stake.registration_message(&secret).unwrap();
        let decoded = <registration::proto::MsgCreateBtcDelegation as prost::Message>::decode(
            message.as_slice(),
        )
        .unwrap();
        let theirs = <registration::proto::MsgCreateBtcDelegation as prost::Message>::decode(
            bytes(&babylon["msg"]).as_slice(),
        )
        .unwrap();
        // Native SegWit's proof of possession is deterministic, so the whole
        // message is theirs; a Taproot one differs in that proof alone.
        if text(&case["profile"]) == "nativeSegWit" {
            assert_eq!(hex::encode(&message), text(&babylon["msg"]), "{name}");
            if babylon["memo"].as_str() == Some("") {
                let transaction = stake.registration_transaction(message).unwrap();
                assert_eq!(
                    hex::encode(transaction.body_bytes()),
                    text(&babylon["body_bytes"]),
                    "{name}"
                );
            }
        } else {
            assert_eq!(
                registration::proto::MsgCreateBtcDelegation {
                    pop: theirs.pop.clone(),
                    ..decoded.clone()
                },
                theirs,
                "{name}"
            );
            assert_ne!(decoded.pop, theirs.pop, "{name}");
        }
    }
    // Only the staker's key signs the stake.
    let case = &fixture["cases"][0];
    let other = secret(&fixture, &fixture["cases"][1]["derivation_path"]);
    assert!(
        prepared(&fixture, case)
            .registration_message(&other)
            .is_err()
    );
}

fn secret_at(fixture: &Value, path: &Value) -> SecretKey {
    secret(fixture, path)
}

#[test]
fn captured_delegation_rebuilds_and_its_covenant_signatures_verify() {
    let fixture = fixture();
    let captured = &fixture["captured"];
    let rebuilt = &fixture["captured_rebuilt"];
    let params = staking_params(
        &captured["params"],
        captured["params_version"].as_u64().unwrap() as u32,
    )
    .unwrap();
    let delegation = btc_delegation(&captured["delegation"]).unwrap();
    assert_eq!(
        delegation.status,
        crate::api::cosmos_rest::DelegationStatus::Active
    );
    let terms = terms(
        &params,
        delegation.staker_key,
        delegation.finality_providers.clone(),
        delegation.staking_time,
    )
    .unwrap();
    let scripts = terms.scripts().unwrap();
    for (label, script) in [
        ("timelock", &scripts.timelock),
        ("unbonding", &scripts.unbonding),
        ("slashing", &scripts.slashing),
        ("unbonding_timelock", &scripts.unbonding_timelock),
    ] {
        assert_eq!(
            hex::encode(script.as_bytes()),
            text(&rebuilt["scripts"][label]),
            "{label}"
        );
    }
    let staking: Transaction = deserialize(&delegation.staking_tx).unwrap();
    let index = delegation.staking_output_index as usize;
    assert_eq!(
        staking.output[index].script_pubkey,
        scripts.staking_output().unwrap().script_pubkey()
    );
    let spent = OutPoint {
        txid: staking.compute_txid(),
        vout: delegation.staking_output_index,
    };
    let unbonding = terms.unbonding(spent, delegation.total).unwrap();
    assert_eq!(
        serialize_hex(&unbonding.transaction),
        text(&captured["delegation"]["undelegation_response"]["unbonding_tx_hex"])
    );
    let sighash = unbonding.sighash().unwrap();
    assert_eq!(
        hex::encode(sighash),
        text(&rebuilt["sighashes"]["unbonding"])
    );
    let quorum = covenant_quorum(&params, &delegation.unbonding_signatures, sighash).unwrap();
    assert_eq!(quorum.len(), params.covenant_quorum as usize);
    // A tampered transaction's sighash is signed by no one.
    let mut other = sighash;
    other[0] ^= 1;
    assert_eq!(
        covenant_quorum(&params, &delegation.unbonding_signatures, other),
        None
    );
    let slashing = terms.staking_slashing(spent, delegation.total).unwrap();
    assert_eq!(
        serialize_hex(&slashing.transaction),
        text(&captured["delegation"]["slashing_tx_hex"])
    );
    assert_eq!(
        hex::encode(slashing.sighash().unwrap()),
        text(&rebuilt["sighashes"]["slashing"])
    );
    // The staker's own slashing signature verifies under its key.
    assert!(tx::verifies(
        &delegation.staker_key,
        &bytes(&captured["delegation"]["delegator_slash_sig_hex"])
            .try_into()
            .unwrap(),
        slashing.sighash().unwrap(),
    ));
}

#[test]
fn finality_providers_parse_from_babylon() {
    let fixture = fixture();
    let providers: Vec<_> = fixture["captured"]["finality_providers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|provider| crate::api::cosmos_rest::finality_provider(provider).unwrap())
        .collect();
    assert!(!providers.is_empty());
    assert_eq!(providers[0].moniker, "Simply Staking");
    assert!(!providers[0].slashed && !providers[0].jailed);
    let active: Vec<_> = fixture["captured"]["active_set"]
        .as_array()
        .unwrap()
        .iter()
        .map(|provider| crate::api::cosmos_rest::active_finality_provider(provider).unwrap())
        .collect();
    assert!(active.iter().all(|provider| provider.voting_power > 0));
}

// Refusals.

#[test]
fn only_native_segwit_and_taproot_addresses_stake() {
    let fixture = fixture();
    let p2wpkh = staker_script(&fixture["cases"][0]);
    let p2tr = staker_script(&fixture["cases"][1]);
    assert!(stakes_from(p2wpkh.as_bytes()));
    assert!(stakes_from(p2tr.as_bytes()));
    let hash = bitcoin::PubkeyHash::from_byte_array([7; 20]);
    assert!(!stakes_from(ScriptBuf::new_p2pkh(&hash).as_bytes()));
    let script_hash = bitcoin::ScriptHash::from_byte_array([7; 20]);
    assert!(!stakes_from(ScriptBuf::new_p2sh(&script_hash).as_bytes()));

    let case = &fixture["cases"][0];
    let mut stake = prepared(&fixture, case);
    stake.staker.source.script_pubkey = ScriptBuf::new_p2pkh(&hash).to_bytes();
    assert!(stake.validate().is_err());
    let mut stake = prepared(&fixture, case);
    stake.inputs[0].utxo.script_pubkey = ScriptBuf::new_p2sh(&script_hash).to_bytes();
    assert!(stake.validate().is_err());
}

#[test]
fn a_stake_that_does_not_add_up_or_leaves_the_bounds_is_refused() {
    let fixture = fixture();
    let case = &fixture["cases"][0];
    let mut stake = prepared(&fixture, case);
    stake.fee += 1;
    assert!(stake.validate().is_err());
    let mut stake = prepared(&fixture, case);
    stake.amount -= 1;
    stake.change += 1;
    assert!(stake.validate().is_err(), "below the minimum stake");
    let mut stake = prepared(&fixture, case);
    stake.staking_time -= 1;
    assert!(stake.validate().is_err(), "below the minimum staking time");
    let mut stake = prepared(&fixture, case);
    stake.inputs.clear();
    assert!(stake.validate().is_err());
}

#[test]
fn slashing_and_unbonding_refuse_what_the_chain_would() {
    let fixture = fixture();
    let case = &fixture["cases"][0];
    let terms = case_terms(&fixture, case);
    let staking = staking_outpoint(case);
    // The slashing fee leaves no change above dust.
    assert!(terms.slashing_transaction(staking, 150_000).is_err());
    // The stake does not cover the unbonding fee.
    assert!(terms.unbonding_transaction(staking, 9_600).is_err());
    for rate in [0.0, 1.0, -0.1, f64::NAN] {
        assert!(tx::slashed_amount(1_000_000, rate).is_err(), "{rate}");
    }
    assert_eq!(tx::slashed_amount(500_000, 0.001).unwrap(), 500);
    assert_eq!(tx::slashed_amount(1_000_001, 0.0015).unwrap(), 1_500);
    // A withdrawal must cover its fee and leave more than dust.
    let destination = staker_script(case);
    assert!(
        terms
            .withdrawal(
                WithdrawalPath::Expired,
                staking,
                1_000,
                destination.clone(),
                900
            )
            .is_err()
    );
}

#[test]
fn unbonding_takes_exactly_a_quorum_of_committee_signatures() {
    let fixture = fixture();
    let case = &fixture["cases"][2];
    let terms = case_terms(&fixture, case);
    let quorum = terms.keys.quorum as usize;
    let members: Vec<_> = terms
        .keys
        .covenants
        .iter()
        .map(|key| (*key, [1u8; 64]))
        .collect();
    assert!(terms.unbonding_stack([0; 64], &members[..quorum]).is_ok());
    assert!(
        terms
            .unbonding_stack([0; 64], &members[..quorum - 1])
            .is_err()
    );
    assert!(terms.unbonding_stack([0; 64], &members).is_err());
    let mut stranger = members[..quorum].to_vec();
    stranger[0].0 = [9; 32];
    assert!(terms.unbonding_stack([0; 64], &stranger).is_err());
}

#[test]
fn scripts_refuse_bad_keys_and_thresholds() {
    let fixture = fixture();
    let case = &fixture["cases"][2];
    let keys = case_terms(&fixture, case).keys;
    let refused = |change: fn(&mut DelegationKeys)| {
        let mut keys = keys.clone();
        change(&mut keys);
        keys.scripts().is_err()
    };
    assert!(refused(|keys| keys.quorum = 0));
    assert!(refused(|keys| keys.quorum = keys.covenants.len() as u32 + 1));
    assert!(refused(|keys| keys.covenants.push(keys.covenants[0])));
    assert!(refused(|keys| keys.finality_providers.clear()));
    assert!(refused(|keys| keys.staking_time = 0));
    // No point on the curve has x = 5: not a key.
    assert!(refused(|keys| keys.staker = {
        let mut x = [0; 32];
        x[31] = 5;
        x
    }));
}

#[test]
fn locks_beyond_sixteen_bits_are_refused() {
    let fixture = fixture();
    let case = &fixture["cases"][0];
    let mut params = params(&fixture, case);
    assert!(terms(&params, key(&case["staker_btc_pk"]), vec![[0; 32]], 70_000).is_err());
    params.unbonding_time = 70_000;
    assert!(terms(&params, key(&case["staker_btc_pk"]), vec![[0; 32]], 64_000).is_err());
}

#[test]
fn deterministic_signatures_are_stable() {
    let secp = Secp256k1::new();
    let secret = SecretKey::from_slice(&[3; 32]).unwrap();
    let digest = [5; 32];
    assert_eq!(tx::sign(&secret, digest), tx::sign(&secret, digest));
    let key = secret.x_only_public_key(&secp).0.serialize();
    assert!(tx::verifies(&key, &tx::sign(&secret, digest), digest));
    assert!(!tx::verifies(&key, &tx::sign(&secret, digest), [6; 32]));
}
