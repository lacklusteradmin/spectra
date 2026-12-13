use super::*;
use serde_json::Value as Json;

fn vectors() -> Json {
    serde_json::from_str(include_str!("../../../tests/fixtures/cardano-dapp.json")).unwrap()
}

fn text(value: &Json) -> &str {
    value.as_str().unwrap()
}

fn address(bech32: &str) -> Vec<u8> {
    crate::derivation::cardano::decode_cardano_addr_bytes(bech32).unwrap()
}

fn asset(policy: &str, name: &str) -> CardanoAssetId {
    CardanoAssetId::new(policy, name).unwrap()
}

/// The ABANDON wallet: its own address, its change address at 1/0 and its
/// stake key.
fn wallet(vectors: &Json) -> DappWallet {
    DappWallet {
        addresses: vec![
            (address(text(&vectors["own"])), None),
            (address(text(&vectors["second"])), Some((1, 0))),
        ],
        stake_key_hash: Some(
            hex::decode(text(&vectors["reward_hex"])).unwrap()[1..]
                .try_into()
                .unwrap(),
        ),
        signs_stake: true,
        is_mainnet: true,
    }
}

/// Each output the vectors' transactions spend, as Koios reports it.
fn resolved(vectors: &Json) -> BTreeMap<OutputReference, DappOutput> {
    vectors["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let assets = row["asset_list"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| {
                    (
                        asset(text(&a["policy_id"]), text(&a["asset_name"])),
                        text(&a["quantity"]).parse().unwrap(),
                    )
                })
                .collect();
            (
                OutputReference {
                    tx_hash: hex::decode(text(&row["tx_hash"]))
                        .unwrap()
                        .try_into()
                        .unwrap(),
                    index: row["tx_index"].as_u64().unwrap() as u32,
                },
                DappOutput {
                    address: address(text(&row["address"])),
                    lovelace: text(&row["value"]).parse().unwrap(),
                    assets,
                },
            )
        })
        .collect()
}

/// The vkey witnesses of a witness set, as `(vkey, signature)` hex pairs,
/// sorted.
fn witness_pairs(set: &[u8]) -> Vec<(String, String)> {
    let set: Value = ciborium::from_reader(set).unwrap();
    let vkeys = &set.as_map().unwrap()[0].1;
    let mut pairs: Vec<_> = array(vkeys)
        .unwrap()
        .iter()
        .map(|pair| {
            let pair = pair.as_array().unwrap();
            (
                hex::encode(pair[0].as_bytes().unwrap()),
                hex::encode(pair[1].as_bytes().unwrap()),
            )
        })
        .collect();
    pairs.sort();
    pairs
}

/// A transaction is read where its body lies, and its id is the hash of
/// those bytes, as cardano-serialization-lib computes it.
#[test]
fn a_dapp_transaction_is_read_as_the_sdk_wrote_it() {
    let vectors = vectors();
    let transaction = DappTransaction::parse(text(&vectors["dapp"]["transaction"])).unwrap();
    assert_eq!(hex::encode(transaction.id), text(&vectors["dapp"]["id"]));
    assert_eq!(transaction.inputs.len(), 3);
    assert_eq!(transaction.collateral.len(), 1);
    assert_eq!(transaction.outputs.len(), 2);
    assert_eq!(transaction.fee, 200_000);
    assert_eq!(transaction.total_collateral, Some(300_000));
    assert_eq!(
        transaction.mint,
        BTreeMap::from([(
            asset(
                text(&vectors["mint"]["policy"]),
                text(&vectors["mint"]["name"])
            ),
            1
        )])
    );
    assert_eq!(transaction.withdrawals.len(), 1);
    assert_eq!(transaction.required_signers.len(), 1);
    assert_eq!(transaction.message.as_deref(), Some("Swap via a dApp"));
    assert!(transaction.runs_scripts);
    assert_eq!(
        transaction.certificates[0].changes,
        [StakeChange::DelegateVote {
            drep: CardanoDrep::AlwaysAbstain
        }]
    );
}

