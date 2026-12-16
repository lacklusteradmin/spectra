use super::*;

fn params() -> CardanoProtocolParams {
    CardanoProtocolParams {
        fee_per_byte: 44,
        fee_fixed: 155_381,
        coins_per_utxo_byte: 4310,
        max_tx_size: 16_384,
        max_value_size: 5000,
    }
}

fn test_key() -> ([u8; 64], [u8; 32]) {
    let (key, public, _) = crate::derivation::cardano::derive_cardano_base_keys(
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        "",
        "m/1852'/1815'/0'/0/0",
    )
    .unwrap();
    (key, public)
}

/// A mainnet address's bech32 from its bytes.
fn address(bytes_hex: &str) -> String {
    bech32::encode::<bech32::Bech32>(
        bech32::Hrp::parse("addr").unwrap(),
        &hex::decode(bytes_hex).unwrap(),
    )
    .unwrap()
}

fn assets(rows: &serde_json::Value) -> Vec<CardanoAssetAmount> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| CardanoAssetAmount {
            asset: CardanoAssetId::new(
                row["policy"].as_str().unwrap(),
                row["name"].as_str().unwrap(),
            )
            .unwrap()
            .identifier(),
            quantity: row["quantity"].as_str().unwrap().parse().unwrap(),
        })
        .collect()
}

fn number(value: &serde_json::Value) -> u64 {
    value
        .as_str()
        .map(|text| text.parse().unwrap())
        .unwrap_or_else(|| value.as_u64().unwrap())
}

#[test]
fn extended_witness_matches_independent_emurgo_transaction() {
    let vector: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/cardano-emurgo-witness.json"
    ))
    .unwrap();
    let (key, public) = test_key();
    assert_eq!(hex::encode(key), vector["privateKey"]);
    assert_eq!(hex::encode(public), vector["publicKey"]);
    let to = vector["address"].as_str().unwrap().to_string();
    let transaction = PreparedCardanoTransaction {
        inputs: vec![CardanoInput {
            address: SENDER.into(),
            path: None,
            tx_hash: "00".repeat(32),
            tx_index: 0,
            lovelace: 1_170_000,
            assets: vec![],
        }],
        outputs: vec![CardanoOutput {
            address: to,
            lovelace: 1_000_000,
            assets: vec![],
        }],
        fee: 170_000,
        ttl: 100,
        script: None,
        message: Vec::new(),
        staking: None,
    };
    assert_eq!(
        hex::encode(transaction.encode_body().unwrap()),
        vector["body"]
    );
    let hash = transaction.transaction_hash().unwrap();
    assert_eq!(hex::encode(hash), vector["hash"]);
    let signature = crate::derivation::ed25519_extended::sign(&key, &public, &hash).unwrap();
    assert_eq!(hex::encode(signature), vector["signature"]);
    ed25519_dalek::VerifyingKey::from_bytes(&public)
        .unwrap()
        .verify_strict(&hash, &ed25519_dalek::Signature::from_bytes(&signature))
        .unwrap();
    assert_eq!(
        transaction.sign(&[(&key, public)]).unwrap(),
        vector["transaction"]
    );
    assert!(crate::derivation::ed25519_extended::sign(&key, &[0; 32], &hash).is_err());
    let mut altered = key;
    altered[0] |= 1;
    assert!(crate::derivation::ed25519_extended::sign(&altered, &public, &hash).is_err());
}

