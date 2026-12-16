//! Account input selection and each network's fee rule.
//!
//! An account transfer as the service builds and signs it, against each
//! account network's own indexer: the outputs it spends come from every
//! address the account holds, each signed for by that address's key, and an
//! output gone since the review is not signed for. Zcash's transfer is bound
//! to its network upgrade and expiry height as well.

use super::*;
use crate::api::endpoint::EndpointApi;
use crate::secrets::backends::InMemorySecretStore;
use crate::secrets::wallet::store_seed_phrase;
use crate::send::SendExecutionRequest;
use crate::send::account_utxo::AccountProtocol;
use crate::send::stages::{SendStage, SubmissionOutcome};
use crate::service::address_discovery::UtxoDerivation;
use crate::store::state::WalletState;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Mutex;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

fn input(index: u8, value: u64, script: &[u8]) -> UtxoPreparedInput {
    UtxoPreparedInput {
        source: UtxoSendSource {
            address: format!("a{index}"),
            derivation_path: None,
            script_pubkey: script.to_vec(),
        },
        utxo: crate::api::utxo::UtxoInput::fixture(
            &hex::encode([index; 32]),
            u32::from(index),
            value,
            script.to_vec(),
        ),
    }
}

const P2PKH: [u8; 25] = {
    let mut script = [0u8; 25];
    script[0] = 0x76;
    script[1] = 0xa9;
    script[2] = 0x14;
    script[23] = 0x88;
    script[24] = 0xac;
    script
};

/// The largest outputs are spent first, only as many as the amount and
/// their fee need; change below the dust floor joins the fee; a reviewed fee
/// below what the inputs now take is refused, and too little is refused.
#[test]
fn selection_spends_the_largest_outputs_it_needs() {
    let policy = FeePolicy::PerKilobyte(1_000);
    let candidates = vec![
        input(1, 5_000, &P2PKH),
        input(2, 50_000, &P2PKH),
        input(3, 20_000, &P2PKH),
    ];
    let selection = select(
        Vec::new(),
        candidates.clone(),
        &[(P2PKH.to_vec(), 60_000)],
        &policy,
        &P2PKH,
        546,
        None,
    )
    .unwrap();
    assert_eq!(
        selection
            .inputs
            .iter()
            .map(|input| input.utxo.value)
            .collect::<Vec<_>>(),
        [50_000, 20_000]
    );
    // Two inputs and two outputs fit one kilobyte.
    assert_eq!((selection.fee, selection.change), (1_000, 9_000));
    // 70,000 - 69,000 - 1,000 leaves nothing; 69,500 leaves 500, dust.
    let exact = select(
        Vec::new(),
        candidates.clone(),
        &[(P2PKH.to_vec(), 69_000)],
        &policy,
        &P2PKH,
        546,
        None,
    )
    .unwrap();
    assert_eq!((exact.fee, exact.change), (1_000, 0));
    let dust = select(
        Vec::new(),
        candidates.clone(),
        &[(P2PKH.to_vec(), 68_500)],
        &policy,
        &P2PKH,
        546,
        None,
    )
    .unwrap();
    assert_eq!((dust.fee, dust.change), (1_500, 0));
    assert!(
        select(
            Vec::new(),
            candidates.clone(),
            &[(P2PKH.to_vec(), 74_500)],
            &policy,
            &P2PKH,
            546,
            None
        )
        .is_err()
    );
    // A reviewed fee: at least the policy's, and paid as reviewed.
    let fixed = select(
        Vec::new(),
        candidates.clone(),
        &[(P2PKH.to_vec(), 60_000)],
        &policy,
        &P2PKH,
        546,
        Some(2_000),
    )
    .unwrap();
    assert_eq!((fixed.fee, fixed.change), (2_000, 8_000));
    assert!(
        select(
            Vec::new(),
            candidates,
            &[(P2PKH.to_vec(), 60_000)],
            &policy,
            &P2PKH,
            546,
            Some(999)
        )
        .is_err()
    );
}

/// Whatever sets a spend's fee, a rate, a reviewed fee or a parent's
/// package, it is refused above 10,000 a virtual byte over the size it was
/// priced at; change too small to stand that joins it is not counted.
#[test]
fn no_fee_passes_the_ceiling_rate() {
    let candidates = vec![input(1, 10_000_000, &P2PKH)];
    let pick = |policy: &FeePolicy, amount: u64, fee: Option<u64>| {
        select(
            Vec::new(),
            candidates.clone(),
            &[(P2PKH.to_vec(), amount)],
            policy,
            &P2PKH,
            546,
            fee,
        )
    };
    // One input, a payment and change: 10 + 148 + 68 bytes.
    let legacy = FeePolicy::PerKilobyte(1_000);
    assert_eq!(
        pick(&legacy, 1_000_000, Some(2_260_000)).unwrap().fee,
        2_260_000
    );
    let refused = pick(&legacy, 1_000_000, Some(2_260_001)).err().unwrap();
    assert!(
        refused.to_string().contains("Invalid fee rate"),
        "{refused}"
    );
    // A child whose package rate of 100 sat/vB puts 13,000 on its own.
    let package = FeePolicy::Package {
        rate: "100".into(),
        parent_vsize: 30_000,
        parent_fee: 0,
        floor: 1,
    };
    let refused = pick(&package, 1_000_000, None).err().unwrap();
    assert!(
        refused.to_string().contains("Invalid fee rate"),
        "{refused}"
    );
    // At the ceiling rate, 500 of change joins the fee.
    let rate = FeePolicy::Rate(MAX_FEE_RATE.to_string());
    let size = rate
        .size(&Shape {
            inputs: vec![P2PKH.as_slice()],
            outputs: vec![25, 25],
        })
        .unwrap();
    let folded = pick(&rate, 10_000_000 - size * MAX_FEE_RATE - 500, None).unwrap();
    assert_eq!((folded.fee, folded.change), (size * MAX_FEE_RATE + 500, 0));
}

/// Each network's fee follows its size: Bitcoin's rate times the virtual
/// size, the legacy networks' fee per started kilobyte, ZIP-317's logical
/// actions, Decred's ten atoms a byte and Kaspa's mass, each at least the
/// network's static fee.
#[test]
fn fees_follow_each_networks_rule() {
    let shape = |inputs: usize| Shape {
        inputs: vec![P2PKH.as_slice(); inputs],
        outputs: vec![25, 25],
    };
    let size = |policy: &FeePolicy, inputs| policy.size(&shape(inputs)).unwrap();
    let fee = |policy: &FeePolicy, inputs| policy.fee(&shape(inputs)).unwrap();
    let rate = FeePolicy::Rate("2.5".into());
    assert_eq!(fee(&rate, 1), (size(&rate, 1) * 5).div_ceil(2));
    let legacy = FeePolicy::PerKilobyte(1_000_000);
    assert_eq!(size(&legacy, 1), 10 + 148 + 68);
    assert_eq!(fee(&legacy, 1), 1_000_000);
    assert_eq!(
        fee(&legacy, 7),
        2_000_000,
        "1,114 bytes start a second kilobyte"
    );
    assert_eq!(fee(&FeePolicy::Zip317, 1), 10_000);
    assert_eq!(fee(&FeePolicy::Zip317, 3), 15_000);
    let decred = FeePolicy::Decred(2_000);
    assert_eq!(fee(&decred, 1), (16 + 166 + 72) * 10);
    assert_eq!(
        FeePolicy::Decred(1_000_000).fee(&shape(1)).unwrap(),
        1_000_000
    );
    // rusty-kaspa's estimated serialized size, field by field, then its
    // compute mass over it. Sized under it, a spend's fee is below the
    // gram-per-byte minimum and no node relays it.
    let kaspa = FeePolicy::Kaspa(1_000);
    let overhead = 2 + 8 + 8 + 8 + 20 + 8 + 32 + 8;
    let input = (32 + 4) + 8 + 66 + 8;
    let output = 8 + 2 + 8 + 34;
    assert_eq!(
        fee(&kaspa, 2),
        overhead + 2 * input + 2 * output + 10 * 2 * 27 + 2 * 1_000
    );
    assert_eq!(fee(&kaspa, 2), 94 + 236 + 104 + 540 + 2_000);
}

/// A Kaspa spend is relayed only within KIP-9's storage mass limit, which
/// charges an output small beside the coins it spends: more inputs are
/// taken while their change is too small to stand, and a spend no
/// selection fits is refused rather than signed.
#[test]
fn kaspa_selection_keeps_within_the_storage_mass_limit() {
    // Pay-to-pubkey Schnorr: a push of 32 bytes and OP_CHECKSIG.
    let p2pk = [[0x20].as_slice(), &[7; 32], &[0xac]].concat();
    let policy = FeePolicy::Kaspa(1_000);
    let kas = 100_000_000;
    let fits = |selection: &Selection, amount: u64| {
        let values: Vec<u64> = selection.inputs.iter().map(|i| i.utxo.value).collect();
        let outputs: Vec<u64> = std::iter::once(amount)
            .chain((selection.change > 0).then_some(selection.change))
            .collect();
        crate::send::kaspa::storage_mass(&values, &outputs).unwrap()
            <= crate::send::kaspa::MAXIMUM_STANDARD_MASS
    };
    // One coin pays 10 KAS and returns about 90 as change.
    let candidates = vec![input(1, 100 * kas, &p2pk), input(2, kas, &p2pk)];
    let plain = select(
        Vec::new(),
        candidates.clone(),
        &[(p2pk.to_vec(), 10 * kas)],
        &policy,
        &p2pk,
        1_000,
        None,
    )
    .unwrap();
    assert_eq!(plain.inputs.len(), 1);
    assert!(fits(&plain, 10 * kas));
    // 99.995 KAS from the large coin leaves change of about 0.005 KAS,
    // which storage mass refuses; the second coin raises it past one KAS.
    let amount = 100 * kas - 500_000;
    let widened = select(
        Vec::new(),
        candidates.clone(),
        &[(p2pk.to_vec(), amount)],
        &policy,
        &p2pk,
        1_000,
        None,
    )
    .unwrap();
    assert_eq!(widened.inputs.len(), 2);
    assert!(widened.change > kas);
    assert!(fits(&widened, amount));
    // 0.05 KAS beside a 100 KAS coin can never be relayed.
    let refused = select(
        Vec::new(),
        candidates,
        &[(p2pk.to_vec(), 5_000_000)],
        &policy,
        &p2pk,
        1_000,
        None,
    )
    .err()
    .unwrap();
    assert!(refused.to_string().contains("storage mass"), "{refused}");
    // Elsewhere the limit does not apply.
    assert!(FeePolicy::PerKilobyte(1_000).admits(&[100 * kas], &[1_000]));
}

const SEED: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// What an account network's indexer holds and reports.
#[derive(Default)]
struct Ledger {
    /// Each address's confirmed outputs: (txid, vout, value).
    outputs: HashMap<String, Vec<(String, u32, u64)>>,
    /// Zcash: the tip, and a consensus branch the indexer claims in place
    /// of the network's own.
    height: u32,
    claimed_branch: Option<u32>,
    /// What a submission is answered with, and every one received.
    accepted_hash: String,
    submitted: Vec<String>,
    /// The raw transactions behind the outputs, where a send reads each
    /// output from its transaction: txid to hex and confirmations.
    transactions: HashMap<String, (String, u64)>,
    /// A block hash the indexer names in place of the network's identity
    /// block: another network's indexer.
    claimed_identity: Option<String>,
    /// Outputs the Ordinals indexer leaves out of the available ones: they
    /// carry an inscription or a rune.
    inscribed: HashSet<(String, u32)>,
    /// Inscriptions the Ordinals indexer knows: id, number and the output
    /// holding it, which it leaves out of the available ones too.
    inscriptions: Vec<(String, i64, (String, u32))>,
    /// The runes the Ordinals indexer lists in an output: each rune's id
    /// and amount. Every rune is "RUNE•<id>", divisible to 2 places.
    runes: HashMap<(String, u32), Vec<(String, u128)>>,
    /// The BRC-20 balances it lists for an address: ticker and overall,
    /// in units of 18 places.
    brc20: Vec<(String, String, u128)>,
    /// Transactions of one output each that Esplora lists spending another
    /// output: txid, the outpoint spent, fee, weight and whether confirmed.
    spenders: Vec<(String, (String, u32), u64, u64, bool)>,
    /// Transactions Esplora no longer knows, as once a replacement evicted
    /// them: it answers each read of one "Transaction not found", but its
    /// status, which it answers unconfirmed.
    gone: HashSet<String>,
}

impl Ledger {
    /// The outputs of the address a path names, whatever form of it the
    /// client sends (Bitcoin Cash's CashAddr for a legacy address).
    fn held(&self, chain: Chain, address: &str) -> Vec<(String, u32, u64)> {
        self.outputs
            .iter()
            .find(|(held, _)| {
                crate::service::send_stage_support::same_utxo_address(chain, held, address)
            })
            .map(|(_, outputs)| outputs.clone())
            .unwrap_or_default()
    }
}

/// The answer `chain`'s default indexer gives to `request`: JSON, but for
/// a block hash Esplora writes as text, and Chronik's protobuf.
fn indexer_response(chain: Chain, ledger: &mut Ledger, request: &Request) -> ResponseTemplate {
    let path = request.url.path().to_string();
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    if let ["ordinals", "v1", "indexer", "height", height, "block"] = parts.as_slice() {
        let (identity, hash) = chain.identity_block().unwrap();
        assert_eq!(height.parse::<u64>().unwrap(), identity, "{chain}");
        return ResponseTemplate::new(200).set_body_json(json!({"code": 0, "msg": "ok", "data": {
            "id": ledger.claimed_identity.clone().unwrap_or(hash), "height": identity,
        }}));
    }
    if let ["ordinals", "v1", "indexer", rest @ ..] = parts.as_slice()
        && let Some(body) = ordinals_answer(chain, ledger, rest)
    {
        return ResponseTemplate::new(200).set_body_json(body);
    }
    if let ["tx", txid, rest @ ..] = parts.as_slice()
        && ledger.gone.contains(*txid)
    {
        return match rest {
            ["status"] => ResponseTemplate::new(200).set_body_json(json!({"confirmed": false})),
            _ => ResponseTemplate::new(404).set_body_string("Transaction not found"),
        };
    }
    match (chain.default_api().unwrap(), parts.as_slice()) {
        (EndpointApi::Esplora, ["block-height", height]) => {
            let (identity, hash) = chain.identity_block().unwrap();
            assert_eq!(height.parse::<u64>().unwrap(), identity, "{chain}");
            ResponseTemplate::new(200)
                .set_body_string(ledger.claimed_identity.clone().unwrap_or(hash))
        }
        (EndpointApi::Esplora, ["tx"]) => {
            ledger
                .submitted
                .push(String::from_utf8(request.body.clone()).unwrap());
            ResponseTemplate::new(200).set_body_string(ledger.accepted_hash.clone())
        }
        (EndpointApi::Chronik, ["block", height]) => {
            let (identity, hash) = chain.identity_block().unwrap();
            assert_eq!(height.parse::<u64>().unwrap(), identity, "{chain}");
            ResponseTemplate::new(200).set_body_bytes(crate::api::chronik::block_answer(
                identity as i32,
                &ledger.claimed_identity.clone().unwrap_or(hash),
            ))
        }
        (EndpointApi::Chronik, ["broadcast-tx"]) => {
            let (raw, answer) = crate::api::chronik::accept_broadcast(&request.body);
            ledger.submitted.push(hex::encode(raw));
            ResponseTemplate::new(200).set_body_bytes(answer)
        }
        (EndpointApi::Chronik, ["script", "p2pkh", hash, "utxos"]) => {
            let script = crate::derivation::utxo_address::ParsedUtxoAddress::P2pkh(
                hex::decode(hash).unwrap().try_into().unwrap(),
            )
            .script_pubkey();
            let outputs: Vec<_> = ledger
                .outputs
                .iter()
                .find(|(address, _)| {
                    crate::send::account_utxo::source_script(chain, address).unwrap() == script
                })
                .map(|(_, outputs)| outputs.clone())
                .unwrap_or_default()
                .into_iter()
                .map(|(txid, vout, value)| (txid, vout, value as i64, 1))
                .collect();
            ResponseTemplate::new(200)
                .set_body_bytes(crate::api::chronik::script_utxos_answer(script, &outputs))
        }
        (EndpointApi::Blockbook, ["api", "v2", "tx", txid]) => {
            let (hex, _) = &ledger.transactions[*txid];
            ResponseTemplate::new(200).set_body_json(json!({"txid": txid, "hex": hex}))
        }
        (EndpointApi::Esplora, ["tx", txid, "hex"]) => match ledger.transactions.get(*txid) {
            Some((hex, _)) => ResponseTemplate::new(200).set_body_string(hex.clone()),
            None => ResponseTemplate::new(404).set_body_string("Transaction not found"),
        },
        (EndpointApi::Blockcypher, ["txs", txid]) if *txid != "push" => {
            let (hex, _) = &ledger.transactions[*txid];
            ResponseTemplate::new(200).set_body_json(json!({"hash": txid, "hex": hex}))
        }
        (EndpointApi::Insight, ["rawtx", txid]) => {
            let (hex, _) = &ledger.transactions[*txid];
            ResponseTemplate::new(200).set_body_json(json!({"rawtx": hex}))
        }
        _ => ResponseTemplate::new(200).set_body_json(indexer_answer(chain, ledger, request)),
    }
}