/// The review weighs the transaction against the wallet: what its own
/// inputs, withdrawals and outputs change, where else its value goes, the
/// collateral it risks, what it does to the stake key, and each key the
/// wallet signs with. A script's input needs no key; another key's input
/// does.
#[test]
fn the_plan_is_what_the_transaction_does_to_the_wallet() {
    let vectors = vectors();
    let wallet = wallet(&vectors);
    let resolved = resolved(&vectors);
    let transaction = DappTransaction::parse(text(&vectors["dapp"]["transaction"])).unwrap();
    let plan = transaction.plan(&wallet, &resolved).unwrap();
    let token = asset(
        text(&vectors["token"]["policy"]),
        text(&vectors["token"]["name"]),
    );
    // Its two inputs and the stake key's 1.5 ADA of rewards go in; 12.8 ADA
    // comes back.
    assert_eq!(
        plan.ada_change,
        12_800_000 - 10_000_000 - 5_000_000 - 1_500_000
    );
    assert_eq!(plan.asset_changes, BTreeMap::from([(token.clone(), -40)]));
    assert_eq!(
        plan.outputs,
        [DappOutput {
            address: address(text(&vectors["script"])),
            lovelace: 3_000_000,
            assets: BTreeMap::from([(token, 40)]),
        }]
    );
    assert_eq!(plan.collateral, Some(300_000));
    assert_eq!(plan.withdrawal, 1_500_000);
    assert_eq!(
        plan.stake_changes,
        [StakeChange::DelegateVote {
            drep: CardanoDrep::AlwaysAbstain
        }]
    );
    assert!(!plan.others_sign);
    assert_eq!(plan.signers.len(), 3);
    assert!(plan.signers.contains(&DappSigner::Stake));
    assert!(plan.signers.contains(&DappSigner::Payment {
        address: address(text(&vectors["second"])),
        path: Some((1, 0)),
    }));

    let stranger = DappTransaction::parse(text(&vectors["with_stranger"]["transaction"])).unwrap();
    let plan = stranger.plan(&wallet, &resolved).unwrap();
    assert!(plan.others_sign);
    assert_eq!(plan.signers.len(), 3);

    // Without its account's stake key the wallet cannot sign for it, and
    // the rewards it withdraws are not the wallet's to give up.
    let raw = DappWallet {
        signs_stake: false,
        ..self::wallet(&vectors)
    };
    let plan = transaction.plan(&raw, &resolved).unwrap();
    assert!(plan.others_sign);
    assert!(!plan.signers.contains(&DappSigner::Stake));
    assert_eq!(plan.ada_change, 12_800_000 - 10_000_000 - 5_000_000);

    let mut unknown = resolved.clone();
    unknown.pop_first();
    assert!(
        transaction
            .plan(&wallet, &unknown)
            .unwrap_err()
            .to_string()
            .contains("not on the chain")
    );
}

/// Tokens on a collateral input of the wallet's must come back to it in the
/// collateral return. A failed script takes the collateral inputs whole, and
/// the review names only the ADA at risk, so tokens riding on one would be
/// lost to a transaction approved as risking a little ADA.
#[test]
fn collateral_that_would_take_the_wallets_tokens_is_refused() {
    let vectors = vectors();
    let wallet = wallet(&vectors);
    let mut resolved = resolved(&vectors);
    let transaction = DappTransaction::parse(text(&vectors["dapp"]["transaction"])).unwrap();
    let token = asset(
        text(&vectors["token"]["policy"]),
        text(&vectors["token"]["name"]),
    );
    let reference = transaction.collateral[0];
    let own = resolved[&reference].address.clone();
    assert!(wallet.holds(&own));
    resolved
        .get_mut(&reference)
        .unwrap()
        .assets
        .insert(token.clone(), 7);
    let lost = |transaction: &DappTransaction| {
        transaction
            .plan(&wallet, &resolved)
            .map(|plan| plan.collateral)
            .map_err(|refusal| refusal.to_string())
    };
    // No return, or the fixture's, which carries no token.
    let refusal = lost(&transaction).unwrap_err();
    assert!(refusal.contains("take tokens"), "{refusal}");
    // A return to another address, or of fewer tokens than the input holds.
    let returning = |address: Vec<u8>, quantity: u64| {
        let mut transaction = transaction.clone();
        transaction.collateral_return = Some(DappOutput {
            address,
            lovelace: 1_000_000,
            assets: BTreeMap::from([(token.clone(), quantity)]),
        });
        transaction
    };
    assert!(lost(&returning(address(text(&vectors["script"])), 7)).is_err());
    assert!(lost(&returning(own.clone(), 6)).is_err());
    // All of them back to the wallet: signed, with the ADA difference at risk.
    let at_risk = lost(&returning(own, 7)).unwrap().unwrap();
    assert_eq!(at_risk, resolved[&reference].lovelace - 1_000_000);

    // Collateral at an address the wallet does not list, under its payment
    // key, is the wallet's all the same.
    let drain = DappTransaction::parse(text(&vectors["drain"]["transaction"])).unwrap();
    let reference = drain.collateral[0];
    assert_eq!(
        resolved[&reference].address,
        address(text(&vectors["own_enterprise"]))
    );
    resolved
        .get_mut(&reference)
        .unwrap()
        .assets
        .insert(token, 7);
    let refusal = drain.plan(&wallet, &resolved).unwrap_err().to_string();
    assert!(refusal.contains("take tokens"), "{refusal}");
}

