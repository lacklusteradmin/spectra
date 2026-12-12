//! A wallet's keys, exported in the forms other wallets import.
//!
//! Revealing the phrase was the only way out; a key-imported wallet, which
//! has no phrase, could not leave at all. Each export here is written the way
//! its network's wallets read it — WIF, a Solana keypair, an `S…` seed, a
//! zpub — and reads back through Spectra's own import as the same wallet.
//! What another wallet needs only to watch is here too: an account's public
//! key, and Monero's view key. Both expose the whole history, so a front end
//! gates every export as it gates the phrase.

use super::*;
use crate::derivation::setup::WalletSecretFormat;
use crate::store::state::{WalletSigning, WalletState};

/// One thing a wallet's keys can be exported as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum WalletKeyKind {
    /// The key the wallet signs with, in its network's own encoding.
    PrivateKey,
    /// Monero's private spend key: with the view key and the address, the
    /// whole wallet.
    MoneroSpendKey,
    /// Monero's private view key: with the address, a view-only wallet.
    MoneroViewKey,
    /// The account's extended public key, which watches every address of
    /// the account.
    AccountPublicKey,
    /// A Zcash account's unified full viewing key (ZIP-316): a watched
    /// wallet that sees what the account receives and spends, shielded and
    /// transparent, and spends nothing.
    ZcashViewingKey,
}

/// One exported key, and the encoding it is written in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WalletKeyExport {
    pub kind: WalletKeyKind,
    pub format: crate::derivation::setup::WalletSecretFormatNote,
    pub value: String,
}

/// What `wallet`'s keys can be exported as.
///
/// A phrase wallet on a network that spreads its funds over many addresses
/// (the account-discovery UTXO chains) has no one key that holds them, so
/// it exports its account's public key where the network takes one, and
/// otherwise only its phrase. Nor does a Cardano phrase wallet's payment
/// key: its base address names the account's stake key too, so it exports
/// only its phrase. Nor does a Substrate phrase wallet whose path has a soft
/// junction, which derives a key no seed gives (`derives_importable_seed`).
/// Nor does an Algorand BIP-39 wallet, whose ARC-52 key is an extended key
/// no Algorand key format holds; a 25-word mnemonic's is its seed.
/// An account key is exported where its network has an encoding for the
/// script the wallet uses, or reads descriptors: a Taproot account, which
/// has no encoding, is exported as a `tr` descriptor. Never for a path no
/// profile names.
pub(crate) fn exportable_keys(wallet: &WalletState) -> Vec<WalletKeyKind> {
    let chain = wallet.chain_id;
    let shielded = super::zcash_shielded::shielded_account(wallet).ok();
    match wallet.signing {
        WalletSigning::WatchOnly
            if shielded == Some(super::zcash_shielded::ShieldedAccount::ViewingKey) =>
        {
            vec![WalletKeyKind::ZcashViewingKey]
        }
        WalletSigning::WatchOnly => {
            if wallet.xpub.is_some() && chain.accepts_account_xpub() {
                vec![WalletKeyKind::AccountPublicKey]
            } else {
                Vec::new()
            }
        }
        _ if chain.scans_for_balance() => {
            vec![WalletKeyKind::MoneroSpendKey, WalletKeyKind::MoneroViewKey]
        }
        WalletSigning::PrivateKey { .. } => vec![WalletKeyKind::PrivateKey],
        WalletSigning::SeedPhrase { .. } => [
            (
                !chain.uses_account_utxo()
                    && !chain.phrase_address_has_stake_key()
                    && !(chain.mainnet_counterpart() == crate::registry::Chain::Algorand
                        && wallet.derivation_path.is_some())
                    && (!chain.derives_along_junctions()
                        || crate::derivation::substrate_path::derives_importable_seed(
                            wallet.derivation_path.as_deref().unwrap_or_default(),
                            wallet.derivation_flags.uniform_expansion,
                        )),
                WalletKeyKind::PrivateKey,
            ),
            (
                account_key_export(wallet).is_some(),
                WalletKeyKind::AccountPublicKey,
            ),
            (shielded.is_some(), WalletKeyKind::ZcashViewingKey),
        ]
        .into_iter()
        .filter_map(|(offered, kind)| offered.then_some(kind))
        .collect(),
    }
}

