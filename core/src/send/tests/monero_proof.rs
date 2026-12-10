use super::*;
use crate::derivation::monero::{monero_base58_decode, monero_base58_encode};

fn scalar(byte: u8) -> Scalar {
    Scalar::from_bytes_mod_order(keccak256([byte]))
}

fn public(secret: &Scalar) -> [u8; 32] {
    bytes(secret * ED25519_BASEPOINT_TABLE)
}

#[test]
fn base58_reads_back_a_last_partial_block() {
    for length in 0..=40 {
        let data: Vec<u8> = (0..length as u8)
            .map(|i| i.wrapping_mul(37) ^ 0xa5)
            .collect();
        assert_eq!(
            monero_base58_decode(&monero_base58_encode(&data)),
            Some(data)
        );
    }
    // One character is no block's length; "zz" is more than one byte holds.
    assert_eq!(monero_base58_decode("1"), None);
    assert_eq!(monero_base58_decode("zz"), None);
}

#[test]
fn a_schnorr_signature_holds_only_for_its_key_and_message() {
    let secret = scalar(1);
    let prefix = keccak256(b"message");
    let sig = sign(&prefix, &secret);
    assert!(verify(&prefix, &public(&secret), &sig));
    assert!(!verify(&keccak256(b"other"), &public(&secret), &sig));
    assert!(!verify(&prefix, &public(&scalar(2)), &sig));
    let mut zero_c = sig;
    zero_c[..32].fill(0);
    assert!(!verify(&prefix, &public(&secret), &zero_c));
}

#[test]
fn a_tx_proof_shows_the_shared_secret_for_its_points() {
    let (r, view, spend) = (scalar(3), scalar(4), scalar(5));
    let prefix = keccak256(b"proof");
    let a = public(&view);
    // A primary address: R = r·G.
    let points = TxProofPoints {
        r: public(&r),
        a,
        b: None,
        d: bytes(r * point(&a).unwrap()),
    };
    let sig = tx_proof(&prefix, &points, &r).unwrap();
    assert!(check_tx_proof(&prefix, &points, &sig, 2));
    assert!(!check_tx_proof(&prefix, &points, &sig, 1));
    assert!(!check_tx_proof(&keccak256(b"other"), &points, &sig, 2));
    let wrong = TxProofPoints {
        d: bytes(scalar(6) * point(&a).unwrap()),
        ..points
    };
    assert!(!check_tx_proof(&prefix, &wrong, &sig, 2));
    // A subaddress: R = r·B.
    let b = public(&spend);
    let points = TxProofPoints {
        r: bytes(r * point(&b).unwrap()),
        a,
        b: Some(b),
        d: bytes(r * point(&a).unwrap()),
    };
    let sig = tx_proof(&prefix, &points, &r).unwrap();
    assert!(check_tx_proof(&prefix, &points, &sig, 2));
    assert!(!check_tx_proof(
        &prefix,
        &TxProofPoints { b: None, ..points },
        &sig,
        2
    ));
}

#[test]
fn a_ring_signature_holds_only_with_its_key_image_and_ring() {
    let secret = scalar(7);
    let ring = [public(&scalar(8)), public(&secret), public(&scalar(9))];
    let image = key_image(&ring[1], &secret);
    let prefix = keccak256(b"ring");
    let sigs = ring_sign(&prefix, &image, &ring, &secret, 1).unwrap();
    assert!(ring_verify(&prefix, &image, &ring, &sigs));
    assert!(!ring_verify(&keccak256(b"other"), &image, &ring, &sigs));
    let other_image = key_image(&ring[0], &scalar(8));
    assert!(!ring_verify(&prefix, &other_image, &ring, &sigs));
    assert!(!ring_verify(&prefix, &image, &ring[..2], &sigs[..2]));
    // The secret must own the member it signs as.
    assert!(ring_sign(&prefix, &image, &ring, &secret, 0).is_err());
    // A key image signs as a ring of one over itself.
    let one = ring_sign(&image, &image, &ring[1..2], &secret, 0).unwrap();
    assert!(key_image_signed(&ring[1], &image, &one[0]));
    assert!(!key_image_signed(&ring[0], &image, &one[0]));
}

#[test]
fn proofs_read_back_as_written() {
    let payment = PaymentProof {
        kind: PaymentProofKind::In,
        version: 2,
        signatures: vec![([1; 32], [2; 64]), ([3; 32], [4; 64])],
    };
    let text = payment.encode();
    assert!(text.starts_with("InProofV2"));
    let read = PaymentProof::decode(&text).unwrap();
    assert_eq!(
        (read.kind, read.version, read.signatures),
        (payment.kind, payment.version, payment.signatures)
    );
    assert!(PaymentProof::decode("OutProofV3").is_none());
    assert!(PaymentProof::decode(&text[..text.len() - 1]).is_none());

    let reserve = ReserveProof {
        version: 2,
        entries: vec![ReserveEntry {
            txid: [5; 32],
            index: 300,
            shared_secret: [6; 32],
            key_image: [7; 32],
            shared_secret_sig: [8; 64],
            key_image_sig: [9; 64],
        }],
        spend_keys: vec![([10; 32], [11; 64])],
    };
    let text = reserve.encode();
    assert!(text.starts_with("ReserveProofV2"));
    assert_eq!(ReserveProof::decode(&text), Some(reserve));
    assert!(ReserveProof::decode(&text[..text.len() - 2]).is_none());
}

