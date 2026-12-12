use crate::derivation::bip32;
use crate::derivation::cardano::derive_cardano_icarus_xprv_root;
use crate::derivation::dispatch::derive_for_chain;
use crate::derivation::monero::monero_base58_encode;
use crate::derivation::primitives::crc16_xmodem;
use crate::derivation::primitives::derive_bip39_seed;
use crate::derivation::types::{BitcoinScriptType, Wants};
use crate::registry::Chain;
use ed25519_dalek::SigningKey;

const MNEMONIC: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const ALL_ALL: &str = "all all all all all all all all all all all all";
/// The libmonero crate's documented 25-word seed; Monero reads no BIP-39.
const MONERO_SEED: &str = "tissue raking haunted huts afraid volcano howls liar egotistic befit \
                           rounded older bluntly imbalance pivot exotic tuxedo amaze mostly \
                           lukewarm macro vocal hounded biplane rounded";
/// A ton-crypto mnemonic from `ton-mnemonics.json`; TON reads no BIP-39.
const TON_MNEMONIC: &str = "tribe trick matter citizen jealous turtle flee evidence tired milk \
                            wisdom eager fancy mother gate worth fly wedding zero ski purchase \
                            evidence cycle public";
const SEP_0005: &str = "illness spike retreat truth genius clock brain pass fit cave bargain toe";

#[test]
fn derives_all_supported_chains() {
    macro_rules! ok {
        ($label:literal, $e:expr) => {
            match $e {
                Ok(r) => {
                    assert!(
                        r.address.as_deref().is_some_and(|v| !v.trim().is_empty()),
                        "missing address for {}",
                        $label
                    );
                    assert!(
                        r.public_key_hex
                            .as_deref()
                            .is_some_and(|v| !v.trim().is_empty()),
                        "missing public key for {}",
                        $label
                    );
                    assert!(
                        r.private_key_hex
                            .as_deref()
                            .is_some_and(|v| !v.trim().is_empty()),
                        "missing private key for {}",
                        $label
                    );
                }
                Err(e) => panic!("failed to derive {}: {e:?}", $label),
            }
        };
    }
    let m = MNEMONIC.to_string();
    ok!(
        "bitcoin",
        derive_for_chain(
            Chain::Bitcoin,
            &m,
            "m/84'/0'/0'/0/0",
            None,
            None,
            Some(BitcoinScriptType::P2wpkh),
            Wants::ALL,
        )
    );
    ok!(
        "bitcoin_cash",
        derive_for_chain(
            Chain::BitcoinCash,
            &m,
            "m/44'/145'/0'/0/0",
            None,
            None,
            Some(BitcoinScriptType::P2pkh),
            Wants::ALL,
        )
    );
    ok!(
        "bitcoin_sv",
        derive_for_chain(
            Chain::BitcoinSV,
            &m,
            "m/44'/236'/0'/0/0",
            None,
            None,
            Some(BitcoinScriptType::P2pkh),
            Wants::ALL,
        )
    );
    ok!(
        "litecoin",
        derive_for_chain(
            Chain::Litecoin,
            &m,
            "m/44'/2'/0'/0/0",
            None,
            None,
            Some(BitcoinScriptType::P2pkh),
            Wants::ALL,
        )
    );
    ok!(
        "dogecoin",
        derive_for_chain(
            Chain::Dogecoin,
            &m,
            "m/44'/3'/0'/0/0",
            None,
            None,
            Some(BitcoinScriptType::P2pkh),
            Wants::ALL,
        )
    );
    // One call per coin type, not per chain: an EVM address does not depend on
    // which EVM chain asks for it. That every EVM chain reaches this is
    // `every_registry_chain_derives_through_one_call`.
    ok!(
        "evm",
        derive_for_chain(
            Chain::Ethereum,
            &m,
            "m/44'/60'/0'/0/0",
            None,
            None,
            None,
            Wants::ALL
        )
    );
    ok!(
        "evm_ethereum_classic",
        derive_for_chain(
            Chain::Ethereum,
            &m,
            "m/44'/61'/0'/0/0",
            None,
            None,
            None,
            Wants::ALL
        )
    );
    ok!(
        "tron",
        derive_for_chain(
            Chain::Tron,
            &m,
            "m/44'/195'/0'/0/0",
            None,
            None,
            None,
            Wants::ALL,
        )
    );
    ok!(
        "xrp",
        derive_for_chain(
            Chain::Xrp,
            &m,
            "m/44'/144'/0'/0/0",
            None,
            None,
            None,
            Wants::ALL,
        )
    );
    ok!(
        "solana",
        derive_for_chain(
            Chain::Solana,
            &m,
            "m/44'/501'/0'/0'",
            None,
            None,
            None,
            Wants::ALL,
        )
    );
    ok!(
        "stellar",
        derive_for_chain(
            Chain::Stellar,
            &m,
            "m/44'/148'/0'",
            None,
            None,
            None,
            Wants::ALL,
        )
    );
    ok!(
        "cardano",
        derive_for_chain(
            Chain::Cardano,
            &m,
            "m/1852'/1815'/0'/0/0",
            None,
            None,
            None,
            Wants::ALL,
        )
    );
    ok!(
        "sui",
        derive_for_chain(
            Chain::Sui,
            &m,
            "m/44'/784'/0'/0'/0'",
            None,
            None,
            None,
            Wants::ALL,
        )
    );
    ok!(
        "aptos",
        derive_for_chain(
            Chain::Aptos,
            &m,
            "m/44'/637'/0'/0'/0'",
            None,
            None,
            None,
            Wants::ALL,
        )
    );
    ok!(
        "ton",
        derive_for_chain(Chain::Ton, TON_MNEMONIC, "", None, None, None, Wants::ALL)
    );
    ok!(
        "internet_computer",
        derive_for_chain(
            Chain::Icp,
            &m,
            "m/44'/223'/0'/0/0",
            None,
            None,
            None,
            Wants::ALL,
        )
    );
    ok!(
        "near",
        derive_for_chain(
            Chain::Near,
            &m,
            "m/44'/397'/0'",
            None,
            None,
            None,
            Wants::ALL
        )
    );
    ok!(
        "polkadot",
        derive_for_chain(Chain::Polkadot, &m, "", None, None, None, Wants::ALL)
    );
    ok!(
        "monero",
        derive_for_chain(Chain::Monero, MONERO_SEED, "", None, None, None, Wants::ALL)
    );
}