/// How an account key on `wallet`'s path is written: its network's first
/// encoding for the script the path's profile pays
/// (`Chain::account_key_versions`), else a descriptor where the network
/// reads one (Taproot). `None` where the network takes neither, or the path
/// is no profile's.
fn account_key_export(wallet: &WalletState) -> Option<AccountKeyExport> {
    let chain = wallet.chain_id;
    let path = wallet.derivation_path.clone()?;
    crate::derivation::path::derivation_profile_of_path(chain, &path)?;
    let script = crate::derivation::dispatch::script_type_for_path(&path);
    chain
        .account_key_versions()
        .iter()
        .find(|version| version.script == script)
        .map(|version| AccountKeyExport::Version(version.version))
        .or_else(|| {
            chain
                .reads_descriptors()
                .then_some(AccountKeyExport::Descriptor)
        })
}

/// How a phrase wallet's account key is written.
enum AccountKeyExport {
    /// In the network's encoding with this version.
    Version([u8; 4]),
    /// As a single-key descriptor.
    Descriptor,
}

#[uniffi::export(async_runtime = "tokio")]
impl WalletService {
    /// What the wallet's keys can be exported as. Reads no secret.
    pub async fn wallet_key_exports(
        &self,
        wallet_id: String,
    ) -> Result<Vec<WalletKeyKind>, SpectraBridgeError> {
        Ok(exportable_keys(&self.stored_wallet(&wallet_id).await?))
    }