#[test]
fn cryptonight_v0_matches_monero_s_slow_hash_vectors() {
    // monero/tests/hash/tests-slow.txt, variant 0.
    for (input, hash) in [
        (
            "de omnibus dubitandum",
            "2f8e3df40bd11f9ac90c743ca8e32bb391da4fb98612aa3b6cdc639ee00b31f5",
        ),
        (
            "caveat emptor",
            "bbec2cacf69866a8e740380fe7b818fc78f8571221742d729d9d02d7f8989b87",
        ),
    ] {
        assert_eq!(
            hex::encode(cuprate_cryptonight::cryptonight_hash_v0(input.as_bytes())),
            hash
        );
    }
}

/// What monero-wallet-rpc and monero-wallet-cli v0.18.5.5 made on a regtest
/// chain (tests/vectors/generate-monero-proof-vectors.py).
fn official() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/monero-proofs.json")).unwrap()
}

fn text(value: &serde_json::Value) -> &str {
    value.as_str().unwrap()
}

fn mainnet(address: &str) -> MoneroAddress {
    MoneroAddress::from_str(monero_wallet::address::Network::Mainnet, address).unwrap()
}

fn transaction(fixture: &serde_json::Value, txid: &str) -> monero_wallet::transaction::Transaction {
    let raw = hex::decode(text(&fixture["transactions"][txid])).unwrap();
    let tx = monero_wallet::transaction::Transaction::read(&mut raw.as_slice()).unwrap();
    assert_eq!(hex::encode(tx.hash()), txid);
    tx
}

fn base(tx: &monero_wallet::transaction::Transaction) -> Option<&RctBase> {
    match tx {
        monero_wallet::transaction::Transaction::V2 {
            proofs: Some(proofs),
            ..
        } => Some(&proofs.base),
        _ => None,
    }
}

fn id(txid: &str) -> [u8; 32] {
    hex::decode(txid).unwrap().try_into().unwrap()
}

fn key(hex_key: &str) -> [u8; 32] {
    hex::decode(hex_key).unwrap().try_into().unwrap()
}

#[test]
fn the_official_wallet_s_payment_proofs_check_to_what_it_found() {
    let fixture = official();
    let message = text(&fixture["message"]);
    for payment in fixture["payments"].as_array().unwrap() {
        let txid = text(&payment["txid"]);
        let tx = transaction(&fixture, txid);
        let address = mainnet(text(&payment["address"]));
        let proof = PaymentProof::decode(text(&payment["signature"])).unwrap();
        assert_eq!(
            PaymentProof::decode(&proof.encode()).unwrap().encode(),
            text(&payment["signature"])
        );
        let received =
            check_payment_proof(&id(txid), tx.prefix(), base(&tx), &address, message, &proof)
                .unwrap();
        assert_eq!(received, payment["received"].as_u64(), "{payment}");
        // Another message, or another address, and the proof fails.
        let other =
            check_payment_proof(&id(txid), tx.prefix(), base(&tx), &address, "other", &proof);
        assert_eq!(other.unwrap(), None);
        let elsewhere = mainnet(text(&fixture["a"]));
        let other = check_payment_proof(
            &id(txid),
            tx.prefix(),
            base(&tx),
            &elsewhere,
            message,
            &proof,
        );
        assert_eq!(other.unwrap(), None);
    }
}

#[test]
fn proofs_made_with_the_official_wallet_s_keys_check_as_its_own_do() {
    let fixture = official();
    let message = "made here";
    let view = canonical(&key(text(&fixture["b"]["private_view_key"]))).unwrap();
    for payment in fixture["payments"].as_array().unwrap() {
        let txid = text(&payment["txid"]);
        let tx = transaction(&fixture, txid);
        let address = mainnet(text(&payment["address"]));
        let keys = hex::decode(text(&fixture["tx_keys"][txid])).unwrap();
        let r = canonical(&keys[..32]).unwrap();
        let additional: Vec<Zeroizing<Scalar>> = keys[32..]
            .chunks(32)
            .map(|k| Zeroizing::new(canonical(k).unwrap()))
            .collect();
        let made = [
            out_proof(
                &id(txid),
                tx.prefix(),
                base(&tx),
                &address,
                message,
                &r,
                &additional,
            )
            .unwrap(),
            in_proof(&id(txid), tx.prefix(), base(&tx), &address, message, &view).unwrap(),
        ];
        for proof in made {
            let proof = PaymentProof::decode(&proof).unwrap();
            assert_eq!(proof.signatures.len(), 1 + additional.len());
            let received =
                check_payment_proof(&id(txid), tx.prefix(), base(&tx), &address, message, &proof)
                    .unwrap();
            assert_eq!(received, payment["received"].as_u64(), "{payment}");
        }
        // A transaction that paid an address nothing proves nothing to it.
        let elsewhere = mainnet(
            "44AFFq5kSiGBoZ4NMDwYtN18obc8AemS33DBLWs3H7otXft3XjrpDtQGv7SqSsaBYBb98uNbr2VBBEt7f2wfn3RVGQBEP3A",
        );
        assert!(
            out_proof(
                &id(txid),
                tx.prefix(),
                base(&tx),
                &elsewhere,
                message,
                &r,
                &additional
            )
            .is_err()
        );
    }
}

