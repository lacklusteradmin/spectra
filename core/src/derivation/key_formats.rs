//! Each chain's own private-key encodings, read into the hex key derivation
//! takes.
//!
//! Wallets export keys in their chain's format, not as bare hex: WIF on the
//! Bitcoin family, a base58 or JSON 64-byte keypair on Solana, an `S…` secret
//! seed on Stellar, `suiprivkey1…` on Sui, AIP-80 on Aptos, `ed25519:…` on
//! NEAR, `edsk…` on Tezos and DER hex on Hedera. Every check here refuses before anything is
//! sealed: a WIF for another
//! network or for an uncompressed key, and a keypair whose public half is not
//! its secret's. Vectors from each chain's own SDK are in
//! `core/tests/fixtures/private-key-formats.json`.

use ed25519_dalek::SigningKey;
use zeroize::Zeroizing;

use crate::derivation::error::DerivationError;
use crate::derivation::setup::WalletSecretFormat;
use crate::registry::Chain;

/// The key in `input`, in whichever of `chain`'s private-key formats it is
/// written, as lowercase hex: 32 bytes, or Cardano's 64.
pub(crate) fn parse_private_key(
    chain: Chain,
    input: &str,
) -> Result<Zeroizing<String>, DerivationError> {
    let input = input.trim();
    for format in &chain.private_key_formats() {
        if let Some(read) = read(*format, chain, input) {
            return read;
        }
    }
    Err(DerivationError::refused(
        "This is not a private key %@ takes.",
        [chain.chain_display_name()],
    ))
}

/// Whether `raw_value` is a private key `chain` takes: the yes-or-no a key
/// editor asks as it is typed, so no copy of the key crosses back.
#[uniffi::export]
pub fn is_valid_private_key(chain: Chain, raw_value: String) -> bool {
    parse_private_key(chain, &raw_value).is_ok()
}

/// `None` when `input` is not written in `format` at all; `Some(Err)` when it
/// is, but is not a key this chain can use.
fn read(
    format: WalletSecretFormat,
    chain: Chain,
    input: &str,
) -> Option<Result<Zeroizing<String>, DerivationError>> {
    match format {
        WalletSecretFormat::HexSecret32 => hex_key(input, 32).map(Ok),
        WalletSecretFormat::CardanoExtendedKey => hex_key(input, 64).map(Ok),
        WalletSecretFormat::MoneroSpendKey => hex_key(input, 32).map(|key| {
            let bytes: [u8; 32] = hex::decode(key.as_str())
                .ok()
                .and_then(|bytes| bytes.try_into().ok())
                .unwrap_or_default();
            // wallet2 reduces a key it is given; one that is not reduced
            // already was never a wallet's spend key.
            if bool::from(curve25519_dalek::Scalar::from_canonical_bytes(bytes).is_some())
                && bytes != [0; 32]
            {
                Ok(key)
            } else {
                Err(DerivationError::refused(
                    "This is not a private key %@ takes.",
                    [chain.chain_display_name()],
                ))
            }
        }),
        WalletSecretFormat::Wif => wif(chain, input),
        WalletSecretFormat::SolanaKeypair => solana_keypair(input),
        WalletSecretFormat::StellarSecretSeed => stellar_secret_seed(input),
        WalletSecretFormat::SuiPrivateKey => sui_private_key(input),
        WalletSecretFormat::AptosPrivateKey => {
            let rest = input.strip_prefix("ed25519-priv-")?;
            Some(hex_key(rest, 32).ok_or_else(|| {
                DerivationError::invalid("An AIP-80 Aptos key holds 32 bytes of hex.")
            }))
        }
        WalletSecretFormat::NearSecretKey => near_secret_key(input),
        WalletSecretFormat::TezosSecretKey => tezos_secret_key(input),
        WalletSecretFormat::StarknetPrivateKey => starknet_private_key(input),
        WalletSecretFormat::HederaPrivateKey => {
            super::hedera::HederaPrivateKey::from_der_hex(input).map(|key| Ok(key?.der_hex()))
        }
        _ => None,
    }
}

/// `bytes` bytes of hex, with or without `0x`, lowercased.
fn hex_key(input: &str, bytes: usize) -> Option<Zeroizing<String>> {
    let digits = input
        .strip_prefix("0x")
        .or_else(|| input.strip_prefix("0X"))
        .unwrap_or(input);
    (digits.len() == bytes * 2 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| Zeroizing::new(digits.to_ascii_lowercase()))
}

