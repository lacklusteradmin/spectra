//! Zcash transparent: t1… P2PKH base58check encoding
//! (2-byte version prefix). Every Zcash address form, shielded ones too, is
//! validated by `validation::address` through librustzcash.

use crate::derivation::bitcoin::{base58check_encode, hash160};

/// A Zcash transparent P2PKH address from its 2-byte version prefix and a
/// compressed public key.
pub(crate) fn zcash_p2pkh_addr(version: [u8; 2], pubkey: &secp256k1::PublicKey) -> String {
    let mut payload = vec![version[0], version[1]];
    payload.extend_from_slice(&hash160(&pubkey.serialize()));
    base58check_encode(&payload)
}

/// A Zcash account watched by its unified full viewing key (ZIP-316): the
/// key as Zcash encodes it, and the transparent account it names, as the
/// account public key its transparent funds are read by and the address
/// that key's first receive key pays, which is the wallet's.
pub(crate) struct ViewingKey {
    pub encoded: String,
    pub xpub: String,
    pub address: String,
}

/// `text` as a UFVK on `chain`'s network, with the transparent, Sapling and
/// Orchard parts a phrase wallet's account has. A key for the other network,
/// and one without those parts, is refused.
pub(crate) fn viewing_key(
    chain: crate::registry::Chain,
    text: &str,
) -> Result<ViewingKey, crate::derivation::error::DerivationError> {
    use crate::derivation::error::DerivationError;
    use zcash_keys::encoding::UnifiedDecodingError;
    use zcash_keys::keys::UnifiedFullViewingKey;
    let network = chain
        .zcash_network()
        .map_err(|error| DerivationError::invalid(error.to_string()))?;
    let text = text.trim();
    let key = UnifiedFullViewingKey::decode(&network, text).map_err(|error| match error {
        UnifiedDecodingError::NetworkMismatch { .. } => {
            DerivationError::invalid("That viewing key belongs to a different network.")
        }
        _ => DerivationError::refused(
            "Not a unified full viewing key %@ reads.",
            [chain.chain_display_name()],
        ),
    })?;
    let (Some(transparent), Some(_), Some(_)) = (key.p2pkh(), key.sapling(), key.orchard()) else {
        return Err(DerivationError::invalid(
            "A Zcash viewing key is watched with its transparent, Sapling and Orchard parts.",
        ));
    };
    // The UFVK keeps the account key's chain code and public key alone; the
    // depth, parent and index an xpub writes are librustzcash's placeholders
    // for an account key, which no address depends on.
    let serialized = transparent.serialize();
    let account = bitcoin::bip32::Xpub {
        network: if chain.is_testnet() {
            bitcoin::NetworkKind::Test
        } else {
            bitcoin::NetworkKind::Main
        },
        depth: 3,
        parent_fingerprint: bitcoin::bip32::Fingerprint::from([0xff; 4]),
        child_number: bitcoin::bip32::ChildNumber::Hardened { index: 0 },
        chain_code: bitcoin::bip32::ChainCode::from(
            <[u8; 32]>::try_from(&serialized[..32]).expect("a 32-byte chain code"),
        ),
        public_key: secp256k1::PublicKey::from_slice(&serialized[32..])
            .map_err(|error| DerivationError::invalid(error.to_string()))?,
    };
    let xpub = crate::derivation::bip32::encode_xpub(
        &account,
        if chain.is_testnet() {
            crate::derivation::bip32::XPUB_VERSION_TESTNET
        } else {
            crate::derivation::bip32::XPUB_VERSION_MAINNET
        },
    );
    let address = crate::derivation::account_key::first_receive_address(chain, &xpub)?;
    Ok(ViewingKey {
        encoded: key
            .encode(&network)
            .map_err(|error| DerivationError::invalid(error.to_string()))?,
        xpub,
        address,
    })
}

/// The unified full viewing key of the ZIP-32 account `seed` derives at
/// `account` on `chain`'s network: what a wallet watched by it scans.
pub(crate) fn seed_viewing_key(
    chain: crate::registry::Chain,
    seed: &[u8],
    account: u32,
) -> Result<String, crate::derivation::error::DerivationError> {
    use crate::derivation::error::DerivationError;
    let network = chain
        .zcash_network()
        .map_err(|error| DerivationError::invalid(error.to_string()))?;
    let account = zip32::AccountId::try_from(account)
        .map_err(|_| DerivationError::invalid("Invalid Zcash account"))?;
    zcash_keys::keys::UnifiedSpendingKey::from_seed(&network, seed, account)
        .map_err(|error| DerivationError::invalid(format!("Zcash key derivation: {error:?}")))?
        .to_unified_full_viewing_key()
        .encode(&network)
        .map_err(|error| DerivationError::invalid(error.to_string()))
}
