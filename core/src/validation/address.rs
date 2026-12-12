//! Per-chain address and string-identifier rules.

use serde::{Deserialize, Serialize};

use crate::derivation::bitcoin::{BitcoinNetworkKind, parse_bitcoin_address};
use crate::registry::Chain;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AddressValidationResult {
    pub is_valid: bool,
    pub normalized_value: Option<String>,
}

/// Whether `value` is an address on `chain`, and its canonical spelling.
/// Each testnet is judged against its own network.
pub fn validate_address(chain: Chain, value: &str) -> AddressValidationResult {
    let value = value.trim();
    if value.is_empty() {
        return invalid_result();
    }
    if chain.is_evm() {
        // XDC's wallets, explorers and some exchanges write the same twenty
        // bytes behind `xdc`; the node and the wire take `0x`.
        if chain.mainnet_counterpart() == Chain::Xdc
            && let Some(body) = value
                .strip_prefix("xdc")
                .or_else(|| value.strip_prefix("XDC"))
        {
            return validate_evm_address(&format!("0x{body}"));
        }
        // EVM addresses are network-agnostic on the wire.
        return validate_evm_address(value);
    }
    if chain.is_cosmos() {
        return validate_cosmos_address(chain, value);
    }
    if chain.is_substrate() {
        return validate_substrate_address(chain, value);
    }
    // VeChainThor's addresses are Ethereum's, written with the same EIP-55
    // checksum: a mixed-case one must carry it.
    if chain.is_vechain() {
        return validate_evm_address(value);
    }
    match chain {
        Chain::Bitcoin => validate_bitcoin_address(value, BitcoinNetworkKind::Mainnet),
        Chain::BitcoinTestnet | Chain::BitcoinTestnet4 | Chain::BitcoinSignet => {
            validate_bitcoin_address(value, BitcoinNetworkKind::Testnet)
        }
        Chain::BitcoinCash
        | Chain::BitcoinCashTestnet
        | Chain::BitcoinSV
        | Chain::BitcoinSVTestnet
        | Chain::BitcoinGold
        | Chain::Dogecoin
        | Chain::DogecoinTestnet
        | Chain::Peercoin
        | Chain::PeercoinTestnet
        | Chain::Dash
        | Chain::DashTestnet
        | Chain::Qtum
        | Chain::FractalBitcoin
        | Chain::Ecash
        | Chain::Digibyte => validate_fixed_utxo_address(value, chain),
        Chain::Litecoin | Chain::LitecoinTestnet => validate_litecoin_address(value, chain),
        Chain::Decred | Chain::DecredTestnet => validate_decred_address(value, chain),
        Chain::Zcash => validate_zcash_address(value, false),
        Chain::ZcashTestnet => validate_zcash_address(value, true),
        Chain::Kaspa | Chain::KaspaTestnet => validate_kaspa_address(chain, value),
        Chain::Tron | Chain::TronNile => validate_tron_address(value),
        Chain::Solana | Chain::SolanaDevnet => validate_solana_address(value),
        Chain::Stellar | Chain::StellarTestnet => validate_stellar_address(value),
        Chain::Xrp | Chain::XrpTestnet => validate_xrp_address(value),
        Chain::Sui | Chain::SuiTestnet => validate_sui_address(value),
        Chain::Aptos | Chain::AptosTestnet => validate_aptos_address(value),
        Chain::Ton => validate_ton_address(value, false),
        Chain::TonTestnet => validate_ton_address(value, true),
        Chain::Icp => validate_icp_address(value),
        Chain::Near | Chain::NearTestnet => validate_near_address(value),
        Chain::Monero | Chain::MoneroStagenet => validate_monero_address(chain, value),
        Chain::Cardano | Chain::CardanoPreprod => validate_cardano_address(chain, value),
        Chain::Algorand | Chain::AlgorandTestnet => validate_algorand_address(value),
        Chain::Filecoin | Chain::FilecoinCalibration => {
            match crate::derivation::filecoin::decode_address(chain, value) {
                Ok(_) => make_result(value.to_string()),
                Err(_) => invalid_result(),
            }
        }
        Chain::Tezos | Chain::TezosShadownet => validate_tezos_address(value),
        Chain::Starknet | Chain::StarknetSepolia => validate_starknet_address(chain, value),
        Chain::Hedera | Chain::HederaTestnet => validate_hedera_address(chain, value),
        // Every EVM network returned above; `a_derived_address_passes_its_own_validator`
        // catches a new network missing here.
        _ => invalid_result(),
    }
}

/// A Cosmos SDK account on `chain`, written in lowercase.
fn validate_cosmos_address(chain: Chain, value: &str) -> AddressValidationResult {
    match crate::derivation::cosmos::decode_address(chain, value) {
        Ok(_) => make_result(value.to_ascii_lowercase()),
        Err(_) => invalid_result(),
    }
}

/// A Tezos implicit account (`tz1`–`tz4`) or contract (`KT1`), exactly as
/// written: base58 is case sensitive.
fn validate_tezos_address(value: &str) -> AddressValidationResult {
    match crate::derivation::tezos::decode_address(value) {
        Ok(_) => make_result(value.to_string()),
        Err(_) => invalid_result(),
    }
}

/// A Starknet account, written as its padded lowercase felt.
fn validate_starknet_address(chain: Chain, value: &str) -> AddressValidationResult {
    match crate::derivation::starknet::decode_address(chain, value) {
        Ok(address) => make_result(crate::derivation::starknet::felt_hex(&address)),
        Err(_) => invalid_result(),
    }
}