/// The Ordinals indexer's answer to `parts` (after `/v1/indexer`), from
/// the ledger: the outputs of an address that carry nothing, those holding
/// inscriptions, where an inscription sits and the runes of an output.
fn ordinals_answer(chain: Chain, ledger: &Ledger, parts: &[&str]) -> Option<Value> {
    let held_by = |outpoint: &(String, u32)| {
        ledger.outputs.iter().find_map(|(address, outputs)| {
            outputs
                .iter()
                .find(|(txid, vout, _)| (txid, vout) == (&outpoint.0, &outpoint.1))
                .map(|(_, _, value)| (address.clone(), *value))
        })
    };
    let inscriptions_of = |outpoint: &(String, u32)| -> Vec<Value> {
        ledger
            .inscriptions
            .iter()
            .filter(|(_, _, at)| at == outpoint)
            .map(|(id, number, _)| json!({"inscriptionId": id, "inscriptionNumber": number, "offset": 0}))
            .collect()
    };
    let output = |outpoint: &(String, u32), address: &str, value: u64| {
        let script = hex::encode(crate::send::account_utxo::source_script(chain, address).unwrap());
        json!({
            "txid": outpoint.0, "vout": outpoint.1, "satoshi": value, "scriptPk": script,
            "address": address, "height": 1, "confirmations": 6, "isSpent": false,
            "inscriptions": inscriptions_of(outpoint),
        })
    };
    let answer = |data: Value| json!({"code": 0, "msg": "ok", "data": data});
    Some(match parts {
        ["address", address, "available-utxo-data"] => {
            crate::api::unisat_open_api::available_answer(
                chain,
                address,
                &ledger
                    .held(chain, address)
                    .into_iter()
                    .filter(|(txid, vout, _)| {
                        let outpoint = (txid.clone(), *vout);
                        !ledger.inscribed.contains(&outpoint)
                            && !ledger.runes.contains_key(&outpoint)
                            && inscriptions_of(&outpoint).is_empty()
                    })
                    .collect::<Vec<_>>(),
            )
        }
        ["address", address, "inscription-utxo-data"] => {
            let utxo: Vec<Value> = ledger
                .held(chain, address)
                .into_iter()
                .map(|(txid, vout, value)| ((txid, vout), value))
                .filter(|(outpoint, _)| !inscriptions_of(outpoint).is_empty())
                .map(|(outpoint, value)| output(&outpoint, address, value))
                .collect();
            answer(json!({"cursor": 0, "total": utxo.len(), "utxo": utxo}))
        }
        ["inscription", "info", id] => {
            let (id, number, at) = ledger.inscriptions.iter().find(|(held, ..)| held == id)?;
            answer(match held_by(at) {
                Some((address, value)) => json!({
                    "inscriptionId": id, "inscriptionNumber": number,
                    "utxo": output(at, &address, value),
                }),
                None => Value::Null,
            })
        }
        ["runes", "utxo", txid, vout, "balance"] => answer(json!(
            ledger
                .runes
                .get(&(txid.to_string(), vout.parse().unwrap()))
                .map(|held| runes_of(held))
                .unwrap_or_default()
        )),
        ["address", address, "runes", "balance-list"] => {
            let mut sums: std::collections::BTreeMap<String, u128> = Default::default();
            for (txid, vout, _) in ledger.held(chain, address) {
                for (id, amount) in ledger.runes.get(&(txid, vout)).into_iter().flatten() {
                    *sums.entry(id.clone()).or_default() += amount;
                }
            }
            let detail = runes_of(&sums.into_iter().collect::<Vec<_>>());
            answer(json!({"start": 0, "total": detail.len(), "detail": detail}))
        }
        ["address", address, "runes", rune, "utxo"] => {
            let utxo: Vec<Value> = ledger
                .held(chain, address)
                .into_iter()
                .filter_map(|(txid, vout, value)| {
                    let held = ledger.runes.get(&(txid.clone(), vout))?;
                    held.iter().any(|(id, _)| id == rune).then(|| {
                        let mut listed = output(&(txid, vout), address, value);
                        listed["runes"] = json!(runes_of(held));
                        listed
                    })
                })
                .collect();
            answer(json!({"start": 0, "total": utxo.len(), "utxo": utxo}))
        }
        ["runes", rune, "info"] => answer(json!(runes_of(&[(rune.to_string(), 0)]).remove(0))),
        ["address", address, "brc20", "summary"] => {
            let detail: Vec<Value> = ledger
                .brc20
                .iter()
                .filter(|(holder, ..)| holder == address)
                .map(|(_, ticker, overall)| {
                    json!({
                        "ticker": ticker, "overallBalance": overall.to_string(),
                        "transferableBalance": "0", "availableBalance": overall.to_string(),
                        "decimal": 18,
                    })
                })
                .collect();
            answer(json!({"start": 0, "total": detail.len(), "detail": detail}))
        }
        ["brc20", ticker, "info"] => answer(json!({"ticker": ticker, "decimal": 18})),
        _ => return None,
    })
}

/// Runes as the Ordinals indexer lists them.
fn runes_of(held: &[(String, u128)]) -> Vec<Value> {
    held.iter()
        .map(|(id, amount)| {
            json!({"rune": format!("RUNE{id}"), "runeid": id, "spacedRune": format!("RUNE•{id}"),
                "amount": amount.to_string(), "symbol": "R", "divisibility": 2})
        })
        .collect()
}

/// The JSON answer `chain`'s default indexer gives to `request`.
fn indexer_answer(chain: Chain, ledger: &mut Ledger, request: &Request) -> Value {
    let path = request.url.path().to_string();
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let query = request.url.query().unwrap_or_default();
    match (chain.default_api().unwrap(), parts.as_slice()) {
        (EndpointApi::Blockbook, ["api", "v2", "block-index", "0"]) => {
            json!({"blockHash": match chain.mainnet_counterpart() {
                Chain::Zcash => chain.zcash_genesis().unwrap().to_string(),
                _ => ledger
                    .claimed_identity
                    .clone()
                    .unwrap_or_else(|| chain.identity_block().unwrap().1),
            }})
        }
        (EndpointApi::Blockbook, ["api", "v2"]) => {
            let height = ledger.height;
            let branch = |height| {
                let branch = chain.zcash_consensus_branch(height).unwrap();
                format!("{:08x}", ledger.claimed_branch.unwrap_or(branch))
            };
            let mut status = json!({
                "blockbook": {"coin": chain.chain_display_name(),
                    "decimals": chain.native_decimals(), "bestHeight": height},
                "backend": {"blocks": height},
            });
            if chain.mainnet_counterpart() == Chain::Zcash {
                status["backend"]["consensus"] =
                    json!({"chaintip": branch(height), "nextblock": branch(height + 1)});
            }
            status
        }
        (EndpointApi::Blockbook, ["api", "v2", "utxo", address]) => json!(
            ledger
                .held(chain, address)
                .iter()
                .map(|(txid, vout, value)| {
                    let confirmations = ledger.transactions.get(txid).map_or(6, |(_, c)| *c);
                    json!({
                        "txid": txid, "vout": vout, "value": value.to_string(),
                        "confirmations": confirmations,
                        "height": u64::from(ledger.height) + 1 - confirmations,
                    })
                })
                .collect::<Vec<_>>()
        ),
        (EndpointApi::Blockbook, ["api", "v2", "sendtx", ..]) => {
            ledger
                .submitted
                .push(String::from_utf8(request.body.clone()).unwrap());
            json!({"result": ledger.accepted_hash})
        }
        (EndpointApi::Esplora, ["fee-estimates"]) => {
            json!({"1": 3.0, "6": 2.0, "144": 1.0})
        }
        (EndpointApi::Esplora, ["address", address, "utxo"]) => json!(
            ledger
                .held(chain, address)
                .iter()
                .map(|(txid, vout, value)| {
                    let confirmed = ledger.transactions.get(txid).is_none_or(|(_, c)| *c > 0);
                    json!({
                        "txid": txid, "vout": vout, "value": value,
                        "status": if confirmed {
                            json!({"confirmed": true, "block_height": 1})
                        } else {
                            json!({"confirmed": false})
                        },
                    })
                })
                .collect::<Vec<_>>()
        ),
        (EndpointApi::Esplora, ["tx", txid, "status"]) => {
            if ledger.transactions.get(*txid).is_none_or(|(_, c)| *c > 0) {
                json!({"confirmed": true, "block_height": 1})
            } else {
                json!({"confirmed": false})
            }
        }
        (EndpointApi::Esplora, ["tx", txid, "outspends"]) => {
            let outputs = match ledger.transactions.get(*txid) {
                Some((raw, _)) => {
                    bitcoin::consensus::encode::deserialize_hex::<bitcoin::Transaction>(raw)
                        .unwrap()
                        .output
                        .len()
                }
                None => 1,
            };
            json!(
                (0..outputs)
                    .map(|vout| {
                        ledger
                            .spenders
                            .iter()
                            .find(|(_, spent, ..)| {
                                (spent.0.as_str(), spent.1 as usize) == (*txid, vout)
                            })
                            .map_or(json!({"spent": false}), |(spender, .., confirmed)| {
                                json!({"spent": true, "txid": spender, "vin": 0,
                                    "status": {"confirmed": confirmed}})
                            })
                    })
                    .collect::<Vec<_>>()
            )
        }
        (EndpointApi::Esplora, ["tx", txid]) => {
            let (spender, _, fee, weight, confirmed) = ledger
                .spenders
                .iter()
                .find(|(spender, ..)| spender == txid)
                .unwrap_or_else(|| panic!("no spender {txid}"));
            json!({"txid": spender, "fee": fee, "weight": weight, "vout": [{"value": 1}],
                "status": {"confirmed": confirmed}})
        }
        (EndpointApi::Whatsonchain, ["address", address, "unspent"]) => json!(
            ledger
                .held(chain, address)
                .iter()
                .map(|(txid, vout, value)| json!({
                    "tx_hash": txid, "tx_pos": vout, "value": value, "height": 1,
                }))
                .collect::<Vec<_>>()
        ),
        (EndpointApi::Blockcypher, ["addrs", address]) if query.contains("unspentOnly") => {
            json!({"txrefs": ledger.held(chain, address).iter().map(|(txid, vout, value)| json!({
                "tx_hash": txid, "tx_output_n": vout, "value": value,
                "block_height": 1, "confirmations": 6,
            })).collect::<Vec<_>>()})
        }
        (EndpointApi::Insight, ["addr", address, "utxo"]) => json!(
            ledger
                .held(chain, address)
                .iter()
                .map(|(txid, vout, value)| json!({
                    "txid": txid, "vout": vout, "satoshis": value, "confirmations": 6,
                }))
                .collect::<Vec<_>>()
        ),
        (EndpointApi::KaspaRest, ["addresses", address, "utxos"]) => {
            // As api.kaspa.org answers (2026-11-26): no script version, it
            // being protobuf's default 0.
            let script = crate::send::account_utxo::source_script(chain, address).unwrap();
            json!(
                ledger
                    .held(chain, address)
                    .iter()
                    .map(|(txid, vout, value)| json!({
                        "address": address,
                        "outpoint": {"transactionId": txid, "index": vout},
                        "utxoEntry": {"amount": value.to_string(),
                            "scriptPublicKey": {"scriptPublicKey": hex::encode(&script)},
                            "blockDaaScore": "1", "isCoinbase": false},
                    }))
                    .collect::<Vec<_>>()
            )
        }
        (api, _) => panic!("unexpected {} read {path}?{query}", api.as_str()),
    }
}

/// An account wallet on `chain` with its phrase, its own address the
/// account's first, and receive 7 and change 3 handed out; and its indexer.
struct Account {
    chain: Chain,
    service: Arc<WalletService>,
    server: MockServer,
    ledger: Arc<Mutex<Ledger>>,
    context: UtxoDerivation,
    root: String,
    /// (address, path) of receive 7 and change 3.
    receive: (String, Option<String>),
    change: (String, Option<String>),
    _database: crate::test_support::TempPath,
}

impl Account {
    async fn new(chain: Chain) -> Self {
        let ledger = Arc::new(Mutex::new(Ledger {
            height: 3_620_000,
            accepted_hash: "00".repeat(32),
            ..Default::default()
        }));
        let reads = ledger.clone();
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(move |request: &Request| {
                indexer_response(chain, &mut reads.lock().unwrap(), request)
            })
            .mount(&server)
            .await;
        let service = WalletService::serving(vec![ChainEndpoints {
            capabilities: EndpointCapability::ALL.to_vec(),
            chain_id: chain,
            endpoints: vec![server.uri()],
        }])
        .unwrap();
        let database = crate::test_support::temp_path("account-send.sqlite");
        service.opened(database.string()).await.unwrap();
        let secrets = Arc::new(InMemorySecretStore::new());
        store_seed_phrase(&*secrets, "w", SEED, &Default::default(), None).unwrap();
        service.set_secret_store(secrets);
        let path = crate::derivation::path::default_path_from_catalog(chain).unwrap();
        let context = UtxoDerivation::new(chain, SEED, path.clone()).unwrap();
        let root = context.derive(0).unwrap().0;
        let mut wallet = WalletState::single_address(
            "w",
            "Account",
            chain,
            root.clone(),
            Some(path.clone()),
            false,
        );
        wallet.xpub =
            Some(UtxoDerivation::account_xpub(chain, SEED, &path, &Default::default()).unwrap());
        service.upsert_wallet(wallet).await.unwrap();
        let receive = context.derive(7).unwrap();
        let change = context.derive_on_branch(1, 3).unwrap();
        for ((address, path), branch, index) in [
            (&receive, crate::wallet_db::AddressBranch::Receive, 7),
            (&change, crate::wallet_db::AddressBranch::Change, 3),
        ] {
            service
                .register_owned_address(
                    "w".into(),
                    chain,
                    address.clone(),
                    path.clone(),
                    Some(branch),
                    Some(index),
                )
                .await
                .unwrap();
        }
        Self {
            chain,
            service,
            server,
            ledger,
            context,
            root,
            receive,
            change,
            _database: database,
        }
    }

    /// One output of `value` at `address`, output 1 of its transaction:
    /// a real one where a send reads outputs from their transactions.
    fn fund(&self, address: &str, serial: u64, value: u64) {
        let script = crate::send::account_utxo::source_script(self.chain, address).unwrap();
        let output = if self.chain.mainnet_counterpart() == Chain::Decred {
            self.decred_transaction(serial, script, value)
        } else if self.chain.reads_outputs_from_transactions(&script) {
            self.transaction(serial, (P2PKH.to_vec(), 1), (script, value), 6)
        } else {
            (format!("{serial:064x}"), 1, value)
        };
        self.ledger
            .lock()
            .unwrap()
            .outputs
            .insert(address.into(), vec![output]);
    }

