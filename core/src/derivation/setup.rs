//! The ways a wallet can be added on each network, and what each accepts.
//!
//! One answer for every front end: the app's network page lists these
//! methods, `spectra wallet methods` prints them, and `import_wallets` refuses
//! any import whose kind the chosen network does not offer. The per-network
//! facts are `registry::Chain`'s; this module only assembles them.

use serde::Serialize;

use crate::derivation::error::DerivationError;
use crate::derivation::import::WalletImportKind;
use crate::registry::Chain;

/// A way to add a wallet on a network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum WalletSetupMethod {
    /// Generate a new phrase and import it.
    CreatePhrase,
    /// Restore from an existing phrase.
    ImportPhrase,
    /// Add one account from its raw private key.
    ImportPrivateKey,
    /// Track addresses without keys, one wallet per address.
    WatchAddresses,
    /// Track a whole account from its extended public key.
    WatchAccountXpub,
    /// Scan what a wallet receives from its viewing key: a Monero wallet's
    /// address and private view key, a Zcash account's unified full viewing
    /// key.
    WatchViewKey,
    /// Watch a multisig account from its policy.
    WatchMultisig,
}

impl WalletSetupMethod {
    /// The method an import of `kind` uses. A phrase import is the one
    /// operation behind both creating and restoring; whether the phrase was
    /// just generated is the front end's knowledge, not core's.
    pub fn for_kind(kind: &WalletImportKind) -> Self {
        match kind {
            WalletImportKind::Phrase => Self::ImportPhrase,
            WalletImportKind::PrivateKey => Self::ImportPrivateKey,
            WalletImportKind::WatchAddresses { .. } => Self::WatchAddresses,
            WalletImportKind::WatchAccountXpub { .. } => Self::WatchAccountXpub,
            WalletImportKind::WatchViewKey { .. } => Self::WatchViewKey,
            WalletImportKind::WatchMultisig { .. } => Self::WatchMultisig,
        }
    }
}

/// One encoding a setup method accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum WalletSecretFormat {
    /// A BIP-39 phrase of 12, 15, 18, 21 or 24 words.
    Bip39Phrase,
    /// Monero's 25-word seed, in any of Monero's wordlists.
    MoneroPhrase,
    /// A 16-word Polyseed, in any of its wordlists.
    Polyseed,
    /// TON's own 24-word mnemonic, from the BIP-39 English list but not
    /// BIP-39.
    TonMnemonic,
    /// Algorand's 25-word mnemonic: one account's 32-byte Ed25519 key in
    /// 11-bit words of the BIP-39 English list and a checksum word, not
    /// BIP-39.
    AlgorandMnemonic,
    /// A 32-byte secret as 64 hex digits, with or without `0x`.
    HexSecret32,
    /// Cardano's 64-byte extended key (kL ‖ kR) as 128 hex digits.
    CardanoExtendedKey,
    /// Wallet Import Format: Base58Check of the network's version byte, the
    /// key and the compressed-key flag.
    Wif,
    /// A 64-byte `secret ‖ public` keypair in base58, or as the Solana CLI's
    /// JSON byte array.
    SolanaKeypair,
    /// A Stellar `S…` secret seed.
    StellarSecretSeed,
    /// A Sui `suiprivkey1…` key.
    SuiPrivateKey,
    /// An AIP-80 `ed25519-priv-0x…` Aptos key.
    AptosPrivateKey,
    /// A NEAR `ed25519:…` key string.
    NearSecretKey,
    /// A Tezos `edsk…` Ed25519 key, as Temple, Kukai, Umami and
    /// octez-client export it: the 32-byte seed or the 64-byte secret key.
    TezosSecretKey,
    /// A Stark private key: a field element as up to 64 hex digits, with or
    /// without `0x`, as Starknet wallets export it.
    StarknetPrivateKey,
    /// A Hedera private key in DER hex, as its wallets export it: PKCS#8
    /// naming Ed25519 (`302e…`) or secp256k1 (`3030…`).
    HederaPrivateKey,
    /// An address on the network.
    Address,
    /// A BIP-32 account public key: xpub, ypub or zpub, or tpub, upub or vpub
    /// on a test network.
    AccountXpub,
    /// A `pkh`, `sh(wpkh)`, `wpkh` or `tr` output descriptor of one account
    /// key that names its origin, where the network reads descriptors.
    AccountDescriptor,
    /// A Monero private view key, 64 hex digits.
    MoneroViewKey,
    /// A Zcash unified full viewing key (ZIP-316), `uview1…` or
    /// `uviewtest1…`.
    ZcashViewingKey,
    /// A Monero private spend key, 64 hex digits: the view key is derived
    /// from it.
    MoneroSpendKey,
    /// A `wsh(sortedmulti(k, …))` or, without SegWit, `sh(sortedmulti(k,
    /// …))` output descriptor whose keys name their origin.
    MultisigDescriptor,
    /// Sui's multisig public key as its SDK takes it: a threshold and
    /// weighted keys in Sui's base64 form.
    SuiMultisigPublicKey,
    /// An Aptos MultiKey as its SDK takes it: the signatures required and
    /// AIP-80 public keys.
    AptosMultiKey,
    /// A Cardano native script as cardano-cli writes it.
    CardanoNativeScript,
    /// A Substrate multisig: a threshold and its signatories' addresses.
    SubstrateMultisig,
}