/// A Hedera account `0.0.N`, its HIP-15 checksum checked where it is
/// written and dropped from the stored form.
fn validate_hedera_address(chain: Chain, value: &str) -> AddressValidationResult {
    match crate::derivation::hedera::HederaAccountId::parse(chain, value) {
        Ok(account) => make_result(account.to_string()),
        Err(_) => invalid_result(),
    }
}

fn invalid_result() -> AddressValidationResult {
    AddressValidationResult {
        is_valid: false,
        normalized_value: None,
    }
}

fn make_result(normalized_value: String) -> AddressValidationResult {
    AddressValidationResult {
        is_valid: true,
        normalized_value: Some(normalized_value),
    }
}

const BASE58_LUT: [bool; 128] = {
    let mut lut = [false; 128];
    let alphabet = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    let mut i = 0;
    while i < alphabet.len() {
        lut[alphabet[i] as usize] = true;
        i += 1;
    }
    lut
};

fn is_base58(value: &str) -> bool {
    value.bytes().all(|b| (b < 128) && BASE58_LUT[b as usize])
}

fn is_hex(value: &str) -> bool {
    value.chars().all(|character| character.is_ascii_hexdigit())
}

fn validate_bitcoin_address(
    value: &str,
    expected_network: BitcoinNetworkKind,
) -> AddressValidationResult {
    let parsed = match parse_bitcoin_address(value) {
        Ok(parsed) => parsed,
        Err(_) => return invalid_result(),
    };
    let network = match &parsed {
        crate::derivation::bitcoin::ParsedBitcoinAddress::Legacy { network, .. }
        | crate::derivation::bitcoin::ParsedBitcoinAddress::SegWit { network, .. } => network,
    };
    let is_valid = match expected_network {
        BitcoinNetworkKind::Mainnet => matches!(network, BitcoinNetworkKind::Mainnet),
        BitcoinNetworkKind::Testnet => matches!(network, BitcoinNetworkKind::Testnet),
    };
    if !is_valid {
        return invalid_result();
    }
    make_result(match parsed {
        crate::derivation::bitcoin::ParsedBitcoinAddress::SegWit { .. } => {
            value.to_ascii_lowercase()
        }
        crate::derivation::bitcoin::ParsedBitcoinAddress::Legacy { .. } => value.to_string(),
    })
}

fn validate_fixed_utxo_address(
    value: &str,
    chain: crate::registry::Chain,
) -> AddressValidationResult {
    if let Ok(parsed) = crate::derivation::utxo_address::parse_utxo_address(chain, value) {
        // A CashAddr-only network spells an address with its prefix.
        if chain.fixed_utxo_address_versions().is_err() {
            return match crate::derivation::utxo_address::encode_cashaddr(chain, &parsed) {
                Ok(address) => make_result(address),
                Err(_) => invalid_result(),
            };
        }
        let canonical_lowercase = matches!(
            parsed,
            crate::derivation::utxo_address::ParsedUtxoAddress::Witness { .. }
        ) || (chain.cashaddr_prefix().is_some()
            && bs58::decode(value).with_check(None).into_vec().is_err());
        return make_result(if canonical_lowercase {
            value.to_ascii_lowercase()
        } else {
            value.to_string()
        });
    }
    invalid_result()
}

/// A Litecoin address: transparent, or an MWEB stealth address, which a
/// payment from transparent funds reaches by a peg-in and one from MWEB funds
/// directly.
fn validate_litecoin_address(
    value: &str,
    chain: crate::registry::Chain,
) -> AddressValidationResult {
    if crate::send::litecoin_mweb::keys::StealthAddress::decode(chain, value).is_some() {
        return make_result(value.to_ascii_lowercase());
    }
    validate_fixed_utxo_address(value, chain)
}

/// Every Zcash address form on the network: transparent (`t1`/`t3`), TEX
/// (ZIP-320), Sapling and unified (ZIP-316). Each is payable — transparent
/// and TEX from the transparent balance, Sapling and unified from shielded
/// funds — so each is an address the wallet can be asked to send to.
fn validate_zcash_address(value: &str, testnet: bool) -> AddressValidationResult {
    let network = if testnet {
        zcash_protocol::consensus::Network::TestNetwork
    } else {
        zcash_protocol::consensus::Network::MainNetwork
    };
    if zcash_keys::address::Address::decode(&network, value).is_some() {
        return make_result(value.to_string());
    }
    invalid_result()
}

/// Pubkey and script hash addresses: the forms a Decred send can pay.
fn validate_decred_address(value: &str, chain: crate::registry::Chain) -> AddressValidationResult {
    if crate::derivation::decred::parse_decred_address(chain, value).is_ok() {
        return make_result(value.to_string());
    }
    invalid_result()
}

/// A Kaspa address of `chain`'s own network: its prefix names the network
/// (`kaspa` or `kaspatest`), and the checksum is keyed on it.
fn validate_kaspa_address(chain: Chain, value: &str) -> AddressValidationResult {
    if crate::derivation::kaspa::decode_kaspa_address(chain, value).is_ok() {
        return make_result(value.trim().to_ascii_lowercase());
    }
    invalid_result()
}