/// Every input, withdrawal and refund the wallet signs for is debited, at an
/// address it lists or not: the outputs of its payment key at its
/// enterprise address and under another stake key, its stake key's rewards
/// and its deposit, all paid to another key, are what it loses. The
/// collateral it signs for is at risk wherever it lies.
#[test]
fn everything_the_wallets_keys_give_up_is_debited() {
    let vectors = vectors();
    let wallet = wallet(&vectors);
    let resolved = resolved(&vectors);
    let token = asset(
        text(&vectors["token"]["policy"]),
        text(&vectors["token"]["name"]),
    );
    let drain = DappTransaction::parse(text(&vectors["drain"]["transaction"])).unwrap();
    assert_eq!(hex::encode(drain.id), text(&vectors["drain"]["id"]));
    let spent: Vec<_> = drain.inputs.iter().map(|input| &resolved[input]).collect();
    assert_eq!(spent[0].address, address(text(&vectors["own_enterprise"])));
    assert_eq!(spent[1].address, address(text(&vectors["own_elsewhere"])));
    assert!(spent.iter().all(|input| !wallet.holds(&input.address)));

    let plan = drain.plan(&wallet, &resolved).unwrap();
    assert_eq!(
        plan.ada_change,
        -(6_000_000 + 3_000_000 + 1_500_000 + 2_000_000)
    );
    assert_eq!(plan.asset_changes, BTreeMap::from([(token.clone(), -25)]));
    assert_eq!(
        plan.outputs,
        [DappOutput {
            address: address(text(&vectors["stranger"])),
            lovelace: 12_300_000,
            assets: BTreeMap::from([(token, 25)]),
        }]
    );
    assert_eq!(plan.collateral, Some(5_000_000));
    assert_eq!(
        plan.signers,
        [
            DappSigner::Payment {
                address: address(text(&vectors["own"])),
                path: None,
            },
            DappSigner::Stake,
        ]
    );
    assert!(!plan.others_sign);
    assert_eq!(
        plan.stake_changes,
        [StakeChange::Deregister {
            refund: Some(2_000_000)
        }]
    );
    assert_eq!(plan.withdrawal, 1_500_000);

    // Without the stake key, the rewards and the deposit are another
    // signer's, and only the inputs are the wallet's.
    let raw = DappWallet {
        signs_stake: false,
        ..self::wallet(&vectors)
    };
    let plan = drain.plan(&raw, &resolved).unwrap();
    assert!(plan.others_sign);
    assert_eq!(plan.ada_change, -(6_000_000 + 3_000_000));
}

/// Shelley's deregistration leaves its refund to the deposit the ledger
/// recorded, which the transaction does not state, so the wallet cannot
/// count what deregistering its own stake key pays out. One of another
/// key's is that key's to weigh.
#[test]
fn a_deregistration_of_the_wallets_key_without_its_refund_is_refused() {
    let vectors = vectors();
    let resolved = resolved(&vectors);
    let shelley = DappTransaction::parse(text(&vectors["drain_shelley"]["transaction"])).unwrap();
    assert_eq!(
        hex::encode(shelley.id),
        text(&vectors["drain_shelley"]["id"])
    );
    assert_eq!(
        shelley.certificates[0].changes,
        [StakeChange::Deregister { refund: None }]
    );
    let refusal = shelley
        .plan(&wallet(&vectors), &resolved)
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("without naming its refund"), "{refusal}");

    let raw = DappWallet {
        signs_stake: false,
        ..wallet(&vectors)
    };
    let plan = shelley.plan(&raw, &resolved).unwrap();
    assert!(plan.others_sign);
    assert_eq!(plan.ada_change, -(6_000_000 + 3_000_000));
}