impl WalletSecretFormat {
    /// Whether a phrase in this format is read with a passphrase: BIP-39's,
    /// or the password a TON mnemonic made with one needs. Monero's seeds and
    /// Algorand's mnemonic take none.
    pub fn takes_passphrase(self) -> bool {
        matches!(self, Self::Bip39Phrase | Self::TonMnemonic)
    }

    /// What the format looks like, in the words every front end shows. The
    /// text is the key a front end translates it by.
    pub fn note(self) -> &'static str {
        match self {
            Self::Bip39Phrase => "BIP-39 phrase, 12 to 24 words",
            Self::MoneroPhrase => "Monero seed, 25 words",
            Self::Polyseed => "Polyseed, 16 words",
            Self::TonMnemonic => "TON mnemonic, 24 words",
            Self::AlgorandMnemonic => "Algorand mnemonic, 25 words",
            Self::HexSecret32 => "32-byte key in hex",
            Self::CardanoExtendedKey => "64-byte extended key in hex",
            Self::Wif => "WIF",
            Self::SolanaKeypair => "Base58 or JSON keypair",
            Self::StellarSecretSeed => "Secret seed (S…)",
            Self::SuiPrivateKey => "suiprivkey1…",
            Self::AptosPrivateKey => "AIP-80 key (ed25519-priv-0x…)",
            Self::NearSecretKey => "Key string (ed25519:…)",
            Self::TezosSecretKey => "Secret key (edsk…)",
            Self::StarknetPrivateKey => "Stark key in hex",
            Self::HederaPrivateKey => "DER key in hex (302e… or 3030…)",
            Self::Address => "Addresses, one per line",
            Self::AccountXpub => "Account public key",
            Self::AccountDescriptor => "Output descriptor of one key, pkh(…), wpkh(…) or tr(…)",
            Self::MoneroViewKey => "Private view key, 64 hex digits",
            Self::ZcashViewingKey => "Unified full viewing key (uview…)",
            Self::MoneroSpendKey => "Private spend key, 64 hex digits",
            Self::MultisigDescriptor => "Output descriptor, sortedmulti(…)",
            Self::SuiMultisigPublicKey => {
                "Threshold and weighted public keys, as Sui's SDK takes them"
            }
            Self::AptosMultiKey => "Signatures required and public keys, as Aptos's SDK takes them",
            Self::CardanoNativeScript => "Native script, as cardano-cli writes it",
            Self::SubstrateMultisig => "Threshold and signatory addresses",
        }
    }
}

/// A format, with the words that describe it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WalletSecretFormatNote {
    pub format: WalletSecretFormat,
    /// [`WalletSecretFormat::note`].
    pub note: String,
}

impl From<WalletSecretFormat> for WalletSecretFormatNote {
    fn from(format: WalletSecretFormat) -> Self {
        Self {
            format,
            note: format.note().to_string(),
        }
    }
}

fn noted(formats: Vec<WalletSecretFormat>) -> Vec<WalletSecretFormatNote> {
    formats.into_iter().map(Into::into).collect()
}

/// A value a method asks for beside its secret or addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum WalletSetupField {
    /// Where a Monero wallet's scan starts. Optional: a Polyseed carries its
    /// birthday, and a 25-word seed otherwise scans from the start.
    RestoreHeight,
    /// A named account the key controls (NEAR's `alice.near`, Hedera's
    /// `0.0.N`), confirmed on the network at import. Optional: without it a
    /// NEAR wallet is the key's implicit account, and a Hedera wallet the
    /// one account the network finds holding the key.
    NamedAccount,
    /// The wallet contract a TON key holds its account under. Optional: W5
    /// unless the wallet being restored is an older version.
    TonWalletVersion,
    /// A Substrate derivation path of hard (`//`) and soft (`/`) junctions,
    /// as subkey and polkadot.js write it (`//polkadot//0`). Optional: none
    /// derives the phrase's root key.
    JunctionPath,
    /// The passphrase a phrase is read with: BIP-39's, or the password that
    /// opens a password-protected TON mnemonic. Optional: none reads the
    /// phrase without one.
    Passphrase,
    /// A custom master HMAC key, on the networks whose derivation takes one
    /// (`Chain::supports_derivation_hmac_override`). Optional: none uses the
    /// network's own.
    HmacKey,
}