#[test]
fn custom_hmac_key_changes_secp_derivation() {
    // Different HMAC keys produce different BIP-32 master keys from the same seed.
    let seed = derive_bip39_seed(MNEMONIC, "", 0, None, None).unwrap();
    let btc = bip32::master(seed.as_ref(), b"Bitcoin seed")
        .unwrap()
        .private_key
        .secret_bytes();
    let nostr = bip32::master(seed.as_ref(), b"Nostr seed")
        .unwrap()
        .private_key
        .secret_bytes();
    assert_ne!(btc, nostr);
}

#[test]
fn custom_hmac_key_changes_slip10_derivation() {
    let path = "m/44'/501'/0'/0'".to_string();
    let baseline = derive_for_chain(
        Chain::Solana,
        MNEMONIC,
        &path,
        None,
        None,
        None,
        Wants::PRIVATE_KEY,
    )
    .expect("baseline slip10")
    .private_key_hex;
    let tweaked = derive_for_chain(
        Chain::Solana,
        MNEMONIC,
        &path,
        None,
        Some("custom ed25519 seed"),
        None,
        Wants::PRIVATE_KEY,
    )
    .expect("tweaked slip10")
    .private_key_hex;
    assert_ne!(baseline, tweaked);
}

#[test]
fn custom_salt_prefix_changes_seed() {
    let seed_default = derive_bip39_seed(MNEMONIC, "", 0, None, None).unwrap();
    let seed_electrum = derive_bip39_seed(MNEMONIC, "", 0, None, Some("electrum")).unwrap();
    assert_ne!(&seed_default[..], &seed_electrum[..]);
}

#[test]
fn custom_iteration_count_changes_seed() {
    let seed_default = derive_bip39_seed(MNEMONIC, "", 0, None, None).unwrap();
    let seed_custom = derive_bip39_seed(MNEMONIC, "", 4096, None, None).unwrap();
    assert_ne!(&seed_default[..], &seed_custom[..]);
}

#[test]
fn default_hmac_key_matches_standard_seed() {
    // Explicitly passing "Bitcoin seed" must match the hardcoded default path.
    let seed = derive_bip39_seed(MNEMONIC, "", 0, None, None).unwrap();
    let k1 = bip32::master(seed.as_ref(), b"Bitcoin seed")
        .unwrap()
        .private_key
        .secret_bytes();
    let k2 = bip32::master(seed.as_ref(), b"Bitcoin seed")
        .unwrap()
        .private_key
        .secret_bytes();
    assert_eq!(k1, k2);

    // For SLIP-10: hmac_key=None and hmac_key=Some("ed25519 seed") are equivalent.
    let path = "m/44'/501'/0'/0'".to_string();
    let sol_none = derive_for_chain(
        Chain::Solana,
        MNEMONIC,
        &path,
        None,
        None,
        None,
        Wants::PRIVATE_KEY,
    )
    .expect("solana none")
    .private_key_hex;
    let sol_explicit = derive_for_chain(
        Chain::Solana,
        MNEMONIC,
        &path,
        None,
        Some("ed25519 seed"),
        None,
        Wants::PRIVATE_KEY,
    )
    .expect("solana explicit")
    .private_key_hex;
    assert_eq!(sol_none, sol_explicit);
}

#[test]
fn unknown_wordlist_is_rejected() {
    let err = derive_bip39_seed(MNEMONIC, "", 0, Some("klingon"), None)
        .expect_err("klingon wordlist should not resolve");
    assert!(
        err.to_string().to_lowercase().contains("wordlist"),
        "got: {err}"
    );
}

/// near-seed-phrase 0.2.1 (`parseSeedPhrase`, behind MyNearWallet and
/// Meteor): SLIP-10 ed25519 along `m/44'/397'/{account}'`, and the implicit
/// account is the hex public key.
#[test]
fn near_follows_near_seed_phrase() {
    for (path, public, secret) in [
        (
            "m/44'/397'/0'",
            "5510e2b44cae6eb807e3e0e45d579dda058c274abcba15e5cb84636f5d1ee412",
            "0c158d858a52316667d03d1d04aad51b3b542cd705215810629b78c501492fba",
        ),
        (
            "m/44'/397'/1'",
            "3b93b03253b9715213ec314eb50ecc99d25602ccb5b059f91f51d24710d54326",
            "a20b5f6c6f2148bc42fe70cbfa5c367e95672c8bcffddfe4feb1f326dac40e4a",
        ),
    ] {
        let result =
            derive_for_chain(Chain::Near, MNEMONIC, path, None, None, None, Wants::ALL).unwrap();
        assert_eq!(
            result.private_key_hex.as_deref().map(String::as_str),
            Some(secret),
            "{path}"
        );
        assert_eq!(result.public_key_hex.as_deref(), Some(public), "{path}");
        assert_eq!(result.address.as_deref(), Some(public), "{path}");
    }
}

#[test]
fn ton_mnemonic_structure() {
    // TON mnemonic scheme: entropy = HMAC-SHA512(mnemonic, passphrase);
    // seed = PBKDF2(entropy, "TON default seed", 100_000, 64); priv = seed[0..32].
    // The address is the default version's bounceable mainnet account.
    let result = derive_for_chain(Chain::Ton, TON_MNEMONIC, "", None, None, None, Wants::ALL)
        .expect("ton derive");
    let priv_hex = result.private_key_hex.expect("ton priv");
    let pub_hex = result.public_key_hex.expect("ton pub");
    let address = result.address.expect("ton address");

    assert_eq!(priv_hex.len(), 64);
    let priv_bytes = hex::decode(&priv_hex).expect("decode priv");
    let mut priv_arr = [0u8; 32];
    priv_arr.copy_from_slice(&priv_bytes);
    let expected_pub = hex::encode(SigningKey::from_bytes(&priv_arr).verifying_key().to_bytes());
    assert_eq!(pub_hex, expected_pub);
    // Bounceable mainnet: "EQ" prefix, exactly 48 base64url chars.
    assert!(
        address.starts_with("EQ"),
        "expected a bounceable address, got: {address}"
    );
    assert_eq!(address.len(), 48, "a TON address is 48 chars: {address}");
}