/// Bodies, signed transactions, each output's minimum ADA and the minimum
/// fee, as the Cardano Serialization Library computes them.
#[test]
fn native_asset_transactions_match_csl() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/cardano-assets.json")).unwrap();
    let (key, public) = test_key();
    for case in fixture["cases"].as_array().unwrap() {
        let transaction = PreparedCardanoTransaction {
            inputs: case["inputs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|input| CardanoInput {
                    address: SENDER.into(),
                    path: None,
                    tx_hash: input["tx_hash"].as_str().unwrap().into(),
                    tx_index: input["tx_index"].as_u64().unwrap() as u32,
                    lovelace: number(&input["lovelace"]),
                    assets: assets(&input["assets"]),
                })
                .collect(),
            outputs: case["outputs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|output| CardanoOutput {
                    address: address(output["address"].as_str().unwrap()),
                    lovelace: number(&output["lovelace"]),
                    assets: assets(&output["assets"]),
                })
                .collect(),
            fee: number(&case["fee"]),
            ttl: number(&case["ttl"]),
            script: None,
            message: Vec::new(),
            staking: None,
        };
        let name = &case["name"];
        assert_eq!(
            hex::encode(transaction.encode_body().unwrap()),
            case["body"],
            "{name}"
        );
        assert_eq!(
            transaction.sign(&[(&key, public)]).unwrap(),
            case["transaction"],
            "{name}"
        );
        assert_eq!(
            transaction.minimum_fee(&params()).unwrap(),
            number(&case["min_fee"]),
            "{name}"
        );
        for (output, expected) in transaction
            .outputs
            .iter()
            .zip(case["outputs"].as_array().unwrap())
        {
            assert_eq!(
                minimum_ada(&output.address, &output.assets, &params()).unwrap(),
                number(&expected["min_ada"]),
                "{name}"
            );
        }
        transaction.conserves().unwrap();
    }
}

const SENDER: &str = "addr1vy8ac7qqy0vtulyl7wntmsxc6wex80gvcyjy33qffrhm7ss7lxrqp";

fn recipient() -> String {
    address(&format!("61{}", "22".repeat(28)))
}

fn token(name: &str) -> String {
    CardanoAssetId::new(&"aa".repeat(28), name)
        .unwrap()
        .identifier()
}

fn utxo(n: u8, lovelace: u64, held: &[(&str, u64)]) -> CardanoInput {
    CardanoInput {
        address: SENDER.into(),
        path: None,
        tx_hash: format!("{n:02x}").repeat(32),
        tx_index: 0,
        lovelace,
        assets: held
            .iter()
            .map(|(name, quantity)| CardanoAssetAmount {
                asset: token(name),
                quantity: *quantity,
            })
            .collect(),
    }
}

fn plan(
    utxos: &[CardanoInput],
    transfer: CardanoTransfer,
) -> Result<PreparedCardanoTransaction, SendError> {
    PreparedCardanoTransaction::plan(
        utxos,
        &params(),
        SENDER,
        &recipient(),
        &transfer,
        100,
        None,
        &[],
    )
}

/// ADA held beside tokens can pay: the token-bearing input is spent and its
/// tokens come back as change, with the ADA to carry them.
#[test]
fn ada_sends_spend_token_bearing_inputs_and_return_their_tokens() {
    let utxos = [utxo(1, 3_000_000, &[("01", 5)]), utxo(2, 1_200_000, &[])];
    let transaction = plan(&utxos, CardanoTransfer::Ada(2_000_000)).unwrap();
    transaction.conserves().unwrap();
    assert_eq!(transaction.outputs[0].lovelace, 2_000_000);
    let change = &transaction.outputs[1];
    assert_eq!(change.address, SENDER);
    assert_eq!(
        change.assets,
        vec![CardanoAssetAmount {
            asset: token("01"),
            quantity: 5
        }]
    );
    assert!(change.lovelace >= minimum_ada(SENDER, &change.assets, &params()).unwrap());
    assert!(transaction.fee >= transaction.minimum_fee(&params()).unwrap());
    // ADA alone comes first; tokens are spent only when it is not enough.
    let enough = [utxo(1, 3_000_000, &[("01", 5)]), utxo(2, 9_000_000, &[])];
    let transaction = plan(&enough, CardanoTransfer::Ada(2_000_000)).unwrap();
    assert_eq!(transaction.inputs.len(), 1);
    assert!(transaction.inputs[0].assets.is_empty());
}