/// The witnesses of the wallet's keys are the SDK's, key for key.
#[test]
fn the_wallets_witnesses_are_the_sdks() {
    let vectors = vectors();
    let transaction = DappTransaction::parse(text(&vectors["dapp"]["transaction"])).unwrap();
    let account = crate::derivation::cardano::account_signing_key(
        text(&vectors["phrase"]),
        "",
        "m/1852'/1815'/0'/0/0",
    )
    .unwrap();
    let keys = [
        crate::derivation::cardano::payment_signing_key(&account, (0, 0)).unwrap(),
        crate::derivation::cardano::payment_signing_key(&account, (1, 0)).unwrap(),
        crate::derivation::cardano::stake_signing_key(&account).unwrap(),
    ];
    let witnesses: Vec<_> = keys
        .iter()
        .map(|(key, public)| {
            (
                *public,
                crate::derivation::ed25519_extended::sign(key, public, &transaction.id).unwrap(),
            )
        })
        .collect();
    let ours = witness_set(&witnesses);
    assert_eq!(
        hex::encode(&ours),
        text(&vectors["dapp"]["witness_set"]),
        "the SDK's order and encoding"
    );
    let expected: Vec<(String, String)> = vectors["dapp"]["witnesses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| (text(&pair[0]).into(), text(&pair[1]).into()))
        .collect();
    let mut expected = expected;
    expected.sort();
    assert_eq!(witness_pairs(&ours), expected);
}

/// `getUtxos` and `getBalance` encode as the SDK does.
#[test]
fn unspent_outputs_and_the_balance_encode_as_the_sdk() {
    let vectors = vectors();
    let row = &vectors["unspent_output"]["utxo"];
    let input = crate::send::cardano::CardanoInput {
        address: text(&row["address"]).into(),
        path: None,
        tx_hash: text(&row["tx_hash"]).into(),
        tx_index: 0,
        lovelace: 10_000_000,
        assets: vec![crate::send::cardano::CardanoAssetAmount {
            asset: format!(
                "{}.{}",
                text(&vectors["token"]["policy"]),
                text(&vectors["token"]["name"])
            ),
            quantity: 100,
        }],
    };
    assert_eq!(
        hex::encode(crate::send::cardano::encode_unspent_output(&input).unwrap()),
        text(&vectors["unspent_output"]["cbor"])
    );
    assert_eq!(
        hex::encode(crate::send::cardano::encode_balance(&[input]).unwrap()),
        text(&vectors["balance"])
    );
    let (lovelace, assets) = parse_value(text(&vectors["balance"])).unwrap();
    assert_eq!((lovelace, assets.len()), (10_000_000, 1));
}

/// `signData` of bytes by a payment address and by a reward address is the
/// message-signing SDK's COSE_Sign1 and COSE_Key.
#[test]
fn signed_data_is_the_sdks() {
    let vectors = vectors();
    let account = crate::derivation::cardano::account_signing_key(
        text(&vectors["phrase"]),
        "",
        "m/1852'/1815'/0'/0/0",
    )
    .unwrap();
    let payment = crate::derivation::cardano::payment_signing_key(&account, (0, 0)).unwrap();
    let stake = crate::derivation::cardano::stake_signing_key(&account).unwrap();
    for (case, key) in vectors["sign_data"]
        .as_array()
        .unwrap()
        .iter()
        .zip([&payment.0, &payment.0, &stake.0])
    {
        let (signature, cose_key) = crate::send::message::cardano::sign_data(
            key,
            &hex::decode(text(&case["address"])).unwrap(),
            &hex::decode(text(&case["payload"])).unwrap(),
        )
        .unwrap();
        assert_eq!(signature, text(&case["signature"]));
        assert_eq!(cose_key, text(&case["key"]));
    }
    // The stake key does not sign for a payment address.
    assert!(
        crate::send::message::cardano::sign_data(
            &stake.0,
            &hex::decode(text(&vectors["own_hex"])).unwrap(),
            b"x"
        )
        .is_err()
    );
}

fn encoded(value: &Value) -> Vec<u8> {
    let mut bytes = vec![];
    ciborium::into_writer(value, &mut bytes).unwrap();
    bytes
}

fn int(n: i64) -> Value {
    Value::Integer(n.into())
}

/// A transaction of `body`, with no witnesses and `auxiliary`.
fn transaction_of(body: Vec<(Value, Value)>, valid: bool, auxiliary: Value) -> String {
    hex::encode(encoded(&Value::Array(vec![
        Value::Map(body),
        Value::Map(vec![]),
        Value::Bool(valid),
        auxiliary,
    ])))
}

fn spending() -> Vec<(Value, Value)> {
    vec![
        (
            int(0),
            Value::Array(vec![Value::Array(vec![
                Value::Bytes(vec![0x11; 32]),
                int(0),
            ])]),
        ),
        (int(1), Value::Array(vec![])),
        (int(2), int(170_000)),
    ]
}

fn refusal(hex: &str) -> String {
    DappTransaction::parse(hex).unwrap_err().to_string()
}

/// What Spectra does not read it refuses rather than sign unread: a
/// governance vote or proposal, a pool, committee or DRep certificate, a
/// field it does not know, a field named twice, metadata the body does not
/// name, a transaction marked invalid, bytes past its end.
#[test]
fn what_is_not_read_is_refused() {
    let with = |key: i64, value: Value| {
        let mut body = spending();
        body.push((int(key), value));
        transaction_of(body, true, Value::Null)
    };
    assert!(refusal(&with(19, Value::Map(vec![]))).contains("governance"));
    assert!(refusal(&with(20, Value::Array(vec![]))).contains("governance"));
    assert!(refusal(&with(99, int(0))).contains("does not read"));
    assert!(refusal(&with(2, int(1))).contains("twice"));
    let pool_retirement = Value::Array(vec![Value::Array(vec![
        int(4),
        Value::Bytes(vec![0xab; 28]),
        int(300),
    ])]);
    assert!(refusal(&with(4, pool_retirement)).contains("pool, committee or DRep"));
    let message = Value::Map(vec![(int(674), Value::Map(vec![]))]);
    assert!(refusal(&transaction_of(spending(), true, message)).contains("metadata"));
    assert!(refusal(&transaction_of(spending(), false, Value::Null)).contains("invalid"));
    let mut trailing = hex::decode(transaction_of(spending(), true, Value::Null)).unwrap();
    trailing.push(0);
    assert!(refusal(&hex::encode(trailing)).contains("array of its body"));
    assert!(DappTransaction::parse(&transaction_of(spending(), true, Value::Null)).is_ok());
}

/// An output or a withdrawal on another network is refused, and so is a
/// body naming another network.
#[test]
fn another_networks_transaction_is_refused() {
    let vectors = vectors();
    let wallet = wallet(&vectors);
    let resolved = resolved(&vectors);
    let mut testnet_address = address(text(&vectors["own"]));
    testnet_address[0] &= 0xf0;
    let mut body = spending();
    body[1].1 = Value::Array(vec![Value::Array(vec![
        Value::Bytes(testnet_address),
        int(2_000_000),
    ])]);
    let transaction = DappTransaction::parse(&transaction_of(body, true, Value::Null)).unwrap();
    assert!(
        transaction
            .plan(&wallet, &resolved)
            .unwrap_err()
            .to_string()
            .contains("another network")
    );
    let mut body = spending();
    body.push((int(15), int(0)));
    let transaction = DappTransaction::parse(&transaction_of(body, true, Value::Null)).unwrap();
    assert!(
        transaction
            .plan(&wallet, &resolved)
            .unwrap_err()
            .to_string()
            .contains("another network")
    );
}

/// The id is the hash of the body's own bytes, however the dApp encoded
/// them: an indefinite-length array is hashed as written, not as it would
/// be re-encoded.
#[test]
fn the_id_is_the_hash_of_the_bodys_own_bytes() {
    let body = [
        &[0xa3, 0x00, 0x9f, 0x82, 0x58, 0x20][..],
        &[0x11; 32],
        &[0x00, 0xff, 0x01, 0x80, 0x02, 0x19, 0x03, 0xe8],
    ]
    .concat();
    let transaction = [&[0x84][..], &body, &[0xa0, 0xf5, 0xf6]].concat();
    let read = DappTransaction::parse(&hex::encode(transaction)).unwrap();
    assert_eq!(
        read.id,
        crate::derivation::primitives::blake2b::<32>(&[&body])
    );
    assert_eq!(read.fee, 1000);
    assert_eq!(read.inputs.len(), 1);
}
