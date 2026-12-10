//! Private-key encodings against each chain's own SDK
//! (`private-key-formats.json`, from tests/vectors/generate-private-key-vectors.cjs).

use super::*;

fn fixtures() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/private-key-formats.json"
    ))
    .unwrap()
}

fn text(value: &serde_json::Value, key: &str) -> String {
    value[key].as_str().unwrap().to_string()
}

fn address(chain: Chain, hex: &str) -> String {
    crate::derivation::dispatch::derive_from_private_key(chain, hex.to_string(), true, false)
        .unwrap()
        .address
        .unwrap()
}

#[test]
fn compressed_wifs_read_as_their_keys_on_their_own_network() {
    for vector in fixtures()["wif"].as_array().unwrap() {
        let chain = Chain::from_str_id(&text(vector, "chain")).unwrap();
        let read = parse_private_key(chain, &text(vector, "compressed")).unwrap();
        assert_eq!(*read, text(vector, "key"), "{chain}");
        assert!(is_valid_private_key(chain, text(vector, "compressed")));
    }
}

/// An uncompressed key owns another address, so it is refused rather than
/// read as the compressed key's wallet.
#[test]
fn an_uncompressed_wif_is_refused() {
    for vector in fixtures()["wif"].as_array().unwrap() {
        let chain = Chain::from_str_id(&text(vector, "chain")).unwrap();
        let refused = parse_private_key(chain, &text(vector, "uncompressed")).unwrap_err();
        assert!(
            refused.to_string().contains("uncompressed"),
            "{chain}: {refused}"
        );
    }
}

#[test]
fn a_wif_for_another_network_is_refused() {
    let fixtures = fixtures();
    let wif = |chain: &str| {
        fixtures["wif"]
            .as_array()
            .unwrap()
            .iter()
            .find(|vector| vector["chain"] == chain)
            .map(|vector| text(vector, "compressed"))
            .unwrap()
    };
    for (key_chain, import_chain) in [
        ("bitcoin", Chain::BitcoinTestnet),
        ("bitcoin-testnet", Chain::Bitcoin),
        ("litecoin", Chain::Bitcoin),
        ("dogecoin", Chain::Litecoin),
        ("dash", Chain::Peercoin),
    ] {
        assert!(
            parse_private_key(import_chain, &wif(key_chain)).is_err(),
            "{key_chain} key on {import_chain}"
        );
    }
    // A WIF on a chain without WIF is no key at all.
    assert!(parse_private_key(Chain::Ethereum, &wif("bitcoin")).is_err());
}

#[test]
fn solana_keypairs_in_base58_and_json_read_as_their_seed() {
    let vector = &fixtures()["solana"];
    for encoded in [text(vector, "base58"), text(vector, "json")] {
        let read = parse_private_key(Chain::Solana, &encoded).unwrap();
        assert_eq!(*read, text(vector, "key"));
        assert_eq!(address(Chain::Solana, &read), text(vector, "address"));
    }
}

#[test]
fn ed25519_chains_read_their_own_secret_encodings() {
    let fixtures = fixtures();
    for (chain, name) in [
        (Chain::Stellar, "stellar"),
        (Chain::Sui, "sui"),
        (Chain::Aptos, "aptos"),
    ] {
        let vector = &fixtures[name];
        let read = parse_private_key(chain, &text(vector, "secret")).unwrap();
        assert_eq!(*read, text(vector, "key"), "{chain}");
        assert_eq!(address(chain, &read), text(vector, "address"), "{chain}");
    }
    let near = &fixtures["near"];
    let read = parse_private_key(Chain::Near, &text(near, "secret")).unwrap();
    assert_eq!(*read, text(near, "key"));
    assert_eq!(address(Chain::Near, &read), text(near, "implicit_account"));
}

#[test]
fn a_keypair_whose_public_half_is_another_keys_is_refused() {
    let refused =
        parse_private_key(Chain::Near, &text(&fixtures(), "near_mismatched")).unwrap_err();
    assert!(refused.to_string().contains("public key"), "{refused}");
}

/// Each encoding belongs to its chain; hex keeps working everywhere it did.
#[test]
fn an_encoding_on_the_wrong_chain_is_refused_and_hex_still_reads() {
    let fixtures = fixtures();
    assert!(parse_private_key(Chain::Solana, &text(&fixtures["stellar"], "secret")).is_err());
    assert!(parse_private_key(Chain::Aptos, &text(&fixtures["sui"], "secret")).is_err());
    assert!(parse_private_key(Chain::Ethereum, &text(&fixtures["near"], "secret")).is_err());
    let hex = format!("0X{}", "AB".repeat(32));
    assert_eq!(
        *parse_private_key(Chain::Ethereum, &hex).unwrap(),
        "ab".repeat(32)
    );
    assert!(parse_private_key(Chain::Cardano, &"ab".repeat(32)).is_err());
    assert!(parse_private_key(Chain::Monero, &"ab".repeat(32)).is_err());
}

/// Every format the setup descriptor offers is one `parse_private_key` reads.
#[test]
fn the_descriptor_lists_only_formats_this_reads() {
    for chain in Chain::all() {
        for format in chain.private_key_formats() {
            assert!(
                matches!(
                    format,
                    WalletSecretFormat::HexSecret32
                        | WalletSecretFormat::CardanoExtendedKey
                        | WalletSecretFormat::Wif
                        | WalletSecretFormat::SolanaKeypair
                        | WalletSecretFormat::StellarSecretSeed
                        | WalletSecretFormat::SuiPrivateKey
                        | WalletSecretFormat::AptosPrivateKey
                        | WalletSecretFormat::NearSecretKey
                        | WalletSecretFormat::TezosSecretKey
                        | WalletSecretFormat::StarknetPrivateKey
                        | WalletSecretFormat::HederaPrivateKey
                        | WalletSecretFormat::MoneroSpendKey
                ),
                "{chain}: {format:?}"
            );
        }
        if chain.wif_version().is_some() {
            assert!(
                chain
                    .private_key_formats()
                    .contains(&WalletSecretFormat::Wif)
            );
        }
    }
}

