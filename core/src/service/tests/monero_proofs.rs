//! How a wallet picks what its proofs cover, derives its subaddress keys and
//! matches imported key images to its outputs. The proofs themselves are
//! checked against the official wallet's in `send::monero_proof`.

use super::*;
use crate::send::monero_local::ScanKeys;

#[test]
fn a_reserve_proof_covers_what_wallet2_would() {
    let outputs = [(0, 1), (0, 5), (0, 3), (1, 9)];
    assert_eq!(reserve_selection(&outputs, None).unwrap(), [0, 1, 2, 3]);
    // The fewest of the account's largest outputs: the largest are dropped
    // while the next one alone holds the amount.
    assert_eq!(reserve_selection(&outputs, Some((0, 3))).unwrap(), [2]);
    assert_eq!(reserve_selection(&outputs, Some((0, 4))).unwrap(), [1]);
    assert_eq!(reserve_selection(&outputs, Some((0, 7))).unwrap(), [1, 2]);
    assert_eq!(reserve_selection(&outputs, Some((1, 9))).unwrap(), [3]);
    // Refused: more than the account holds, nothing, or a wallet of nothing.
    assert!(reserve_selection(&outputs, Some((0, 10))).is_err());
    assert!(reserve_selection(&outputs, Some((0, 0))).is_err());
    assert!(reserve_selection(&outputs, Some((2, 1))).is_err());
    assert!(reserve_selection(&[], None).is_err());
    assert!(reserve_selection(&[(0, 0)], None).is_err());
}

fn subaddress_fixture() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/monero-subaddresses.json"
    ))
    .unwrap()
}

#[test]
fn subaddress_spend_keys_are_wallet2_s() {
    // wallet2's own subaddresses, compiled by monero-ts.
    for network in subaddress_fixture()["networks"].as_array().unwrap() {
        let view = hex::decode(network["private_view_key"].as_str().unwrap()).unwrap();
        let view: [u8; 32] = view.try_into().unwrap();
        let spend = curve25519_dalek::edwards::CompressedEdwardsY(
            hex::decode(network["public_spend_key"].as_str().unwrap())
                .unwrap()
                .try_into()
                .unwrap(),
        )
        .decompress()
        .unwrap();
        for subaddress in network["subaddresses"].as_array().unwrap() {
            let index = (
                subaddress["account"].as_u64().unwrap() as u32,
                subaddress["address"].as_u64().unwrap() as u32,
            );
            let address = MoneroAddress::from_str_with_unchecked_network(
                subaddress["encoded"].as_str().unwrap(),
            )
            .unwrap();
            let derived = spend + &subaddress_secret(&view, index) * ED25519_BASEPOINT_TABLE;
            assert_eq!(
                derived.compress().to_bytes(),
                address.spend().compress().to_bytes(),
                "{index:?}"
            );
        }
    }
}

#[test]
fn a_wallet_owns_its_primary_address_and_subaddresses_only() {
    let fixture = subaddress_fixture();
    let network = &fixture["networks"][0];
    let chain = Chain::Monero;
    let keys = Keys {
        view: crate::derivation::monero::view_keys(
            chain,
            network["primary"].as_str().unwrap(),
            network["private_view_key"].as_str().unwrap(),
        )
        .unwrap(),
        spend: None,
    };
    for subaddress in network["subaddresses"].as_array().unwrap() {
        let address =
            MoneroAddress::from_str_with_unchecked_network(subaddress["encoded"].as_str().unwrap())
                .unwrap();
        assert!(keys.owns(&address).unwrap(), "{subaddress}");
    }
    let proofs: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/monero-proofs.json")).unwrap();
    for other in [
        &proofs["a"],
        &proofs["b"]["address"],
        &proofs["b"]["subaddress"],
    ] {
        let address =
            MoneroAddress::from_str_with_unchecked_network(other.as_str().unwrap()).unwrap();
        assert!(!keys.owns(&address).unwrap(), "{other}");
    }
    // Without its spend key the wallet signs no proof that needs one.
    assert!(keys.subaddress_spend((0, 0)).is_err());
}

fn fixture_wallet() -> (LocalWallet, ScanKeys) {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/monero-local.json")).unwrap();
    let private = crate::derivation::dispatch::derive_for_chain(
        Chain::Monero,
        crate::derivation::phrase::test_phrase(Chain::Monero),
        "",
        None,
        None,
        None,
        crate::derivation::types::Wants::ALL,
    )
    .unwrap()
    .private_key_hex
    .unwrap();
    let key = super::super::monero_wallet::cache_key(
        fixture["wallet_id"].as_str().unwrap(),
        &hex::decode(&private).unwrap()[32..],
    );
    let wallet = serde_json::from_str(
        &crate::secrets::seed_envelope::decrypt(
            fixture["cache"].as_str().unwrap().as_bytes(),
            &key,
        )
        .unwrap(),
    )
    .unwrap();
    (wallet, ScanKeys::signing(Chain::Monero, &private).unwrap())
}

#[test]
fn imported_key_images_find_their_outputs_wherever_the_file_lists_them() {
    let (mut wallet, keys) = fixture_wallet();
    let spend: Scalar = (**keys.spend.as_ref().unwrap()).into();
    let signed: Vec<([u8; 32], [u8; 32], proof::Signature)> = wallet
        .outputs
        .iter()
        .map(|held| {
            let held = output(&held.encoded).unwrap();
            let key = held.key().compress().to_bytes();
            let secret = spend + held.key_offset().into();
            let image = proof::key_image(&key, &secret);
            let sig = proof::ring_sign(&image, &image, &[key], &secret, 0).unwrap()[0];
            (key, image, sig)
        })
        .collect();
    assert!(signed.len() > 2);
    // The scan with the spend key found the same key images.
    for ((_, image, _), held) in signed.iter().zip(&wallet.outputs) {
        assert_eq!(held.key_image.as_deref(), Some(hex::encode(image).as_str()));
    }
    // The file skips the first output and lists the rest backwards, with
    // one record whose signature is another output's.
    let mut images: Vec<([u8; 32], proof::Signature)> = signed[1..]
        .iter()
        .rev()
        .map(|(_, image, sig)| (*image, *sig))
        .collect();
    images.push((signed[0].1, signed[1].2));
    let file = proof::SignedKeyImages {
        offset: 1,
        spend: [0; 32],
        view: [0; 32],
        images,
    };
    wallet.imported_key_images.clear();
    let matched = match_key_images(&mut wallet, &file).unwrap();
    assert_eq!(matched as usize, signed.len() - 1);
    for (key, image, _) in &signed[1..] {
        assert_eq!(
            wallet.imported_key_images.get(&hex::encode(key)),
            Some(&hex::encode(image))
        );
    }
    assert!(
        !wallet
            .imported_key_images
            .contains_key(&hex::encode(signed[0].0))
    );
}