/// A token travels with its minimum ADA; the rest of every asset the inputs
/// held comes back.
#[test]
fn token_sends_carry_their_minimum_ada_and_conserve_assets() {
    let utxos = [
        utxo(1, 1_500_000, &[("01", 100), ("02", 7)]),
        utxo(2, 2_000_000, &[]),
        utxo(3, 1_400_000, &[("01", 30)]),
    ];
    let asset = CardanoAssetId::parse(&token("01")).unwrap();
    let transaction = plan(
        &utxos,
        CardanoTransfer::Asset {
            asset: asset.clone(),
            quantity: 120,
        },
    )
    .unwrap();
    transaction.conserves().unwrap();
    let sent = &transaction.outputs[0];
    assert_eq!(
        sent.assets,
        vec![CardanoAssetAmount {
            asset: token("01"),
            quantity: 120
        }]
    );
    assert_eq!(
        sent.lovelace,
        minimum_ada(&recipient(), &sent.assets, &params()).unwrap()
    );
    let change = &transaction.outputs[1];
    assert_eq!(
        change.assets,
        vec![
            CardanoAssetAmount {
                asset: token("01"),
                quantity: 10
            },
            CardanoAssetAmount {
                asset: token("02"),
                quantity: 7
            }
        ]
    );
    let terms = transaction.terms(1).unwrap();
    assert_eq!(
        (terms.debited.as_str(), terms.received.as_str()),
        ("12", "12")
    );
    assert_eq!(
        terms.carried_native,
        Some(crate::amount::decimal::from_units(
            u128::from(sent.lovelace),
            6
        ))
    );
    // More than is held, and enough tokens without the ADA to carry them.
    let error = plan(
        &utxos,
        CardanoTransfer::Asset {
            asset: asset.clone(),
            quantity: 131,
        },
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("Insufficient token balance"),
        "{error}"
    );
    let poor = [utxo(1, 1_100_000, &[("01", 100)])];
    let error = plan(
        &poor,
        CardanoTransfer::Asset {
            asset,
            quantity: 50,
        },
    )
    .unwrap_err();
    assert!(matches!(error, SendError::InsufficientFunds(_)), "{error}");
}

/// Change too small to stand as an output, with no input left to add, joins
/// the fee, and an ADA output below the protocol minimum is refused.
#[test]
fn dust_joins_the_fee_and_small_outputs_are_refused() {
    let utxos = [utxo(1, 2_500_000, &[])];
    let transaction = plan(&utxos, CardanoTransfer::Ada(2_000_000)).unwrap();
    assert_eq!(transaction.outputs.len(), 1);
    assert_eq!(transaction.fee, 500_000);
    transaction.conserves().unwrap();
    let error = plan(&utxos, CardanoTransfer::Ada(800_000)).unwrap_err();
    assert!(error.to_string().contains("at least"), "{error}");
    assert!(plan(&utxos, CardanoTransfer::Ada(2_400_000)).is_err());
}

/// Change the first inputs leave too small to stand as an output takes the
/// next input, and the assets it holds, rather than joining the fee; the fee
/// is the larger transaction's minimum.
#[test]
fn change_too_small_to_stand_takes_the_next_input() {
    // The first input alone would pay its 500,000 of change away.
    for next in [utxo(2, 1_500_000, &[]), utxo(2, 1_500_000, &[("01", 5)])] {
        let transaction = plan(
            &[utxo(1, 2_500_000, &[]), next.clone()],
            CardanoTransfer::Ada(2_000_000),
        )
        .unwrap();
        assert_eq!(transaction.inputs.len(), 2);
        let change = &transaction.outputs[1];
        assert_eq!(
            (change.address.as_str(), &change.assets),
            (SENDER, &next.assets)
        );
        assert!(change.lovelace >= minimum_ada(SENDER, &change.assets, &params()).unwrap());
        assert_eq!(transaction.fee, transaction.minimum_fee(&params()).unwrap());
        transaction.within_limits(&params()).unwrap();
    }
    // A token send whose input holds too little ADA beside the tokens sent.
    let transaction = plan(
        &[utxo(1, 1_500_000, &[("01", 10)]), utxo(2, 3_000_000, &[])],
        CardanoTransfer::Asset {
            asset: CardanoAssetId::parse(&token("01")).unwrap(),
            quantity: 10,
        },
    )
    .unwrap();
    assert_eq!(transaction.inputs.len(), 2);
    assert_eq!(transaction.outputs.len(), 2);
    assert!(transaction.outputs[1].assets.is_empty());
    assert_eq!(transaction.fee, transaction.minimum_fee(&params()).unwrap());
    transaction.within_limits(&params()).unwrap();
    // Every input spent and the change still too small: all of it is fee.
    let transaction = plan(
        &[utxo(1, 2_500_000, &[]), utxo(2, 1_000_000, &[])],
        CardanoTransfer::Ada(3_200_000),
    )
    .unwrap();
    assert_eq!(
        (transaction.inputs.len(), transaction.outputs.len()),
        (2, 1)
    );
    assert_eq!(transaction.fee, 300_000);
    transaction.within_limits(&params()).unwrap();
}