#[test]
fn the_official_wallet_s_spend_proof_checks_over_its_rings() {
    let fixture = official();
    let message = text(&fixture["message"]);
    let spend = &fixture["spend"];
    let txid = id(text(&spend["txid"]));
    let rings: Vec<(Vec<[u8; 32]>, [u8; 32])> = spend["rings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|input| {
            (
                input["ring"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|k| key(text(k)))
                    .collect(),
                key(text(&input["key_image"])),
            )
        })
        .collect();
    let tx = transaction(&fixture, text(&spend["txid"]));
    let images: Vec<[u8; 32]> = super::rings(tx.prefix())
        .into_iter()
        .map(|(_, image)| image)
        .collect();
    assert_eq!(
        images,
        rings.iter().map(|(_, image)| *image).collect::<Vec<_>>()
    );
    let proof = text(&spend["signature"]);
    assert!(check_spend_proof(&txid, message, &rings, proof));
    assert!(!check_spend_proof(&txid, "other", &rings, proof));
    let mut swapped = rings.clone();
    swapped[0].0.swap(0, 1);
    assert!(!check_spend_proof(&txid, message, &swapped, proof));
    assert!(!check_spend_proof(
        &txid,
        message,
        &rings,
        &proof[..proof.len() - 88]
    ));
}

#[test]
fn the_official_wallet_s_reserve_proofs_check_to_what_it_found() {
    let fixture = official();
    let message = text(&fixture["message"]);
    let address = mainnet(text(&fixture["b"]["address"]));
    for reserve in fixture["reserves"].as_array().unwrap() {
        let signature = text(&reserve["signature"]);
        let proof = ReserveProof::decode(signature).unwrap();
        // The archive reads back byte for byte.
        assert_eq!(proof.encode(), signature);
        let transactions: Vec<_> = proof
            .entries
            .iter()
            .map(|entry| transaction(&fixture, &hex::encode(entry.txid)))
            .collect();
        let outputs: Vec<ReservedOutput<'_>> = proof
            .entries
            .iter()
            .zip(&transactions)
            .map(|(entry, tx)| ReservedOutput {
                prefix: tx.prefix(),
                base: base(tx),
                in_pool: false,
                spent: fixture["key_image_spent"][hex::encode(entry.key_image)]
                    .as_bool()
                    .unwrap(),
            })
            .collect();
        let found = check_reserve_proof(&address, message, &proof, &outputs).unwrap();
        assert_eq!(
            found,
            Some((
                reserve["total"].as_u64().unwrap(),
                reserve["spent"].as_u64().unwrap()
            )),
            "{reserve}"
        );
        assert_eq!(
            check_reserve_proof(&address, "other", &proof, &outputs).unwrap(),
            None
        );
        // Not the address the proof's spend keys sign for.
        assert!(check_reserve_entries(&mainnet(text(&fixture["a"])), &proof).is_err());
        let mut twice = proof.clone();
        twice.entries.push(twice.entries[0].clone());
        assert!(check_reserve_entries(&address, &twice).is_err());
    }
}

#[test]
fn the_official_key_image_file_opens_with_the_view_key() {
    let fixture = official();
    let images = &fixture["key_images"];
    let file = hex::decode(text(&images["file"])).unwrap();
    let view = canonical(&key(text(&fixture["b"]["private_view_key"]))).unwrap();
    let read = read_key_images(&file, &view).unwrap();
    let address = mainnet(text(&fixture["b"]["address"]));
    assert_eq!(read.spend, address.spend().compress().to_bytes());
    assert_eq!(read.view, address.view().compress().to_bytes());
    assert_eq!(u64::from(read.offset), images["offset"].as_u64().unwrap());
    let signed = images["signed"].as_array().unwrap();
    assert_eq!(read.images.len(), signed.len());
    for ((image, sig), (official, output)) in read
        .images
        .iter()
        .zip(signed.iter().zip(images["output_keys"].as_array().unwrap()))
    {
        assert_eq!(hex::encode(image), text(&official["key_image"]));
        // Each export signs afresh: the file's signature and wallet-rpc's
        // both hold for the output.
        let rpc: Signature = hex::decode(text(&official["signature"]))
            .unwrap()
            .try_into()
            .unwrap();
        assert!(key_image_signed(&key(text(output)), image, sig));
        assert!(key_image_signed(&key(text(output)), image, &rpc));
    }
    // Another view key, or a changed byte, and the file is refused.
    assert!(read_key_images(&file, &(view + Scalar::ONE)).is_err());
    let mut changed = file.clone();
    let last = changed.len() - 70;
    changed[last] ^= 1;
    assert!(read_key_images(&changed, &view).is_err());
}
