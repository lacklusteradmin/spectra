//! Account public keys: the extended public key at an account's depth
//! (`m/purpose'/coin'/account'`), in the encodings its network's wallets
//! write it (`Chain::account_key_versions`). Watching one watches the whole
//! account; no private key is ever involved.

use super::error::DerivationError;
use super::types::BitcoinScriptType;
use crate::registry::Chain;
use bitcoin::bip32::Xpub;

/// An account public key as a network reads it: the key, the script its
/// addresses pay, and the text stored for it.
pub(crate) struct AccountKey {
    pub key: Xpub,
    pub script: BitcoinScriptType,
    /// The key as written, or a descriptor in the one spelling
    /// `multisig::Cosigner::expression` writes, with its checksum.
    pub canonical: String,
}

/// `text` as an account public key on `chain`, refused unless it is one of
/// the network's encodings, decodes with a valid checksum and public key,
/// and sits at an account's depth under a hardened account index. On a
/// network that reads descriptors it may be one: `pkh`, `sh(wpkh)`, `wpkh`
/// or `tr` of one such key that names its origin, for a script the
/// network's phrase wallets pay. A descriptor is the only way to watch a
/// Taproot account, which has no encoding of its own.
pub(crate) fn parse(chain: Chain, text: &str) -> Result<AccountKey, DerivationError> {
    let text = text.trim();
    if text.contains('(') {
        return descriptor(chain, text);
    }
    let (key, version) = super::bip32::decode_xpub(text).map_err(|_| {
        DerivationError::refused(
            "Not an account public key %@ reads.",
            [chain.chain_display_name()],
        )
    })?;
    let Some(version) = chain
        .account_key_versions()
        .iter()
        .find(|known| known.version == version)
        .copied()
    else {
        // The same family's other network writes it: say which mistake it is.
        let sibling = Chain::all().any(|other| {
            other != chain
                && other.mainnet_counterpart() == chain.mainnet_counterpart()
                && other
                    .account_key_versions()
                    .iter()
                    .any(|known| known.version == version)
        });
        return Err(if sibling {
            DerivationError::invalid("Account public key belongs to a different network.")
        } else {
            DerivationError::refused(
                "Not an account public key %@ reads.",
                [chain.chain_display_name()],
            )
        });
    };
    at_account_depth(&key)?;
    Ok(AccountKey {
        key,
        script: version.script,
        canonical: text.to_string(),
    })
}

fn at_account_depth(key: &Xpub) -> Result<(), DerivationError> {
    if key.depth != 3 || key.child_number.is_normal() {
        return Err(DerivationError::invalid(
            "An account public key is the key at an account's depth: m/purpose'/coin'/account'.",
        ));
    }
    Ok(())
}

/// A single-key descriptor, read as `parse` says.
fn descriptor(chain: Chain, text: &str) -> Result<AccountKey, DerivationError> {
    use super::multisig::{checked_body, network_kind, parse_key, with_checksum};
    const FORMS: [(&str, &str, BitcoinScriptType); 4] = [
        ("pkh(", ")", BitcoinScriptType::P2pkh),
        ("sh(wpkh(", "))", BitcoinScriptType::P2shP2wpkh),
        ("wpkh(", ")", BitcoinScriptType::P2wpkh),
        ("tr(", ")", BitcoinScriptType::P2tr),
    ];
    if !chain.reads_descriptors() {
        return Err(DerivationError::refused(
            "Not an account public key %@ reads.",
            [chain.chain_display_name()],
        ));
    }
    let body = checked_body(text)?;
    let not_one = || {
        DerivationError::refused(
            "A watched account on %@ is pkh, sh(wpkh), wpkh or tr of one key that names its origin, followed by /<0;1>/* or /0/*.",
            [chain.chain_display_name()],
        )
    };
    let (open, close, script, inner) = FORMS
        .iter()
        .find_map(|(open, close, script)| {
            let inner = body.strip_prefix(open)?.strip_suffix(close)?;
            Some((*open, *close, *script, inner))
        })
        .ok_or_else(not_one)?;
    let cosigner = parse_key(inner, network_kind(chain)).ok_or_else(not_one)?;
    let paid = chain.derivation_profiles().into_iter().any(|profile| {
        chain
            .derivation_profile_path(profile, 0)
            .is_some_and(|path| super::dispatch::script_type_for_path(&path) == script)
    });
    if !paid {
        return Err(DerivationError::refused(
            "%@ wallets do not pay %@ outputs.",
            [chain.chain_display_name(), open.trim_end_matches('(')],
        ));
    }
    at_account_depth(&cosigner.key)?;
    Ok(AccountKey {
        key: cosigner.key,
        script,
        canonical: with_checksum(format!("{open}{}{close}", cosigner.expression())),
    })
}

/// Whether two account public keys are one account, whatever encoding each
/// was written in: the same key and chain code at the same place.
pub(crate) fn same_account(chain: Chain, a: &str, b: &str) -> bool {
    let identity = |text: &str| {
        parse(chain, text)
            .ok()
            .map(|account| account.key)
            .map(|key| (key.public_key, key.chain_code, key.depth, key.child_number))
    };
    let cardano = |text: &str| super::cardano::CardanoAccountKey::parse(text).ok();
    identity(a).is_some_and(|a| Some(a) == identity(b))
        || cardano(a).is_some_and(|a| Some(a) == cardano(b))
}

/// The account's first receive address, `0/0`, as `chain` encodes it.
pub(crate) fn first_receive_address(chain: Chain, text: &str) -> Result<String, DerivationError> {
    let account = parse(chain, text)?;
    let child = super::bip32::derive_public(&account.key, &[0, 0])?;
    chain.encode_discovery_address(&child.public_key, account.script)
}

#[cfg(test)]
#[path = "tests/account_key.rs"]
mod tests;