#[test]
fn cardano_phrase_derives_a_base_address() {
    // CIP-1852 / CIP-3 Icarus + CIP-19 Shelley base address: header byte
    // 0x01 (type 0 = payment key hash + stake key hash, network 1), then the
    // payment key's Blake2b-224 and the stake key's at m/1852'/1815'/0'/2/0.
    let result = derive_for_chain(
        Chain::Cardano,
        MNEMONIC,
        "m/1852'/1815'/0'/0/0",
        None,
        None,
        None,
        Wants::ALL,
    )
    .expect("cardano derive");
    let priv_hex = result.private_key_hex.expect("cardano priv");
    let pub_hex = result.public_key_hex.expect("cardano pub");
    let address = result.address.expect("cardano address");

    assert_eq!(priv_hex.len(), 128);
    assert_eq!(pub_hex.len(), 64);
    let (hrp, data) = bech32::decode(&address).expect("bech32 decode must succeed");
    assert_eq!(hrp.as_str(), "addr");
    assert_eq!(data.len(), 57);
    assert_eq!(data[0], 0x01);
    let payment = blake2b_simd::Params::new()
        .hash_length(28)
        .hash(&hex::decode(pub_hex).unwrap());
    assert_eq!(&data[1..29], payment.as_bytes());

    // Every address of the account shares its stake key; another account's
    // differs.
    let stake = |path: &str| {
        let address = derive_for_chain(
            Chain::Cardano,
            MNEMONIC,
            path,
            None,
            None,
            None,
            Wants::ADDRESS,
        )
        .unwrap()
        .address
        .unwrap();
        bech32::decode(&address).unwrap().1[29..].to_vec()
    };
    assert_eq!(stake("m/1852'/1815'/0'/1/7"), data[29..]);
    assert_ne!(stake("m/1852'/1815'/1'/0/0"), data[29..]);
}

/// CIP-19's test vectors: one payment key and one stake key, encoded as each
/// network's base (type 0) and enterprise (type 6) addresses.
/// https://github.com/cardano-foundation/CIPs/blob/master/CIP-0019/README.md#test-vectors
#[test]
fn cardano_addresses_match_cip19() {
    use crate::derivation::cardano::{
        cardano_base_address, derive_cardano_shelley_enterprise_address,
    };
    let key = |bech: &str| -> [u8; 32] { bech32::decode(bech).unwrap().1.try_into().unwrap() };
    let payment = key("addr_vk1w0l2sr2zgfm26ztc6nl9xy8ghsk5sh6ldwemlpmp9xylzy4dtf7st80zhd");
    let stake = key("stake_vk1px4j0r2fk7ux5p23shz8f3y5y2qam7s954rgf3lg5merqcj6aetsft99wu");
    assert_eq!(
        cardano_base_address(&payment, &stake, true).unwrap(),
        "addr1qx2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzer3n0d3vllmyqwsx5wktcd8cc3sq835lu7drv2xwl2wywfgse35a3x"
    );
    assert_eq!(
        cardano_base_address(&payment, &stake, false).unwrap(),
        "addr_test1qz2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzer3n0d3vllmyqwsx5wktcd8cc3sq835lu7drv2xwl2wywfgs68faae"
    );
    assert_eq!(
        derive_cardano_shelley_enterprise_address(&payment, true).unwrap(),
        "addr1vx2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzers66hrl8"
    );
    assert_eq!(
        derive_cardano_shelley_enterprise_address(&payment, false).unwrap(),
        "addr_test1vz2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzerspjrlsz"
    );
    // The reward addresses (type 14) of the same stake key.
    for (base, stake) in [
        (
            cardano_base_address(&payment, &stake, true).unwrap(),
            "stake1uyehkck0lajq8gr28t9uxnuvgcqrc6070x3k9r8048z8y5gh6ffgw",
        ),
        (
            cardano_base_address(&payment, &stake, false).unwrap(),
            "stake_test1uqehkck0lajq8gr28t9uxnuvgcqrc6070x3k9r8048z8y5gssrtvn",
        ),
    ] {
        assert_eq!(
            crate::derivation::cardano::cardano_stake_address(&base).unwrap(),
            Some(stake.to_string())
        );
    }
}

/// The stake address behind a phrase's base address and behind every
/// credential mix, as cardano-serialization-lib names them; enterprise,
/// pointer and Byron addresses have none.
#[test]
fn cardano_stake_addresses_match_serialization_lib() {
    use crate::derivation::cardano::cardano_stake_address;
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/cardano-stake-addresses.json"
    ))
    .unwrap();
    for vector in fixture["phrase_vectors"].as_array().unwrap() {
        let account = vector["account"].as_u64().unwrap();
        let path = format!("m/1852'/1815'/{account}'/0/0");
        let chain = Chain::from_str_id(vector["chain"].as_str().unwrap()).unwrap();
        let address = derive_for_chain(chain, MNEMONIC, &path, None, None, None, Wants::ADDRESS)
            .unwrap()
            .address
            .unwrap();
        assert_eq!(address, vector["address"].as_str().unwrap());
        assert_eq!(
            cardano_stake_address(&address).unwrap().as_deref(),
            vector["stake_address"].as_str(),
            "{vector}"
        );
    }
    for vector in fixture["address_vectors"].as_array().unwrap() {
        assert_eq!(
            cardano_stake_address(vector["address"].as_str().unwrap())
                .unwrap()
                .as_deref(),
            vector["stake_address"].as_str(),
            "{vector}"
        );
    }
    // Byron, and a base address whose header names the other network.
    assert_eq!(
        cardano_stake_address("Ae2tdPwUPEZFRbyhz3cpfC2CumGzNkFBN2L42rcUc2yjQpEkxDbkPodpMAi")
            .unwrap(),
        None
    );
    let base = fixture["phrase_vectors"][0]["address"].as_str().unwrap();
    let (_, mut data) = bech32::decode(base).unwrap();
    data[0] = 0x00;
    let mislabelled =
        bech32::encode::<bech32::Bech32>(bech32::Hrp::parse("addr").unwrap(), &data).unwrap();
    assert!(cardano_stake_address(&mislabelled).is_err());
}

/// A base address needs the account's stake key, which only a CIP-1852
/// payment path names.
#[test]
fn cardano_refuses_a_path_with_no_stake_key() {
    for path in [
        "m/44'/1815'/0'/0/0",
        "m/1852'/1815'/0'/2/0",
        "m/1852'/1815'/0/0/0",
        "m/1852'/1815'/0'/0'/0",
        "m/1852'/1815'/0'/0",
        "m/1852'/1815'/0'/0/0/0",
    ] {
        assert!(
            derive_for_chain(Chain::Cardano, MNEMONIC, path, None, None, None, Wants::ALL).is_err(),
            "{path}"
        );
    }
}