fn validate_evm_address(value: &str) -> AddressValidationResult {
    let trimmed = value.trim();
    let normalized = trimmed.to_lowercase();
    if normalized.len() != 42 || !normalized.starts_with("0x") {
        return invalid_result();
    }
    if !is_hex(&normalized[2..]) {
        return invalid_result();
    }
    // An address whose letters are not all one case carries an EIP-55
    // checksum, and the point of that checksum is to catch a mistyped or
    // corrupted character. Lowercasing first and never checking discards it:
    // any forty hex digits passed, so a pasted address with one letter changed
    // was accepted and the funds went somewhere nobody owns.
    //
    // All-lowercase and all-uppercase carry no checksum — that is the
    // pre-EIP-55 form, and it is still valid — so only the mixed case is
    // verified.
    let body = &trimmed[2..];
    let has_upper = body.chars().any(|c| c.is_ascii_uppercase());
    let has_lower = body.chars().any(|c| c.is_ascii_lowercase());
    if has_upper && has_lower {
        let Ok(bytes) = hex::decode(&normalized[2..]) else {
            return invalid_result();
        };
        if crate::derivation::evm::eip55_checksum(&bytes) != trimmed {
            return invalid_result();
        }
    }
    make_result(normalized)
}

fn validate_tron_address(value: &str) -> AddressValidationResult {
    if crate::derivation::tron::tron_base58_to_evm_hex(value).is_ok() {
        return make_result(value.to_string());
    }
    invalid_result()
}

/// A Solana address is the base58 of a 32-byte public key.
///
/// This checked the length range and the alphabet, which any base58 string of
/// the right length passes — including one three characters short of a real
/// address. Decoding is what tells them apart.
fn validate_solana_address(value: &str) -> AddressValidationResult {
    if !(32..=44).contains(&value.len()) || !is_base58(value) {
        return invalid_result();
    }
    match bs58::decode(value).into_vec() {
        Ok(bytes) if bytes.len() == 32 => make_result(value.to_string()),
        _ => invalid_result(),
    }
}

fn validate_stellar_address(value: &str) -> AddressValidationResult {
    let canonical = value.to_ascii_uppercase();
    if crate::derivation::stellar::decode_stellar_address(&canonical).is_ok() {
        return make_result(canonical);
    }
    invalid_result()
}

/// An Algorand address, read in either case and spelled in base32's
/// uppercase.
fn validate_algorand_address(value: &str) -> AddressValidationResult {
    match crate::derivation::algorand::decode_address(value) {
        Ok(_) => make_result(value.to_ascii_uppercase()),
        Err(_) => invalid_result(),
    }
}

fn validate_xrp_address(value: &str) -> AddressValidationResult {
    if crate::derivation::xrp::decode_xrp_address(value).is_ok() {
        return make_result(value.to_string());
    }
    invalid_result()
}

/// A Sui account address: `0x` and all 64 hex digits of its 32 bytes, as
/// `@mysten/sui`'s `isValidSuiAddress` reads one. The address has no
/// checksum, so its length is all that tells a whole address from one that
/// lost a character on the way; a shorter one is not padded into another
/// account's.
fn validate_sui_address(value: &str) -> AddressValidationResult {
    let normalized = value.to_lowercase();
    match normalized.strip_prefix("0x") {
        Some(body) if body.len() == 64 && is_hex(body) => make_result(normalized),
        _ => invalid_result(),
    }
}

/// An Aptos account address: all 64 hex digits, with or without `0x`. AIP-40
/// writes only the special addresses `0x0` to `0xf` short, and none of
/// those is an account a payment goes to.
fn validate_aptos_address(value: &str) -> AddressValidationResult {
    let lowered = value.to_lowercase();
    let body = lowered.strip_prefix("0x").unwrap_or(&lowered);
    if body.len() != 64 || !is_hex(body) {
        return invalid_result();
    }
    make_result(format!("0x{body}"))
}

/// The package or account address in front of a Move type: `0x` and 1 to 64
/// hex digits, since the framework's own are written short (`0x2::sui::SUI`,
/// `0x1::aptos_coin::AptosCoin`).
fn is_move_type_address(value: &str) -> bool {
    value
        .strip_prefix("0x")
        .is_some_and(|body| !body.is_empty() && body.len() <= 64 && is_hex(body))
}

fn validate_ton_address(value: &str, testnet: bool) -> AddressValidationResult {
    match crate::derivation::ton::parse_ton_address(value).and_then(|a| a.for_network(testnet)) {
        Ok(_) => make_result(if value.contains(':') {
            value.to_lowercase()
        } else {
            value.replace('+', "-").replace('/', "_")
        }),
        Err(_) => invalid_result(),
    }
}

fn validate_icp_address(value: &str) -> AddressValidationResult {
    match crate::derivation::icp::validate_account(value) {
        Ok(bytes) => make_result(hex::encode(bytes)),
        Err(_) => invalid_result(),
    }
}

fn validate_near_address(value: &str) -> AddressValidationResult {
    let normalized = value.to_lowercase();

    if normalized.len() == 64 && is_hex(&normalized) {
        return make_result(normalized);
    }

    if !(2..=64).contains(&normalized.len()) {
        return invalid_result();
    }
    if normalized.starts_with('.') || normalized.ends_with('.') {
        return invalid_result();
    }
    if normalized.starts_with('-')
        || normalized.ends_with('-')
        || normalized.starts_with('_')
        || normalized.ends_with('_')
    {
        return invalid_result();
    }
    if !normalized.chars().all(|character| {
        character.is_ascii_lowercase() || character.is_ascii_digit() || "._-".contains(character)
    }) {
        return invalid_result();
    }

    let mut previous_was_separator = false;
    for character in normalized.chars() {
        let is_separator = "._-".contains(character);
        if is_separator && previous_was_separator {
            return invalid_result();
        }
        previous_was_separator = is_separator;
    }

    make_result(normalized)
}

/// An SS58 address carrying `chain`'s own prefix. Another network's prefix
/// names the same key, but the address was written for that network (an
/// exchange's Kusama deposit address is not its Polkadot one), so it is
/// refused rather than read as this network's.
fn validate_substrate_address(chain: Chain, value: &str) -> AddressValidationResult {
    if crate::derivation::polkadot::decode_ss58(chain, value).is_ok() {
        return make_result(value.to_string());
    }
    invalid_result()
}