/// Change too small to stand is paid away only where standing it would add
/// more to the fee than it holds.
#[test]
fn change_is_paid_away_only_where_standing_it_costs_more() {
    let least = PreparedCardanoTransaction {
        inputs: vec![utxo(1, 2_200_000, &[])],
        outputs: vec![CardanoOutput {
            address: recipient(),
            lovelace: 2_000_000,
            assets: Vec::new(),
        }],
        fee: 200_000,
        ttl: 100,
        script: None,
        message: Vec::new(),
        staking: None,
    }
    .minimum_fee(&params())
    .unwrap();
    let send = |change| {
        plan(
            &[
                utxo(1, 2_000_000 + least + change, &[]),
                utxo(2, 1_500_000, &[]),
            ],
            CardanoTransfer::Ada(2_000_000),
        )
        .unwrap()
    };
    let kept = send(10_000);
    assert_eq!((kept.inputs.len(), kept.outputs.len()), (2, 2));
    assert!(kept.fee < least + 10_000, "{}", kept.fee);
    let paid = send(1_000);
    assert_eq!((paid.inputs.len(), paid.outputs.len()), (1, 1));
    assert_eq!(paid.fee, least + 1_000);
    assert!(paid.fee < kept.fee);
}

/// A changed value no longer balances: what signing refuses.
#[test]
fn an_unbalanced_transaction_is_refused() {
    let utxos = [utxo(1, 3_000_000, &[("01", 5)])];
    let mut transaction = plan(&utxos, CardanoTransfer::Ada(1_000_000)).unwrap();
    transaction.outputs[1].assets.clear();
    assert!(transaction.conserves().is_err());
    let (key, public) = test_key();
    assert!(transaction.sign(&[(&key, public)]).is_err());
    let mut transaction = plan(&utxos, CardanoTransfer::Ada(1_000_000)).unwrap();
    transaction.fee -= 1;
    assert!(transaction.clone().within_limits(&params()).is_err());
}

/// CIP-20 messages: lines split between characters as the vectors split
/// them, and the auxiliary data, body, signed transaction and minimum fee
/// cardano-serialization-lib computes.
#[test]
fn cip20_messages_match_csl() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/cardano-memo.json")).unwrap();
    let (key, public) = test_key();
    let text = |value: &serde_json::Value| value.as_str().unwrap().to_string();
    for case in fixture["transfers"].as_array().unwrap() {
        let lines = message_lines(case["memo"].as_str().unwrap());
        assert_eq!(serde_json::json!(lines), case["lines"]);
        let transaction = PreparedCardanoTransaction {
            inputs: vec![CardanoInput {
                address: text(&fixture["sender"]),
                path: None,
                tx_hash: text(&case["input"]["tx_hash"]),
                tx_index: 0,
                lovelace: number(&case["input"]["lovelace"]),
                assets: Vec::new(),
            }],
            outputs: vec![
                CardanoOutput {
                    address: text(&case["recipient"]),
                    lovelace: 2_000_000,
                    assets: Vec::new(),
                },
                CardanoOutput {
                    address: text(&case["change"]),
                    lovelace: 2_800_000,
                    assets: Vec::new(),
                },
            ],
            fee: number(&case["fee"]),
            ttl: number(&case["ttl"]),
            script: None,
            message: lines,
            staking: None,
        };
        assert_eq!(
            hex::encode(transaction.auxiliary_data().unwrap()),
            case["auxiliary_data"]
        );
        assert_eq!(
            hex::encode(transaction.encode_body().unwrap()),
            case["body"]
        );
        assert_eq!(
            transaction.sign(&[(&key, public)]).unwrap(),
            case["transaction"]
        );
        assert_eq!(
            transaction.minimum_fee(&params()).unwrap(),
            number(&case["min_fee"])
        );
        assert_eq!(transaction.memo().as_deref(), case["memo"].as_str());
    }
    assert!(message_lines("").is_empty());
}