/// Base58Check: version, 32-byte key, and `0x01` for a compressed key.
fn wif(chain: Chain, input: &str) -> Option<Result<Zeroizing<String>, DerivationError>> {
    let expected = chain.wif_version()?;
    let payload = Zeroizing::new(bs58::decode(input).with_check(None).into_vec().ok()?);
    let compressed = match payload.len() {
        34 if payload[33] == 0x01 => true,
        33 => false,
        _ => return None,
    };
    Some(if payload[0] != expected {
        Err(DerivationError::refused(
            "This key is not for %@.",
            [chain.chain_display_name()],
        ))
    } else if !compressed {
        // An uncompressed key owns a different address; compressing it would
        // import a wallet the key's own address does not belong to.
        Err(DerivationError::invalid(
            "This WIF is for an uncompressed key, which Spectra does not sign with.",
        ))
    } else {
        Ok(Zeroizing::new(hex::encode(&payload[1..33])))
    })
}

/// The secret half of a `secret ‖ public` ed25519 keypair, refused when the
/// public half is not the secret's.
fn ed25519_pair(pair: &[u8]) -> Result<Zeroizing<String>, DerivationError> {
    let secret: [u8; 32] = pair[..32]
        .try_into()
        .map_err(|_| DerivationError::invalid("A keypair holds 64 bytes."))?;
    let secret = Zeroizing::new(secret);
    if SigningKey::from_bytes(&secret).verifying_key().as_bytes() != &pair[32..] {
        return Err(DerivationError::invalid(
            "This keypair's public key does not belong to its secret key.",
        ));
    }
    Ok(Zeroizing::new(hex::encode(*secret)))
}

/// A Solana keypair: 64 bytes in base58, as wallets export it, or as the JSON
/// byte array the Solana CLI keeps.
fn solana_keypair(input: &str) -> Option<Result<Zeroizing<String>, DerivationError>> {
    let bytes = Zeroizing::new(if input.starts_with('[') {
        serde_json::from_str::<Vec<u8>>(input).ok()?
    } else {
        bs58::decode(input).into_vec().ok()?
    });
    (bytes.len() == 64).then(|| ed25519_pair(&bytes))
}

/// A Stellar secret seed: StrKey version `18 << 3` (`S…`), 32 bytes, and a
/// little-endian CRC-16/XMODEM.
fn stellar_secret_seed(input: &str) -> Option<Result<Zeroizing<String>, DerivationError>> {
    if !input.starts_with('S') || input.len() != 56 {
        return None;
    }
    let decoded = Zeroizing::new(data_encoding::BASE32_NOPAD.decode(input.as_bytes()).ok()?);
    if decoded.len() != 35 || decoded[0] != 18 << 3 {
        return None;
    }
    const CRC: crc::Crc<u16> = crc::Crc::<u16>::new(&crc::CRC_16_XMODEM);
    Some(
        if CRC.checksum(&decoded[..33]).to_le_bytes() == decoded[33..] {
            Ok(Zeroizing::new(hex::encode(&decoded[1..33])))
        } else {
            Err(DerivationError::invalid(
                "This Stellar secret seed's checksum does not match.",
            ))
        },
    )
}

/// A Sui key: bech32 `suiprivkey`, a scheme flag and 32 bytes. Sui wallets
/// here are ed25519, flag 0.
fn sui_private_key(input: &str) -> Option<Result<Zeroizing<String>, DerivationError>> {
    if !input.starts_with("suiprivkey1") {
        return None;
    }
    let (hrp, data) = bech32::decode(input).ok()?;
    if hrp.as_str() != "suiprivkey" || data.len() != 33 {
        return None;
    }
    let data = Zeroizing::new(data);
    Some(if data[0] == 0x00 {
        Ok(Zeroizing::new(hex::encode(&data[1..])))
    } else {
        Err(DerivationError::invalid(
            "This Sui key is not an Ed25519 key, the scheme Spectra's Sui wallets use.",
        ))
    })
}

/// A NEAR key string: `ed25519:` and the base58 `secret ‖ public` keypair.
fn near_secret_key(input: &str) -> Option<Result<Zeroizing<String>, DerivationError>> {
    let encoded = input.strip_prefix("ed25519:")?;
    let bytes = Zeroizing::new(bs58::decode(encoded).into_vec().ok()?);
    (bytes.len() == 64).then(|| ed25519_pair(&bytes))
}

/// A Tezos `edsk…` key. Another scheme's key or an encrypted one is
/// refused by name rather than read as no key at all: Spectra's Tezos
/// wallets are tz1 accounts, which sign with an unencrypted Ed25519 key.
fn tezos_secret_key(input: &str) -> Option<Result<Zeroizing<String>, DerivationError>> {
    if ["spsk", "p2sk", "BLsk", "mdsk"]
        .iter()
        .any(|other| input.starts_with(other))
    {
        return Some(Err(DerivationError::invalid(
            "Spectra's Tezos wallets are tz1 accounts, which sign with an Ed25519 (edsk…) key.",
        )));
    }
    if input.starts_with("edesk") {
        return Some(Err(DerivationError::invalid(
            "This Tezos key is encrypted. Export it unencrypted (edsk…) to import it.",
        )));
    }
    Some(
        crate::derivation::tezos::read_secret_key(input)?
            .map(|seed| Zeroizing::new(hex::encode(*seed))),
    )
}