/// A Monero standard address, subaddress or integrated address of `chain`'s
/// own network, its Keccak checksum checked. A featured address, which only
/// one library reads, is refused.
fn validate_monero_address(chain: Chain, value: &str) -> AddressValidationResult {
    use monero_wallet::address::{AddressType, MoneroAddress};
    let Ok(network) = crate::derivation::monero::address_network(chain) else {
        return invalid_result();
    };
    match MoneroAddress::from_str(network, value).map(|address| *address.kind()) {
        Ok(AddressType::Legacy | AddressType::LegacyIntegrated(_) | AddressType::Subaddress) => {
            make_result(value.to_string())
        }
        _ => invalid_result(),
    }
}

/// A Shelley payment address of `chain`'s own network, written in lowercase:
/// bech32 under `addr` on mainnet or `addr_test` on a test network, its
/// checksum checked, and a CIP-19 header whose network nibble agrees (1
/// mainnet, 0 a test network) and whose type's length matches. A Byron
/// address is refused.
fn validate_cardano_address(chain: Chain, value: &str) -> AddressValidationResult {
    let lowered = value.to_lowercase();
    let mainnet = !chain.is_testnet();
    let Ok((hrp, data)) = bech32::decode(&lowered) else {
        return invalid_result();
    };
    if hrp.as_str() != if mainnet { "addr" } else { "addr_test" } {
        return invalid_result();
    }
    let Some(&header) = data.first() else {
        return invalid_result();
    };
    let length_fits = match header >> 4 {
        // Base addresses: a payment and a stake credential.
        0..=3 => data.len() == 57,
        // Pointer addresses: a payment credential, then three naturals of
        // at least a byte each.
        4 | 5 => data.len() >= 32,
        // Enterprise addresses: a payment credential alone.
        6 | 7 => data.len() == 29,
        _ => false,
    };
    if !length_fits || header & 0x0f != u8::from(mainnet) {
        return invalid_result();
    }
    make_result(lowered)
}

/// A Sui coin type: a package address, or `0xADDR::module::NAME`.
///
/// Same shape as the Aptos rule beside it: the address component has to be
/// an address, so a mistyped package address is refused rather than stored.
pub fn validate_sui_coin_type(value: &str) -> AddressValidationResult {
    let value = value.trim();
    let normalized = value.trim().to_lowercase();
    if normalized.is_empty() {
        return invalid_result();
    }

    if is_move_type_address(&normalized) {
        return make_result(normalized);
    }

    let Some((address_component, rest)) = normalized.split_once("::") else {
        return invalid_result();
    };
    if !is_move_type_address(address_component) {
        return invalid_result();
    }
    // `module::NAME`: both halves have to be there, and neither may be empty.
    match rest.split_once("::") {
        Some((module, name)) if !module.is_empty() && !name.is_empty() && !name.contains("::") => {
            make_result(normalized)
        }
        _ => invalid_result(),
    }
}