    /// A transaction of two outputs, `first` and `second` (script, value),
    /// with `confirmations`, that the indexer serves; the outpoint of its
    /// second output.
    fn transaction(
        &self,
        serial: u64,
        first: (Vec<u8>, u64),
        second: (Vec<u8>, u64),
        confirmations: u64,
    ) -> (String, u32, u64) {
        use bitcoin::hashes::Hash as _;
        let value = second.1;
        let tx = bitcoin::Transaction {
            version: bitcoin::transaction::Version::TWO,
            lock_time: bitcoin::absolute::LockTime::ZERO,
            input: vec![bitcoin::TxIn {
                previous_output: bitcoin::OutPoint {
                    txid: bitcoin::Txid::from_byte_array([serial as u8; 32]),
                    vout: 0,
                },
                ..Default::default()
            }],
            output: [first, second]
                .into_iter()
                .map(|(script, value)| bitcoin::TxOut {
                    value: bitcoin::Amount::from_sat(value),
                    script_pubkey: bitcoin::ScriptBuf::from_bytes(script),
                })
                .collect(),
        };
        let txid = tx.compute_txid().to_string();
        self.ledger.lock().unwrap().transactions.insert(
            txid.clone(),
            (
                bitcoin::consensus::encode::serialize_hex(&tx),
                confirmations,
            ),
        );
        (txid, 1, value)
    }

    /// A Decred transaction whose second output pays `script` `value`, in
    /// its full serialization, that the indexer serves; the outpoint of
    /// that output. Its id is BLAKE-256 of its prefix.
    fn decred_transaction(&self, serial: u64, script: Vec<u8>, value: u64) -> (String, u32, u64) {
        let compact = |n: usize| bitcoin::consensus::serialize(&bitcoin::VarInt(n as u64));
        let mut prefix = Vec::new();
        prefix.extend(compact(1));
        prefix.extend([serial as u8; 32]);
        prefix.extend(0u32.to_le_bytes());
        prefix.push(0);
        prefix.extend(u32::MAX.to_le_bytes());
        prefix.extend(compact(2));
        for (script, value) in [(P2PKH.to_vec(), 1u64), (script, value)] {
            prefix.extend(value.to_le_bytes());
            prefix.extend(0u16.to_le_bytes());
            prefix.extend(compact(script.len()));
            prefix.extend(script);
        }
        prefix.extend([0; 8]);
        let mut id = crate::derivation::decred::blake256(
            &[&((1u32 << 16) | 1).to_le_bytes()[..], &prefix].concat(),
        );
        id.reverse();
        let mut raw = 1u32.to_le_bytes().to_vec();
        raw.extend(prefix);
        raw.extend(compact(1));
        raw.extend([0; 16]);
        raw.extend(compact(0));
        let txid = hex::encode(id);
        self.ledger
            .lock()
            .unwrap()
            .transactions
            .insert(txid.clone(), (hex::encode(raw), 6));
        (txid, 1, value)
    }

    fn request(&self, chain: Chain, units: u64) -> SendExecutionRequest {
        SendExecutionRequest {
            token_standard: None,
            chain_id: chain,
            wallet_id: "w".into(),
            password: None,
            to_address: self.context.derive(9).unwrap().0,
            amount_str: crate::amount::decimal::from_units(
                u128::from(units),
                u32::from(chain.native_decimals()),
            ),
            contract_address: None,
            token_decimals: None,
            fee_rate_svb: None,
            fee_sat: None,
            gas_budget: None,
            fee_amount: None,
            evm_overrides: None,
            memo: None,
            coins: Vec::new(),
            additional_payments: Vec::new(),
            fee_priority: None,
        }
    }
}

/// Every account network but Litecoin and Peercoin, whose transfers have
/// stages of their own; with the amounts' scale (Dogecoin's static fee and
/// Qtum's fee rate are a hundred times the others', and Kaspa's storage
/// mass refuses outputs of less than about a tenth of a kaspa beside the
/// coins they spend).
fn account_networks() -> impl Iterator<Item = (Chain, u64)> {
    Chain::all()
        .filter(|chain| {
            chain.uses_account_utxo()
                && !matches!(
                    chain.mainnet_counterpart(),
                    Chain::Litecoin | Chain::Peercoin
                )
        })
        .map(|chain| {
            let scale = match chain.mainnet_counterpart() {
                // Qtum's minimum fee rate is 400 sat/vB.
                Chain::Dogecoin | Chain::Qtum => 100,
                Chain::Kaspa => 1_000,
                _ => 1,
            };
            (chain, scale)
        })
}

/// A send spends the largest outputs it needs from any of the account's
/// addresses, each input carrying the source whose key signs it, and
/// returns its change to the wallet's own address.
#[tokio::test]
async fn an_account_transfer_spends_outputs_from_each_address_with_its_own_key() {
    for (chain, scale) in account_networks() {
        let account = Account::new(chain).await;
        account.fund(&account.root, 1, 100_000 * scale);
        account.fund(&account.receive.0, 2, 300_000 * scale);
        account.fund(&account.change.0, 3, 500_000 * scale);
        let built = account
            .service
            .build_send(account.request(chain, 600_000 * scale))
            .await
            .unwrap();
        let PreparedPayload::AccountTransfer(prepared) = account
            .service
            .load_send_artifact(built.id.clone())
            .await
            .unwrap()
            .prepared
        else {
            panic!("{chain}: not an account transfer")
        };
        let sources: Vec<_> = prepared
            .inputs
            .iter()
            .map(|input| {
                (
                    input.source.address.clone(),
                    input.source.derivation_path.clone(),
                    input.utxo.value,
                )
            })
            .collect();
        assert_eq!(
            sources,
            [
                (
                    account.change.0.clone(),
                    account.change.1.clone(),
                    500_000 * scale
                ),
                (
                    account.receive.0.clone(),
                    account.receive.1.clone(),
                    300_000 * scale
                ),
            ],
            "{chain}"
        );
        assert!(prepared.fee > 0, "{chain}");
        assert_eq!(
            prepared.outputs,
            [
                (
                    crate::send::account_utxo::recipient_script(
                        chain,
                        &account.context.derive(9).unwrap().0
                    )
                    .unwrap(),
                    600_000 * scale
                ),
                (
                    crate::send::account_utxo::source_script(chain, &account.root).unwrap(),
                    200_000 * scale - prepared.fee
                ),
            ],
            "{chain}"
        );
        let signed = account
            .service
            .sign_send(built.id, built.review_digest, None, None)
            .await
            .unwrap();
        assert_eq!(signed.stage, SendStage::Signed, "{chain}");
        assert!(signed.signed_payload.is_some(), "{chain}");
    }
}

/// An output spent since the review is not signed for.
#[tokio::test]
async fn an_output_spent_after_review_is_refused_at_signing() {
    for (chain, scale) in account_networks() {
        let account = Account::new(chain).await;
        account.fund(&account.root, 1, 100_000 * scale);
        account.fund(&account.change.0, 3, 500_000 * scale);
        let built = account
            .service
            .build_send(account.request(chain, 100_000 * scale))
            .await
            .unwrap();
        account
            .ledger
            .lock()
            .unwrap()
            .outputs
            .remove(&account.change.0);
        let refused = account
            .service
            .sign_send(built.id.clone(), built.review_digest, None, None)
            .await
            .unwrap_err();
        assert!(
            refused.to_string().contains("Input changed or was spent"),
            "{chain}: {refused}"
        );
        assert_eq!(
            account.service.inspect_send(built.id).await.unwrap().stage,
            SendStage::Prepared,
            "{chain}"
        );
    }
}

/// Where a signature would not commit to an input's amount, an output the
/// indexer lists for less than its transaction pays is refused before
/// anything is built: the amount is the transaction's, so a difference
/// cannot go unseen to the fee.
#[tokio::test]
async fn an_understated_input_is_refused_where_signatures_commit_no_amount() {
    let mut read = Vec::new();
    for (chain, scale) in account_networks() {
        let account = Account::new(chain).await;
        let script = crate::send::account_utxo::source_script(chain, &account.root).unwrap();
        if !chain.reads_outputs_from_transactions(&script) {
            continue;
        }
        account.fund(&account.root, 1, 1_000_000 * scale);
        account
            .ledger
            .lock()
            .unwrap()
            .outputs
            .get_mut(&account.root)
            .unwrap()[0]
            .2 /= 10;
        let refused = account
            .service
            .build_send(account.request(chain, 50_000 * scale))
            .await
            .unwrap_err();
        assert!(
            refused.to_string().contains("does not pay"),
            "{chain}: {refused}"
        );
        read.push(chain.mainnet_counterpart());
    }
    for chain in [Chain::Dogecoin, Chain::Dash, Chain::Decred, Chain::Qtum] {
        assert!(read.contains(&chain), "{chain}: {read:?}");
    }
}

/// An amount the network would not relay is refused before it is built, on
/// every account network as on its multisig accounts. Kaspa's storage mass
/// refuses one this small beside the coin it spends as well.
#[tokio::test]
async fn an_amount_below_the_dust_threshold_is_refused() {
    for (chain, scale) in account_networks() {
        let account = Account::new(chain).await;
        account.fund(&account.root, 1, 1_000_000 * scale);
        let dust = crate::service::send_stage::utxo::change_dust(chain).unwrap();
        let refused = account
            .service
            .build_send(account.request(chain, dust - 1))
            .await
            .unwrap_err();
        assert!(
            refused.to_string().contains("dust threshold"),
            "{chain}: {refused}"
        );
        let at_dust = account
            .service
            .build_send(account.request(chain, dust))
            .await;
        if chain.mainnet_counterpart() == Chain::Kaspa {
            let refused = at_dust.unwrap_err().to_string();
            assert!(refused.contains("storage mass"), "{chain}: {refused}");
        } else {
            at_dust.unwrap();
        }
    }
}

/// Where outputs carry inscriptions and runes, a send spends only the
/// outputs the Ordinals indexer lists as carrying nothing else, and with no
/// Ordinals indexer it is not built at all.
#[tokio::test]
async fn an_output_carrying_an_inscription_or_a_rune_is_never_spent() {
    for chain in Chain::all().filter(|chain| chain.carries_ordinals()) {
        let account = Account::new(chain).await;
        account.fund(&account.root, 1, 100_000);
        account.fund(&account.receive.0, 2, 900_000);
        {
            let mut ledger = account.ledger.lock().unwrap();
            let (txid, vout, _) = ledger.held(chain, &account.receive.0)[0].clone();
            ledger.inscribed.insert((txid, vout));
        }
        let refused = account
            .service
            .build_send(account.request(chain, 200_000))
            .await
            .unwrap_err();
        assert!(
            refused.to_string().contains("Insufficient funds"),
            "{chain}: {refused}"
        );
        let built = account
            .service
            .build_send(account.request(chain, 50_000))
            .await
            .unwrap();
        let PreparedPayload::AccountTransfer(prepared) = account
            .service
            .load_send_artifact(built.id)
            .await
            .unwrap()
            .prepared
        else {
            panic!("{chain}: not an account transfer")
        };
        let spent: Vec<_> = prepared
            .inputs
            .iter()
            .map(|input| input.source.address.as_str())
            .collect();
        assert_eq!(spent, [account.root.as_str()], "{chain}");

        let mut capabilities = EndpointCapability::ALL.to_vec();
        capabilities.retain(|capability| *capability != EndpointCapability::Ordinals);
        account
            .service
            .serve(vec![ChainEndpoints {
                capabilities,
                chain_id: chain,
                endpoints: vec![account.server.uri()],
            }])
            .await
            .unwrap();
        let refused = account
            .service
            .build_send(account.request(chain, 50_000))
            .await
            .unwrap_err();
        assert!(
            refused.to_string().contains("No Ordinals indexer"),
            "{chain}: {refused}"
        );
    }
}

/// A coin the user freezes is spent by no send until thawed.
#[tokio::test]
async fn a_frozen_coin_is_not_spent() {
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000);
    account.fund(&account.receive.0, 2, 900_000);
    let (txid, vout, _) = account
        .ledger
        .lock()
        .unwrap()
        .held(chain, &account.receive.0)[0]
        .clone();
    account
        .service
        .set_coin_frozen("w".into(), txid.clone(), vout, true)
        .await
        .unwrap();
    let refused = account
        .service
        .build_send(account.request(chain, 200_000))
        .await
        .unwrap_err();
    assert!(
        refused.to_string().contains("Insufficient funds"),
        "{refused}"
    );
    account
        .service
        .set_coin_frozen("w".into(), txid, vout, false)
        .await
        .unwrap();
    account
        .service
        .build_send(account.request(chain, 200_000))
        .await
        .unwrap();
}

/// A Bitcoin send pays each recipient in order, then its memo in an
/// `OP_RETURN` output, then its change; spends exactly the coins chosen, at
/// the rate asked; and its review states the exact fee and everything that
/// leaves the wallet. A chosen coin that is frozen or not the wallet's is
/// refused, as are these options on another network.
#[tokio::test]
async fn a_bitcoin_send_pays_each_recipient_its_memo_from_the_coins_chosen() {
    use crate::send::stages::{FeeBound, NetworkFee};
    use crate::send::{CoinOutpoint, SendPayment};
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000);
    account.fund(&account.receive.0, 2, 900_000);
    let (txid, vout, _) = account.ledger.lock().unwrap().held(chain, &account.root)[0].clone();
    let second = account.context.derive(10).unwrap().0;
    let memo = crate::send::payment_memo::PaymentMemo {
        kind: crate::registry::PaymentMemoKind::MemoText,
        value: "rent".into(),
    };
    let request = || {
        let mut request = account.request(chain, 40_000);
        request.coins = vec![CoinOutpoint {
            txid: txid.clone(),
            vout,
        }];
        request.additional_payments = vec![SendPayment {
            address: second.clone(),
            amount: "0.0003".into(),
            memo: None,
        }];
        request.memo = Some(memo.clone());
        request.fee_rate_svb = Some("3".into());
        request
    };
    let built = account.service.build_send(request()).await.unwrap();
    let PreparedPayload::AccountTransfer(prepared) = account
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap()
        .prepared
    else {
        panic!("not an account transfer")
    };
    let spent: Vec<_> = prepared
        .inputs
        .iter()
        .map(|input| (input.utxo.txid.to_string(), input.utxo.vout))
        .collect();
    assert_eq!(spent, [(txid.clone(), vout)]);
    let script =
        |address: &str| crate::send::account_utxo::recipient_script(chain, address).unwrap();
    let to = account.request(chain, 1).to_address;
    let change = 100_000 - 40_000 - 30_000 - prepared.fee;
    assert_eq!(
        prepared.outputs,
        [
            (script(&to), 40_000),
            (script(&second), 30_000),
            (
                crate::send::bitcoin::op_return_script(chain, &memo).unwrap(),
                0
            ),
            (
                crate::send::account_utxo::source_script(chain, &account.root).unwrap(),
                change
            ),
        ]
    );
    let vsize = crate::send::bitcoin::estimate_vsize(
        prepared
            .inputs
            .iter()
            .map(|input| input.utxo.script_pubkey.as_slice()),
        prepared.outputs.iter().map(|(script, _)| script.len()),
    )
    .unwrap();
    assert_eq!(prepared.fee, vsize * 3);
    let units = |sats: u64| crate::amount::decimal::from_units(u128::from(sats), 8);
    assert_eq!(
        built.review.network_fee,
        Some(NetworkFee {
            amount: units(prepared.fee),
            bound: FeeBound::Exact,
            value: None,
        })
    );
    assert_eq!(built.review.total, Some(units(70_000 + prepared.fee)));
    assert_eq!(built.additional_payments, request().additional_payments);

    account
        .service
        .set_coin_frozen("w".into(), txid.clone(), vout, true)
        .await
        .unwrap();
    let refused = account.service.build_send(request()).await.unwrap_err();
    assert!(refused.to_string().contains("frozen"), "{refused}");
    let mut stranger = request();
    stranger.coins[0].txid = "77".repeat(32);
    let refused = account.service.build_send(stranger).await.unwrap_err();
    assert!(
        refused.to_string().contains("not this wallet's"),
        "{refused}"
    );

    // A rate above Bitcoin Core's own ceiling is refused, typed or not: at
    // 10,001 sat/vB this send would pay more in fee than it sends.
    for (rate, taken) in [("10000", true), ("10001", false), ("1000000", false)] {
        let policy = account.service.account_fee_policy(chain, Some(rate)).await;
        assert_eq!(policy.is_ok(), taken, "{rate}");
    }
    let mut dear = request();
    dear.fee_rate_svb = Some("10001".into());
    let refused = account.service.build_send(dear).await.unwrap_err();
    assert!(
        refused.to_string().contains("Invalid fee rate"),
        "{refused}"
    );

    // A further recipient passes the same address rule as the first:
    // another network's address, or none at all, is refused before anything
    // is built.
    for foreign in ["1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2", "not an address"] {
        let mut request = request();
        request.additional_payments[0].address = foreign.into();
        let refused = account.service.build_send(request).await.unwrap_err();
        assert!(
            refused.to_string().contains("Invalid destination"),
            "{foreign}: {refused}"
        );
    }

    let dogecoin = Account::new(Chain::Dogecoin).await;
    dogecoin.fund(&dogecoin.root, 1, 1_000_000_000);
    let mut request = dogecoin.request(Chain::Dogecoin, 100_000_000);
    request.additional_payments = vec![SendPayment {
        address: dogecoin.receive.0.clone(),
        amount: "1".into(),
        memo: None,
    }];
    let refused = dogecoin.service.build_send(request).await.unwrap_err();
    assert!(
        refused.to_string().contains("does not take that option"),
        "{refused}"
    );
}