/// The most ADA a preview offers to send still pays the fee of a transfer
/// carrying the longest message a memo holds: 256 bytes in five lines.
#[test]
fn the_most_a_preview_offers_carries_the_longest_message() {
    // A four-byte character after 61 bytes starts the next line.
    let longest = [
        "a".repeat(61),
        format!("𝄞{}", "a".repeat(57)).repeat(3),
        format!("𝄞{}", "a".repeat(8)),
    ]
    .concat();
    assert_eq!(
        Some(longest.len()),
        crate::registry::Chain::Cardano.memo_text_limit()
    );
    let message = message_lines(&longest);
    assert_eq!(message.len(), 5);
    let utxos = [utxo(1, 3_000_000, &[]), utxo(2, 2_500_000, &[])];
    let (_, max) = ada_preview(&utxos, &params(), SENDER).unwrap();
    for message in [Vec::new(), message] {
        let transaction = PreparedCardanoTransaction::plan(
            &utxos,
            &params(),
            SENDER,
            &recipient(),
            &CardanoTransfer::Ada(max),
            100,
            None,
            &message,
        )
        .unwrap();
        assert_eq!(transaction.message, message);
        assert_eq!(transaction.outputs.len(), 1);
    }
}

/// Registering and delegating, delegating the vote, withdrawing and
/// deregistering: bodies, signed transactions and minimum fees as
/// cardano-serialization-lib writes them, witnessed by the payment key and
/// then the stake key.
#[test]
fn staking_transactions_match_csl() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/cardano-staking.json")).unwrap();
    let text = |value: &serde_json::Value| value.as_str().unwrap().to_string();
    let pool = pool_key_hash(fixture["pool"].as_str().unwrap()).unwrap();
    assert_eq!(pool, fixture["pool_key_hash"]);
    let drep = CardanoDrep::parse(fixture["drep"].as_str().unwrap()).unwrap();
    assert_eq!(drep, CardanoDrep::Key(text(&fixture["drep_key_hash"])));
    assert_eq!(drep.id().unwrap(), fixture["drep"]);
    let deposit = number(&fixture["deposit"]);
    let phrase = fixture["phrase"].as_str().unwrap();
    let account =
        crate::derivation::cardano::account_signing_key(phrase, "", "m/1852'/1815'/0'/0/0")
            .unwrap();
    let (payment, payment_public) =
        crate::derivation::cardano::payment_signing_key(&account, (0, 0)).unwrap();
    let (stake, stake_public) = crate::derivation::cardano::stake_signing_key(&account).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let certificates = match case["name"].as_str().unwrap() {
            "register-and-delegate" => vec![
                CardanoCertificate::Register { deposit },
                CardanoCertificate::DelegateStake { pool: pool.clone() },
            ],
            "delegate-vote-key" => vec![CardanoCertificate::DelegateVote { drep: drep.clone() }],
            "delegate-vote-abstain" => vec![CardanoCertificate::DelegateVote {
                drep: CardanoDrep::parse("drep_always_abstain").unwrap(),
            }],
            "delegate-vote-no-confidence" => vec![CardanoCertificate::DelegateVote {
                drep: CardanoDrep::parse("drep_always_no_confidence").unwrap(),
            }],
            "withdraw" => Vec::new(),
            "withdraw-and-deregister" => {
                vec![CardanoCertificate::Deregister { refund: deposit }]
            }
            other => panic!("unknown case {other}"),
        };
        let transaction = PreparedCardanoTransaction {
            inputs: vec![CardanoInput {
                address: text(&fixture["sender"]),
                path: None,
                tx_hash: text(&fixture["input"]["tx_hash"]),
                tx_index: 0,
                lovelace: number(&fixture["input"]["lovelace"]),
                assets: Vec::new(),
            }],
            outputs: vec![CardanoOutput {
                address: text(&fixture["sender"]),
                lovelace: number(&case["change"]),
                assets: Vec::new(),
            }],
            fee: number(&fixture["fee"]),
            ttl: number(&fixture["ttl"]),
            script: None,
            message: Vec::new(),
            staking: Some(CardanoStaking {
                stake_key_hash: text(&fixture["stake_key_hash"]),
                is_mainnet: true,
                certificates,
                withdrawal: number(&case["withdrawal"]),
            }),
        };
        let name = &case["name"];
        assert_eq!(
            hex::encode(transaction.encode_body().unwrap()),
            case["body"],
            "{name}"
        );
        assert_eq!(
            transaction
                .sign(&[(&payment, payment_public), (&stake, stake_public)])
                .unwrap(),
            case["transaction"],
            "{name}"
        );
        assert_eq!(
            transaction.minimum_fee(&params()).unwrap(),
            number(&case["min_fee"]),
            "{name}"
        );
        // The stake key signs last, and nothing else signs for it.
        assert!(transaction.sign(&[(&payment, payment_public)]).is_err());
        assert!(
            transaction
                .sign(&[(&payment, payment_public), (&payment, payment_public)])
                .is_err()
        );
    }
    assert!(CardanoDrep::parse(fixture["pool"].as_str().unwrap()).is_err());
    assert!(pool_key_hash(fixture["drep"].as_str().unwrap()).is_err());
}