pub fn validate_aptos_token_type(value: &str) -> AddressValidationResult {
    let trimmed = value.trim();
    // The address in front, or the whole of a fungible asset's metadata
    // address, which Aptos also writes without `0x` and short (`0xa`). A
    // Move module's and struct's names keep their case: `AptosCoin` and
    // `aptoscoin` are two types.
    let (address, names) = trimmed.split_at(trimmed.find("::").unwrap_or(trimmed.len()));
    let address = address.to_lowercase();
    let prefixed = match address.strip_prefix("0x") {
        Some(_) => address,
        None => format!("0x{address}"),
    };
    if !is_move_type_address(&prefixed) {
        return invalid_result();
    }
    make_result(format!("{prefixed}{names}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MNEMONIC: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    fn validate(chain: Chain, value: String) -> AddressValidationResult {
        validate_address(chain, &value)
    }

    fn mutate_last_char(value: &str) -> String {
        let mut out = value.to_string();
        let replacement = if out.ends_with('q') { 'p' } else { 'q' };
        out.pop();
        out.push(replacement);
        out
    }

    /// BSV pays P2PKH alone: since Genesis its consensus refuses a
    /// transaction with a P2SH output, so a P2SH address is refused there,
    /// while Bitcoin Cash, which shares the versions, still pays it.
    #[test]
    fn bsv_refuses_a_p2sh_recipient() {
        use crate::derivation::bitcoin::base58check_encode;
        for (bsv, bch, version) in [
            (Chain::BitcoinSV, Chain::BitcoinCash, 0x05),
            (Chain::BitcoinSVTestnet, Chain::BitcoinCashTestnet, 0xc4),
        ] {
            let p2sh = base58check_encode(&[[version].as_slice(), &[0x11; 20]].concat());
            assert!(validate(bch, p2sh.clone()).is_valid, "{p2sh}");
            assert!(!validate(bsv, p2sh.clone()).is_valid, "{p2sh}");
        }
    }

    /// Every Zcash address form is an address on its network — transparent
    /// P2PKH and P2SH, TEX, Sapling and unified — and none is one on the
    /// other network.
    #[test]
    fn zcash_takes_every_address_form_on_its_network() {
        use zcash_keys::address::Address;
        use zcash_protocol::consensus::Network;
        let vectors: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/zcash-addresses.json"))
                .unwrap();
        let usk = zcash_keys::keys::UnifiedSpendingKey::from_seed(
            &Network::MainNetwork,
            &[0; 32],
            zip32::AccountId::ZERO,
        )
        .unwrap();
        let sapling = Address::Sapling(Box::new(
            usk.sapling()
                .to_diversifiable_full_viewing_key()
                .default_address()
                .1,
        ))
        .encode(&Network::MainNetwork);
        let p2sh = Address::Transparent(
            zcash_transparent::address::TransparentAddress::ScriptHash([2; 20]),
        )
        .encode(&Network::MainNetwork);
        for address in [
            vectors["tex"]["vectors"][0]["transparent"]
                .as_str()
                .unwrap(),
            vectors["tex"]["vectors"][0]["tex"].as_str().unwrap(),
            vectors["unified"]["vectors"][0]["unified_addr"]
                .as_str()
                .unwrap(),
            &sapling,
            &p2sh,
        ] {
            assert!(
                validate(Chain::Zcash, address.to_string()).is_valid,
                "{address}"
            );
            assert!(
                !validate(Chain::ZcashTestnet, address.to_string()).is_valid,
                "{address}"
            );
        }
        for address in [
            "",
            "not-a-zec-address",
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
        ] {
            assert!(
                !validate(Chain::Zcash, address.to_string()).is_valid,
                "{address}"
            );
        }
    }

    #[test]
    fn normalizes_evm_addresses() {
        // All one case: no EIP-55 checksum to verify, so this stays a test
        // about trimming and lowercasing.
        let result = validate_address(
            Chain::Ethereum,
            " 0XABCDABCDABCDABCDABCDABCDABCDABCDABCDABCD ",
        );

        assert!(result.is_valid);
        assert_eq!(
            result.normalized_value.as_deref(),
            Some("0xabcdabcdabcdabcdabcdabcdabcdabcdabcdabcd")
        );
    }

    /// A Sui or Aptos recipient is all 32 bytes of the address. Neither
    /// format has a checksum, so one that lost characters in a paste is
    /// still hex, and padding it with zeros names another account: the send
    /// would go where nobody holds a key.
    #[test]
    fn a_sui_or_aptos_recipient_is_the_whole_address() {
        use crate::registry::Chain;
        let whole = format!("0x{}", "ab".repeat(32));
        for chain in [Chain::Sui, Chain::Aptos] {
            let result = validate_address(chain, &whole.to_uppercase().replacen("0X", "0x", 1));
            assert_eq!(result.normalized_value.as_deref(), Some(whole.as_str()));
            for short in ["0xabcd", &whole[..whole.len() - 1], "0x", "0x2", "0xa"] {
                assert!(
                    !validate_address(chain, short).is_valid,
                    "{chain:?} {short}"
                );
            }
            assert!(!validate_address(chain, &format!("{whole}0")).is_valid);
        }
        // Aptos writes an address without `0x` too; Sui does not.
        assert!(validate_address(Chain::Aptos, &whole[2..]).is_valid);
        assert!(!validate_address(Chain::Sui, &whole[2..]).is_valid);
    }

    /// A mixed-case EVM address is checked against its EIP-55 checksum.
    ///
    /// The validator lowercased first and never looked, so any forty hex
    /// digits passed. A checksummed address with one letter's case changed —
    /// which is what a mistyped or corrupted paste looks like — was accepted,
    /// and a send to it goes to an address nobody holds a key for.
    #[test]
    fn a_mixed_case_evm_address_must_checksum() {
        let valid = "0x742d35Cc6634C0532925a3b844Bc454e4438f44e";
        assert!(validate_address(crate::registry::Chain::Ethereum, valid).is_valid);

        // One letter's case flipped: still forty hex digits, no longer a
        // checksum.
        let corrupted = "0x742d35cC6634C0532925a3b844Bc454e4438f44e";
        assert!(
            !validate_address(crate::registry::Chain::Ethereum, corrupted).is_valid,
            "a broken checksum must be refused"
        );

        // All one case carries no checksum — the pre-EIP-55 form, still valid.
        for unchecked in [
            "0x742d35cc6634c0532925a3b844bc454e4438f44e",
            "0X742D35CC6634C0532925A3B844BC454E4438F44E",
        ] {
            assert!(
                validate_address(crate::registry::Chain::Ethereum, unchecked).is_valid,
                "{unchecked}"
            );
        }
    }

    /// An XDC address written behind `xdc`, as XDC's wallets and some
    /// exchanges' deposit pages write it, is the same `0x` address, checksum
    /// included; no other network reads the prefix.
    #[test]
    fn an_xdc_prefix_is_read_as_0x_on_xdc_only() {
        use crate::registry::Chain;
        let normalized = "0x742d35cc6634c0532925a3b844bc454e4438f44e";
        for spelled in [
            "xdc742d35Cc6634C0532925a3b844Bc454e4438f44e",
            "XDC742d35cc6634c0532925a3b844bc454e4438f44e",
            "0x742d35Cc6634C0532925a3b844Bc454e4438f44e",
        ] {
            let result = validate_address(Chain::Xdc, spelled);
            assert!(result.is_valid, "{spelled}");
            assert_eq!(result.normalized_value.as_deref(), Some(normalized));
        }
        assert!(
            !validate_address(Chain::Xdc, "xdc742d35cC6634C0532925a3b844Bc454e4438f44e").is_valid
        );
        assert!(
            !validate_address(
                Chain::Ethereum,
                "xdc742d35cc6634c0532925a3b844bc454e4438f44e"
            )
            .is_valid
        );
    }

    #[test]
    fn rejects_invalid_near_addresses() {
        let result = validate_address(crate::registry::Chain::Near, "bad..near");

        assert!(!result.is_valid);
    }

    /// A Sui coin type is a package address or `address::module::NAME`.
    ///
    /// The composer judged this with `hasPrefix("0x") && (contains("::") || count > 2)`,
    /// which takes every string below that is now refused.
    #[test]
    fn validates_sui_coin_types() {
        let package = "0x0000000000000000000000000000000000000000000000000000000000000002";
        // Short form is a real Sui address — `0x2` is the framework package —
        // so it is a coin type on its own and as the address half of one.
        for good in [
            package,
            "0x2",
            &format!("{package}::sui::SUI"),
            &format!("{package}::coin::COIN"),
            "0x2::sui::SUI",
        ] {
            assert!(
                validate_sui_coin_type(good).is_valid,
                "{good} should be a coin type"
            );
        }
        for bad in [
            "",
            "0xzz",
            "0x",
            &format!("{package}::"),
            &format!("{package}::sui"),
            &format!("{package}::sui::SUI::EXTRA"),
            &format!("{package}::::SUI"),
            "sui::SUI",
        ] {
            assert!(
                !validate_sui_coin_type(bad).is_valid,
                "{bad:?} should not be a coin type"
            );
        }
    }

    #[test]
    fn validates_aptos_token_types() {
        let result = validate_aptos_token_type("0x1::aptos_coin::AptosCoin");

        assert!(result.is_valid);
        assert_eq!(
            result.normalized_value.as_deref(),
            Some("0x1::aptos_coin::AptosCoin")
        );
        // The address is read in any case and without its prefix; the
        // names stay as written.
        assert_eq!(
            validate_aptos_token_type("1A::Coin::T")
                .normalized_value
                .as_deref(),
            Some("0x1a::Coin::T")
        );
        // A fungible asset is named by its metadata address alone, and
        // APT's own is the short `0xa`.
        for (written, read) in [("0xa", "0xa"), ("A", "0xa")] {
            let result = validate_aptos_token_type(written);
            assert_eq!(result.normalized_value.as_deref(), Some(read));
        }
        for bad in ["", "0x", "0xzz::coin::T", "::coin::T", &"a".repeat(65)] {
            assert!(!validate_aptos_token_type(bad).is_valid, "{bad:?}");
        }
    }

    #[test]
    fn rejects_mutated_checksum_addresses() {
        let xrp = crate::derivation::dispatch::derive_for_chain(
            Chain::Xrp,
            MNEMONIC,
            "m/44'/144'/0'/0/0",
            None,
            None,
            None,
            crate::derivation::types::Wants::ADDRESS,
        )
        .unwrap()
        .address
        .unwrap();
        assert!(validate(Chain::Xrp, xrp.clone()).is_valid);
        assert!(!validate(Chain::Xrp, mutate_last_char(&xrp)).is_valid);

        let tron = crate::derivation::dispatch::derive_for_chain(
            Chain::Tron,
            MNEMONIC,
            "m/44'/195'/0'/0/0",
            None,
            None,
            None,
            crate::derivation::types::Wants::ADDRESS,
        )
        .unwrap()
        .address
        .unwrap();
        assert!(validate(Chain::Tron, tron.clone()).is_valid);
        assert!(!validate(Chain::Tron, mutate_last_char(&tron)).is_valid);

        let stellar = crate::derivation::dispatch::derive_for_chain(
            Chain::Stellar,
            MNEMONIC,
            "m/44'/148'/0'",
            None,
            None,
            None,
            crate::derivation::types::Wants::ADDRESS,
        )
        .unwrap()
        .address
        .unwrap();
        assert!(validate(Chain::Stellar, stellar.clone()).is_valid);
        assert!(!validate(Chain::Stellar, mutate_last_char(&stellar)).is_valid);

        let bittensor = crate::derivation::dispatch::derive_for_chain(
            Chain::Bittensor,
            MNEMONIC,
            "",
            None,
            None,
            None,
            crate::derivation::types::Wants::ADDRESS,
        )
        .unwrap()
        .address
        .unwrap();
        assert!(validate(Chain::Bittensor, bittensor.clone()).is_valid);
        assert!(!validate(Chain::Bittensor, mutate_last_char(&bittensor)).is_valid);
    }

    /// One key's address on each Substrate network is valid there and on no
    /// network with another SS58 prefix: an exchange's Kusama deposit
    /// address is not its Polkadot or Astar one.
    #[test]
    fn a_substrate_address_is_valid_only_under_its_networks_prefix() {
        let substrate: Vec<Chain> = Chain::all().filter(|c| c.is_substrate()).collect();
        assert!(substrate.contains(&Chain::Kusama) && substrate.contains(&Chain::Astar));
        let key = [7u8; 32];
        for chain in &substrate {
            let address =
                crate::derivation::primitives::encode_ss58(&key, chain.ss58_prefix().unwrap());
            for other in &substrate {
                assert_eq!(
                    validate(*other, address.clone()).is_valid,
                    other.ss58_prefix() == chain.ss58_prefix(),
                    "{chain} address on {other}"
                );
            }
            assert!(!validate(*chain, mutate_last_char(&address)).is_valid);
        }
        // The key's address on each network, from polkadot.js's
        // `encodeAddress`.
        for (chain, address) in [
            (
                Chain::Polkadot,
                "1ADRXEpxCcHPze36zV1imej5DNcGZ8puqopyUhbppXyGuhP",
            ),
            (
                Chain::Kusama,
                "CjXwWKdinMji7Sxv4F4UaBaNBfCNvPsHiv6CqzCkXiwqerR",
            ),
            (
                Chain::Astar,
                "W6WiUwqseyvBHfMdet8cGyrJe65YUHRrYaV3tv796WQga3d",
            ),
            (
                Chain::Bittensor,
                "5CDvHBym6RLoxTdX9MS1acpaDbNxaFagqM5LpBiFGjWT6o1n",
            ),
        ] {
            assert_eq!(
                crate::derivation::primitives::encode_ss58(&key, chain.ss58_prefix().unwrap()),
                address
            );
        }
    }

    #[test]
    fn validates_utxo_family_by_decoded_network() {
        let bch_cashaddr = "bitcoincash:qpm2qsznhks23z7629mms6s4cwef74vcwvy22gdx6a".to_string();
        assert!(validate(Chain::BitcoinCash, bch_cashaddr.clone()).is_valid);
        assert!(!validate(Chain::BitcoinCash, mutate_last_char(&bch_cashaddr)).is_valid);

        let doge = crate::derivation::dispatch::derive_for_chain(
            Chain::Dogecoin,
            MNEMONIC,
            "m/44'/3'/0'/0/0",
            None,
            None,
            Some(crate::derivation::types::BitcoinScriptType::P2pkh),
            crate::derivation::types::Wants::ADDRESS,
        )
        .unwrap()
        .address
        .unwrap();
        assert!(validate(Chain::Dogecoin, doge.clone()).is_valid);
        assert!(!validate(Chain::DogecoinTestnet, doge).is_valid);

        let ltc = crate::derivation::dispatch::derive_for_chain(
            Chain::Litecoin,
            MNEMONIC,
            "m/44'/2'/0'/0/0",
            None,
            None,
            Some(crate::derivation::types::BitcoinScriptType::P2pkh),
            crate::derivation::types::Wants::ADDRESS,
        )
        .unwrap()
        .address
        .unwrap();
        assert!(validate(Chain::Litecoin, ltc.clone()).is_valid);
        assert!(!validate(Chain::LitecoinTestnet, ltc).is_valid);
    }

    #[test]
    fn litecoin_takes_mweb_addresses_on_their_own_network() {
        use crate::registry::Chain;
        use crate::send::litecoin_mweb::keys::StealthAddress;
        let key = secp256k1::PublicKey::from_secret_key(
            &secp256k1::Secp256k1::new(),
            &secp256k1::SecretKey::from_slice(&[1; 32]).unwrap(),
        );
        let address = StealthAddress {
            scan: key,
            spend: key,
        };
        let mainnet = address.encode(Chain::Litecoin).unwrap();
        let testnet = address.encode(Chain::LitecoinTestnet).unwrap();
        assert!(mainnet.starts_with("ltcmweb1") && testnet.starts_with("tmweb1"));
        for (chain, own, other) in [
            (Chain::Litecoin, &mainnet, &testnet),
            (Chain::LitecoinTestnet, &testnet, &mainnet),
        ] {
            let result = validate(chain, own.clone());
            assert!(result.is_valid);
            assert_eq!(result.normalized_value.as_ref(), Some(own));
            assert!(crate::send::flow::is_valid_send_address(
                chain,
                own.to_ascii_uppercase()
            ));
            assert!(!validate(chain, other.clone()).is_valid);
            // Bech32m and a changed character are not MWEB addresses.
            let payload = [key.serialize(), key.serialize()].concat();
            let hrp = bech32::Hrp::parse(&own[..own.find('1').unwrap()]).unwrap();
            let bech32m = bech32::encode::<bech32::Bech32m>(hrp, &payload).unwrap();
            assert!(!validate(chain, bech32m).is_valid);
            let mut changed = own.clone();
            let last = changed.pop().unwrap();
            changed.push(if last == 'q' { 'p' } else { 'q' });
            assert!(!validate(chain, changed).is_valid);
        }
    }
}

#[cfg(test)]
mod every_chain_accepts_what_it_derives {
    use crate::registry::Chain;

    const MNEMONIC: &str =
        "legal winner thank year wave sausage worth useful legal winner thank yellow";

    /// A chain's validator accepts the address that chain derives.
    ///
    /// The two halves are written separately — `derivation/*` produces
    /// the address, `validation/address.rs` judges it — so nothing made them
    /// agree. A chain whose derived address its own validator refuses can be
    /// imported and then cannot be sent to, and neither side's tests would
    /// show it.
    #[test]
    fn a_derived_address_passes_its_own_validator() {
        let mut checked = 0;
        let mut failures: Vec<String> = Vec::new();
        for chain in Chain::all() {
            let Ok(path) = crate::derivation::path::default_path_from_catalog(chain) else {
                continue;
            };
            let derived = crate::derivation::dispatch::derive_for_chain(
                chain,
                MNEMONIC,
                &path,
                None,
                None,
                None,
                crate::derivation::types::Wants::ADDRESS,
            );
            let Ok(result) = derived else { continue };
            let Some(address) = result.address.filter(|a| !a.is_empty()) else {
                continue;
            };
            // A Hedera key derives the public key its account is found by,
            // not an address.
            if chain.finds_accounts_by_key() {
                continue;
            }
            checked += 1;
            let verdict = super::validate_address(chain, &address);
            if !verdict.is_valid {
                failures.push(format!(
                    "{} derived {address} and its own validator refuses it",
                    chain.str_id(),
                ));
            }
        }
        // Every network that derives at all, which is most of them: a
        // network `validate_address` has no arm for fails here.
        assert!(
            checked >= 40,
            "only {checked} chains derived — the probe is broken"
        );
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}

#[cfg(test)]
mod ton_validation_tests {
    use super::*;
    #[test]
    fn ton_checks_checksum_flags_network_and_both_base64_alphabets() {
        let main = "EQDKbjIcfM6ezt8KjKJJLshZJJSqX7XOA4ff-W72r5gqPrHF";
        let test = "kQDKbjIcfM6ezt8KjKJJLshZJJSqX7XOA4ff-W72r5gqPgpP";
        let check = |s: &str, chain: Chain| validate_address(chain, s).is_valid;
        assert!(check(main, Chain::Ton));
        assert!(check(&main.replace('-', "+"), Chain::Ton));
        assert!(check(test, Chain::TonTestnet));
        assert!(!check(test, Chain::Ton));
        assert!(!check(&"A".repeat(48), Chain::Ton));
        for i in 0..48 {
            let mut typo = main.as_bytes().to_vec();
            typo[i] = if typo[i] == b'A' { b'B' } else { b'A' };
            assert!(
                !check(std::str::from_utf8(&typo).unwrap(), Chain::Ton),
                "character {i}"
            );
        }
        use base64::Engine;
        let mut bytes = [0u8; 36];
        bytes[0] = 0x12; // Wrong tag with an otherwise correct checksum.
        let crc = crate::derivation::primitives::crc16_xmodem(&bytes[..34]);
        bytes[34..].copy_from_slice(&crc.to_be_bytes());
        assert!(!check(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes),
            Chain::Ton
        ));
        assert!(check(&format!("-1:{}", "ab".repeat(32)), Chain::Ton));
    }
}

#[cfg(test)]
mod a_sibling_networks_address_is_refused {
    use crate::registry::Chain;
    use monero_wallet::address::{AddressType, MoneroAddress, Network};

    const MNEMONIC: &str =
        "legal winner thank year wave sausage worth useful legal winner thank yellow";

    fn derive(chain: Chain) -> Option<String> {
        let path = crate::derivation::path::default_path_from_catalog(chain).ok()?;
        crate::derivation::dispatch::derive_for_chain(
            chain,
            MNEMONIC,
            &path,
            None,
            None,
            None,
            crate::derivation::types::Wants::ADDRESS,
        )
        .ok()?
        .address
    }

    /// Where a test network's address differs from its mainnet's, each
    /// network's validator refuses the other's: the address names a network,
    /// and a send to it on the wrong one pays nobody. (Cardano's, Kaspa's
    /// and Monero's validators read only the form, so either network's
    /// address passed on both.)
    #[test]
    fn where_the_address_names_its_network() {
        let mut compared = 0;
        let mut failures = Vec::new();
        for testnet in Chain::all().filter(|chain| chain.is_testnet()) {
            let mainnet = testnet.mainnet_counterpart();
            let (Some(on_testnet), Some(on_mainnet)) = (derive(testnet), derive(mainnet)) else {
                continue;
            };
            if on_testnet == on_mainnet {
                continue;
            }
            compared += 1;
            for (chain, address) in [(mainnet, &on_testnet), (testnet, &on_mainnet)] {
                if super::validate_address(chain, address).is_valid {
                    failures.push(format!("{} accepts {address}", chain.str_id()));
                }
            }
        }
        assert!(compared >= 14, "only {compared} pairs derived");
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// Monero's standard address, subaddress and integrated address pass on
    /// their own network only, a changed character fails the checksum, and
    /// a featured address is refused on either.
    #[test]
    fn monero() {
        let point = monero_wallet::ed25519::Point::from(
            curve25519_dalek::constants::ED25519_BASEPOINT_POINT,
        );
        let address = |network, kind| MoneroAddress::new(network, kind, point, point).to_string();
        for kind in [
            AddressType::Legacy,
            AddressType::Subaddress,
            AddressType::LegacyIntegrated([7; 8]),
        ] {
            let mainnet = address(Network::Mainnet, kind);
            let stagenet = address(Network::Stagenet, kind);
            assert!(super::validate_address(Chain::Monero, &mainnet).is_valid);
            assert!(super::validate_address(Chain::MoneroStagenet, &stagenet).is_valid);
            assert!(!super::validate_address(Chain::Monero, &stagenet).is_valid);
            assert!(!super::validate_address(Chain::MoneroStagenet, &mainnet).is_valid);
            let mut changed = mainnet.clone();
            let last = changed.pop().unwrap();
            changed.push(if last == 'a' { 'b' } else { 'a' });
            assert!(!super::validate_address(Chain::Monero, &changed).is_valid);
        }
        let featured = AddressType::Featured {
            subaddress: false,
            payment_id: None,
            guaranteed: true,
        };
        assert!(
            !super::validate_address(Chain::Monero, &address(Network::Mainnet, featured)).is_valid
        );
    }

    /// A Cardano address whose header names another network than its
    /// prefix, or whose length does not fit its type, is refused.
    #[test]
    fn cardano_header() {
        let encode = |hrp: &str, data: &[u8]| {
            bech32::encode::<bech32::Bech32>(bech32::Hrp::parse(hrp).unwrap(), data).unwrap()
        };
        let base = [[0x01].as_slice(), &[0x11; 56]].concat();
        assert!(super::validate_address(Chain::Cardano, &encode("addr", &base)).is_valid);
        let testnet_header = [[0x00].as_slice(), &[0x11; 56]].concat();
        assert!(
            !super::validate_address(Chain::Cardano, &encode("addr", &testnet_header)).is_valid
        );
        assert!(!super::validate_address(Chain::Cardano, &encode("addr", &base[..29])).is_valid);
        let enterprise = [[0x60].as_slice(), &[0x11; 28]].concat();
        assert!(
            super::validate_address(Chain::CardanoPreprod, &encode("addr_test", &enterprise))
                .is_valid
        );
        assert!(!super::validate_address(Chain::Cardano, &encode("stake", &enterprise)).is_valid);
        let upper = encode("addr", &base).to_ascii_uppercase();
        assert_eq!(
            super::validate_address(Chain::Cardano, &upper).normalized_value,
            Some(upper.to_ascii_lowercase())
        );
    }
}
