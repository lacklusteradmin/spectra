//! Account public keys against the bip32 library's encodings
//! (`account-keys.json`) and independent addresses (`derivation-profiles.json`).

use super::*;

fn fixture(name: &str) -> serde_json::Value {
    serde_json::from_str(
        &std::fs::read_to_string(format!(
            "{}/tests/fixtures/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    )
    .unwrap()
}

/// Every encoding a network reads is the library's, and its first receive
/// address the profile's address at account 0; every encoding the library
/// writes for a network is one the network reads.
#[test]
fn every_networks_account_keys_watch_its_profile_addresses() {
    let keys = fixture("account-keys.json");
    let profiles = fixture("derivation-profiles.json");
    let address = |chain: &str, profile: &str| {
        profiles["vectors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["chain"] == chain && v["profile"] == profile && v["account"] == 0)
            .unwrap_or_else(|| panic!("{chain} {profile}"))["address"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mut read = std::collections::HashSet::new();
    for vector in keys["vectors"].as_array().unwrap() {
        let chain = Chain::from_str_id(vector["chain"].as_str().unwrap()).unwrap();
        let xpub = vector["xpub"].as_str().unwrap();
        let prefix = vector["prefix"].as_str().unwrap();
        let account = parse(chain, &format!("  {xpub}  ")).unwrap();
        let version = chain
            .account_key_versions()
            .iter()
            .find(|version| version.prefix == prefix && xpub.starts_with(prefix))
            .unwrap_or_else(|| panic!("{chain} {prefix}"));
        assert_eq!(account.script, version.script, "{chain} {prefix}");
        assert_eq!(account.canonical, xpub);
        assert_eq!(
            first_receive_address(chain, xpub).unwrap(),
            address(
                vector["chain"].as_str().unwrap(),
                vector["profile"].as_str().unwrap()
            ),
            "{chain} {prefix}"
        );
        read.insert((chain, version.prefix));
    }
    for chain in Chain::all() {
        for version in chain.account_key_versions() {
            assert!(
                read.contains(&(chain, version.prefix)),
                "{chain} {}",
                version.prefix
            );
        }
    }
}

/// A key of the family's other network, another network's encoding, a key
/// off an account's depth or index, and a corrupted key are refused; the
/// same account in two encodings is one account.
#[test]
fn a_key_is_read_only_as_its_networks_account() {
    let keys = fixture("account-keys.json");
    let key = |chain: &str, prefix: &str| {
        keys["vectors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["chain"] == chain && v["prefix"] == prefix)
            .unwrap()["xpub"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let refusal = |chain, text: &str| parse(chain, text).err().unwrap().to_string();
    assert!(refusal(Chain::Bitcoin, &key("bitcoin-testnet", "vpub")).contains("different network"));
    assert!(refusal(Chain::BitcoinTestnet, &key("bitcoin", "zpub")).contains("different network"));
    assert!(refusal(Chain::KaspaTestnet, &key("kaspa", "kpub")).contains("different network"));
    // Another network's encoding, and a SegWit key on a network that signs
    // only P2PKH.
    for (chain, text) in [
        (Chain::Dogecoin, key("litecoin", "Ltub")),
        (Chain::Decred, key("bitcoin", "xpub")),
        (Chain::BitcoinGold, key("bitcoin", "zpub")),
        (Chain::Ethereum, key("bitcoin", "xpub")),
    ] {
        assert!(
            refusal(chain, &text).contains("Not an account public key"),
            "{chain}"
        );
    }
    let account = parse(Chain::Bitcoin, &key("bitcoin", "xpub")).unwrap();
    let child = crate::derivation::bip32::derive_public(&account.key, &[0]).unwrap();
    assert!(
        refusal(
            Chain::Bitcoin,
            &crate::derivation::bip32::encode_xpub(&child, 0x0488_b21e_u32.to_be_bytes())
        )
        .contains("depth")
    );
    let mut unhardened = account.key;
    unhardened.child_number = bitcoin::bip32::ChildNumber::Normal { index: 0 };
    assert!(
        refusal(
            Chain::Bitcoin,
            &crate::derivation::bip32::encode_xpub(&unhardened, 0x0488_b21e_u32.to_be_bytes())
        )
        .contains("depth")
    );
    // A bad checksum, a payload that is no public key, a short payload and
    // no key at all.
    use crate::derivation::bitcoin::{base58check_decode, base58check_encode};
    let mut corrupted = key("bitcoin", "xpub").into_bytes();
    let last = corrupted.last_mut().unwrap();
    *last = if *last == b'1' { b'2' } else { b'1' };
    let payload = base58check_decode(&key("bitcoin", "xpub")).unwrap();
    let mut no_point = payload.clone();
    no_point[45..].fill(0);
    for text in [
        String::from_utf8(corrupted).unwrap(),
        base58check_encode(&no_point),
        base58check_encode(&payload[..77]),
        "zpub-whatever".to_string(),
    ] {
        assert!(
            refusal(Chain::Bitcoin, &text).contains("Not an account public key"),
            "{text}"
        );
    }

    assert!(same_account(
        Chain::Dash,
        &key("dash", "xpub"),
        &key("dash", "drkp")
    ));
    assert!(!same_account(
        Chain::Bitcoin,
        &key("bitcoin", "xpub"),
        &key("bitcoin", "zpub")
    ));
}

fn descriptors() -> Vec<serde_json::Value> {
    fixture("account-keys.json")["descriptors"]
        .as_array()
        .unwrap()
        .clone()
}

/// Every single-key descriptor bitcoinjs-lib's addresses were derived for
/// watches them, on its receive and change branches, in the spelling
/// written whatever spelling was read, and is how the phrase's wallet on
/// that path exports its account.
#[test]
fn a_single_key_descriptor_watches_the_accounts_addresses() {
    use crate::service::address_discovery::UtxoDerivation;
    let phrase = fixture("account-keys.json")["phrase"]
        .as_str()
        .unwrap()
        .to_string();
    for vector in descriptors() {
        let chain = Chain::from_str_id(vector["chain"].as_str().unwrap()).unwrap();
        let descriptor = vector["descriptor"].as_str().unwrap();
        let body = descriptor.split_once('#').unwrap().0;
        let account = parse(chain, descriptor).unwrap();
        assert_eq!(account.canonical, descriptor);
        // Apostrophes, one branch, no checksum and line breaks are read as
        // the same account.
        let (script, rest) = body.split_once('[').unwrap();
        let (origin, key) = rest.split_once(']').unwrap();
        for spelling in [
            format!("{script}[{}]{key}", origin.replace('h', "'")),
            body.replace("/<0;1>/*", "/0/*"),
            format!("  {}\n", body.replace(']', "]\n")),
        ] {
            assert_eq!(parse(chain, &spelling).unwrap().canonical, descriptor);
        }
        let watched = UtxoDerivation::from_watched_xpub(chain, descriptor).unwrap();
        let place = |branch, index| watched.derive_on_branch(branch, index).unwrap().0;
        for (index, address) in vector["receive"].as_array().unwrap().iter().enumerate() {
            assert_eq!(
                place(0, index as u32),
                address.as_str().unwrap(),
                "{descriptor}"
            );
        }
        assert_eq!(place(1, 0), vector["change"][0].as_str().unwrap());
        assert_eq!(
            first_receive_address(chain, descriptor).unwrap(),
            vector["receive"][0].as_str().unwrap()
        );
        let purpose = match vector["script"].as_str().unwrap() {
            "pkh" => 44,
            "sh(wpkh)" => 49,
            "wpkh" => 84,
            _ => 86,
        };
        let path = origin.split_once('/').unwrap().1.replace('h', "'");
        assert!(path.starts_with(&format!("{purpose}'")), "{path}");
        assert_eq!(
            UtxoDerivation::account_descriptor(
                chain,
                &phrase,
                &format!("m/{path}/0/0"),
                &Default::default()
            )
            .unwrap(),
            descriptor
        );
        assert!(same_account(
            chain,
            descriptor,
            &body.replace("/<0;1>/*", "/0/*")
        ));
    }
}

/// A descriptor is refused unless its checksum is its own, it is one key
/// naming its origin at an account's depth in the network's version, and
/// the network reads descriptors and its wallets pay the script.
#[test]
fn a_descriptor_is_read_only_as_a_single_key_account_its_network_pays() {
    let find = |chain: &str, script: &str| {
        descriptors()
            .into_iter()
            .find(|v| v["chain"] == chain && v["script"] == script)
            .unwrap()["descriptor"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let refusal = |chain, text: &str| parse(chain, text).err().unwrap().to_string();
    let taproot = find("bitcoin", "tr");
    let body = taproot.split_once('#').unwrap().0.to_string();
    let key = body.strip_prefix("tr(").unwrap().strip_suffix(')').unwrap();
    let mut wrong = taproot.clone();
    wrong.pop();
    wrong.push(if taproot.ends_with('q') { 'p' } else { 'q' });
    assert!(refusal(Chain::Bitcoin, &wrong).contains("checksum"));
    for text in [
        // No origin, a script path, a multi-key script, and a key with no
        // branches.
        format!("tr({})", key.split_once(']').unwrap().1),
        format!("tr({key},pk({key}))"),
        format!("wsh({key})"),
        format!("tr({})", key.strip_suffix("/<0;1>/*").unwrap()),
    ] {
        assert!(refusal(Chain::Bitcoin, &text).contains("one key"), "{text}");
    }
    // A mainnet key on a test network.
    assert!(refusal(Chain::BitcoinTestnet, &body).contains("one key"));
    // A Taproot account where the network's wallets pay no Taproot output,
    // and a network that reads no descriptors.
    let litecoin = find("litecoin", "wpkh").replace("wpkh(", "tr(");
    let litecoin = litecoin.split_once('#').unwrap().0;
    assert!(refusal(Chain::Litecoin, litecoin).contains("do not pay tr"));
    assert!(refusal(Chain::Peercoin, &body).contains("Not an account public key"));
}