/// A Stark key of up to 64 hex digits, as 64; refused at zero and from the
/// curve order up.
fn starknet_private_key(input: &str) -> Option<Result<Zeroizing<String>, DerivationError>> {
    let digits = input
        .strip_prefix("0x")
        .or_else(|| input.strip_prefix("0X"))
        .unwrap_or(input);
    if digits.is_empty() || digits.len() > 64 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let key = Zeroizing::new(format!("{:0>64}", digits.to_ascii_lowercase()));
    let bytes = Zeroizing::new(hex::decode(key.as_str()).ok()?);
    Some(crate::derivation::starknet::private_key(&bytes).map(|_| key))
}

/// The encoding a key on `chain` is exported in: the chain's own, where its
/// wallets have one, or hex.
pub(crate) fn export_format(chain: Chain) -> WalletSecretFormat {
    chain
        .private_key_formats()
        .into_iter()
        .find(|format| *format != WalletSecretFormat::HexSecret32)
        .unwrap_or(WalletSecretFormat::HexSecret32)
}

/// `key_hex` written in `format` for `chain`: the inverse of
/// [`parse_private_key`], so an exported key reads back as itself.
pub(crate) fn encode_private_key(
    chain: Chain,
    format: WalletSecretFormat,
    key_hex: &str,
) -> Result<Zeroizing<String>, DerivationError> {
    let key = Zeroizing::new(hex::decode(key_hex).map_err(DerivationError::invalid)?);
    let seed = || -> Result<Zeroizing<[u8; 32]>, DerivationError> {
        let seed: [u8; 32] = key
            .as_slice()
            .try_into()
            .map_err(|_| DerivationError::invalid("Private key must be exactly 32 bytes"))?;
        Ok(Zeroizing::new(seed))
    };
    // An ed25519 keypair as wallets write it: the secret, then its public key.
    let pair = || -> Result<Zeroizing<Vec<u8>>, DerivationError> {
        let seed = seed()?;
        let mut pair = Zeroizing::new(seed.to_vec());
        pair.extend_from_slice(SigningKey::from_bytes(&seed).verifying_key().as_bytes());
        Ok(pair)
    };
    Ok(Zeroizing::new(match format {
        WalletSecretFormat::HexSecret32 | WalletSecretFormat::MoneroSpendKey => {
            hex::encode(*seed()?)
        }
        WalletSecretFormat::CardanoExtendedKey if key.len() == 64 => hex::encode(&*key),
        WalletSecretFormat::Wif => {
            let version = chain.wif_version().ok_or_else(|| {
                DerivationError::refused(
                    "This is not a private key %@ takes.",
                    [chain.chain_display_name()],
                )
            })?;
            // Compressed: the key Spectra signs with owns the compressed
            // key's address.
            let mut payload = Zeroizing::new(vec![version]);
            payload.extend_from_slice(&*seed()?);
            payload.push(0x01);
            bs58::encode(&*payload).with_check().into_string()
        }
        WalletSecretFormat::SolanaKeypair => bs58::encode(&*pair()?).into_string(),
        WalletSecretFormat::NearSecretKey => {
            format!("ed25519:{}", bs58::encode(&*pair()?).into_string())
        }
        WalletSecretFormat::StellarSecretSeed => {
            const CRC: crc::Crc<u16> = crc::Crc::<u16>::new(&crc::CRC_16_XMODEM);
            let mut payload = Zeroizing::new(vec![18 << 3]);
            payload.extend_from_slice(&*seed()?);
            let checksum = CRC.checksum(&payload).to_le_bytes();
            payload.extend_from_slice(&checksum);
            data_encoding::BASE32_NOPAD.encode(&payload)
        }
        WalletSecretFormat::SuiPrivateKey => {
            let mut payload = Zeroizing::new(vec![0x00]);
            payload.extend_from_slice(&*seed()?);
            bech32::encode::<bech32::Bech32>(bech32::Hrp::parse_unchecked("suiprivkey"), &payload)
                .map_err(DerivationError::invalid)?
        }
        WalletSecretFormat::AptosPrivateKey => {
            format!("ed25519-priv-0x{}", hex::encode(*seed()?))
        }
        WalletSecretFormat::TezosSecretKey => {
            crate::derivation::tezos::secret_key_string(&*seed()?).to_string()
        }
        // As Ready exports it: `0x` and 64 digits.
        WalletSecretFormat::StarknetPrivateKey => {
            crate::derivation::starknet::private_key(&key)?;
            format!("0x{}", hex::encode(&*key))
        }
        // Stored in the DER it is exported in.
        WalletSecretFormat::HederaPrivateKey => {
            super::hedera::stored_key(key_hex)?.der_hex().to_string()
        }
        _ => {
            return Err(DerivationError::refused(
                "This is not a private key %@ takes.",
                [chain.chain_display_name()],
            ));
        }
    }))
}

#[cfg(test)]
#[path = "tests/key_formats.rs"]
mod tests;