    /// One of the wallet's keys, written as its network's wallets import it.
    /// Opens the wallet's seal with its password where the key is derived
    /// from the secret; a watched account key needs none.
    pub async fn export_wallet_key(
        &self,
        wallet_id: String,
        kind: WalletKeyKind,
        password: Option<String>,
    ) -> Result<WalletKeyExport, SpectraBridgeError> {
        let wallet = self.stored_wallet(&wallet_id).await?;
        if !exportable_keys(&wallet).contains(&kind) {
            return Err(SpectraBridgeError::invalid(
                "This wallet's keys cannot be exported that way.",
            ));
        }
        let chain = wallet.chain_id;
        let password = password.map(zeroize::Zeroizing::new);
        let password = password.as_deref().map(String::as_str);
        let store = || self.secrets();
        let (format, value) = match (wallet.signing, kind) {
            (WalletSigning::WatchOnly, WalletKeyKind::ZcashViewingKey) => (
                WalletSecretFormat::ZcashViewingKey,
                crate::secrets::wallet::load_scan_key(&*store()?, &wallet.id)?
                    .ok_or_else(|| SpectraBridgeError::failure("The viewing key is missing"))?,
            ),
            (WalletSigning::WatchOnly, _) => {
                let key = wallet.xpub.clone().unwrap_or_default();
                let format = if key.contains('(') {
                    WalletSecretFormat::AccountDescriptor
                } else {
                    WalletSecretFormat::AccountXpub
                };
                (format, zeroize::Zeroizing::new(key))
            }
            (
                WalletSigning::PrivateKey { .. },
                WalletKeyKind::MoneroSpendKey | WalletKeyKind::MoneroViewKey,
            ) => {
                let key =
                    crate::secrets::wallet::load_private_key(&*store()?, &wallet.id, password)?;
                let keys = crate::derivation::dispatch::derive_from_private_key(
                    chain,
                    key.to_string(),
                    false,
                    false,
                )?
                .private_key_hex
                .unwrap_or_default();
                monero_key(kind, &keys)
            }
            (WalletSigning::PrivateKey { .. }, _) => {
                let key =
                    crate::secrets::wallet::load_private_key(&*store()?, &wallet.id, password)?;
                export_private_key(chain, &key)?
            }
            (WalletSigning::SeedPhrase { .. }, kind) => {
                let crate::secrets::wallet::Mnemonic { phrase, overrides } =
                    crate::secrets::wallet::load_mnemonic(&*store()?, &wallet.id, password)?;
                let overrides = &overrides.0;
                match kind {
                    WalletKeyKind::ZcashViewingKey => {
                        let super::zcash_shielded::ShieldedAccount::Seed(account) =
                            super::zcash_shielded::shielded_account(&wallet)?
                        else {
                            return Err(SpectraBridgeError::failure(
                                "This wallet has no seeded shielded account",
                            ));
                        };
                        let seed = crate::derivation::primitives::derive_bip39_seed(
                            &phrase,
                            overrides.passphrase.as_deref().unwrap_or_default(),
                            0,
                            None,
                            None,
                        )?;
                        (
                            WalletSecretFormat::ZcashViewingKey,
                            zeroize::Zeroizing::new(crate::derivation::zcash::seed_viewing_key(
                                chain, &*seed, account,
                            )?),
                        )
                    }
                    WalletKeyKind::MoneroSpendKey | WalletKeyKind::MoneroViewKey => {
                        let keys = crate::derivation::monero::derive_from_seed_phrase(
                            chain,
                            &phrase,
                            crate::derivation::types::Wants::PRIVATE_KEY,
                        )?
                        .private_key_hex
                        .unwrap_or_default();
                        monero_key(kind, &keys)
                    }
                    WalletKeyKind::AccountPublicKey => {
                        let path = wallet.derivation_path.as_deref().unwrap_or_default();
                        match account_key_export(&wallet).ok_or_else(|| {
                            SpectraBridgeError::failure("This wallet has no account key")
                        })? {
                            AccountKeyExport::Version(version) => {
                                let account =
                                    super::address_discovery::UtxoDerivation::account_private_key(
                                        chain, &phrase, path, overrides,
                                    )?;
                                (
                                    WalletSecretFormat::AccountXpub,
                                    zeroize::Zeroizing::new(crate::derivation::bip32::encode_xpub(
                                        &bitcoin::bip32::Xpub::from_priv(
                                            secp256k1::SECP256K1,
                                            &account,
                                        ),
                                        version,
                                    )),
                                )
                            }
                            AccountKeyExport::Descriptor => (
                                WalletSecretFormat::AccountDescriptor,
                                zeroize::Zeroizing::new(
                                    super::address_discovery::UtxoDerivation::account_descriptor(
                                        chain, &phrase, path, overrides,
                                    )?,
                                ),
                            ),
                        }
                    }
                    WalletKeyKind::PrivateKey => {
                        let key = if chain.has_wallet_versions() {
                            let (secret, _) = crate::derivation::ton::ton_key_pair(
                                &phrase,
                                overrides.passphrase.as_deref(),
                            )?;
                            zeroize::Zeroizing::new(hex::encode(*secret))
                        } else {
                            let derived = crate::derivation::dispatch::derive_for_chain(
                                chain,
                                &phrase,
                                wallet.derivation_path.as_deref().unwrap_or_default(),
                                overrides.passphrase.as_deref(),
                                overrides.hmac_key.as_deref(),
                                None,
                                crate::derivation::types::Wants::PRIVATE_KEY,
                            )?;
                            derived.private_key_hex.unwrap_or_default()
                        };
                        export_private_key(chain, &key)?
                    }
                }
            }
        };
        Ok(WalletKeyExport {
            kind,
            format: format.into(),
            value: value.to_string(),
        })
    }
}

/// The half of a Monero wallet's private key (spend ‖ view, in hex) `kind`
/// names, in the format each is imported in.
fn monero_key(kind: WalletKeyKind, keys: &str) -> (WalletSecretFormat, zeroize::Zeroizing<String>) {
    let (format, half) = if kind == WalletKeyKind::MoneroSpendKey {
        (WalletSecretFormat::MoneroSpendKey, keys.get(..64))
    } else {
        (WalletSecretFormat::MoneroViewKey, keys.get(64..))
    };
    (
        format,
        zeroize::Zeroizing::new(half.unwrap_or_default().to_string()),
    )
}

/// A key in hex, written in its network's export encoding.
fn export_private_key(
    chain: Chain,
    key_hex: &str,
) -> Result<(WalletSecretFormat, zeroize::Zeroizing<String>), SpectraBridgeError> {
    let format = crate::derivation::key_formats::export_format(chain);
    let value = crate::derivation::key_formats::encode_private_key(chain, format, key_hex)?;
    Ok((format, value))
}

#[cfg(test)]
#[path = "tests/wallet_keys.rs"]
mod tests;