/// Dogecoin Core charges an output under 0.01 DOGE that much again in fee
/// and relays none under 0.001 DOGE, so smaller change joins the fee.
#[tokio::test]
async fn dogecoin_change_under_its_dust_limit_joins_the_fee() {
    let chain = Chain::Dogecoin;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000_000);
    // One input and two outputs fit a kilobyte: a 0.01 DOGE fee, leaving
    // 0.005 DOGE of change.
    let built = account
        .service
        .build_send(account.request(chain, 98_500_000))
        .await
        .unwrap();
    let PreparedPayload::AccountTransfer(prepared) = account
        .service
        .load_send_artifact(built.id)
        .await
        .unwrap()
        .prepared
    else {
        panic!("not an account transfer")
    };
    assert_eq!(prepared.outputs.len(), 1);
    assert_eq!(prepared.fee, 1_500_000);
}

/// A Zcash transfer is bound to the network upgrade and expiry height it was
/// built under: an indexer on another upgrade's branch, or a tip at its
/// expiry, signs nothing, and a signed transfer past its expiry is not sent
/// again.
#[tokio::test]
async fn a_zcash_transfer_is_signed_and_sent_only_on_its_branch_before_its_expiry() {
    let chain = Chain::Zcash;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 1_000_000);
    let built = account
        .service
        .build_send(account.request(chain, 100_000))
        .await
        .unwrap();
    let PreparedPayload::AccountTransfer(prepared) = account
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap()
        .prepared
    else {
        panic!("not an account transfer")
    };
    let AccountProtocol::Zcash { expiry_height, .. } = prepared.protocol else {
        panic!("not a Zcash transfer")
    };
    // NU7's 120 blocks past the next one.
    assert_eq!(expiry_height, 3_620_121);
    let sign = || {
        account
            .service
            .sign_send(built.id.clone(), built.review_digest.clone(), None, None)
    };
    // NU5's branch, NU6.2's, and NU6.3's, which NU7 replaced.
    for stale in [0xc2d6_d0b4, 0x5437_f330, 0x37a5_165b] {
        account.ledger.lock().unwrap().claimed_branch = Some(stale);
        let refused = sign().await.unwrap_err();
        assert!(
            refused
                .to_string()
                .contains("Zcash consensus upgrade is unsupported or inconsistent"),
            "{stale:08x}: {refused}"
        );
    }
    account.ledger.lock().unwrap().claimed_branch = None;
    account.ledger.lock().unwrap().height = expiry_height;
    let refused = sign().await.unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("Zcash transaction expired or consensus changed"),
        "{refused}"
    );
    assert_eq!(
        account
            .service
            .inspect_send(built.id.clone())
            .await
            .unwrap()
            .stage,
        SendStage::Prepared
    );

    account.ledger.lock().unwrap().height = 3_620_000;
    let signed = sign().await.unwrap();
    account.ledger.lock().unwrap().accepted_hash = signed.transaction_hash.clone().unwrap();
    let sent = account
        .service
        .broadcast_send(signed.id.clone(), vec![account.server.uri()])
        .await
        .unwrap();
    assert_eq!(sent.attempts[0].outcome, SubmissionOutcome::Accepted);
    account.ledger.lock().unwrap().height = expiry_height;
    let refused = account
        .service
        .broadcast_send(signed.id.clone(), vec![account.server.uri()])
        .await
        .unwrap_err();
    assert!(
        refused.to_string().contains("Signed transaction expired"),
        "{refused}"
    );
    assert_eq!(
        account.ledger.lock().unwrap().submitted,
        [signed.signed_payload.unwrap()]
    );
    assert_eq!(
        account
            .service
            .inspect_send(signed.id)
            .await
            .unwrap()
            .attempts
            .len(),
        1
    );
}

/// A transparent Zcash send spends exactly the coins chosen and pays each
/// recipient in order, then its change, for ZIP-317's conventional fee of
/// what it spends and pays: librustzcash's builder, given the same coins,
/// outputs and expiry under the same upgrade, accepts that fee and makes the
/// same bytes. A fee rate is not a Zcash send's option.
#[tokio::test]
async fn a_zcash_send_pays_each_recipient_from_the_coins_chosen_as_librustzcash_builds_it() {
    use crate::send::stages::{FeeBound, NetworkFee};
    use crate::send::{CoinOutpoint, SendPayment};
    use zcash_primitives::transaction::builder::{BuildConfig, Builder, BundlePadding};
    use zcash_primitives::transaction::fees::zip317::FeeRule;
    use zcash_protocol::consensus::{BlockHeight, Network};
    use zcash_protocol::value::Zatoshis;
    let chain = Chain::Zcash;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 1_000_000);
    account.fund(&account.receive.0, 2, 600_000);
    let (txid, vout, _) = account
        .ledger
        .lock()
        .unwrap()
        .held(chain, &account.receive.0)[0]
        .clone();
    let second = account.context.derive(10).unwrap().0;
    let request = || {
        let mut request = account.request(chain, 100_000);
        request.coins = vec![CoinOutpoint {
            txid: txid.clone(),
            vout,
        }];
        request.additional_payments = vec![SendPayment {
            address: second.clone(),
            amount: "0.002".into(),
            memo: None,
        }];
        request
    };
    let built = account.service.build_send(request()).await.unwrap();
    let PreparedPayload::AccountTransfer(prepared) = account
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap()
        .prepared
    else {
        panic!("not an account transfer")
    };
    let spent: Vec<_> = prepared
        .inputs
        .iter()
        .map(|input| (input.utxo.txid.to_string(), input.utxo.vout))
        .collect();
    assert_eq!(spent, [(txid.clone(), vout)]);
    let script =
        |address: &str| crate::send::account_utxo::recipient_script(chain, address).unwrap();
    let to = account.request(chain, 1).to_address;
    // One input and three outputs: three logical actions.
    assert_eq!(prepared.fee, 15_000);
    assert_eq!(
        prepared.outputs,
        [
            (script(&to), 100_000),
            (script(&second), 200_000),
            (script(&account.root), 600_000 - 300_000 - 15_000),
        ]
    );
    assert_eq!(
        built.review.network_fee,
        Some(NetworkFee {
            amount: "0.00015".into(),
            bound: FeeBound::Exact,
            value: None,
        })
    );
    assert_eq!(built.additional_payments, request().additional_payments);
    let AccountProtocol::Zcash { expiry_height, .. } = prepared.protocol else {
        panic!("not a Zcash transfer")
    };
    let signed = account
        .service
        .sign_send(built.id.clone(), built.review_digest.clone(), None, None)
        .await
        .unwrap();

    // librustzcash's builder: V5 under NU7 at the next block, the same
    // expiry, and the coin's key from the same phrase and path.
    let key = crate::derivation::dispatch::derive_for_chain(
        chain,
        SEED,
        account.receive.1.as_deref().unwrap(),
        None,
        None,
        None,
        crate::derivation::types::Wants::PRIVATE_KEY,
    )
    .unwrap()
    .private_key_hex
    .unwrap();
    let key = secp256k1_zcash::SecretKey::from_secret_bytes(
        hex::decode(key).unwrap().try_into().unwrap(),
    )
    .unwrap();
    let mut keys = zcash_transparent::builder::TransparentSigningSet::new();
    let pubkey = keys.add_key(key);
    let mut builder = Builder::new(
        Network::MainNetwork,
        BlockHeight::from_u32(3_620_001),
        BuildConfig::Standard {
            sapling_anchor: None,
            orchard_anchor: None,
            ironwood_anchor: None,
            orchard_padding: BundlePadding::DEFAULT,
            ironwood_padding: BundlePadding::DEFAULT,
        },
    )
    .with_expiry_height(BlockHeight::from_u32(expiry_height));
    builder
        .propose_version::<std::convert::Infallible>(zcash_primitives::transaction::TxVersion::V5)
        .unwrap();
    for input in &prepared.inputs {
        builder
            .add_transparent_p2pkh_input(
                pubkey,
                zcash_transparent::bundle::OutPoint::new(
                    input.utxo.txid.wire_bytes(),
                    input.utxo.vout,
                ),
                zcash_transparent::bundle::TxOut::new(
                    Zatoshis::from_u64(input.utxo.value).unwrap(),
                    zcash_transparent::address::Script(zcash_script::script::Code(
                        input.utxo.script_pubkey.clone(),
                    )),
                ),
            )
            .unwrap();
    }
    for (script, value) in &prepared.outputs {
        let hash: [u8; 20] = script[3..23].try_into().unwrap();
        builder
            .add_transparent_output(
                &zcash_transparent::address::TransparentAddress::PublicKeyHash(hash),
                Zatoshis::from_u64(*value).unwrap(),
            )
            .unwrap();
    }
    // The build balances only at the fee ZIP-317 requires.
    let reference = builder
        .build(
            &keys,
            &[],
            &[],
            crate::wallet_db::zcash::zcash_rng(),
            &crate::send::zcash_shielded::NoSapling,
            &crate::send::zcash_shielded::NoSapling,
            &FeeRule::standard(),
        )
        .unwrap();
    let mut bytes = Vec::new();
    reference.transaction().write(&mut bytes).unwrap();
    assert_eq!(signed.signed_payload.unwrap(), hex::encode(bytes));
    assert_eq!(
        signed.transaction_hash.unwrap(),
        reference.transaction().txid().to_string()
    );

    let mut rated = request();
    rated.fee_rate_svb = Some("3".into());
    let options = crate::send::SendOptions {
        fee_rate: Some("3".into()),
        ..Default::default()
    };
    let refused = options.apply(&mut rated).unwrap_err();
    assert!(
        refused.to_string().contains("does not take that option"),
        "{refused}"
    );
}

/// Qtum, Fractal Bitcoin, eCash and DigiByte: a send is built from the
/// account's outputs, signed, and broadcast through the network's own
/// indexer API (Blockbook, Esplora, Chronik's protobuf), which is first
/// checked to be the network, and the bytes sent are the bytes signed.
#[tokio::test]
async fn each_new_network_builds_signs_and_broadcasts_through_its_indexer() {
    for chain in [
        Chain::Qtum,
        Chain::FractalBitcoin,
        Chain::Ecash,
        Chain::Digibyte,
    ] {
        let scale = if chain == Chain::Qtum { 100 } else { 1 };
        let account = Account::new(chain).await;
        account.fund(&account.root, 1, 100_000 * scale);
        account.fund(&account.change.0, 3, 500_000 * scale);
        let built = account
            .service
            .build_send(account.request(chain, 300_000 * scale))
            .await
            .unwrap();
        let PreparedPayload::AccountTransfer(prepared) = account
            .service
            .load_send_artifact(built.id.clone())
            .await
            .unwrap()
            .prepared
        else {
            panic!("{chain}: not an account transfer")
        };
        assert_eq!(
            prepared.protocol,
            AccountProtocol::for_chain(chain).unwrap(),
            "{chain}"
        );
        // Each network's fee floor: Qtum's 400 sat/vB on one P2PKH input
        // and two outputs (226 bytes), DigiByte's 100 on one P2WPKH input
        // (141 vB), eCash's 1,000 per started kilobyte; Fractal pays the
        // indexer's 2 sat/vB.
        let expected_fee = match chain {
            Chain::Qtum => 226 * 400,
            Chain::Digibyte => 141 * 100,
            Chain::Ecash => 1_000,
            _ => 141 * 2,
        };
        assert_eq!(prepared.fee, expected_fee, "{chain}");
        let signed = account
            .service
            .sign_send(built.id, built.review_digest, None, None)
            .await
            .unwrap();
        let hash = signed.transaction_hash.clone().unwrap();
        account.ledger.lock().unwrap().accepted_hash = hash.clone();
        let sent = account
            .service
            .broadcast_send(signed.id.clone(), vec![account.server.uri()])
            .await
            .unwrap();
        assert_eq!(
            sent.attempts[0].outcome,
            SubmissionOutcome::Accepted,
            "{chain}"
        );
        assert_eq!(
            sent.transaction_hash.as_deref(),
            Some(hash.as_str()),
            "{chain}"
        );
        assert_eq!(
            account.ledger.lock().unwrap().submitted,
            [signed.signed_payload.unwrap()],
            "{chain}"
        );
    }
}

/// Fractal's keys and addresses are Bitcoin's, so its outputs are read
/// only from an indexer naming Fractal's block 1: in a process whose
/// indexer names Bitcoin's, a send is neither built nor, once reviewed,
/// signed. eCash's indexer must name its block 896,800 before it
/// broadcasts.
#[tokio::test]
async fn an_indexer_on_another_network_is_refused_before_signing() {
    let bitcoin_block_one = Chain::Bitcoin.identity_block().unwrap().1;
    let account = Account::new(Chain::FractalBitcoin).await;
    account.fund(&account.root, 1, 500_000);
    account.ledger.lock().unwrap().claimed_identity = Some(bitcoin_block_one.clone());
    account.service.network_checks.forget();
    let refused = account
        .service
        .build_send(account.request(Chain::FractalBitcoin, 100_000))
        .await
        .unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("is not on the Fractal Bitcoin network"),
        "{refused}"
    );
    account.ledger.lock().unwrap().claimed_identity = None;
    account.service.network_checks.forget();
    let built = account
        .service
        .build_send(account.request(Chain::FractalBitcoin, 100_000))
        .await
        .unwrap();
    account.ledger.lock().unwrap().claimed_identity = Some(bitcoin_block_one);
    account.service.network_checks.forget();
    let refused = account
        .service
        .sign_send(built.id.clone(), built.review_digest, None, None)
        .await
        .unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("is not on the Fractal Bitcoin network"),
        "{refused}"
    );
    assert_eq!(
        account.service.inspect_send(built.id).await.unwrap().stage,
        SendStage::Prepared
    );

    // A Bitcoin Cash Chronik (any block there but eCash's) takes no eCash
    // broadcast.
    let account = Account::new(Chain::Ecash).await;
    account.fund(&account.root, 1, 500_000);
    let built = account
        .service
        .build_send(account.request(Chain::Ecash, 100_000))
        .await
        .unwrap();
    let signed = account
        .service
        .sign_send(built.id, built.review_digest, None, None)
        .await
        .unwrap();
    account.ledger.lock().unwrap().claimed_identity = Some("11".repeat(32));
    account.service.network_checks.forget();
    assert!(
        account
            .service
            .broadcast_send(signed.id, vec![account.server.uri()])
            .await
            .is_err()
    );
    assert!(account.ledger.lock().unwrap().submitted.is_empty());
}