/// One method a network offers, with the formats it accepts there, the
/// derivation profiles a phrase can take on it and the values it asks for
/// beside them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WalletSetupOption {
    pub method: WalletSetupMethod,
    pub formats: Vec<WalletSecretFormatNote>,
    /// The phrase methods' derivation profiles, default first, each with an
    /// account index; empty for every other method and on a chain that
    /// derives without a path.
    pub profiles: Vec<crate::catalog::chains::DerivationProfile>,
    pub fields: Vec<WalletSetupField>,
}

/// Everything a front end needs to offer the ways of adding a wallet on one
/// network, in the order to offer them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WalletSetupDescriptor {
    pub chain: Chain,
    pub options: Vec<WalletSetupOption>,
}

impl WalletSetupDescriptor {
    pub fn option(&self, method: WalletSetupMethod) -> Option<&WalletSetupOption> {
        self.options.iter().find(|option| option.method == method)
    }
}

/// The ways a wallet can be added on `chain`. Every network restores a
/// phrase, and creates one unless its accounts are created by a transaction;
/// the rest are offered where the network supports them.
#[uniffi::export]
pub fn wallet_setup_descriptor(chain: Chain) -> WalletSetupDescriptor {
    // A scanning chain asks where a restored wallet's scan starts; a created
    // one starts near now without asking.
    let restore_fields = if crate::catalog::restore_heights::takes_restore_height(chain) {
        vec![WalletSetupField::RestoreHeight]
    } else {
        Vec::new()
    };
    // A key may control a named account as well as its implicit one, and a
    // TON key one account per wallet version.
    let key_fields = if chain.supports_named_sender_accounts() {
        vec![WalletSetupField::NamedAccount]
    } else if chain.has_wallet_versions() {
        vec![WalletSetupField::TonWalletVersion]
    } else {
        Vec::new()
    };
    // A Substrate phrase derives along junctions rather than a profile.
    let path_fields = if chain.derives_along_junctions() {
        vec![WalletSetupField::JunctionPath]
    } else {
        Vec::new()
    };
    // The overrides a phrase is read with: a passphrase where its format
    // takes one, and a custom HMAC key where the network's derivation does.
    // A created TON mnemonic takes no password: Spectra creates none that
    // needs one.
    let overrides = |passphrase: bool| {
        let mut fields = Vec::new();
        if passphrase {
            fields.push(WalletSetupField::Passphrase);
        }
        if chain.supports_derivation_hmac_override() {
            fields.push(WalletSetupField::HmacKey);
        }
        fields
    };
    let created_passphrase = chain
        .created_phrase_formats()
        .contains(&WalletSecretFormat::Bip39Phrase);
    let mut options = Vec::new();
    // A new phrase holds no account where the network creates accounts by a
    // transaction: it would import as nothing.
    if !chain.finds_accounts_by_key() {
        options.push(WalletSetupOption {
            method: WalletSetupMethod::CreatePhrase,
            formats: noted(chain.created_phrase_formats()),
            profiles: chain.derivation_profiles(),
            fields: [path_fields.clone(), overrides(created_passphrase)].concat(),
        });
    }
    options.push(WalletSetupOption {
        method: WalletSetupMethod::ImportPhrase,
        formats: noted(chain.phrase_formats()),
        profiles: chain.derivation_profiles(),
        fields: [
            path_fields,
            overrides(chain.supports_derivation_passphrase()),
            restore_fields.clone(),
            key_fields.clone(),
        ]
        .concat(),
    });
    // A Monero spend key scans from a restore height as its phrase does.
    let key_restore_fields = if chain.watches_with_view_key() {
        restore_fields
    } else {
        Vec::new()
    };
    options.push(WalletSetupOption {
        method: WalletSetupMethod::ImportPrivateKey,
        formats: noted(chain.private_key_formats()),
        profiles: Vec::new(),
        fields: [key_fields, key_restore_fields].concat(),
    });
    if chain.supports_watch_only_import() {
        options.push(WalletSetupOption {
            method: WalletSetupMethod::WatchAddresses,
            formats: noted(vec![WalletSecretFormat::Address]),
            profiles: Vec::new(),
            fields: Vec::new(),
        });
    }
    if chain.accepts_account_xpub() {
        options.push(WalletSetupOption {
            method: WalletSetupMethod::WatchAccountXpub,
            formats: noted(
                std::iter::once(WalletSecretFormat::AccountXpub)
                    .chain(
                        chain
                            .reads_descriptors()
                            .then_some(WalletSecretFormat::AccountDescriptor),
                    )
                    .collect(),
            ),
            profiles: Vec::new(),
            fields: Vec::new(),
        });
    }
    if let Some(format) = chain.multisig_policy_format() {
        options.push(WalletSetupOption {
            method: WalletSetupMethod::WatchMultisig,
            formats: noted(vec![format]),
            profiles: Vec::new(),
            fields: Vec::new(),
        });
    }
    let view_key_formats = chain.view_key_formats();
    if !view_key_formats.is_empty() {
        options.push(WalletSetupOption {
            method: WalletSetupMethod::WatchViewKey,
            formats: noted(view_key_formats),
            profiles: Vec::new(),
            fields: vec![WalletSetupField::RestoreHeight],
        });
    }
    WalletSetupDescriptor { chain, options }
}