/// A staking transaction's change carries every input, refund and
/// withdrawal less the deposits and the fee; one its inputs cannot pay for
/// is refused.
#[test]
fn a_staking_transaction_returns_its_refunds_and_rewards_as_change() {
    let staking = |certificates, withdrawal| CardanoStaking {
        stake_key_hash: "e557890352095f1cf6fd2b7d1a28e3c3cb029f48cf34ff890a28d176".into(),
        is_mainnet: true,
        certificates,
        withdrawal,
    };
    let utxos = [utxo(1, 5_000_000, &[]), utxo(2, 3_000_000, &[])];
    let register = PreparedCardanoTransaction::plan_staking(
        &utxos,
        &params(),
        SENDER,
        100,
        staking(
            vec![
                CardanoCertificate::Register { deposit: 2_000_000 },
                CardanoCertificate::DelegateStake {
                    pool: "aa".repeat(28),
                },
            ],
            0,
        ),
    )
    .unwrap();
    assert_eq!(register.inputs.len(), 1);
    assert_eq!(
        register.outputs[0].lovelace + register.fee + 2_000_000,
        5_000_000
    );
    let leave = PreparedCardanoTransaction::plan_staking(
        &utxos,
        &params(),
        SENDER,
        100,
        staking(
            vec![CardanoCertificate::Deregister { refund: 2_000_000 }],
            700_000,
        ),
    )
    .unwrap();
    assert_eq!(
        leave.outputs[0].lovelace + leave.fee,
        5_000_000 + 2_000_000 + 700_000
    );
    leave.conserves().unwrap();
    assert!(
        PreparedCardanoTransaction::plan_staking(
            &[utxo(1, 2_100_000, &[])],
            &params(),
            SENDER,
            100,
            staking(vec![CardanoCertificate::Register { deposit: 2_000_000 }], 0),
        )
        .is_err()
    );
    assert!(
        PreparedCardanoTransaction::plan_staking(
            &utxos,
            &params(),
            SENDER,
            100,
            staking(vec![], 0)
        )
        .is_err()
    );
}