/// A Qtum staking reward is spent only once it has 2,000 confirmations, and
/// a coinstake output paying the key itself (P2PK) is never spent by the
/// account's P2PKH signer; an output the indexer lists that its
/// transaction does not pay is refused.
#[tokio::test]
async fn qtum_spends_only_mature_outputs_paying_its_address() {
    let chain = Chain::Qtum;
    let account = Account::new(chain).await;
    let script = crate::send::account_utxo::source_script(chain, &account.root).unwrap();
    let p2pk = [&[0x21][..], &[0x02; 33][..], &[0xac][..]].concat();
    // A coinstake's first output is empty and worthless.
    let coinstake = (Vec::new(), 0);
    let ordinary = account.transaction(1, (P2PKH.to_vec(), 1), (script.clone(), 50_000_000), 6);
    let maturing = account.transaction(2, coinstake.clone(), (script.clone(), 200_000_000), 1_999);
    let to_the_key = account.transaction(3, coinstake.clone(), (p2pk, 300_000_000), 5_000);
    account.ledger.lock().unwrap().outputs.insert(
        account.root.clone(),
        vec![ordinary.clone(), maturing, to_the_key],
    );
    let refused = account
        .service
        .build_send(account.request(chain, 60_000_000))
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("nsufficient"), "{refused}");
    let built = account
        .service
        .build_send(account.request(chain, 20_000_000))
        .await
        .unwrap();
    let PreparedPayload::AccountTransfer(prepared) = account
        .service
        .load_send_artifact(built.id)
        .await
        .unwrap()
        .prepared
    else {
        panic!("not an account transfer")
    };
    assert_eq!(prepared.inputs.len(), 1);
    assert_eq!(prepared.inputs[0].utxo.txid.to_string(), ordinary.0);

    // Matured at 2,000 confirmations, the reward is spent too.
    let matured = account.transaction(4, coinstake, (script.clone(), 200_000_000), 2_000);
    account
        .ledger
        .lock()
        .unwrap()
        .outputs
        .insert(account.root.clone(), vec![ordinary, matured.clone()]);
    let built = account
        .service
        .build_send(account.request(chain, 150_000_000))
        .await
        .unwrap();
    let PreparedPayload::AccountTransfer(prepared) = account
        .service
        .load_send_artifact(built.id)
        .await
        .unwrap()
        .prepared
    else {
        panic!("not an account transfer")
    };
    assert_eq!(prepared.inputs[0].utxo.txid.to_string(), matured.0);

    // The indexer lists an amount its transaction does not pay.
    account
        .ledger
        .lock()
        .unwrap()
        .outputs
        .insert(account.root.clone(), vec![(matured.0, 1, 199_999_999)]);
    assert!(
        account
            .service
            .build_send(account.request(chain, 20_000_000))
            .await
            .is_err()
    );
}

/// Sign and broadcast `built`, the indexer accepting it and serving it
/// unconfirmed, the outputs it spends gone from the addresses' lists.
async fn sign_and_broadcast(
    account: &Account,
    built: crate::send::stages::SendArtifact,
) -> crate::send::stages::SendArtifact {
    let PreparedPayload::AccountTransfer(prepared) = account
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap()
        .prepared
    else {
        panic!("not an account transfer")
    };
    let signed = account
        .service
        .sign_send(built.id, built.review_digest, None, None)
        .await
        .unwrap();
    let hash = signed.transaction_hash.clone().unwrap();
    {
        let mut ledger = account.ledger.lock().unwrap();
        ledger.accepted_hash = hash.clone();
        ledger
            .transactions
            .insert(hash, (signed.signed_payload.clone().unwrap(), 0));
        for input in &prepared.inputs {
            for outputs in ledger.outputs.values_mut() {
                outputs.retain(|(txid, vout, _)| {
                    (txid.as_str(), *vout)
                        != (input.utxo.txid.to_string().as_str(), input.utxo.vout)
                });
            }
        }
    }
    let sent = account
        .service
        .broadcast_send(signed.id, vec![account.server.uri()])
        .await
        .unwrap();
    assert_eq!(
        sent.attempts.last().unwrap().outcome,
        SubmissionOutcome::Accepted
    );
    sent
}

/// The account transfer the stored send `id` prepared.
async fn prepared_transfer(account: &Account, id: &str) -> PreparedAccountTransfer {
    let PreparedPayload::AccountTransfer(prepared) = account
        .service
        .load_send_artifact(id.to_string())
        .await
        .unwrap()
        .prepared
    else {
        panic!("not an account transfer")
    };
    prepared
}

/// BIP-125's floor: every evicted fee, the replaced transaction's
/// descendants' included, and 1 sat/vB of the replacement's own size; a
/// higher rate than the replaced one's in whole sat per 1,000 vB; and the
/// rate of the best chunk of what it evicts, four weight units a virtual
/// byte.
#[test]
fn a_replacement_pays_what_it_evicts_its_relay_and_a_higher_rate() {
    use super::super::fee_bump::{Evicted, replacement_minimum_fee};
    let alone = Evicted::alone;
    assert_eq!(replacement_minimum_fee(&alone(282, 564), 141), 423);
    // A much larger replacement still pays a higher rate: 10 sat/vB over
    // 100 vB is 1,000, so 500 vB pays more than 5,000.
    assert_eq!(replacement_minimum_fee(&alone(1_000, 400), 500), 5_001);
    // 20,001 over 2,000 vB is 10,000.5 sat per 1,000 vB, which Bitcoin
    // Core 29 rounds down to the replaced rate and refuses.
    assert_eq!(replacement_minimum_fee(&alone(1_000, 400), 2_000), 20_002);
    // A child's 2,200 sat is paid too.
    let with_child = alone(282, 564).with(2_200, 440, &[0]);
    assert_eq!(replacement_minimum_fee(&with_child, 141), 282 + 2_200 + 141);
    // A replacement larger than a parent and its child together pays their
    // rate together, 20 sat/vB, over all of its size.
    let paid_for = alone(1_000, 400).with(3_000, 400, &[0]);
    assert_eq!(replacement_minimum_fee(&paid_for, 500), 10_000);
}

/// The chunk whose rate a replacement pays is the evicted set paying the
/// most per weight unit among those holding every evicted transaction
/// their members spend: two children that pay more than their parent go
/// together and a grandchild paying less stays out; a grandchild comes
/// with both its parents, in whatever order they are listed.
#[test]
fn a_replacement_pays_the_rate_of_the_best_chunk_it_evicts() {
    use super::super::fee_bump::{Evicted, replacement_minimum_fee};
    // The replaced transaction pays nothing over 400 units, each child
    // 4,000 over 400 and a grandchild nothing over 4,000: the best is the
    // first three, 8,000 over 1,200 units, so 1,000 vB pays 26,667.
    let children = Evicted::alone(0, 400)
        .with(4_000, 400, &[0])
        .with(4_000, 400, &[0])
        .with(0, 4_000, &[1]);
    assert_eq!(replacement_minimum_fee(&children, 1_000), 26_667);
    // A grandchild of 10,000 spends both children of 100 each, so all four
    // are the chunk: 10,300 over 1,600 units.
    let both = Evicted::alone(100, 400)
        .with(100, 400, &[0])
        .with(100, 400, &[0])
        .with(10_000, 400, &[1, 2]);
    assert_eq!(replacement_minimum_fee(&both, 1_000), 25_750);
    let listed_first = Evicted::alone(100, 400)
        .with(10_000, 400, &[2, 3])
        .with(100, 400, &[0])
        .with(100, 400, &[0]);
    assert_eq!(replacement_minimum_fee(&listed_first, 1_000), 25_750);
}

/// The wallet's own sends a replacement evicts: those spending an output
/// of the replaced transaction, and those spending theirs in turn, in any
/// order; not one spending something else.
#[test]
fn a_replacement_evicts_the_sends_spending_what_it_replaces() {
    use super::super::fee_bump::spending;
    let txid = |byte: u8| -> Txid { hex::encode([byte; 32]).parse().unwrap() };
    let spends = |parents: &[u8]| parents.iter().map(|byte| txid(*byte)).collect();
    // 4 spends 3, which spends 1, which spends the replaced 9; 2 spends
    // an unrelated 8; 5 spends 8 and 4.
    let sends = vec![
        (txid(4), spends(&[3])),
        (txid(2), spends(&[8])),
        (txid(3), spends(&[1])),
        (txid(1), spends(&[9, 7])),
        (txid(5), spends(&[8, 4])),
    ];
    let mut found = spending(&sends, BTreeSet::from([txid(9)]));
    found.sort();
    assert_eq!(found, [0, 2, 3, 4]);
    assert!(spending(&sends, BTreeSet::from([txid(6)])).is_empty());
}

/// A transaction the replaced one's outputs fund, and so on, as Esplora
/// lists them: each one's fee is paid again and its size counted, the
/// rate asked refused below that, a transaction a confirmed one spends is
/// not replaced, and nor is one evicting more than 100 with it.
#[tokio::test]
async fn a_replacement_pays_for_the_transactions_spending_the_replaced_one() {
    use crate::send::stages::WalletOperation;
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000);
    let mut request = account.request(chain, 60_000);
    request.fee_rate_svb = Some("2".into());
    let original =
        sign_and_broadcast(&account, account.service.build_send(request).await.unwrap()).await;
    let hash = original.transaction_hash.clone().unwrap();
    let replaced = prepared_transfer(&account, &original.id).await;
    let vsize = crate::send::bitcoin::estimate_vsize(
        replaced
            .inputs
            .iter()
            .map(|input| input.utxo.script_pubkey.as_slice()),
        replaced.outputs.iter().map(|(script, _)| script.len()),
    )
    .unwrap();
    // The recipient spends its output at 40 sat/vB, and another spends
    // that: 5,640 and 4,000 sat more to pay, 141 and 100 vB more evicted.
    let spender = |serial: u8| hex::encode([serial; 32]);
    account.ledger.lock().unwrap().spenders = vec![
        (spender(1), (hash.clone(), 0), 5_640, 564, false),
        (spender(2), (spender(1), 0), 4_000, 400, false),
    ];
    let build = |rate: &str| {
        account
            .service
            .build_bitcoin_replacement(original.id.clone(), rate.into(), false)
    };
    // 20 sat/vB pays ten times the replaced rate, short of the children.
    let minimum = replaced.fee + 5_640 + 4_000 + vsize;
    let refused = build("20").await.unwrap_err();
    assert!(
        refused
            .to_string()
            .contains(&format!("at least {} sat/vB", minimum.div_ceil(vsize))),
        "{refused}"
    );
    let built = build(&minimum.div_ceil(vsize).to_string()).await.unwrap();
    let stored = account.service.load_send_artifact(built.id).await.unwrap();
    let PreparedPayload::AccountTransfer(prepared) = &stored.prepared else {
        panic!("not an account transfer")
    };
    assert!(prepared.fee >= minimum);
    assert!(matches!(
        stored.view.operation,
        Some(WalletOperation::ReplaceTransaction { cancel: false, .. })
    ));

    // A confirmed spender confirms what it spends.
    account.ledger.lock().unwrap().spenders[1].4 = true;
    let refused = build("200").await.unwrap_err();
    assert!(refused.to_string().contains("confirmed"), "{refused}");

    // 99 descendants are evicted with it, the most nodes relay; a 100th
    // is one too many.
    let chain_of = |count: u8| {
        (1..=count)
            .map(|serial| {
                let spent = if serial == 1 {
                    hash.clone()
                } else {
                    spender(serial - 1)
                };
                (spender(serial), (spent, 0), 100, 400, false)
            })
            .collect::<Vec<_>>()
    };
    account.ledger.lock().unwrap().spenders = chain_of(99);
    build("200").await.unwrap();
    account.ledger.lock().unwrap().spenders = chain_of(100);
    let refused = build("200").await.unwrap_err();
    assert!(refused.to_string().contains("more than 100"), "{refused}");
}

/// A replacement larger than the replaced send and its child together
/// pays their rate together over all of its size, though a large
/// grandchild paying little brings the rate of everything evicted down and
/// the evicted fees with the relay fee come to less: Bitcoin Core 31
/// refuses a replacement below it, whose feerate diagram would be lower
/// where the send and its child first pay.
#[tokio::test]
async fn a_replacement_pays_the_rate_of_the_best_chunk_of_what_it_evicts() {
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    let own = crate::send::account_utxo::source_script(chain, &account.root).unwrap();
    let coins = [100_000, 10_000, 10_000, 10_000]
        .into_iter()
        .zip(1..)
        .map(|(value, serial)| {
            account.transaction(serial, (P2PKH.to_vec(), 1), (own.clone(), value), 6)
        })
        .collect();
    account
        .ledger
        .lock()
        .unwrap()
        .outputs
        .insert(account.root.clone(), coins);
    let mut request = account.request(chain, 95_000);
    request.fee_rate_svb = Some("2".into());
    let original =
        sign_and_broadcast(&account, account.service.build_send(request).await.unwrap()).await;
    let hash = original.transaction_hash.clone().unwrap();
    let replaced = prepared_transfer(&account, &original.id).await;
    assert_eq!(replaced.inputs.len(), 1);
    let weight = {
        let ledger = account.ledger.lock().unwrap();
        bitcoin::consensus::encode::deserialize_hex::<bitcoin::Transaction>(
            &ledger.transactions[&hash].0,
        )
        .unwrap()
        .weight()
        .to_wu()
    };
    // The recipient's child pays 20,000 over 440 units; its own child
    // 1,000 over 40,000.
    let spender = |serial: u8| hex::encode([serial; 32]);
    account.ledger.lock().unwrap().spenders = vec![
        (spender(1), (hash.clone(), 0), 20_000, 440, false),
        (spender(2), (spender(1), 0), 1_000, 40_000, false),
    ];
    // The replaced coin and two more pay the recipient and change.
    let vsize = crate::send::bitcoin::estimate_vsize(
        [own.as_slice(); 3],
        replaced.outputs.iter().map(|(script, _)| script.len()),
    )
    .unwrap();
    let minimum = ((replaced.fee + 20_000) * 4 * vsize).div_ceil(weight + 440);
    let evicted_and_relay = replaced.fee + 21_000 + vsize;
    assert!(evicted_and_relay < minimum);
    let build = |rate: u64| {
        account
            .service
            .build_bitcoin_replacement(original.id.clone(), rate.to_string(), false)
    };
    let refused = build(evicted_and_relay.div_ceil(vsize)).await.unwrap_err();
    assert!(
        refused
            .to_string()
            .contains(&format!("at least {} sat/vB", minimum.div_ceil(vsize))),
        "{refused}"
    );
    let built = build(minimum.div_ceil(vsize)).await.unwrap();
    let prepared = prepared_transfer(&account, &built.id).await;
    assert_eq!(prepared.inputs.len(), 3);
    assert!(prepared.fee >= minimum);
}