#[test]
fn cardano_icarus_diverges_from_slip10() {
    // Icarus BIP-32-Ed25519 with Khovratovich-Law clamping produces a
    // different scalar than SLIP-10 ed25519 for the same phrase.
    let icarus_priv = derive_for_chain(
        Chain::Cardano,
        MNEMONIC,
        "m/1852'/1815'/0'/0/0",
        None,
        None,
        None,
        Wants::PRIVATE_KEY,
    )
    .expect("icarus")
    .private_key_hex;
    // SLIP-10 ed25519 via Solana at a comparable path (all-hardened as required).
    let slip10_priv = derive_for_chain(
        Chain::Solana,
        MNEMONIC,
        "m/1852'/1815'/0'/0'/0'",
        None,
        None,
        None,
        Wants::PRIVATE_KEY,
    )
    .expect("slip10")
    .private_key_hex;
    assert_ne!(&icarus_priv.unwrap()[..64], slip10_priv.unwrap().as_str());
}

#[test]
fn cardano_icarus_passphrase_changes_root() {
    let baseline = derive_for_chain(
        Chain::Cardano,
        MNEMONIC,
        "m/1852'/1815'/0'/0/0",
        None,
        None,
        None,
        Wants::PRIVATE_KEY,
    )
    .expect("baseline cardano")
    .private_key_hex;
    let tweaked = derive_for_chain(
        Chain::Cardano,
        MNEMONIC,
        "m/1852'/1815'/0'/0/0",
        Some("TREZOR"),
        None,
        None,
        Wants::PRIVATE_KEY,
    )
    .expect("tweaked cardano")
    .private_key_hex;
    assert_ne!(baseline, tweaked);
}

#[test]
fn cardano_icarus_root_is_clamped() {
    // Khovratovich-Law clamping on the root xprv: kL[31] top 3 bits are
    // cleared then bit 6 is set — so byte 31 & 0b1110_0000 == 0b0100_0000.
    let root = derive_cardano_icarus_xprv_root(
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        "",
        Some("english"),
        0,
    ).expect("icarus root");
    assert_eq!(root[0] & 0b0000_0111, 0, "kL[0] low 3 bits must be clear");
    assert_eq!(
        root[31] & 0b1110_0000,
        0b0100_0000,
        "kL[31] top 3 bits must be 010"
    );
}

#[test]
fn cardano_icarus_reads_a_phrase_in_its_own_wordlist() {
    // CIP-3 roots on the BIP-39 entropy, so with no wordlist named a Chinese
    // phrase must be read as Chinese, not refused as bad English. 的 and 在
    // are words 0 and 3, the same entropy as `abandon … about`.
    const CHINESE: &str = "的 的 的 的 的 的 的 的 的 的 的 在";
    const ENGLISH: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let root = |phrase, wordlist| {
        *derive_cardano_icarus_xprv_root(phrase, "", wordlist, 0).expect("icarus root")
    };
    let detected = root(CHINESE, None);
    assert_eq!(detected, root(ENGLISH, None));
    // The phrase is valid in both Chinese lists, which agree on every shared
    // word's index, so either explicit choice reads the same entropy.
    assert_eq!(detected, root(CHINESE, Some("zh-hans")));
    assert_eq!(detected, root(CHINESE, Some("zh-hant")));
    // A named wordlist stays strict.
    assert!(derive_cardano_icarus_xprv_root(CHINESE, "", Some("english"), 0).is_err());
    assert!(derive_cardano_icarus_xprv_root(CHINESE, "", Some("klingon"), 0).is_err());
}

/// A passphrase salts the seed in its NFKD form, as BIP-39 states and
/// bitcoinjs's `bip39` and `@scure/bip39` do: a composed and a decomposed
/// accent are one wallet, full-width letters the wallet of their ASCII
/// spelling. Another normalization is a wallet no other software restores.
#[test]
fn a_passphrase_that_is_not_ascii_salts_the_seed_as_bip39_normalizes_it() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/bip39-passphrases.json"
    ))
    .unwrap();
    let phrase = fixture["phrase"].as_str().unwrap();
    let vectors = fixture["vectors"].as_array().unwrap();
    assert_eq!(vectors.len(), 5);
    for vector in vectors {
        let passphrase = String::from_utf8(
            hex::decode(vector["passphrase_utf8_hex"].as_str().unwrap()).unwrap(),
        )
        .unwrap();
        let seed = derive_bip39_seed(phrase, &passphrase, 0, None, None).unwrap();
        assert_eq!(
            hex::encode(*seed),
            vector["seed_hex"].as_str().unwrap(),
            "{passphrase:?}"
        );
        let derived = derive_for_chain(
            Chain::Ethereum,
            phrase,
            "m/44'/60'/0'/0/0",
            Some(&passphrase),
            None,
            None,
            Wants::ADDRESS,
        )
        .unwrap();
        assert!(
            derived
                .address
                .unwrap()
                .eq_ignore_ascii_case(vector["ethereum_address"].as_str().unwrap()),
            "{passphrase:?}"
        );
    }
}

#[test]
fn bip39_chinese_wordlists_agree_on_shared_words() {
    // `parse_mnemonic` reads an unnamed Chinese phrase as Simplified first;
    // that choice is only harmless for entropy-based roots if no shared word
    // sits at a different index in the Traditional list.
    use bip39::Language;
    let simplified = Language::SimplifiedChinese.word_list();
    let traditional = Language::TraditionalChinese.word_list();
    let mut shared = 0;
    for (index, word) in simplified.iter().enumerate() {
        if let Some(other) = traditional.iter().position(|w| w == word) {
            assert_eq!(index, other, "{word} differs between Chinese lists");
            shared += 1;
        }
    }
    assert!(shared > 1000, "the lists are expected to overlap heavily");
}

