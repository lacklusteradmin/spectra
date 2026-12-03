use super::*;
use crate::send::cardano::{CardanoInput, CardanoOutput, PreparedCardanoTransaction};

fn vectors() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/cardano-account.json")).unwrap()
}

fn path(vector: &serde_json::Value) -> CardanoKeyPath {
    (
        vector["role"].as_u64().unwrap() as u32,
        vector["index"].as_u64().unwrap() as u32,
    )
}

#[test]
fn an_account_key_derives_what_the_serialization_lib_derives() {
    let vectors = vectors();
    let phrase = vectors["phrase"].as_str().unwrap();
    for account in vectors["accounts"].as_array().unwrap() {
        let mainnet = account["chain"] == "cardano";
        let path = format!("m/1852'/1815'/{}'/0/0", account["account"]);
        let key =
            CardanoAccountKey::from_phrase(phrase, account["passphrase"].as_str().unwrap(), &path)
                .unwrap();
        assert_eq!(key.encode().unwrap(), account["account_key"], "{path}");
        assert_eq!(
            CardanoAccountKey::parse(account["account_key"].as_str().unwrap()).unwrap(),
            key
        );
        assert_eq!(
            key.stake_address(mainnet).unwrap(),
            account["stake_address"],
            "{path}"
        );
        for address in account["addresses"].as_array().unwrap() {
            assert_eq!(
                key.base_address(self::path(address), mainnet).unwrap(),
                address["address"],
                "{path} {address}"
            );
        }
    }
    let first = vectors["accounts"][0]["account_key"].as_str().unwrap();
    assert!(CardanoAccountKey::parse(&first.replacen("acct_xvk", "acct_xsk", 1)).is_err());
    assert!(
        CardanoAccountKey::parse(first)
            .unwrap()
            .base_address((2, 0), true)
            .is_err()
    );
}

#[test]
fn a_wallet_owns_the_used_addresses_its_account_derives_within_the_gap() {
    let vectors = vectors();
    let account = &vectors["accounts"][0];
    let key = CardanoAccountKey::parse(account["account_key"].as_str().unwrap()).unwrap();
    let at = |role, index| key.base_address((role, index), true).unwrap();
    let own = at(0, 0);
    let used = vec![
        own.clone(),
        at(0, 1),
        at(0, 19),
        // Twenty-six past index 19: beyond the gap.
        at(0, 45),
        at(1, 3),
        // Account 1's payment key under this account's stake key.
        vectors["franken"].as_str().unwrap().into(),
    ];
    let owned = owned_addresses(&key, &own, &used, true).unwrap();
    assert_eq!(
        owned,
        [
            OwnedCardanoAddress {
                address: own.clone(),
                path: None
            },
            OwnedCardanoAddress {
                address: at(0, 1),
                path: Some((0, 1))
            },
            OwnedCardanoAddress {
                address: at(0, 19),
                path: Some((0, 19))
            },
            OwnedCardanoAddress {
                address: at(1, 3),
                path: Some((1, 3))
            },
        ]
    );
    // An account with nothing used owns its own address alone.
    assert_eq!(
        addresses(&owned_addresses(&key, &own, &[], true).unwrap()),
        [own]
    );
}

#[test]
fn a_spend_from_several_addresses_is_signed_by_each_as_the_serialization_lib_signs() {
    let vectors = vectors();
    let transfer = &vectors["transfer"];
    let inputs: Vec<CardanoInput> = transfer["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|input| CardanoInput {
            address: input["address"].as_str().unwrap().into(),
            path: Some(path(input)),
            tx_hash: input["tx_hash"].as_str().unwrap().into(),
            tx_index: input["tx_index"].as_u64().unwrap() as u32,
            lovelace: input["lovelace"].as_str().unwrap().parse().unwrap(),
            assets: Vec::new(),
        })
        .collect();
    let transaction = PreparedCardanoTransaction {
        inputs,
        outputs: vec![
            CardanoOutput {
                address: transfer["recipient"].as_str().unwrap().into(),
                lovelace: 4_000_000,
                assets: Vec::new(),
            },
            CardanoOutput {
                address: transfer["change"].as_str().unwrap().into(),
                lovelace: 1_800_000,
                assets: Vec::new(),
            },
        ],
        fee: 200_000,
        ttl: 5000,
        script: None,
        message: Vec::new(),
        staking: None,
    };
    assert_eq!(hex::encode(transaction.body().unwrap()), transfer["body"]);
    let account = crate::derivation::cardano::account_signing_key(
        vectors["phrase"].as_str().unwrap(),
        "",
        "m/1852'/1815'/0'/0/0",
    )
    .unwrap();
    let keys: Vec<_> = transaction
        .inputs
        .iter()
        .map(|input| {
            crate::derivation::cardano::payment_signing_key(&account, input.path.unwrap()).unwrap()
        })
        .collect();
    let signing: Vec<(&[u8; 64], [u8; 32])> =
        keys.iter().map(|(key, public)| (&**key, *public)).collect();
    assert_eq!(transaction.sign(&signing).unwrap(), transfer["transaction"]);
    // Each key signs for its own address, and every address is signed for.
    let mut swapped = signing.clone();
    swapped.swap(0, 1);
    assert!(transaction.sign(&swapped).is_err());
    assert!(transaction.sign(&signing[..2]).is_err());
}