/// What a replacement evicts is read again before it is signed: a
/// transaction spending the replaced send that appeared after the
/// replacement was built, whose fee the replacement no longer pays, is
/// refused until it is built again, as is one now confirmed; once it is
/// gone, the replacement signs.
#[tokio::test]
async fn a_replacement_reads_what_it_evicts_again_before_it_is_signed() {
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000);
    let mut request = account.request(chain, 60_000);
    request.fee_rate_svb = Some("2".into());
    let original =
        sign_and_broadcast(&account, account.service.build_send(request).await.unwrap()).await;
    let hash = original.transaction_hash.clone().unwrap();
    let built = account
        .service
        .build_bitcoin_replacement(original.id.clone(), "10".into(), false)
        .await
        .unwrap();
    let sign = || {
        account
            .service
            .sign_send(built.id.clone(), built.review_digest.clone(), None, None)
    };
    // The recipient spends its output at 40 sat/vB.
    account.ledger.lock().unwrap().spenders =
        vec![(hex::encode([1; 32]), (hash, 0), 5_640, 564, false)];
    let refused = sign().await.unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("Network fee changed; build and review again"),
        "{refused}"
    );
    account.ledger.lock().unwrap().spenders[0].4 = true;
    let refused = sign().await.unwrap_err();
    assert!(refused.to_string().contains("confirmed"), "{refused}");
    account.ledger.lock().unwrap().spenders.clear();
    sign().await.unwrap();
}

/// What a signed replacement evicts is read again before its first
/// broadcast: a transaction spending the replaced send that appeared after
/// the replacement was signed, whose fee it no longer pays, keeps it from
/// every node, as do one now confirmed and more than nodes evict; once they
/// are gone, the replacement is sent.
#[tokio::test]
async fn a_replacement_reads_what_it_evicts_again_before_it_is_broadcast() {
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000);
    let mut request = account.request(chain, 60_000);
    request.fee_rate_svb = Some("2".into());
    let original =
        sign_and_broadcast(&account, account.service.build_send(request).await.unwrap()).await;
    let hash = original.transaction_hash.clone().unwrap();
    let built = account
        .service
        .build_bitcoin_replacement(original.id.clone(), "10".into(), false)
        .await
        .unwrap();
    let signed = account
        .service
        .sign_send(built.id, built.review_digest, None, None)
        .await
        .unwrap();
    let broadcast = || {
        account
            .service
            .broadcast_send(signed.id.clone(), vec![account.server.uri()])
    };
    let submitted = account.ledger.lock().unwrap().submitted.len();
    // The recipient spends its output at 40 sat/vB.
    account.ledger.lock().unwrap().spenders =
        vec![(hex::encode([1; 32]), (hash.clone(), 0), 5_640, 564, false)];
    let refused = broadcast().await.unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("Network fee changed; build and review again"),
        "{refused}"
    );
    account.ledger.lock().unwrap().spenders[0].4 = true;
    let refused = broadcast().await.unwrap_err();
    assert!(refused.to_string().contains("confirmed"), "{refused}");
    // A chain of 100 spenders is more than nodes evict for one replacement.
    account.ledger.lock().unwrap().spenders = (1..=100u8)
        .map(|serial| {
            let spent = if serial == 1 {
                hash.clone()
            } else {
                hex::encode([serial - 1; 32])
            };
            (hex::encode([serial; 32]), (spent, 0), 100, 400, false)
        })
        .collect();
    let refused = broadcast().await.unwrap_err();
    assert!(refused.to_string().contains("more than 100"), "{refused}");
    assert_eq!(account.ledger.lock().unwrap().submitted.len(), submitted);
    account.ledger.lock().unwrap().spenders.clear();
    account.ledger.lock().unwrap().accepted_hash = signed.transaction_hash.clone().unwrap();
    let sent = broadcast().await.unwrap();
    assert_eq!(
        sent.attempts.last().unwrap().outcome,
        SubmissionOutcome::Accepted
    );
}

/// A replacement a node took before its first recorded broadcast is no
/// longer read against the replaced send, which the indexer then no longer
/// knows: served by the indexer, it is sent. Served by neither, it is
/// refused.
#[tokio::test]
async fn a_replacement_the_indexer_serves_is_sent_though_the_replaced_send_is_gone() {
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000);
    let mut request = account.request(chain, 60_000);
    request.fee_rate_svb = Some("2".into());
    let original =
        sign_and_broadcast(&account, account.service.build_send(request).await.unwrap()).await;
    let built = account
        .service
        .build_bitcoin_replacement(original.id.clone(), "10".into(), false)
        .await
        .unwrap();
    let signed = account
        .service
        .sign_send(built.id, built.review_digest, None, None)
        .await
        .unwrap();
    let broadcast = || {
        account
            .service
            .broadcast_send(signed.id.clone(), vec![account.server.uri()])
    };
    let hash = signed.transaction_hash.clone().unwrap();
    account
        .ledger
        .lock()
        .unwrap()
        .gone
        .insert(original.transaction_hash.clone().unwrap());
    assert!(broadcast().await.is_err());
    {
        let mut ledger = account.ledger.lock().unwrap();
        ledger.accepted_hash = hash.clone();
        ledger
            .transactions
            .insert(hash, (signed.signed_payload.clone().unwrap(), 0));
    }
    let sent = broadcast().await.unwrap();
    assert_eq!(
        sent.attempts.last().unwrap().outcome,
        SubmissionOutcome::Accepted
    );
}

/// A child the wallet built to speed up its own pending send, spending
/// that send's change, is evicted by a replacement of the send: its fee is
/// paid again though the indexer does not list it yet, and once the
/// replacement is accepted the send's record is marked replaced and the
/// child's failed for its parent's replacement, each naming the
/// replacement.
#[tokio::test]
async fn a_replacement_pays_for_and_marks_the_wallets_own_child() {
    use crate::store::persistence_models::TransactionFailure;
    use crate::store::wallet_domain::TransactionStatus;
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    let own = crate::send::account_utxo::source_script(chain, &account.root).unwrap();
    let coin = account.transaction(1, (P2PKH.to_vec(), 1), (own.clone(), 100_000), 6);
    account
        .ledger
        .lock()
        .unwrap()
        .outputs
        .insert(account.root.clone(), vec![coin]);
    let mut request = account.request(chain, 60_000);
    request.fee_rate_svb = Some("2".into());
    let original =
        sign_and_broadcast(&account, account.service.build_send(request).await.unwrap()).await;
    let hash = original.transaction_hash.clone().unwrap();
    let replaced = prepared_transfer(&account, &original.id).await;
    let change = replaced.outputs[1].1;
    account
        .ledger
        .lock()
        .unwrap()
        .outputs
        .insert(account.root.clone(), vec![(hash.clone(), 1, change)]);
    let child = account
        .service
        .build_bitcoin_child_pays_for_parent("w".into(), hash.clone(), 1, "20".into())
        .await
        .unwrap();
    let child = sign_and_broadcast(&account, child).await;
    let child_fee = prepared_transfer(&account, &child.id).await.fee;

    let vsize = crate::send::bitcoin::estimate_vsize(
        [own.as_slice()],
        replaced.outputs.iter().map(|(script, _)| script.len()),
    )
    .unwrap();
    let minimum = replaced.fee + child_fee + vsize;
    let refused = account
        .service
        .build_bitcoin_replacement(original.id.clone(), "10".into(), false)
        .await
        .unwrap_err();
    assert!(
        refused
            .to_string()
            .contains(&format!("at least {} sat/vB", minimum.div_ceil(vsize))),
        "{refused}"
    );
    let built = account
        .service
        .build_bitcoin_replacement(original.id.clone(), "60".into(), false)
        .await
        .unwrap();
    let replacement = sign_and_broadcast(&account, built).await;
    let transaction_hash = replacement.transaction_hash.clone().unwrap();
    for (id, failure) in [
        (
            &original.id,
            TransactionFailure::Replaced {
                transaction_hash: transaction_hash.clone(),
            },
        ),
        (
            &child.id,
            TransactionFailure::AncestorReplaced { transaction_hash },
        ),
    ] {
        let record = account.service.history_record(id).await.unwrap().unwrap();
        assert_eq!(record.status, TransactionStatus::Failed, "{id}");
        assert_eq!(record.failure_reason, Some(failure), "{id}");
    }
    assert!(
        account
            .service
            .history_record(&replacement.id)
            .await
            .unwrap()
            .is_some_and(|record| record.status == TransactionStatus::Pending)
    );
}

/// The wallet's own pending Bitcoin send is replaced from what Spectra
/// signed: sped up to the same recipient, adding a confirmed coin when its
/// change cannot pay; then cancelled, everything back to the wallet. Each
/// replacement takes over the replaced one's coins and marks its record
/// replaced. A cancel is never sped up, a rate under BIP-125's floor is
/// refused, and a confirmed send is not replaced.
#[tokio::test]
async fn a_pending_bitcoin_send_is_sped_up_then_cancelled() {
    use crate::send::stages::WalletOperation;
    use crate::store::persistence_models::TransactionFailure;
    use crate::store::wallet_domain::{TransactionKind, TransactionStatus};
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000);
    account.fund(&account.receive.0, 2, 30_000);
    let script =
        |address: &str| crate::send::account_utxo::recipient_script(chain, address).unwrap();
    let own = crate::send::account_utxo::source_script(chain, &account.root).unwrap();
    let mut request = account.request(chain, 95_000);
    request.fee_rate_svb = Some("2".into());
    let to = request.to_address.clone();
    let built = account.service.build_send(request).await.unwrap();
    let original = sign_and_broadcast(&account, built).await;
    let replaceable = account.service.replaceable_sends().await.unwrap();
    assert_eq!(replaceable.len(), 1);
    assert_eq!(replaceable[0].transaction_id, original.id);
    assert!(replaceable[0].can_speed_up);
    assert!(
        replaceable[0]
            .fee_rate
            .as_deref()
            .is_some_and(|rate| rate.starts_with('2'))
    );

    let refused = account
        .service
        .build_bitcoin_replacement(original.id.clone(), "2".into(), false)
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("sat/vB"), "{refused}");
    let built = account
        .service
        .build_bitcoin_replacement(original.id.clone(), "50".into(), false)
        .await
        .unwrap();
    let stored = account
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap();
    let PreparedPayload::AccountTransfer(prepared) = &stored.prepared else {
        panic!("not an account transfer")
    };
    assert_eq!(prepared.inputs.len(), 2);
    assert_eq!(prepared.outputs[0], (script(&to), 95_000));
    assert_eq!(prepared.outputs[1].0, own);
    assert_eq!(
        prepared.outputs[0].1 + prepared.outputs[1].1 + prepared.fee,
        130_000
    );
    let vsize = crate::send::bitcoin::estimate_vsize(
        prepared
            .inputs
            .iter()
            .map(|input| input.utxo.script_pubkey.as_slice()),
        prepared.outputs.iter().map(|(script, _)| script.len()),
    )
    .unwrap();
    assert_eq!(prepared.fee, vsize * 50);
    assert_eq!(
        stored.view.operation,
        Some(WalletOperation::ReplaceTransaction {
            replaced: original.transaction_hash.clone().unwrap(),
            cancel: false,
        })
    );
    let sped_up = sign_and_broadcast(&account, built).await;
    let record = account
        .service
        .history_record(&original.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.status, TransactionStatus::Failed);
    assert_eq!(
        record.failure_reason,
        Some(TransactionFailure::Replaced {
            transaction_hash: sped_up.transaction_hash.clone().unwrap()
        })
    );
    let replaceable = account.service.replaceable_sends().await.unwrap();
    assert_eq!(replaceable.len(), 1);
    assert_eq!(replaceable[0].transaction_id, sped_up.id);
    assert!(
        account
            .service
            .build_bitcoin_replacement(original.id.clone(), "90".into(), true)
            .await
            .is_err()
    );

    let built = account
        .service
        .build_bitcoin_replacement(sped_up.id.clone(), "60".into(), true)
        .await
        .unwrap();
    let stored = account
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap();
    let PreparedPayload::AccountTransfer(prepared) = &stored.prepared else {
        panic!("not an account transfer")
    };
    assert_eq!(prepared.inputs.len(), 2);
    assert_eq!(prepared.outputs, [(own.clone(), 130_000 - prepared.fee)]);
    assert_eq!(built.recipient, account.root);
    let cancelled = sign_and_broadcast(&account, built).await;
    let record = account
        .service
        .history_record(&cancelled.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.kind, TransactionKind::CancelSend);
    assert_eq!(
        account
            .service
            .history_record(&sped_up.id)
            .await
            .unwrap()
            .unwrap()
            .status,
        TransactionStatus::Failed
    );
    let replaceable = account.service.replaceable_sends().await.unwrap();
    assert_eq!(replaceable.len(), 1);
    assert!(!replaceable[0].can_speed_up);

    let refused = account
        .service
        .build_bitcoin_replacement(cancelled.id.clone(), "70".into(), false)
        .await
        .unwrap_err();
    assert!(
        refused.to_string().contains("only be cancelled again"),
        "{refused}"
    );
    account
        .ledger
        .lock()
        .unwrap()
        .transactions
        .get_mut(cancelled.transaction_hash.as_deref().unwrap())
        .unwrap()
        .1 = 1;
    let refused = account
        .service
        .build_bitcoin_replacement(cancelled.id, "80".into(), true)
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("confirmed"), "{refused}");
}

/// A pending transaction paying the wallet is sped up by a child spending
/// its output back to the wallet at a fee that brings the two to the rate
/// asked, the parent's fee read from what its inputs spend. A parent that
/// already pays the rate, an output carrying an inscription or a rune, and
/// a parent spending another unconfirmed transaction are refused.
#[tokio::test]
async fn a_pending_payment_to_the_wallet_is_sped_up_by_its_child() {
    use crate::send::stages::WalletOperation;
    use crate::store::wallet_domain::TransactionKind;
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    let payer =
        crate::send::account_utxo::recipient_script(chain, &account.context.derive(9).unwrap().0)
            .unwrap();
    let receive = crate::send::account_utxo::source_script(chain, &account.receive.0).unwrap();
    let own = crate::send::account_utxo::source_script(chain, &account.root).unwrap();
    let (funding, _, _) = account.transaction(3, (P2PKH.to_vec(), 1), (payer.clone(), 60_000), 6);
    let parent = bitcoin::Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: vec![bitcoin::TxIn {
            previous_output: bitcoin::OutPoint {
                txid: funding.parse().unwrap(),
                vout: 1,
            },
            sequence: bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: bitcoin::Witness::from_slice(&[vec![1u8; 72], vec![2u8; 33]]),
            ..Default::default()
        }],
        output: [(receive.clone(), 50_000), (payer, 9_000)]
            .into_iter()
            .map(|(script, value)| bitcoin::TxOut {
                value: bitcoin::Amount::from_sat(value),
                script_pubkey: bitcoin::ScriptBuf::from_bytes(script),
            })
            .collect(),
    };
    let parent_txid = parent.compute_txid().to_string();
    let parent_vsize = parent.vsize() as u64;
    {
        let mut ledger = account.ledger.lock().unwrap();
        ledger.transactions.insert(
            parent_txid.clone(),
            (bitcoin::consensus::encode::serialize_hex(&parent), 0),
        );
        ledger.outputs.insert(
            account.receive.0.clone(),
            vec![(parent_txid.clone(), 0, 50_000)],
        );
    }
    let build = |rate: &str| {
        account.service.build_bitcoin_child_pays_for_parent(
            "w".into(),
            parent_txid.clone(),
            0,
            rate.into(),
        )
    };
    let refused = build("5").await.unwrap_err();
    assert!(refused.to_string().contains("already pays"), "{refused}");
    let built = build("20").await.unwrap();
    let stored = account
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap();
    let PreparedPayload::AccountTransfer(prepared) = &stored.prepared else {
        panic!("not an account transfer")
    };
    let vsize = crate::send::bitcoin::estimate_vsize([receive.as_slice()], [own.len()]).unwrap();
    assert_eq!(prepared.fee, (parent_vsize + vsize) * 20 - 1_000);
    assert_eq!(prepared.outputs, [(own, 50_000 - prepared.fee)]);
    let Some(WalletOperation::ChildPaysForParent {
        parent,
        vout: 0,
        package_fee_rate,
    }) = &stored.view.operation
    else {
        panic!("not a child")
    };
    assert_eq!(
        (parent.as_str(), package_fee_rate.as_str()),
        (parent_txid.as_str(), "20")
    );
    let child = sign_and_broadcast(&account, built).await;
    let record = account
        .service
        .history_record(&child.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.kind, TransactionKind::SpeedUp);

    account.ledger.lock().unwrap().outputs.insert(
        account.receive.0.clone(),
        vec![(parent_txid.clone(), 0, 50_000)],
    );
    account
        .ledger
        .lock()
        .unwrap()
        .inscribed
        .insert((parent_txid.clone(), 0));
    let refused = build("20").await.unwrap_err();
    assert!(refused.to_string().contains("inscription"), "{refused}");
    account.ledger.lock().unwrap().inscribed.clear();
    account
        .ledger
        .lock()
        .unwrap()
        .transactions
        .get_mut(&funding)
        .unwrap()
        .1 = 0;
    let refused = build("20").await.unwrap_err();
    assert!(
        refused.to_string().contains("another unconfirmed"),
        "{refused}"
    );
}