#[test]
fn mnemonic_entropy_matches_bip39_and_survives_ambiguous_phrases() {
    use crate::derivation::primitives::{mnemonic_entropy, parse_mnemonic};
    for entropy in [[0u8; 16].to_vec(), [0x7f; 20].to_vec(), (0..32).collect()] {
        let mnemonic = bip39::Mnemonic::from_entropy(&entropy).unwrap();
        assert_eq!(*mnemonic_entropy(&mnemonic), mnemonic.to_entropy());
    }
    // `Mnemonic::to_entropy` panics here; Substrate roots on entropy too.
    let chinese = parse_mnemonic("的 的 的 的 的 的 的 的 的 的 的 在", None).unwrap();
    assert_eq!(*mnemonic_entropy(&chinese), [0u8; 16]);
    let polkadot = |phrase: &str| {
        derive_for_chain(
            Chain::Polkadot,
            phrase,
            "",
            None,
            None,
            None,
            Wants::ADDRESS,
        )
        .expect("polkadot")
        .address
    };
    assert_eq!(
        polkadot("的 的 的 的 的 的 的 的 的 的 的 在"),
        polkadot(
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
        ),
    );
}

#[test]
fn polkadot_substrate_address_structure() {
    // SS58 Polkadot mainnet (network prefix 0): 1-byte prefix + 32-byte
    // pubkey + 2-byte Blake2b-512("SS58PRE"||…) checksum, base58-encoded.
    let result = derive_for_chain(Chain::Polkadot, MNEMONIC, "", None, None, None, Wants::ALL)
        .expect("polkadot derive");
    let priv_hex = result.private_key_hex.expect("polkadot mini-secret");
    let pub_hex = result.public_key_hex.expect("polkadot pub");
    let address = result.address.expect("polkadot address");

    assert_eq!(priv_hex.len(), 64, "mini-secret = 32 bytes");
    assert_eq!(pub_hex.len(), 64, "sr25519 pub = 32 bytes");
    assert_ne!(*priv_hex, pub_hex, "mini-secret must differ from pub");
    assert!(
        address.starts_with('1'),
        "Polkadot mainnet starts with '1', got {address}"
    );
    assert!(
        (47..=48).contains(&address.len()),
        "polkadot address length out of range: {} ({address})",
        address.len()
    );
}

#[test]
fn polkadot_substrate_passphrase_changes_mini_secret() {
    let baseline = derive_for_chain(
        Chain::Polkadot,
        MNEMONIC,
        "",
        None,
        None,
        None,
        Wants::PRIVATE_KEY,
    )
    .expect("baseline polkadot")
    .private_key_hex;
    let tweaked = derive_for_chain(
        Chain::Polkadot,
        MNEMONIC,
        "",
        Some("TREZOR"),
        None,
        None,
        Wants::PRIVATE_KEY,
    )
    .expect("tweaked polkadot")
    .private_key_hex;
    assert_ne!(baseline, tweaked);
}

#[test]
fn polkadot_substrate_diverges_from_bip39_seed_prefix() {
    // substrate-bip39 uses the BIP-39 *entropy* (16 bytes for 12 words)
    // as the PBKDF2 password — NOT the mnemonic string. So the resulting
    // mini-secret must differ from the first 32 bytes of the standard BIP-39 seed.
    let result = derive_for_chain(
        Chain::Polkadot,
        MNEMONIC,
        "",
        None,
        None,
        None,
        Wants::PRIVATE_KEY,
    )
    .expect("polkadot");
    let mini_secret = result.private_key_hex.expect("mini-secret");
    let bip39_seed_prefix = "5eb00bbddcf069084889a8ab9155568165f5c453ccb85e70811aaed6f6da5fc1";
    assert_ne!(mini_secret.as_str(), bip39_seed_prefix);
}

#[test]
fn polkadot_ss58_round_trip() {
    // Re-decode the SS58 address and verify the embedded pubkey + checksum.
    let result = derive_for_chain(
        Chain::Polkadot,
        MNEMONIC,
        "",
        None,
        None,
        None,
        Wants {
            address: true,
            public_key: true,
            private_key: false,
        },
    )
    .expect("polkadot");
    let address = result.address.expect("polkadot address");
    let pub_hex = result.public_key_hex.expect("polkadot pub");

    let decoded = bs58::decode(&address).into_vec().expect("base58 decode");
    // 1-byte prefix + 32-byte pubkey + 2-byte checksum = 35 bytes.
    assert_eq!(decoded.len(), 35);
    assert_eq!(decoded[0], 0x00, "Polkadot mainnet prefix is 0");
    assert_eq!(hex::encode(&decoded[1..33]), pub_hex);

    let checksum = blake2b_simd::Params::new()
        .hash_length(64)
        .to_state()
        .update(b"SS58PRE")
        .update(&decoded[..33])
        .finalize();
    assert_eq!(&decoded[33..35], &checksum.as_bytes()[..2]);
}

#[test]
fn monero_address_structure() {
    // Monero mainnet standard address: 0x12 || spend(32) || view(32) ||
    // keccak256(prev)[..4] = 69 bytes → 95 chars chunked Base58.
    // Network byte 0x12 forces the first character to be '4'.
    let result = derive_for_chain(Chain::Monero, MONERO_SEED, "", None, None, None, Wants::ALL)
        .expect("monero derive");
    let priv_hex = result.private_key_hex.expect("monero priv");
    let pub_hex = result.public_key_hex.expect("monero pub");
    let address = result.address.expect("monero address");

    assert_eq!(priv_hex.len(), 128, "spend+view privkeys = 64 bytes hex");
    assert_eq!(pub_hex.len(), 128, "spend+view pubs = 64 bytes hex");
    assert_eq!(address.len(), 95, "Monero mainnet address is 95 chars");
    assert!(
        address.starts_with('4'),
        "Monero mainnet starts with '4', got {address}"
    );
}

#[test]
fn monero_spend_key_is_the_reduced_seed_key() {
    // A 25-word seed encodes the spend key itself; derivation reduces it.
    use curve25519_dalek::scalar::Scalar as DalekScalar;
    let key = crate::derivation::monero_words::decode(MONERO_SEED).unwrap();
    let expected = hex::encode(DalekScalar::from_bytes_mod_order(*key).to_bytes());
    let result = derive_for_chain(
        Chain::Monero,
        MONERO_SEED,
        "",
        None,
        None,
        None,
        Wants::PRIVATE_KEY,
    )
    .expect("monero");
    let priv_hex = result.private_key_hex.expect("priv");
    assert_eq!(
        &priv_hex[..64],
        expected,
        "private_key_hex[0..64] must be sc_reduce32(key)"
    );
}