/// Refuse an import whose kind `chain` does not offer, naming the network.
pub(crate) fn check_offered(chain: Chain, kind: &WalletImportKind) -> Result<(), DerivationError> {
    let method = WalletSetupMethod::for_kind(kind);
    if wallet_setup_descriptor(chain).option(method).is_some() {
        return Ok(());
    }
    let template = match method {
        WalletSetupMethod::WatchAddresses => "%@ cannot be imported as watch-only.",
        WalletSetupMethod::WatchAccountXpub => "%@ does not take an account public key.",
        WalletSetupMethod::WatchViewKey => "%@ does not take a view key.",
        WalletSetupMethod::WatchMultisig => "%@ has no multisig wallets.",
        WalletSetupMethod::CreatePhrase => {
            "%@ accounts are created by a transaction: import the phrase or key of one."
        }
        // Every network restores a phrase and a key; the descriptor test
        // holds it.
        WalletSetupMethod::ImportPhrase | WalletSetupMethod::ImportPrivateKey => return Ok(()),
    };
    Err(DerivationError::refused(
        template,
        [chain.chain_display_name()],
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::derivation::import::{WalletImportCommit, WalletImportRequest};
    use crate::service::WalletService;
    use crate::store::wallet_domain::WalletDerivationOverrides;

    const PHRASE: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    fn commit(chain: Chain, kind: WalletImportKind) -> WalletImportCommit {
        WalletImportCommit {
            password: None,
            request: WalletImportRequest {
                wallet_name: String::new(),
                chain,
                kind,
            },
            derivation_path: None,
            derivation_overrides: Default::default(),
            seed_phrase: None,
            private_key: None,
            restore_height: None,
            named_account: None,
            ton_wallet_version: None,
            upgrade_wallet_id: None,
            created: false,
        }
    }

    /// A Hedera import reads its key's account from a mirror node: the test
    /// one holds an account for every key, on each network.
    pub(crate) async fn test_mirrors() -> Vec<crate::service::ChainEndpoints> {
        let mut mirrors = Vec::new();
        for chain in [Chain::Hedera, Chain::HederaTestnet] {
            mirrors.push(crate::service::ChainEndpoints {
                chain_id: chain,
                endpoints: vec![crate::api::hedera_mirror::test_mirror::url(chain).await],
                capabilities: vec![
                    crate::api::endpoint::EndpointCapability::Balance,
                    crate::api::endpoint::EndpointCapability::History,
                    crate::api::endpoint::EndpointCapability::Fee,
                    crate::api::endpoint::EndpointCapability::Verification,
                ],
            });
        }
        mirrors
    }

    pub(crate) async fn service() -> (std::sync::Arc<WalletService>, crate::test_support::TempPath)
    {
        let database = crate::test_support::temp_path("state.db");
        let service = WalletService::serving(test_mirrors().await).unwrap();
        service.set_secret_store(std::sync::Arc::new(
            crate::secrets::backends::InMemorySecretStore::new(),
        ));
        service.opened(database.string()).await.unwrap();
        (service, database)
    }

    /// A phrase in the chain's own format: BIP-39 for most, a documented
    /// Monero seed, a ton-crypto mnemonic.
    pub(crate) fn phrase(chain: Chain) -> &'static str {
        match chain.mainnet_counterpart() {
            Chain::Monero => {
                "tissue raking haunted huts afraid volcano howls liar egotistic befit rounded \
                 older bluntly imbalance pivot exotic tuxedo amaze mostly lukewarm macro vocal \
                 hounded biplane rounded"
            }
            Chain::Ton => {
                "tribe trick matter citizen jealous turtle flee evidence tired milk wisdom eager \
                 fancy mother gate worth fly wedding zero ski purchase evidence cycle public"
            }
            _ => PHRASE,
        }
    }

    /// The fixture for each method on `chain`, derived from one phrase so
    /// every network has one: the phrase itself, the key and address it
    /// derives, and for an account-xpub network the account's public key.
    pub(crate) fn fixture(chain: Chain, method: WalletSetupMethod) -> WalletImportCommit {
        let path = crate::derivation::path::default_path_from_catalog(chain).unwrap();
        let derived = crate::derivation::dispatch::derive_for_chain(
            chain,
            phrase(chain),
            &path,
            None,
            None,
            None,
            crate::derivation::types::Wants {
                address: true,
                public_key: false,
                private_key: true,
            },
        )
        .unwrap();
        match method {
            WalletSetupMethod::CreatePhrase | WalletSetupMethod::ImportPhrase => {
                let mut commit = commit(chain, WalletImportKind::Phrase);
                commit.created = method == WalletSetupMethod::CreatePhrase;
                commit.seed_phrase = Some(if commit.created {
                    crate::derivation::phrase::generate_seed_phrase(chain, None).unwrap()
                } else {
                    phrase(chain).to_string()
                });
                commit
            }
            WalletSetupMethod::ImportPrivateKey => {
                let mut commit = commit(chain, WalletImportKind::PrivateKey);
                // An Algorand BIP-39 account's key is an ARC-52 extended
                // key, which no Algorand key format holds; a raw key is the
                // seed a 25-word mnemonic holds (algosdk's, in
                // `algorand-vectors.json`).
                let key = if chain.mainnet_counterpart() == Chain::Algorand {
                    crate::derivation::algorand::seed_from_mnemonic(
                        "pluck impulse gesture kangaroo mechanic fan harsh friend kidney siege \
                         mandate average wise during rescue moral sign manual number boost \
                         between omit reopen absent series",
                    )
                    .map(|seed| hex::encode(*seed))
                    .ok()
                } else if chain.watches_with_view_key() {
                    // A Monero wallet's private key is spend ‖ view; its
                    // spend key is what is imported.
                    derived.private_key_hex.map(|key| key[..64].to_string())
                } else {
                    derived.private_key_hex.map(|key| key.to_string())
                };
                commit.private_key = Some(key.unwrap_or_else(|| "4c".repeat(32)));
                commit
            }
            // A Hedera key derives no address: the account the test mirror
            // holds for it is watched.
            WalletSetupMethod::WatchAddresses if chain.finds_accounts_by_key() => {
                let key = crate::derivation::hedera::HederaPublicKey::from_der_hex(
                    &derived.address.unwrap(),
                )
                .unwrap();
                commit(
                    chain,
                    WalletImportKind::WatchAddresses {
                        addresses: vec![crate::api::hedera_mirror::test_mirror::account_of(
                            &key.bytes,
                        )],
                    },
                )
            }
            WalletSetupMethod::WatchAddresses => commit(
                chain,
                WalletImportKind::WatchAddresses {
                    addresses: vec![derived.address.unwrap()],
                },
            ),
            WalletSetupMethod::WatchAccountXpub => {
                // The account's key in its network's own encoding; a chain
                // that takes no account key is offered a Bitcoin one, which
                // it must refuse.
                let xpub_chain = if chain.accepts_account_xpub() {
                    chain
                } else {
                    Chain::Bitcoin
                };
                let account =
                    crate::derivation::path::default_path_from_catalog(xpub_chain).unwrap();
                let key = crate::service::address_discovery::UtxoDerivation::account_private_key(
                    xpub_chain,
                    PHRASE,
                    &account,
                    &Default::default(),
                )
                .unwrap();
                let key = bitcoin::bip32::Xpub::from_priv(secp256k1::SECP256K1, &key);
                let script = crate::derivation::dispatch::script_type_for_path(&account);
                let version = xpub_chain
                    .account_key_versions()
                    .iter()
                    .find(|version| version.script == script)
                    .unwrap()
                    .version;
                commit(
                    chain,
                    WalletImportKind::WatchAccountXpub {
                        xpub: crate::derivation::bip32::encode_xpub(&key, version),
                    },
                )
            }
            WalletSetupMethod::WatchMultisig => commit(
                chain,
                WalletImportKind::WatchMultisig {
                    // Bitcoin's own where the network has none, which it
                    // must refuse.
                    policy: crate::derivation::multisig_policy::tests::policy_of_phrases(
                        if chain.multisig_policy_format().is_some() {
                            chain
                        } else {
                            Chain::Bitcoin
                        },
                    ),
                },
            ),
            // The phrase's account's viewing key on a Zcash network.
            WalletSetupMethod::WatchViewKey if chain.mainnet_counterpart() == Chain::Zcash => {
                commit(
                    chain,
                    WalletImportKind::WatchViewKey {
                        address: None,
                        view_key: crate::derivation::zcash::seed_viewing_key(
                            chain,
                            &*crate::derivation::primitives::derive_bip39_seed(
                                phrase(chain),
                                "",
                                0,
                                None,
                                None,
                            )
                            .unwrap(),
                            0,
                        )
                        .unwrap(),
                    },
                )
            }
            WalletSetupMethod::WatchViewKey => {
                // The phrase's view key on a Monero network; anywhere else
                // Monero's, which the network must refuse.
                let monero = if chain.watches_with_view_key() {
                    chain
                } else {
                    Chain::Monero
                };
                let private = crate::derivation::dispatch::derive_for_chain(
                    monero,
                    phrase(monero),
                    &crate::derivation::path::default_path_from_catalog(monero).unwrap(),
                    None,
                    None,
                    None,
                    crate::derivation::types::Wants::PRIVATE_KEY,
                )
                .unwrap()
                .private_key_hex
                .unwrap();
                let keys =
                    crate::derivation::monero::ViewKeys::from_private(monero, &private).unwrap();
                commit(
                    chain,
                    WalletImportKind::WatchViewKey {
                        address: Some(keys.address.to_string()),
                        view_key: hex::encode(*keys.view),
                    },
                )
            }
        }
    }

    const METHODS: [WalletSetupMethod; 7] = [
        WalletSetupMethod::CreatePhrase,
        WalletSetupMethod::ImportPhrase,
        WalletSetupMethod::ImportPrivateKey,
        WalletSetupMethod::WatchAddresses,
        WalletSetupMethod::WatchAccountXpub,
        WalletSetupMethod::WatchViewKey,
        WalletSetupMethod::WatchMultisig,
    ];

    /// The descriptor is honest: on every network, each method it offers
    /// imports a wallet, and each method it does not offer is refused before
    /// anything is stored.
    #[tokio::test]
    async fn every_offered_method_imports_and_every_other_is_refused() {
        for chain in Chain::all() {
            let descriptor = wallet_setup_descriptor(chain);
            let (service, _database) = service().await;
            for method in METHODS {
                let offered = descriptor.option(method).is_some();
                let before = service.app_state().await.wallets.len();
                let outcome = service.import_wallets(fixture(chain, method)).await;
                let after = service.app_state().await.wallets.len();
                if offered {
                    let outcome = outcome
                        .unwrap_or_else(|error| panic!("{chain} {method:?} refused: {error}"));
                    assert_eq!(outcome.wallets.len(), 1, "{chain} {method:?}");
                    assert_eq!(outcome.wallets[0].chain_id, chain);
                    assert_eq!(after, before + 1, "{chain} {method:?}");
                    // The fixtures share one phrase's address, so each method
                    // starts from an empty store rather than as a duplicate.
                    service
                        .apply_state_command(crate::store::state::StateCommand::RemoveWallet {
                            wallet_id: outcome.wallets[0].id.clone(),
                        })
                        .await
                        .unwrap();
                } else {
                    assert!(outcome.is_err(), "{chain} accepted {method:?}");
                    assert_eq!(after, before, "{chain} stored a refused {method:?}");
                }
            }
        }
    }

    /// Every profile a phrase method offers imports at a second account and
    /// stores that path — including on the account-UTXO chains, whose signer
    /// spends only the profiles it can rediscover — and a path on a chain
    /// that derives without one is refused rather than ignored.
    #[tokio::test]
    async fn every_offered_profile_imports_at_its_path() {
        for chain in Chain::all() {
            let descriptor = wallet_setup_descriptor(chain);
            let option = descriptor.option(WalletSetupMethod::ImportPhrase).unwrap();
            let (service, _database) = service().await;
            for profile in &option.profiles {
                let path = chain.derivation_profile_path(*profile, 1).unwrap();
                let mut commit = commit(chain, WalletImportKind::Phrase);
                commit.seed_phrase = Some(phrase(chain).to_string());
                commit.derivation_path = Some(path.clone());
                let outcome = service
                    .import_wallets(commit)
                    .await
                    .unwrap_or_else(|error| panic!("{chain} {profile:?} refused: {error}"));
                let wallet = &outcome.wallets[0];
                assert_eq!(wallet.derivation_path.as_deref(), Some(path.as_str()));
            }
            if option.profiles.is_empty() {
                let mut commit = commit(chain, WalletImportKind::Phrase);
                commit.seed_phrase = Some(phrase(chain).to_string());
                commit.derivation_path = Some("m/44'/0'/1'".into());
                assert!(service.import_wallets(commit).await.is_err(), "{chain}");
                assert!(service.app_state().await.wallets.is_empty(), "{chain}");
            }
        }
    }

    /// On every network and method, the preview shows the address the import
    /// then stores — for a watched account its key's first receive address —
    /// and previewing stores and seals nothing.
    #[tokio::test]
    async fn the_preview_is_the_address_the_import_stores() {
        for chain in Chain::all() {
            let descriptor = wallet_setup_descriptor(chain);
            let (service, _database) = service().await;
            for option in &descriptor.options {
                let preview = service
                    .preview_wallet_import(fixture(chain, option.method))
                    .await
                    .unwrap_or_else(|error| panic!("{chain} {:?}: {error}", option.method));
                assert!(service.app_state().await.wallets.is_empty(), "{chain}");
                if option.method == WalletSetupMethod::CreatePhrase {
                    // A created phrase is new each time; its preview is
                    // checked against itself below through ImportPhrase.
                    continue;
                }
                let outcome = service
                    .import_wallets(fixture(chain, option.method))
                    .await
                    .unwrap();
                let stored: Vec<String> = outcome
                    .wallets
                    .iter()
                    .map(|wallet| match wallet.address.as_deref() {
                        Some(address) => address.to_string(),
                        None => crate::derivation::account_key::first_receive_address(
                            chain,
                            wallet.xpub.as_deref().unwrap(),
                        )
                        .unwrap(),
                    })
                    .collect();
                assert_eq!(preview.addresses, stored, "{chain} {:?}", option.method);
                // Start each method from an empty store.
                for wallet in outcome.wallets {
                    service
                        .apply_state_command(crate::store::state::StateCommand::RemoveWallet {
                            wallet_id: wallet.id,
                        })
                        .await
                        .unwrap();
                }
            }
        }
    }

    #[test]
    fn every_network_offers_a_phrase_and_lists_formats_for_every_method() {
        for chain in Chain::all() {
            let descriptor = wallet_setup_descriptor(chain);
            // A new phrase holds no account where a transaction creates them.
            assert_eq!(
                descriptor.option(WalletSetupMethod::CreatePhrase).is_some(),
                !chain.finds_accounts_by_key(),
                "{chain}"
            );
            assert!(descriptor.option(WalletSetupMethod::ImportPhrase).is_some());
            for option in &descriptor.options {
                assert!(!option.formats.is_empty(), "{chain} {:?}", option.method);
            }
        }
    }

    /// A phrase format's note names the fewest and most words it takes, and
    /// a hex key's its length: the facts the reader checks a secret against
    /// are core's own.
    #[test]
    fn a_format_note_states_the_format_s_own_lengths() {
        for chain in Chain::all() {
            for option in wallet_setup_descriptor(chain).options {
                for noted in option.formats {
                    assert_eq!(noted.note, noted.format.note());
                    let counts = crate::derivation::phrase::word_counts(noted.format);
                    if let (Some(fewest), Some(most)) = (counts.first(), counts.last()) {
                        assert!(
                            noted.note.contains(&format!("{fewest} "))
                                && noted.note.contains(&format!("{most} words")),
                            "{:?}: {}",
                            noted.format,
                            noted.note
                        );
                    }
                }
            }
        }
        assert!(
            WalletSecretFormat::HexSecret32
                .note()
                .starts_with("32-byte")
        );
        assert!(
            WalletSecretFormat::CardanoExtendedKey
                .note()
                .starts_with("64-byte")
        );
    }

    #[test]
    fn a_testnet_offers_what_its_mainnet_offers() {
        for chain in Chain::all().filter(|chain| chain.is_testnet()) {
            let methods = |chain| {
                wallet_setup_descriptor(chain)
                    .options
                    .into_iter()
                    .map(|option| option.method)
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                methods(chain),
                methods(chain.mainnet_counterpart()),
                "{chain}"
            );
        }
    }

    /// A restored phrase on a network that scans (Monero, Zcash) asks where
    /// its scan starts, and so does a view key; a created phrase starts near
    /// now, and a private key, an address or a policy has no scan to place.
    #[test]
    fn only_a_restored_scanning_wallet_asks_for_a_restore_height() {
        let asks = |chain, method| {
            wallet_setup_descriptor(chain)
                .option(method)
                .is_some_and(|option| option.fields.contains(&WalletSetupField::RestoreHeight))
        };
        for chain in [Chain::Monero, Chain::Zcash, Chain::ZcashTestnet] {
            assert!(asks(chain, WalletSetupMethod::ImportPhrase), "{chain}");
        }
        assert!(asks(Chain::Monero, WalletSetupMethod::WatchViewKey));
        assert!(asks(
            Chain::MoneroStagenet,
            WalletSetupMethod::ImportPrivateKey
        ));
        assert!(!asks(Chain::Zcash, WalletSetupMethod::ImportPrivateKey));
        assert!(!asks(Chain::Bitcoin, WalletSetupMethod::ImportPhrase));
        for chain in Chain::all() {
            for option in wallet_setup_descriptor(chain).options {
                let restored_scan = match option.method {
                    WalletSetupMethod::ImportPhrase => {
                        crate::catalog::restore_heights::takes_restore_height(chain)
                    }
                    WalletSetupMethod::WatchViewKey => !chain.view_key_formats().is_empty(),
                    WalletSetupMethod::ImportPrivateKey => chain.watches_with_view_key(),
                    _ => false,
                };
                assert_eq!(
                    option.fields.contains(&WalletSetupField::RestoreHeight),
                    restored_scan,
                    "{chain} {:?}",
                    option.method
                );
            }
        }
    }

    /// A phrase option offers the overrides its phrase is read with, and no
    /// other option offers one. Monero's seeds take neither, a created TON or
    /// Algorand phrase no passphrase, and only Solana, Stellar and Polkadot
    /// an HMAC key.
    #[test]
    fn a_phrase_option_offers_the_overrides_it_takes() {
        use WalletSetupField::{HmacKey, Passphrase};
        use WalletSetupMethod::{CreatePhrase, ImportPhrase};
        let offers = |chain, method, field| {
            wallet_setup_descriptor(chain)
                .option(method)
                .is_some_and(|option| option.fields.contains(&field))
        };
        for method in [CreatePhrase, ImportPhrase] {
            for field in [Passphrase, HmacKey] {
                assert!(
                    !offers(Chain::Monero, method, field),
                    "{method:?} {field:?}"
                );
            }
            assert!(offers(Chain::Bitcoin, method, Passphrase));
            assert!(!offers(Chain::Bitcoin, method, HmacKey));
            assert!(offers(Chain::Solana, method, HmacKey));
        }
        for chain in [Chain::Ton, Chain::Algorand] {
            assert!(!offers(chain, CreatePhrase, Passphrase), "{chain}");
            assert!(offers(chain, ImportPhrase, Passphrase), "{chain}");
        }
        for chain in Chain::all() {
            for option in wallet_setup_descriptor(chain).options {
                if !matches!(option.method, CreatePhrase | ImportPhrase) {
                    assert!(
                        !option.fields.contains(&Passphrase) && !option.fields.contains(&HmacKey),
                        "{chain} {:?}",
                        option.method
                    );
                }
            }
        }
    }

    /// An override a phrase option does not offer is refused before anything
    /// is stored: a front end that hides it hides nothing that would work.
    #[tokio::test]
    async fn an_override_a_phrase_option_does_not_offer_is_refused() {
        for chain in Chain::all() {
            let descriptor = wallet_setup_descriptor(chain);
            let (service, _database) = service().await;
            for option in &descriptor.options {
                if !matches!(
                    option.method,
                    WalletSetupMethod::CreatePhrase | WalletSetupMethod::ImportPhrase
                ) {
                    continue;
                }
                for (field, overrides) in [
                    (
                        WalletSetupField::Passphrase,
                        WalletDerivationOverrides {
                            passphrase: Some("extra".into()),
                            hmac_key: None,
                        },
                    ),
                    (
                        WalletSetupField::HmacKey,
                        WalletDerivationOverrides {
                            passphrase: None,
                            hmac_key: Some("uniform".into()),
                        },
                    ),
                ] {
                    if option.fields.contains(&field) {
                        continue;
                    }
                    let mut commit = fixture(chain, option.method);
                    commit.derivation_overrides = overrides;
                    assert!(
                        service.import_wallets(commit).await.is_err(),
                        "{chain} {:?} took {field:?}",
                        option.method
                    );
                    assert!(service.app_state().await.wallets.is_empty(), "{chain}");
                }
            }
        }
    }
}