/// A send to a silent payment address reviews a pending output and signs
/// the Taproot key its inputs derive; a speed-up over the same inputs pays
/// the same key. The address is a send's on its own network only.
#[tokio::test]
async fn a_silent_payment_is_signed_to_the_key_its_inputs_derive() {
    use bech32::primitives::iter::{ByteIterExt, Fe32IterExt};
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000);
    // BIP-352's first recipient, on a test network.
    let keys = crate::send::silent_payment::parse(
        Chain::Bitcoin,
        "sp1qqgste7k9hx0qftg6qmwlkqtwuy6cycyavzmzj85c6qdfhjdpdjtdgqjuexzk6murw56suy3e0rd2cgqvycxttddwsvgxe2usfpxumr70xc9pkqwv",
    )
    .unwrap();
    let mut payload = keys.scan.serialize().to_vec();
    payload.extend(keys.spend.serialize());
    let address: String = payload
        .iter()
        .copied()
        .bytes_to_fes()
        .with_checksum::<bech32::Bech32m>(&bech32::Hrp::parse("tsp").unwrap())
        .with_witness_version(bech32::Fe32::Q)
        .chars()
        .collect();
    assert!(crate::send::flow::is_valid_send_address(
        chain,
        address.clone()
    ));
    assert!(!crate::send::flow::is_valid_send_address(
        Chain::Bitcoin,
        address.clone()
    ));
    assert!(!crate::validation::address::validate_address(chain, &address).is_valid);

    let mut request = account.request(chain, 60_000);
    request.to_address = address.clone();
    request.fee_rate_svb = Some("2".into());
    let built = account.service.build_send(request).await.unwrap();
    let PreparedAccountTransfer {
        outputs,
        silent_payments,
        ..
    } = match account
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap()
        .prepared
    {
        PreparedPayload::AccountTransfer(prepared) => prepared,
        _ => panic!("not an account transfer"),
    };
    assert_eq!(
        outputs[0],
        (crate::send::silent_payment::PENDING_OUTPUT.to_vec(), 60_000)
    );
    assert_eq!(
        silent_payments,
        [crate::send::account_utxo::SilentPaymentOutput {
            output: 0,
            address: address.clone(),
        }]
    );
    let signed_outputs = |artifact: &crate::send::stages::SendArtifact| {
        let raw = artifact.signed_payload.clone().unwrap();
        let tx: bitcoin::Transaction =
            bitcoin::consensus::deserialize(&hex::decode(raw).unwrap()).unwrap();
        tx.output
    };
    let original = sign_and_broadcast(&account, built).await;
    let paid = signed_outputs(&original)[0].clone();
    assert!(paid.script_pubkey.is_p2tr());
    assert_ne!(
        paid.script_pubkey.as_bytes(),
        crate::send::silent_payment::PENDING_OUTPUT
    );
    assert_eq!(paid.value.to_sat(), 60_000);

    let built = account
        .service
        .build_bitcoin_replacement(original.id.clone(), "20".into(), false)
        .await
        .unwrap();
    let replacement = sign_and_broadcast(&account, built).await;
    let outputs = signed_outputs(&replacement);
    assert_eq!(outputs[0], paid);
    assert!(outputs.len() == 2);
}

/// An inscription's send spends the output holding it first and pays all
/// of it to the recipient first, so the inscribed satoshi lands there; the
/// fee comes from plain coins. An output holding another inscription or a
/// rune is refused, at build and again at signing, and the send is not
/// replaced.
#[tokio::test]
async fn an_inscription_is_sent_whole_to_its_recipient_first() {
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000);
    let inscribed = (format!("{:064x}", 2), 0u32);
    let id = format!("{}i0", inscribed.0);
    {
        let mut ledger = account.ledger.lock().unwrap();
        ledger.outputs.insert(
            account.receive.0.clone(),
            vec![(inscribed.0.clone(), 0, 546)],
        );
        ledger
            .inscriptions
            .push((id.clone(), 77, inscribed.clone()));
    }
    let nfts = account.service.wallet_nfts("w".into()).await.unwrap();
    assert!(nfts.complete);
    assert_eq!(
        nfts.nfts,
        [crate::service::wallet_nfts::WalletNft {
            standard: crate::registry::NftStandard::Ordinals,
            contract: id.clone(),
            token_id: "77".into(),
            quantity: "1".into(),
            collection: String::new(),
            symbol: "NFT".into(),
            name: None,
        }]
    );

    let recipient = account.context.derive(9).unwrap().0;
    let build = |quantity: &str| {
        account.service.build_nft_transfer(
            "w".into(),
            id.clone(),
            "77".into(),
            quantity.into(),
            recipient.clone(),
        )
    };
    let refused = build("2").await.unwrap_err();
    assert!(refused.to_string().contains("one at a time"), "{refused}");
    // A second inscription in the same output would go with the first.
    account.ledger.lock().unwrap().inscriptions.push((
        format!("{}i1", inscribed.0),
        78,
        inscribed.clone(),
    ));
    let refused = build("1").await.unwrap_err();
    assert!(refused.to_string().contains("2 inscriptions"), "{refused}");
    account.ledger.lock().unwrap().inscriptions.pop();
    account
        .ledger
        .lock()
        .unwrap()
        .runes
        .insert(inscribed.clone(), vec![("1:0".into(), 1)]);
    let refused = build("1").await.unwrap_err();
    assert!(refused.to_string().contains("runes"), "{refused}");
    account.ledger.lock().unwrap().runes.clear();

    let built = build("1").await.unwrap();
    assert_eq!(built.asset, id);
    assert_eq!(built.amount, "1");
    let terms = built.review.transfer_terms.clone().unwrap();
    assert_eq!(terms.carried_native.as_deref(), Some("0.00000546"));
    let stored = account
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap();
    let PreparedPayload::AccountTransfer(prepared) = &stored.prepared else {
        panic!("not an account transfer")
    };
    let recipient_script = crate::send::account_utxo::source_script(chain, &recipient).unwrap();
    assert_eq!(
        (
            prepared.inputs[0].utxo.txid.to_string(),
            prepared.inputs[0].utxo.vout
        ),
        inscribed
    );
    assert_eq!(prepared.inputs.len(), 2);
    assert_eq!(prepared.outputs[0], (recipient_script.clone(), 546));
    let change = crate::send::account_utxo::source_script(chain, &account.root).unwrap();
    assert_eq!(prepared.outputs[1].0, change);
    assert_eq!(
        546 + 100_000,
        prepared.outputs.iter().map(|(_, value)| value).sum::<u64>() + prepared.fee
    );
    assert_eq!(
        built.review.network_fee.as_ref().unwrap().amount,
        crate::amount::decimal::from_units(u128::from(prepared.fee), 8)
    );

    // A rune that reached the output after review is refused at signing.
    account
        .ledger
        .lock()
        .unwrap()
        .runes
        .insert(inscribed.clone(), vec![("1:0".into(), 1)]);
    let refused = account
        .service
        .sign_send(built.id.clone(), built.review_digest.clone(), None, None)
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("runes"), "{refused}");
    account.ledger.lock().unwrap().runes.clear();

    let sent = sign_and_broadcast(&account, built).await;
    let tx: bitcoin::Transaction = bitcoin::consensus::deserialize(
        &hex::decode(sent.signed_payload.clone().unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(tx.input[0].previous_output.txid.to_string(), inscribed.0);
    assert_eq!(tx.output[0].value.to_sat(), 546);
    assert_eq!(tx.output[0].script_pubkey.as_bytes(), recipient_script);
    let record = account
        .service
        .history_record(&sent.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        record.deployment_id.as_deref(),
        Some(
            crate::catalog::tokens::nft_deployment_id(
                chain,
                crate::registry::NftStandard::Ordinals,
                &id,
                "77"
            )
            .as_str()
        )
    );
    assert_eq!(
        (record.amount.as_str(), record.asset_display_name.as_str()),
        ("1", "#77")
    );
    let refused = account
        .service
        .build_bitcoin_replacement(sent.id, "20".into(), false)
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("sped up"), "{refused}");
}

/// A wallet's runes and BRC-20 tokens are the sum over its addresses. A
/// rune is sent from the outputs holding it, largest first and never one
/// that holds an inscription too: its runestone moves the amount to the
/// recipient's output and every other rune those outputs hold back to the
/// wallet's, each output the network's least; the fee is the wallet's
/// plain coins'. A send of a rune is not sped up.
#[tokio::test]
async fn a_rune_is_sent_by_its_runestone_and_the_rest_comes_back() {
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000);
    let rune = "840000:3";
    let outpoint = |n: u64, vout: u32| (format!("{n:064x}"), vout);
    let (large, small, inscribed) = (outpoint(0xa, 0), outpoint(0xb, 1), outpoint(0xc, 0));
    {
        let mut ledger = account.ledger.lock().unwrap();
        ledger.outputs.insert(
            account.receive.0.clone(),
            [&large, &small, &inscribed]
                .map(|(txid, vout)| (txid.clone(), *vout, 546))
                .to_vec(),
        );
        ledger
            .runes
            .insert(large.clone(), vec![(rune.into(), 700), ("2:5".into(), 9)]);
        ledger.runes.insert(small.clone(), vec![(rune.into(), 500)]);
        ledger
            .runes
            .insert(inscribed.clone(), vec![(rune.into(), 10_000)]);
        ledger
            .inscriptions
            .push((format!("{}i0", inscribed.0), 5, inscribed.clone()));
        ledger
            .brc20
            .push((account.receive.0.clone(), "ORDI".into(), 5 * 10u128.pow(18)));
    }

    let held = account
        .service
        .wallet_held_tokens("w".into())
        .await
        .unwrap();
    let listed: Vec<_> = held
        .iter()
        .map(|token| {
            (
                token.contract.as_str(),
                token.standard,
                token.balance.as_str(),
            )
        })
        .collect();
    use crate::registry::TokenStandard::{Brc20, Rune};
    assert_eq!(
        listed,
        [
            ("2:5", Some(Rune), "0.09"),
            (rune, Some(Rune), "112"),
            ("ordi", Some(Brc20), "5"),
        ]
    );

    let recipient = account.context.derive(9).unwrap().0;
    let request = |amount: &str| SendExecutionRequest {
        contract_address: Some(rune.into()),
        amount_str: amount.into(),
        ..account.request(chain, 0)
    };
    // The inscribed output's 100 are not the wallet's to send.
    let refused = account
        .service
        .build_send(request("12.01"))
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("nsufficient"), "{refused}");
    let refused = account
        .service
        .build_send(SendExecutionRequest {
            memo: Some(crate::send::payment_memo::PaymentMemo {
                kind: crate::registry::PaymentMemoKind::MemoText,
                value: "hi".into(),
            }),
            ..request("1")
        })
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("sent alone"), "{refused}");
    let refused = account
        .service
        .build_send(SendExecutionRequest {
            contract_address: Some("ordi".into()),
            ..request("1")
        })
        .await
        .unwrap_err();
    assert!(
        refused.to_string().contains("Sending BRC-20 tokens"),
        "{refused}"
    );

    // 7.5 takes the larger output, then the smaller.
    let built = account.service.build_send(request("7.5")).await.unwrap();
    assert_eq!((built.asset.as_str(), built.amount.as_str()), (rune, "7.5"));
    let terms = built.review.transfer_terms.clone().unwrap();
    assert_eq!(
        (terms.debited.as_str(), terms.carried_native.as_deref()),
        ("7.5", Some("0.00000546"))
    );
    assert_eq!(built.review.total, None);
    let stored = account
        .service
        .load_send_artifact(built.id.clone())
        .await
        .unwrap();
    let PreparedPayload::AccountTransfer(prepared) = &stored.prepared else {
        panic!("not an account transfer")
    };
    let spent: Vec<_> = prepared
        .inputs
        .iter()
        .map(|input| (input.utxo.txid.to_string(), input.utxo.vout))
        .collect();
    assert_eq!(spent[..2], [large.clone(), small.clone()]);
    assert_eq!(spent.len(), 3, "and a plain coin for the fee");
    let own = crate::send::account_utxo::source_script(chain, &account.root).unwrap();
    let runestone = crate::send::runes::transfer_runestone(
        crate::send::runes::RuneId::parse(rune).unwrap(),
        750,
        0,
        1,
    );
    assert_eq!(
        prepared.outputs[..3],
        [
            (
                crate::send::account_utxo::source_script(chain, &recipient).unwrap(),
                546
            ),
            (own.clone(), 546),
            (runestone.clone(), 0),
        ]
    );
    assert!(matches!(&prepared.outputs[3..], [(script, _)] if *script == own));
    assert_eq!(
        546 * 2 + 100_000,
        prepared.outputs.iter().map(|(_, value)| value).sum::<u64>() + prepared.fee
    );

    let sent = sign_and_broadcast(&account, built).await;
    let tx: bitcoin::Transaction = bitcoin::consensus::deserialize(
        &hex::decode(sent.signed_payload.clone().unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(tx.output[2].script_pubkey.as_bytes(), runestone);
    let record = account
        .service
        .history_record(&sent.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        record.deployment_id,
        crate::catalog::tokens::protocol_deployment_id(chain, Rune, rune)
    );
    let refused = account
        .service
        .build_bitcoin_replacement(sent.id, "20".into(), false)
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("sped up"), "{refused}");
}

/// A dapp's call to the wallet, `{id, method, params}`, from one page.
async fn dapp_call(account: &Account, method: &str, params: Value) -> crate::service::DappReply {
    account
        .service
        .dapp_request(
            "w".into(),
            "https://dapp.example".into(),
            json!({"id": 1, "method": method, "params": params}).to_string(),
        )
        .await
}

fn dapp_answer(reply: crate::service::DappReply) -> Value {
    match reply {
        crate::service::DappReply::Answer { json } => serde_json::from_str(&json).unwrap(),
        other => panic!("not an answer: {other:?}"),
    }
}

/// Approve what `method` asks, as its approval reviewed it.
async fn dapp_approve(
    account: &Account,
    method: &str,
    params: Value,
) -> Result<(crate::service::DappApprovalRequest, Value), SpectraBridgeError> {
    let crate::service::DappReply::Approval { approval } =
        dapp_call(account, method, params.clone()).await
    else {
        panic!("{method} asks no approval");
    };
    let answer = account
        .service
        .approve_dapp_request(
            "w".into(),
            "https://dapp.example".into(),
            json!({"id": 1, "method": method, "params": params}).to_string(),
            approval.digest,
            None,
        )
        .await?;
    let answer: Value = serde_json::from_str(&answer).unwrap();
    Ok((approval.request, answer["result"].clone()))
}