/// Each chain's export encoding is the one its own SDK writes for the key.
#[test]
fn keys_export_as_their_chains_sdks_write_them() {
    let fixtures = fixtures();
    for vector in fixtures["wif"].as_array().unwrap() {
        let chain = Chain::from_str_id(&text(vector, "chain")).unwrap();
        assert_eq!(export_format(chain), WalletSecretFormat::Wif, "{chain}");
        let written = encode_private_key(chain, WalletSecretFormat::Wif, &text(vector, "key"));
        assert_eq!(*written.unwrap(), text(vector, "compressed"), "{chain}");
    }
    for (chain, format, field) in [
        (Chain::Solana, WalletSecretFormat::SolanaKeypair, "base58"),
        (
            Chain::Stellar,
            WalletSecretFormat::StellarSecretSeed,
            "secret",
        ),
        (Chain::Sui, WalletSecretFormat::SuiPrivateKey, "secret"),
        (Chain::Aptos, WalletSecretFormat::AptosPrivateKey, "secret"),
        (Chain::Near, WalletSecretFormat::NearSecretKey, "secret"),
    ] {
        let vector = &fixtures[chain.str_id()];
        assert_eq!(export_format(chain), format, "{chain}");
        let written = encode_private_key(chain, format, &text(vector, "key")).unwrap();
        assert_eq!(*written, text(vector, field), "{chain}");
    }
}

/// On every chain that takes a key, the exported key reads back as itself
/// and derives the address the key does.
#[test]
fn every_exported_key_reads_back_as_itself() {
    for chain in Chain::all() {
        let format = export_format(chain);
        let key = if format == WalletSecretFormat::CardanoExtendedKey {
            let path = crate::derivation::path::default_path_from_catalog(chain).unwrap();
            crate::derivation::dispatch::derive_for_chain(
                chain,
                crate::derivation::phrase::test_phrase(chain),
                &path,
                None,
                None,
                None,
                crate::derivation::types::Wants::PRIVATE_KEY,
            )
            .unwrap()
            .private_key_hex
            .unwrap()
            .to_string()
        } else if format == WalletSecretFormat::StarknetPrivateKey {
            // A Stark key is below the curve order, about 2^251.
            "04c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f36231".to_string()
        } else if format == WalletSecretFormat::MoneroSpendKey {
            // A spend key is a reduced scalar, below about 2^252.
            "4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362308".to_string()
        } else if format == WalletSecretFormat::HederaPrivateKey {
            // A Hedera key is stored in the DER that names its scheme.
            "302e020100300506032b6570042204204c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318".to_string()
        } else {
            "4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318".to_string()
        };
        let written = encode_private_key(chain, format, &key).unwrap();
        let read = parse_private_key(chain, &written).unwrap();
        assert_eq!(*read, key, "{chain} {format:?}");
        assert_eq!(address(chain, &read), address(chain, &key), "{chain}");
    }
}

/// Taquito's `edsk…` keys, the seed and the 64-byte secret key alike, read
/// as the seed; a key of another scheme or an encrypted one is refused by
/// name (`tezos-vectors.json`, from tests/vectors/generate-tezos-vectors.cjs).
#[test]
fn tezos_edsk_keys_read_as_their_seed() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/tezos-vectors.json")).unwrap();
    for account in fixture["accounts"].as_array().unwrap() {
        let seed = text(account, "private_key");
        for key in [
            text(account, "edsk_seed"),
            text(account, "edsk_secret_key"),
            seed.clone(),
        ] {
            assert_eq!(
                *parse_private_key(Chain::Tezos, &key).unwrap(),
                seed,
                "{key}"
            );
        }
        assert_eq!(address(Chain::Tezos, &seed), text(account, "address"));
        assert_eq!(
            export_format(Chain::Tezos),
            WalletSecretFormat::TezosSecretKey
        );
        let written =
            encode_private_key(Chain::Tezos, WalletSecretFormat::TezosSecretKey, &seed).unwrap();
        assert_eq!(*written, text(account, "edsk_seed"));
    }
    // A tz2 key, a BLS key and an encrypted edsk say what they are.
    for (key, says) in [
        (
            "spsk1SXmzQjxQWFrq4fSQ4qrSKAz4Tw3Z6EBVgsmVNkqufVzWD8RzZ",
            "tz1",
        ),
        (
            "BLsk1hKAHyGqY9qRbgoSVnjiSmDZr4WZmpJLMxeptfFjbPSBTuSxQx",
            "tz1",
        ),
        (
            "edesk1GXwWmGjXiLHBKxGBxwmNvG21vKBh6FBxc4CyJ8adQQE2avP5vBB57ZUZ93Anm7i4k8RmsHaPzVAvpnHkFF",
            "encrypted",
        ),
    ] {
        let refused = parse_private_key(Chain::Tezos, key)
            .unwrap_err()
            .to_string();
        assert!(refused.contains(says), "{key}: {refused}");
    }
    // An edsk is no key on another network.
    let edsk = text(&fixture["accounts"][0], "edsk_seed");
    assert!(parse_private_key(Chain::Solana, &edsk).is_err());
}