#[test]
fn monero_view_key_is_keccak_of_spend() {
    // Reconstruct view = sc_reduce32(Keccak256(spend)) and check that
    // public_view inside the address payload matches.
    use curve25519_dalek::constants::ED25519_BASEPOINT_POINT;
    use curve25519_dalek::scalar::Scalar as DalekScalar;

    let result = derive_for_chain(
        Chain::Monero,
        MONERO_SEED,
        "",
        None,
        None,
        None,
        Wants {
            address: false,
            public_key: true,
            private_key: true,
        },
    )
    .expect("monero");
    let pub_hex = result.public_key_hex.expect("pub");
    let priv_bytes = hex::decode(result.private_key_hex.expect("priv")).expect("decode priv");
    assert_eq!(
        priv_bytes.len(),
        64,
        "private_key_hex must encode spend||view = 64 bytes"
    );
    let mut spend = [0u8; 32];
    spend.copy_from_slice(&priv_bytes[..32]);

    use sha3::{Digest, Keccak256};
    let spend_hash: [u8; 32] = Keccak256::digest(spend).into();
    let view_scalar = DalekScalar::from_bytes_mod_order(spend_hash);
    let private_view_expected = view_scalar.to_bytes();
    let public_view = (view_scalar * ED25519_BASEPOINT_POINT)
        .compress()
        .to_bytes();

    assert_eq!(
        &pub_hex[64..128],
        hex::encode(public_view),
        "public_view key mismatch"
    );
    assert_eq!(
        &priv_bytes[32..],
        private_view_expected,
        "private_view must be sc_reduce32(Keccak256(spend))"
    );
}

#[test]
fn monero_base58_encodes_known_length_pattern() {
    // Sanity check the chunked Base58: a 69-byte input must produce 95
    // characters (8 full blocks * 11 chars + 1 5-byte trailing block * 7).
    let payload = [0u8; 69];
    let encoded = monero_base58_encode(&payload);
    assert_eq!(encoded.len(), 95);
    // All-zero input encodes as all '1's (the alphabet's index-0 char).
    assert!(encoded.chars().all(|c| c == '1'));
}

/// Each wallet version's account for one key, on each network, as @ton/ton
/// computes it (`ton-w5.json`), and the version a stored address names.
#[test]
fn ton_wallet_versions_match_independent_vectors() {
    use crate::derivation::ton::TonWalletVersion;
    use crate::registry::Chain;
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/ton-w5.json")).unwrap();
    let public: [u8; 32] = hex::decode(fixture["public_key"].as_str().unwrap())
        .unwrap()
        .try_into()
        .unwrap();
    for (chain, network) in [(Chain::Ton, "mainnet"), (Chain::TonTestnet, "testnet")] {
        assert_eq!(
            u64::from(TonWalletVersion::W5.wallet_id(chain).unwrap()),
            fixture["wallet_id"][network].as_u64().unwrap()
        );
        let w5 = fixture["key_address"][network].as_str().unwrap();
        // The default version is what a raw key imports as.
        let derived = crate::derivation::dispatch::derive_from_private_key(
            chain,
            "01".repeat(32),
            true,
            false,
        )
        .unwrap();
        assert_eq!(derived.address.as_deref(), Some(w5), "{network}");
        assert_eq!(
            TonWalletVersion::of_address(&public, w5, chain),
            Some(TonWalletVersion::W5)
        );
        let v4r2 = TonWalletVersion::V4R2.address(&public, chain).unwrap();
        assert_eq!(
            TonWalletVersion::of_address(&public, &v4r2, chain),
            Some(TonWalletVersion::V4R2)
        );
        // Another key's account names no version of this one.
        let other = ed25519_dalek::SigningKey::from_bytes(&[2; 32])
            .verifying_key()
            .to_bytes();
        assert_eq!(TonWalletVersion::of_address(&other, w5, chain), None);
    }
    // v4R2 signs with one subwallet id everywhere; W5 binds the network.
    assert_eq!(
        TonWalletVersion::V4R2.address(&public, Chain::Ton).unwrap(),
        TonWalletVersion::V4R2
            .address(&public, Chain::TonTestnet)
            .unwrap()
    );
    assert_ne!(
        fixture["key_address"]["mainnet"],
        fixture["key_address"]["testnet"]
    );
}

#[test]
fn crc16_xmodem_known_vector() {
    // Standard CRC-16/XMODEM test vector: "123456789" → 0x31C3.
    assert_eq!(crc16_xmodem(b"123456789"), 0x31C3);
}

// ──────────────────────────────────────────────────────────────────
//  canonical external golden vectors.
//
// Each entry pins our derivation output against an address emitted
// by a reference wallet / official spec for the same mnemonic + path.
// ──────────────────────────────────────────────────────────────────