#[tokio::test]
async fn a_bitcoin_dapp_has_the_wallet_sign_only_its_own_plain_coins() {
    use bitcoin::psbt::Psbt;
    let account = Account::new(Chain::Bitcoin).await;
    let root_script =
        crate::send::account_utxo::source_script(Chain::Bitcoin, &account.root).unwrap();
    let foreign = P2PKH.to_vec();
    let payee = account.context.derive(9).unwrap().0;
    let payee_script = crate::send::account_utxo::source_script(Chain::Bitcoin, &payee).unwrap();
    let own = account.transaction(1, (P2PKH.to_vec(), 1), (root_script.clone(), 80_000), 6);
    let inscribed = account.transaction(2, (P2PKH.to_vec(), 1), (root_script.clone(), 546), 6);
    let theirs = account.transaction(3, (P2PKH.to_vec(), 1), (foreign.clone(), 50_000), 6);
    {
        let mut ledger = account.ledger.lock().unwrap();
        ledger
            .outputs
            .insert(account.root.clone(), vec![own.clone(), inscribed.clone()]);
        ledger.outputs.insert("theirs".into(), vec![theirs.clone()]);
        ledger.inscribed.insert((inscribed.0.clone(), 1));
        ledger
            .inscriptions
            .push((format!("{}i0", inscribed.0), 7, (inscribed.0.clone(), 1)));
    }
    let outpoint = |(txid, vout, _): &(String, u32, u64)| bitcoin::OutPoint {
        txid: txid.parse().unwrap(),
        vout: *vout,
    };
    let psbt = |spent: &[&(String, u32, u64)], outputs: &[(&[u8], u64)]| {
        let tx = bitcoin::Transaction {
            version: bitcoin::transaction::Version::TWO,
            lock_time: bitcoin::absolute::LockTime::ZERO,
            input: spent
                .iter()
                .map(|spent| bitcoin::TxIn {
                    previous_output: outpoint(spent),
                    sequence: bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME,
                    ..Default::default()
                })
                .collect(),
            output: outputs
                .iter()
                .map(|(script, value)| bitcoin::TxOut {
                    value: bitcoin::Amount::from_sat(*value),
                    script_pubkey: bitcoin::ScriptBuf::from_bytes(script.to_vec()),
                })
                .collect(),
        };
        crate::send::psbt::encode(&Psbt::from_unsigned_tx(tx).unwrap())
    };
    let error_code = |answer: Value| answer["error"]["code"].as_i64().unwrap();

    // Nothing is read before the page connects.
    assert_eq!(
        error_code(dapp_answer(
            dapp_call(&account, "getAccounts", json!([])).await
        )),
        -32002
    );
    let (request, accounts) = dapp_approve(&account, "connect", json!([])).await.unwrap();
    assert_eq!(request, crate::service::DappApprovalRequest::Connect);
    assert_eq!(accounts[0]["address"], account.root);
    assert_eq!(accounts[0]["addressType"], "p2wpkh");
    assert_eq!(accounts[0]["publicKey"].as_str().unwrap().len(), 66);
    let listed = dapp_answer(dapp_call(&account, "getInscriptions", json!([])).await);
    assert_eq!(listed["result"][0]["inscriptionNumber"], 7);
    assert_eq!(listed["result"][0]["txid"], inscribed.0);

    // A spend beside another wallet's input: the wallet signs its own.
    let shared = psbt(
        &[&own, &theirs],
        &[(&payee_script, 100_000), (&root_script, 29_000)],
    );
    let (request, signed) = dapp_approve(&account, "signPsbt", json!([shared, null, false, false]))
        .await
        .unwrap();
    let crate::service::DappApprovalRequest::SignPsbt { review } = request else {
        panic!("not a PSBT review");
    };
    assert_eq!(
        (
            review.signed_inputs,
            review.unsigned_inputs,
            review.coin_change.as_str(),
            review.fee.as_str()
        ),
        (1, 1, "-0.00051", "0.00001")
    );
    assert_eq!(review.outputs.len(), 1);
    assert_eq!(review.outputs[0].address.as_deref(), Some(payee.as_str()));
    assert!(!review.finalizes && !review.broadcasts && !review.anyone_can_pay);
    let signed = crate::send::psbt::decode(signed["psbt"].as_str().unwrap()).unwrap();
    assert_eq!(signed.inputs[0].partial_sigs.len(), 1);
    assert!(signed.inputs[1].partial_sigs.is_empty());
    let refusal = |reply: crate::service::DappReply| {
        dapp_answer(reply)["error"]["info"]
            .as_str()
            .unwrap()
            .to_string()
    };
    // Not broadcast while another input is unsigned; another's input is not
    // the wallet's to sign; nor is an inscribed coin.
    assert!(
        refusal(dapp_call(&account, "signPsbt", json!([shared, null, true, true])).await)
            .contains("does not sign")
    );
    assert!(
        refusal(dapp_call(&account, "signPsbt", json!([shared, [1], false, false])).await)
            .contains("not this wallet's")
    );
    let inscription = psbt(&[&inscribed, &own], &[(&payee_script, 80_000)]);
    assert!(
        refusal(
            dapp_call(
                &account,
                "signPsbt",
                json!([inscription, null, false, false])
            )
            .await
        )
        .contains("does not list as plain")
    );
    // Declined, the page hears the user rejected it.
    let declined: Value = serde_json::from_str(&crate::service::decline_dapp_request(
        json!({"id": 4, "method": "signPsbt", "params": [shared]}).to_string(),
    ))
    .unwrap();
    assert_eq!(error_code(declined), -32000);

    // The wallet's own spend, finalized and broadcast.
    let alone = psbt(&[&own], &[(&payee_script, 79_000)]);
    let hex = {
        let mut ledger = account.ledger.lock().unwrap();
        ledger.accepted_hash = "ab".repeat(32);
        ledger.submitted.clear();
        ledger.accepted_hash.clone()
    };
    let (_, sent) = dapp_approve(&account, "signPsbt", json!([alone, null, true, true]))
        .await
        .unwrap();
    assert_eq!(sent["txid"], hex);
    let submitted = account.ledger.lock().unwrap().submitted.clone();
    let tx: bitcoin::Transaction =
        bitcoin::consensus::encode::deserialize_hex(&submitted[0]).unwrap();
    assert_eq!(tx.input[0].witness.len(), 2);
    // The reviewed PSBT, changed after its approval, is refused.
    let crate::service::DappReply::Approval { approval } =
        dapp_call(&account, "signPsbt", json!([alone, null, false, false])).await
    else {
        panic!("no approval");
    };
    let changed = psbt(&[&own], &[(&payee_script, 70_000)]);
    assert!(
        account
            .service
            .approve_dapp_request(
                "w".into(),
                "https://dapp.example".into(),
                json!({"id": 1, "method": "signPsbt", "params": [changed, null, false, false]})
                    .to_string(),
                approval.digest,
                None,
            )
            .await
            .unwrap_err()
            .to_string()
            .contains("changed since it was reviewed")
    );

    // A message, from the wallet's address, in the scheme it signs.
    let (request, signed) = dapp_approve(
        &account,
        "signMessage",
        json!([account.root, "Spectra dapp", null]),
    )
    .await
    .unwrap();
    assert!(matches!(
        request,
        crate::service::DappApprovalRequest::SignMessage { .. }
    ));
    assert_eq!(signed["protocol"], "BIP322");
    assert!(crate::send::message::verify_message(
        Chain::Bitcoin,
        account.root.clone(),
        "Spectra dapp".into(),
        signed["signature"].as_str().unwrap().into(),
    ));
    assert!(
        refusal(dapp_call(&account, "signMessage", json!([account.root, "x", "ECDSA"])).await)
            .contains("BIP-322 alone")
    );
    assert!(
        refusal(dapp_call(&account, "signMessage", json!([payee, "x", null])).await)
            .contains("not this wallet's")
    );
}

/// An inscription's output goes whole to the recipient, so one that holds
/// less than the network relays to the recipient's kind of address is
/// refused before anything is built: 330 satoshis reach a Taproot address
/// and not a P2PKH one, whose threshold is Bitcoin Core's 546.
#[tokio::test]
async fn an_inscription_is_not_sent_where_its_postage_is_dust() {
    use crate::service::send_stage::inscription::postage_dust;
    let chain = Chain::BitcoinTestnet;
    let scripts: [(&[u8], u64); 5] = [
        (
            &[&[0x76, 0xa9, 0x14][..], &[7; 20], &[0x88, 0xac]].concat(),
            546,
        ),
        (&[&[0xa9, 0x14][..], &[7; 20], &[0x87]].concat(), 540),
        (&[&[0x00, 0x14][..], &[7; 20]].concat(), 294),
        (&[&[0x00, 0x20][..], &[7; 32]].concat(), 330),
        (&[&[0x51, 0x20][..], &[7; 32]].concat(), 330),
    ];
    for (script, dust) in scripts {
        assert_eq!(postage_dust(chain, script).unwrap(), dust, "{script:02x?}");
    }
    // A network with its own dust limit keeps it for every script.
    assert_eq!(
        postage_dust(Chain::Dogecoin, scripts[4].0).unwrap(),
        1_000_000
    );

    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000);
    let inscribed = (format!("{:064x}", 2), 0u32);
    let id = format!("{}i0", inscribed.0);
    {
        let mut ledger = account.ledger.lock().unwrap();
        ledger.outputs.insert(
            account.receive.0.clone(),
            vec![(inscribed.0.clone(), 0, 330)],
        );
        ledger
            .inscriptions
            .push((id.clone(), 77, inscribed.clone()));
    }
    let address = |script: &[u8]| {
        bitcoin::Address::from_script(
            bitcoin::Script::from_bytes(script),
            bitcoin::Network::Testnet,
        )
        .unwrap()
        .to_string()
    };
    // secp256k1's generator, a key Taproot can commit to.
    let taproot = [
        &[0x51, 0x20][..],
        &hex::decode("79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798").unwrap(),
    ]
    .concat();
    let build = |recipient: String| {
        account.service.build_nft_transfer(
            "w".into(),
            id.clone(),
            "77".into(),
            "1".into(),
            recipient,
        )
    };
    let refused = build(address(scripts[0].0)).await.unwrap_err().to_string();
    assert!(
        refused.contains("0.0000033 tBTC, below the 0.00000546 tBTC"),
        "{refused}"
    );
    assert!(account.service.list_sends().await.unwrap().is_empty());
    let built = build(address(&taproot)).await.unwrap();
    let terms = built.review.transfer_terms.unwrap();
    assert_eq!(terms.carried_native.as_deref(), Some("0.0000033"));
}

/// A quote's maximum is what the build sends: every coin, the rest paying
/// the fee, with no change. The build prices a spend with its change output
/// whether or not change stands, and so does the maximum; one unit more is
/// refused.
#[tokio::test]
async fn a_quoted_maximum_builds_on_every_account_network() {
    for (chain, scale) in account_networks() {
        let account = Account::new(chain).await;
        account.fund(&account.root, 1, 100_000 * scale);
        account.fund(&account.receive.0, 2, 50_000 * scale);
        let decimals = u32::from(chain.native_decimals());
        let units = |raw: u64| crate::amount::decimal::from_units(u128::from(raw), decimals);
        let request = account.request(chain, 1);
        let quote = account
            .service
            .preview_account_send(chain, "w", &units(1), &request.to_address, None)
            .await
            .unwrap();
        let maximum = crate::amount::decimal::to_units(&quote.max_sendable, decimals)
            .and_then(|units| u64::try_from(units).ok())
            .unwrap();
        let built = account
            .service
            .build_send(SendExecutionRequest {
                amount_str: units(maximum),
                ..request.clone()
            })
            .await
            .unwrap_or_else(|error| panic!("{chain}: {error}"));
        let PreparedPayload::AccountTransfer(prepared) = account
            .service
            .load_send_artifact(built.id)
            .await
            .unwrap()
            .prepared
        else {
            panic!("{chain}: not an account transfer")
        };
        assert_eq!(prepared.inputs.len(), 2, "{chain}");
        assert_eq!(
            prepared.outputs,
            [(
                crate::send::account_utxo::recipient_script(chain, &request.to_address).unwrap(),
                maximum
            )],
            "{chain}"
        );
        assert_eq!(prepared.fee, 150_000 * scale - maximum, "{chain}");
        let refused = account
            .service
            .build_send(SendExecutionRequest {
                amount_str: units(maximum + 1),
                ..request
            })
            .await
            .unwrap_err();
        assert!(
            refused.to_string().contains("Insufficient"),
            "{chain}: {refused}"
        );
    }
}

/// A Bitcoin quote counts the `OP_RETURN` output the memo entered adds, so
/// its maximum builds with that memo, which the maximum without one does
/// not; a memo the build refuses is quoted as the longest it takes.
#[tokio::test]
async fn a_bitcoin_maximum_is_quoted_for_the_memo_it_carries() {
    use crate::send::payment_memo::PaymentMemo;
    let chain = Chain::BitcoinTestnet;
    let account = Account::new(chain).await;
    account.fund(&account.root, 1, 100_000);
    account.fund(&account.receive.0, 2, 50_000);
    let holding = crate::store::wallet_domain::AssetHolding {
        name: "Bitcoin Testnet".into(),
        symbol: "tBTC".into(),
        chain_id: chain,
        token_standard: None,
        amount: "0.0015".into(),
        id: String::new(),
        coingecko_id: String::new(),
        contract_address: None,
    };
    let key = holding.deployment_id();
    account
        .service
        .wallet_state
        .write()
        .await
        .wallets
        .iter_mut()
        .find(|wallet| wallet.id == "w")
        .unwrap()
        .holdings
        .push(holding);
    let memo = |value: &str| PaymentMemo {
        kind: crate::registry::PaymentMemoKind::MemoText,
        value: value.into(),
    };
    // No destination is quoted as a payment to the wallet's own address,
    // whose script is as long as the recipient's.
    let quote = |memo: Option<PaymentMemo>| {
        let key = key.clone();
        let service = account.service.clone();
        async move {
            let quote = service
                .preview_owned_send(
                    "w".into(),
                    key,
                    "0.0001".into(),
                    "".into(),
                    None,
                    None,
                    memo,
                )
                .await
                .unwrap()
                .unwrap();
            let crate::send::preview_types::SendFeeTerms::Utxo {
                fee_rate_sat_vb, ..
            } = quote.preview.terms
            else {
                panic!("not a UTXO quote")
            };
            let maximum = crate::amount::decimal::to_units(&quote.preview.max_sendable, 8)
                .and_then(|units| u64::try_from(units).ok())
                .unwrap();
            (maximum, fee_rate_sat_vb.to_string())
        }
    };
    let build = |amount: u64, rate: String, memo: PaymentMemo| {
        let mut request = account.request(chain, amount);
        request.fee_rate_svb = Some(rate);
        request.memo = Some(memo);
        let service = account.service.clone();
        async move { service.build_send(request).await }
    };
    let (plain, rate) = quote(None).await;
    let (rent, _) = quote(Some(memo("rent"))).await;
    assert!(rent < plain, "{rent} {plain}");
    let built = build(rent, rate.clone(), memo("rent")).await.unwrap();
    let PreparedPayload::AccountTransfer(prepared) = account
        .service
        .load_send_artifact(built.id)
        .await
        .unwrap()
        .prepared
    else {
        panic!("not an account transfer")
    };
    assert_eq!(prepared.inputs.len(), 2);
    assert_eq!(
        prepared.outputs,
        [
            (
                crate::send::account_utxo::recipient_script(
                    chain,
                    &account.request(chain, 1).to_address
                )
                .unwrap(),
                rent
            ),
            (
                crate::send::bitcoin::op_return_script(chain, &memo("rent")).unwrap(),
                0
            ),
        ]
    );
    assert_eq!(prepared.fee, 150_000 - rent);
    let refused = build(plain, rate.clone(), memo("rent")).await.unwrap_err();
    assert!(refused.to_string().contains("Insufficient"), "{refused}");

    // 81 bytes, one more than an `OP_RETURN` memo carries: quoted as 80.
    let longest = "m".repeat(80);
    let (over, _) = quote(Some(memo(&"m".repeat(81)))).await;
    let (most, _) = quote(Some(memo(&longest))).await;
    assert_eq!(over, most);
    assert!(most < rent, "{most} {rent}");
    build(most, rate, memo(&longest)).await.unwrap();
}