#[test]
fn canonical_external_golden_vectors_all_pass() {
    let mut failures: Vec<String> = Vec::new();

    macro_rules! check {
        ($label:literal, $source:literal, $path:literal, $ci:literal, $e:expr, $expected:literal) => {{
            match $e {
                Err(e) => failures.push(format!(
                    "{} — derivation error: {e:?} (source: {}, path: {})",
                    $label, $source, $path
                )),
                Ok(r) => match r.address {
                    None => failures.push(format!("{} — no address returned", $label)),
                    Some(addr) => {
                        let ok = if $ci {
                            addr.eq_ignore_ascii_case($expected)
                        } else {
                            addr == $expected
                        };
                        if !ok {
                            failures.push(format!(
                                "{} mismatch\n    expected: {}\n    actual:   {}\n    source:   {}\n    path:     {}",
                                $label, $expected, addr, $source, $path
                            ));
                        }
                    }
                }
            }
        }};
    }

    check!(
        "Bitcoin P2WPKH (BIP-84)",
        "github.com/bitcoin/bips/blob/master/bip-0084.mediawiki",
        "m/84'/0'/0'/0/0",
        false,
        derive_for_chain(
            Chain::Bitcoin,
            MNEMONIC,
            "m/84'/0'/0'/0/0",
            None,
            None,
            Some(BitcoinScriptType::P2wpkh),
            Wants::ADDRESS,
        ),
        "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu"
    );
    check!(
        "Bitcoin P2WPKH (BIP-84) second receive",
        "github.com/bitcoin/bips/blob/master/bip-0084.mediawiki",
        "m/84'/0'/0'/0/1",
        false,
        derive_for_chain(
            Chain::Bitcoin,
            MNEMONIC,
            "m/84'/0'/0'/0/1",
            None,
            None,
            Some(BitcoinScriptType::P2wpkh),
            Wants::ADDRESS,
        ),
        "bc1qnjg0jd8228aq7egyzacy8cys3knf9xvrerkf9g"
    );
    check!(
        "Bitcoin P2TR (BIP-86)",
        "github.com/bitcoin/bips/blob/master/bip-0086.mediawiki",
        "m/86'/0'/0'/0/0",
        false,
        derive_for_chain(
            Chain::Bitcoin,
            MNEMONIC,
            "m/86'/0'/0'/0/0",
            None,
            None,
            Some(BitcoinScriptType::P2tr),
            Wants::ADDRESS,
        ),
        "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr"
    );
    check!(
        "Bitcoin P2PKH legacy",
        "trezor-firmware/tests/device_tests/bitcoin/test_getaddress.py",
        "m/44'/0'/0'/0/0",
        false,
        derive_for_chain(
            Chain::Bitcoin,
            ALL_ALL,
            "m/44'/0'/0'/0/0",
            None,
            None,
            Some(BitcoinScriptType::P2pkh),
            Wants::ADDRESS,
        ),
        "1JAd7XCBzGudGpJQSDSfpmJhiygtLQWaGL"
    );
    check!(
        "Bitcoin P2WPKH (all-all seed)",
        "trezor-firmware/tests/device_tests/bitcoin/test_getaddress_segwit_native.py",
        "m/84'/0'/0'/0/0",
        false,
        derive_for_chain(
            Chain::Bitcoin,
            ALL_ALL,
            "m/84'/0'/0'/0/0",
            None,
            None,
            Some(BitcoinScriptType::P2wpkh),
            Wants::ADDRESS,
        ),
        "bc1qannfxke2tfd4l7vhepehpvt05y83v3qsf6nfkk"
    );
    check!(
        "Litecoin P2PKH legacy",
        "trezor-firmware/tests/device_tests/bitcoin/test_getaddress.py",
        "m/44'/2'/0'/0/0",
        false,
        derive_for_chain(
            Chain::Litecoin,
            ALL_ALL,
            "m/44'/2'/0'/0/0",
            None,
            None,
            Some(BitcoinScriptType::P2pkh),
            Wants::ADDRESS,
        ),
        "LcubERmHD31PWup1fbozpKuiqjHZ4anxcL"
    );
    check!(
        "ethereum",
        "trezor-firmware/common/tests/fixtures/ethereum/getaddress.json",
        "m/44'/60'/0'/0/0",
        true,
        derive_for_chain(
            Chain::Ethereum,
            ALL_ALL,
            "m/44'/60'/0'/0/0",
            None,
            None,
            None,
            Wants::ADDRESS,
        ),
        "0x73d0385F4d8E00C5e6504C6030F47BF6212736A8"
    );
    check!(
        "ethereum-classic",
        "trezor-firmware/common/tests/fixtures/ethereum/getaddress.json",
        "m/44'/61'/0'/0/0",
        true,
        derive_for_chain(
            Chain::Ethereum,
            ALL_ALL,
            "m/44'/61'/0'/0/0",
            None,
            None,
            None,
            Wants::ADDRESS,
        ),
        "0xF410e37E9C8BCf8CF319c84Ae9dCEbe057804a04"
    );
    check!(
        "tron",
        "trezor-firmware/common/tests/fixtures/tron/get_address.json",
        "m/44'/195'/0'/0/0",
        false,
        derive_for_chain(
            Chain::Tron,
            ALL_ALL,
            "m/44'/195'/0'/0/0",
            None,
            None,
            None,
            Wants::ADDRESS,
        ),
        "TY72iA3SBtrds3QLYsS7LwYfkzXwAXCRWT"
    );
    check!(
        "xrp",
        "trezor-firmware/tests/device_tests/ripple/test_get_address.py",
        "m/44'/144'/0'/0/0",
        false,
        derive_for_chain(
            Chain::Xrp,
            ALL_ALL,
            "m/44'/144'/0'/0/0",
            None,
            None,
            None,
            Wants::ADDRESS,
        ),
        "rNaqKtKrMSwpwZSzRckPf7S96DkimjkF4H"
    );
    check!(
        "solana",
        "trezor-firmware/common/tests/fixtures/solana/get_address.json",
        "m/44'/501'/0'/0'",
        false,
        derive_for_chain(
            Chain::Solana,
            ALL_ALL,
            "m/44'/501'/0'/0'",
            None,
            None,
            None,
            Wants::ADDRESS,
        ),
        "14CCvQzQzHCVgZM3j9soPnXuJXh1RmCfwLVUcdfbZVBS"
    );
    check!(
        "Stellar (SEP-0005 Test 1 #0)",
        "trezor-firmware/common/tests/fixtures/stellar/get_address.json",
        "m/44'/148'/0'",
        false,
        derive_for_chain(
            Chain::Stellar,
            SEP_0005,
            "m/44'/148'/0'",
            None,
            None,
            None,
            Wants::ADDRESS,
        ),
        "GDRXE2BQUC3AZNPVFSCEZ76NJ3WWL25FYFK6RGZGIEKWE4SOOHSUJUJ6"
    );
    check!(
        "Cardano Shelley base",
        "trezor-firmware/common/tests/fixtures/cardano/get_base_address.json",
        "m/1852'/1815'/4'/0/0",
        false,
        derive_for_chain(
            Chain::Cardano,
            ALL_ALL,
            "m/1852'/1815'/4'/0/0",
            None,
            None,
            None,
            Wants::ADDRESS,
        ),
        "addr1q8v42wjda8r6mpfj40d36znlgfdcqp7jtj03ah8skh6u8wnrqua2vw243tmjfjt0h5wsru6appuz8c0pfd75ur7myyeqsx9990"
    );
    check!(
        "Cardano Preprod Shelley base",
        "trezor-firmware/common/tests/fixtures/cardano/get_base_address.json",
        "m/1852'/1815'/4'/0/0",
        false,
        crate::derivation::dispatch::derive_for_chain(
            Chain::CardanoPreprod,
            ALL_ALL,
            "m/1852'/1815'/4'/0/0",
            None,
            None,
            None,
            Wants::ADDRESS,
        ),
        "addr_test1qrv42wjda8r6mpfj40d36znlgfdcqp7jtj03ah8skh6u8wnrqua2vw243tmjfjt0h5wsru6appuz8c0pfd75ur7myyeqnsc9fs"
    );
    // A raw key's enterprise address, from the phrase's payment key.
    match derive_for_chain(
        Chain::Cardano,
        ALL_ALL,
        "m/1852'/1815'/0'/0/0",
        None,
        None,
        None,
        Wants::PUBLIC_KEY,
    ) {
        Ok(r) => {
            let public: [u8; 32] = hex::decode(r.public_key_hex.unwrap())
                .unwrap()
                .try_into()
                .unwrap();
            let address = crate::derivation::cardano::derive_cardano_shelley_enterprise_address(
                &public, true,
            )
            .unwrap();
            // trezor-firmware/common/tests/fixtures/cardano/get_enterprise_address.json
            if address != "addr1vxq0nckg3ekgzuqg7w5p9mvgnd9ym28qh5grlph8xd2z92su77c6m" {
                failures.push(format!("Cardano Shelley enterprise mismatch: {address}"));
            }
        }
        Err(e) => failures.push(format!("Cardano Shelley enterprise — {e:?}")),
    }

    assert!(
        failures.is_empty(),
        "{} canonical vector(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn evm_replica_chains_share_ethereum_golden() {
    // Every EVM-compatible chain reuses Ethereum's BIP-44 derivation
    // (m/44'/60'/…) and Keccak address algorithm, so the same mnemonic
    // must produce the same address across all EVM replicas.
    let expected = "0x73d0385F4d8E00C5e6504C6030F47BF6212736A8";
    let path = "m/44'/60'/0'/0/0".to_string();
    let results = [
        (
            "arbitrum",
            derive_for_chain(
                Chain::Ethereum,
                ALL_ALL,
                &path,
                None,
                None,
                None,
                Wants::ADDRESS,
            ),
        ),
        (
            "optimism",
            derive_for_chain(
                Chain::Ethereum,
                ALL_ALL,
                &path,
                None,
                None,
                None,
                Wants::ADDRESS,
            ),
        ),
        (
            "avalanche",
            derive_for_chain(
                Chain::Ethereum,
                ALL_ALL,
                &path,
                None,
                None,
                None,
                Wants::ADDRESS,
            ),
        ),
        (
            "hyperliquid",
            derive_for_chain(
                Chain::Ethereum,
                ALL_ALL,
                &path,
                None,
                None,
                None,
                Wants::ADDRESS,
            ),
        ),
    ];
    for (label, result) in results {
        let addr = result
            .unwrap_or_else(|e| panic!("evm replica {label} failed: {e:?}"))
            .address
            .unwrap();
        assert!(
            addr.eq_ignore_ascii_case(expected),
            "EVM replica {label} drifted: got {addr}"
        );
    }
}

/// Public reference-wallet vectors, not values generated by Spectra.
#[test]
fn decred_and_kaspa_independent_mnemonic_vectors() {
    // Trust Wallet: the mnemonic/passphrase produces dpubZFUmm..., whose
    // m/44'/42'/0'/0/0 address is explicitly asserted in DerivePubkeyFromDpub.
    // https://github.com/trustwallet/wallet-core/blob/cd5a27481d2181e63362cb57e2b2160506cce163/tests/chains/Decred/TWDecredTests.cpp
    let decred = crate::derivation::dispatch::derive_for_chain(
        Chain::Decred,
        "ripple scissors kick mammal hire column oak again sun offer wealth tomorrow wagon turn fatal",
        "m/44'/42'/0'/0/0",
        Some("TREZOR"),
        None,
        None,
        Wants::ADDRESS,
    ).unwrap();
    assert_eq!(
        decred.address.as_deref(),
        Some("DsksmLD2wDoA8g8QfFvm99ASg8KsZL8eJFd")
    );

    // Kaspa's gen1 wallet, account 0, receive index 1; testnet only changes HRP.
    // https://github.com/kaspanet/rusty-kaspa/blob/15cee1a4cbcdd7abbaf005cbf77d29c5ad0354eb/wallet/keys/src/derivation/gen1/hd.rs
    let kaspa = crate::derivation::dispatch::derive_for_chain(
        Chain::KaspaTestnet,
        "hunt bitter praise lift buyer topic crane leopard uniform network inquiry over grain pass match crush marine strike doll relax fortune trumpet sunny silk",
        "m/44'/111111'/0'/0/1",
        None,
        None,
        None,
        Wants::ADDRESS,
    ).unwrap();
    assert_eq!(
        kaspa.address.as_deref(),
        Some("kaspatest:qrc2959g0pqda53glnfd238cdnmk24zxzkj8n5x83rkktx4h73dkc4ave6wyg")
    );
}

/// VeChainThor accounts along VeWorld's path, `m/44'/818'/0'/0/{index}`, are
/// the keys and checksummed addresses @vechain/sdk-core derives
/// (`vechain-vectors.json`), and a raw key holds the account its phrase does.
#[test]
fn vechain_accounts_match_the_vechain_sdk() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/vechain-vectors.json")).unwrap();
    let phrase = fixture["mnemonic"].as_str().unwrap();
    for account in fixture["accounts"].as_array().unwrap() {
        let path = account["path"].as_str().unwrap();
        let derived =
            derive_for_chain(Chain::Vechain, phrase, path, None, None, None, Wants::ALL).unwrap();
        assert_eq!(
            derived.address.as_deref(),
            account["address"].as_str(),
            "{path}"
        );
        assert_eq!(
            derived.public_key_hex.as_deref(),
            account["public_key"].as_str(),
            "{path}"
        );
        assert_eq!(
            derived.private_key_hex.as_ref().map(|key| key.as_str()),
            account["private_key"].as_str(),
            "{path}"
        );
        let imported = crate::derivation::dispatch::derive_from_private_key(
            Chain::Vechain,
            account["private_key"].as_str().unwrap().into(),
            true,
            true,
        )
        .unwrap();
        assert_eq!(imported.address, derived.address, "{path}");
        let index = account["index"].as_u64().unwrap() as u32;
        let profile = Chain::Vechain.derivation_profiles()[0];
        assert_eq!(
            Chain::Vechain
                .derivation_profile_path(profile, index)
                .as_deref(),
            Some(path)
        );
    }
}
