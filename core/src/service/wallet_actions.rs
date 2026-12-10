//! What a wallet's page offers, for every front end.
//!
//! One answer from the wallet's network, its signing kind and what core
//! holds for it: the app's wallet page renders it, and `spectra wallet
//! actions` prints it. An action is listed only where core performs it, and
//! a watch-only wallet lists only what needs no key. Each action carries its
//! note, an English sentence a front end translates by its text, so every
//! front end says the same thing about it.

use super::*;
use crate::derivation::setup::{WalletSetupMethod, wallet_setup_descriptor};
use crate::store::state::{WalletSigning, WalletState};

/// Something a wallet's page offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum WalletAction {
    /// Send from this wallet.
    Send,
    /// A multisig account's signers and its spends: transactions to build,
    /// read, sign and submit with its other signers.
    Multisig,
    /// Show the address this wallet receives at.
    Receive,
    /// This wallet's transactions.
    History,
    /// Open the wallet's address on its network's explorer.
    OpenInExplorer,
    /// Give a watched wallet its keys from the phrase or key that holds its
    /// address, keeping its name and history.
    AddKeys,
    /// This wallet's staking positions, and staking from it.
    Stake,
    /// Scan blocks on this device for the wallet's funds (Monero).
    ScanBlocks,
    /// Import the key images a view-only wallet's own software exports, so
    /// it sees what it spent (Monero).
    ImportKeyImages,
    /// Make and check proofs that a transaction paid an address, that the
    /// wallet sent it, or what the wallet holds (Monero).
    Proofs,
    /// The addresses and coins behind the balance of an account-discovery
    /// UTXO wallet.
    Coins,
    /// Every token the wallet's address holds, and adding to the token list
    /// the ones it lacks.
    HeldTokens,
    /// The ERC-20 allowances an EVM wallet has granted, and revoking them.
    TokenApprovals,
    /// The ERC-721 and ERC-1155 tokens an EVM wallet holds, and sending one.
    Nfts,
    /// Dapps opened in the front end's browser and connected to the wallet
    /// through CIP-30: the sites it is connected to, and approving what
    /// they ask it to sign.
    Dapps,
    /// A Zcash wallet's shielded funds: scanning for them, the address that
    /// receives them, shielding transparent funds and sending.
    ShieldedFunds,
    /// A Litecoin wallet's MWEB funds: scanning for them, the stealth
    /// address that receives them, pegging transparent funds in and sending.
    MwebFunds,
    /// What the wallet's account on its network holds and needs beyond a
    /// balance: resources, a reserve, a contract, storage.
    NetworkAccount,
    /// A NEAR account's access keys, and deleting a function-call key.
    AccessKeys,
    /// The storage deposits NEAR token contracts hold for the account, and
    /// getting them back from tokens it no longer holds.
    TokenStorage,
    /// A Sui wallet's coin objects, and merging a type's objects into one.
    CoinObjects,
    /// A Solana wallet's empty token accounts, and closing them for their
    /// rent.
    TokenAccounts,
    /// An XRP Ledger or Stellar wallet's trust lines: the issued assets it
    /// can hold, trusting another, and removing an empty one.
    TrustLines,
    /// A test network's faucet page.
    GetTestCoins,
    /// Sign a message with the wallet's key to prove it holds its address,
    /// or check a signature.
    SignMessage,
    /// Check that a message was signed by the watched address.
    VerifyMessage,
    /// Add the wallet's key, or watched address, to another network as a
    /// wallet of its own.
    AddToNetwork,
    /// Change the wallet's name.
    Rename,
    /// Show the recovery phrase the wallet was created or restored from.
    RevealPhrase,
    /// Export the wallet's keys as other wallets import them.
    ExportKeys,
    /// Remove the wallet, its history and its keys.
    Delete,
}

/// Where on the page an action belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum WalletActionSection {
    /// Sending, receiving and the wallet's history: what every wallet does.
    Everyday,
    /// What the wallet's network adds.
    Network,
    /// The wallet itself: its name, its keys, deleting it.
    Manage,
}

impl WalletAction {
    /// Every action, in the order a wallet's page offers them.
    pub(crate) const ALL: [Self; 31] = [
        Self::Send,
        Self::Multisig,
        Self::Receive,
        Self::History,
        Self::OpenInExplorer,
        Self::AddKeys,
        Self::Stake,
        Self::ScanBlocks,
        Self::ImportKeyImages,
        Self::Proofs,
        Self::Coins,
        Self::HeldTokens,
        Self::TokenApprovals,
        Self::Nfts,
        Self::Dapps,
        Self::ShieldedFunds,
        Self::MwebFunds,
        Self::NetworkAccount,
        Self::AccessKeys,
        Self::TokenStorage,
        Self::CoinObjects,
        Self::TokenAccounts,
        Self::TrustLines,
        Self::GetTestCoins,
        Self::SignMessage,
        Self::VerifyMessage,
        Self::AddToNetwork,
        Self::Rename,
        Self::RevealPhrase,
        Self::ExportKeys,
        Self::Delete,
    ];

    pub fn section(self) -> WalletActionSection {
        match self {
            Self::Send | Self::Receive | Self::History => WalletActionSection::Everyday,
            Self::Multisig
            | Self::OpenInExplorer
            | Self::AddKeys
            | Self::Stake
            | Self::ScanBlocks
            | Self::ImportKeyImages
            | Self::Proofs
            | Self::Coins
            | Self::HeldTokens
            | Self::TokenApprovals
            | Self::Nfts
            | Self::Dapps
            | Self::ShieldedFunds
            | Self::MwebFunds
            | Self::NetworkAccount
            | Self::AccessKeys
            | Self::TokenStorage
            | Self::CoinObjects
            | Self::GetTestCoins
            | Self::TokenAccounts
            | Self::TrustLines
            | Self::SignMessage
            | Self::VerifyMessage => WalletActionSection::Network,
            Self::AddToNetwork
            | Self::Rename
            | Self::RevealPhrase
            | Self::ExportKeys
            | Self::Delete => WalletActionSection::Manage,
        }
    }

    /// What the action does, in the words every front end shows. The text is
    /// the key a front end translates it by.
    pub fn note(self) -> &'static str {
        match self {
            Self::Send => "Send from this wallet.",
            Self::Multisig => {
                "This account's signers and threshold, and spending from it with their signatures: build a transaction or read one a signer sent, sign it, and submit it once enough have signed."
            }
            Self::Receive => "Show the address this wallet receives at.",
            Self::History => "This wallet's transactions.",
            Self::OpenInExplorer => "Open this wallet's address on the network's explorer.",
            Self::AddKeys => {
                "Add the phrase or key that holds this address, so the wallet can sign. It keeps its name and history."
            }
            Self::Stake => "This wallet's staking positions, and staking from it.",
            Self::ScanBlocks => "Scan blocks on this device for this wallet's funds.",
            Self::ImportKeyImages => {
                "Import the key images this wallet's own software exports, so this view-only wallet sees what it spent."
            }
            Self::Proofs => {
                "Prove that a transaction paid an address, that this wallet sent it, or what it holds, and check such proofs."
            }
            Self::TokenAccounts => {
                "Close the empty token accounts this wallet keeps and get their rent back."
            }
            Self::TrustLines => {
                "The issued assets this wallet can hold, trusting another so it can receive it, and removing an empty line to free its reserve."
            }
            Self::GetTestCoins => {
                "Open this test network's faucet, where its coins are free. Some faucets ask you to sign in."
            }
            Self::CoinObjects => {
                "How many objects hold each coin, and merging them so sends cost less gas."
            }
            Self::AccessKeys => {
                "The keys that can act for this account, and removing the ones dapps were given."
            }
            Self::TokenStorage => {
                "Get back the NEAR token contracts hold for this account's storage, from tokens it no longer holds."
            }
            Self::NetworkAccount => {
                "What this wallet's account on its network holds and needs beyond its balance."
            }
            Self::TokenApprovals => {
                "Contracts this wallet has let spend its tokens, and taking that back."
            }
            Self::Nfts => "The NFTs this wallet holds, and sending one.",
            Self::Dapps => {
                "Open dapps in Spectra's browser, connect this wallet to them and approve what they ask it to sign."
            }
            Self::ShieldedFunds => {
                "Scan for shielded ZEC, receive it privately, move transparent ZEC into the shielded pool, and send from it."
            }
            Self::MwebFunds => {
                "Scan for MWEB LTC, receive it privately, move transparent LTC into MWEB, and send from it."
            }
            Self::Coins => "The addresses this wallet has handed out and the coins they hold.",
            Self::HeldTokens => {
                "Every token this wallet's address holds, and adding to Known Tokens the ones it lacks."
            }
            Self::SignMessage => {
                "Sign a message with this wallet's key to prove it holds this address, or check a signature."
            }
            Self::VerifyMessage => "Check that a message was signed by this address.",
            Self::AddToNetwork => {
                "Add this wallet's key or address to another network, as a wallet of its own."
            }
            Self::Rename => "Change the name this wallet shows.",
            Self::RevealPhrase => {
                "Show the recovery phrase this wallet was created or restored from."
            }
            Self::ExportKeys => {
                "Export this wallet's keys in the form other wallets import, or its public key to watch it elsewhere."
            }
            Self::Delete => "Remove this wallet, its history and its keys from this device.",
        }
    }
}

/// One action a wallet offers, with what it does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WalletActionOffer {
    pub action: WalletAction,
    pub section: WalletActionSection,
    pub note: String,
}

/// Everything a wallet's page offers, in the order to offer it, and the
/// network's capabilities and limits the setup page showed before it was
/// added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WalletActions {
    pub wallet_id: String,
    pub chain: Chain,
    pub actions: Vec<WalletActionOffer>,
    pub summary: WalletSetupSummary,
}

/// The actions `wallet` offers, in page order.
pub(crate) fn offered_actions(wallet: &WalletState) -> Vec<WalletAction> {
    WalletAction::ALL
        .into_iter()
        .filter(|action| offers(wallet, *action))
        .collect()
}

/// Whether `wallet`'s page offers `action`: the one gate the page and the
/// operation behind it both ask.
pub(crate) fn offers(wallet: &WalletState, action: WalletAction) -> bool {
    let chain = wallet.chain_id;
    let signs = !wallet.signing.is_watch_only();
    let message_scheme = || {
        wallet
            .address_on(chain)
            .and_then(|address| crate::send::message::scheme_for(chain, address))
    };
    match action {
        WalletAction::Send => signs && wallet.multisig_policy.is_none(),
        WalletAction::Multisig => super::multisig::MultisigScheme::of(wallet).is_some(),
        WalletAction::Receive
        | WalletAction::History
        | WalletAction::Rename
        | WalletAction::Delete => true,
        WalletAction::OpenInExplorer => wallet
            .address_on(chain)
            .and_then(|address| {
                crate::catalog::explorers::address_explorer_link(chain, address.to_string())
            })
            .is_some(),
        WalletAction::AddKeys => !upgrade_methods(wallet).is_empty(),
        // Positions are read from the address, so a watched wallet sees them;
        // every staking action still needs the key. A Cardano address stakes
        // only through a stake key it names, a Bitcoin one only where it is
        // native SegWit or Taproot.
        WalletAction::Stake => {
            !chain.is_testnet()
                && chain.supports_staking()
                && (chain != Chain::Cardano
                    || wallet.address_on(chain).is_some_and(|address| {
                        matches!(
                            crate::derivation::cardano::cardano_stake_key_hash(address),
                            Ok(Some(_))
                        )
                    }))
                && (chain.staking_registration_chain().is_none()
                    || wallet
                        .address_on(chain)
                        .is_some_and(crate::staking::babylon::address_stakes))
        }
        // The scan reads with the wallet's own keys, or a view-only
        // wallet's view key.
        WalletAction::ScanBlocks => chain.scans_for_balance(),
        WalletAction::ImportKeyImages => chain.scans_for_balance() && !signs,
        WalletAction::Proofs => chain.scans_for_balance(),
        WalletAction::Coins => chain.lists_account_coins(),
        WalletAction::HeldTokens => chain.lists_held_tokens(),
        WalletAction::TokenApprovals => chain.is_evm(),
        WalletAction::Nfts => chain.holds_nfts(),
        // A Bitcoin dapp is handed the public key of the wallet's address,
        // which only a phrase wallet's stored account key derives.
        WalletAction::Dapps => {
            signs
                && wallet.multisig_policy.is_none()
                && chain.connects_dapps()
                && (chain.mainnet_counterpart() != Chain::Bitcoin
                    || matches!(wallet.signing, WalletSigning::SeedPhrase { .. }))
        }
        WalletAction::ShieldedFunds => super::zcash_shielded::shielded_account(wallet).is_ok(),
        WalletAction::MwebFunds => super::litecoin_mweb::holds_mweb_keys(wallet).is_ok(),
        WalletAction::NetworkAccount => super::wallet_network_account::has_network_account(wallet),
        WalletAction::AccessKeys => chain.has_access_keys(),
        WalletAction::TokenStorage => chain.keeps_token_storage(),
        WalletAction::CoinObjects => chain.holds_coin_objects(),
        WalletAction::TokenAccounts => chain.holds_token_accounts(),
        WalletAction::TrustLines => chain.holds_trust_lines(),
        WalletAction::GetTestCoins => chain.faucet_url().is_some(),
        WalletAction::SignMessage => signs && message_scheme().is_some(),
        WalletAction::VerifyMessage => !signs && message_scheme().is_some(),
        WalletAction::AddToNetwork => !super::wallet_copy::copy_targets(wallet).is_empty(),
        WalletAction::RevealPhrase => matches!(wallet.signing, WalletSigning::SeedPhrase { .. }),
        WalletAction::ExportKeys => !super::wallet_keys::exportable_keys(wallet).is_empty(),
    }
}

/// The setup methods that give a watched wallet its keys: a phrase always,
/// and a key where the wallet watches one address rather than an account,
/// each as the network offers it. Empty for a wallet that has its keys.
pub(crate) fn upgrade_methods(wallet: &WalletState) -> Vec<WalletSetupMethod> {
    // Only a UTXO multisig account holds a cosigner's phrase itself; the
    // others' members sign from wallets of their own.
    if !wallet.signing.is_watch_only()
        || (wallet.multisig_policy.is_some() && wallet.chain_id.utxo_multisig_script().is_none())
    {
        return Vec::new();
    }
    let descriptor = wallet_setup_descriptor(wallet.chain_id);
    [
        WalletSetupMethod::ImportPhrase,
        WalletSetupMethod::ImportPrivateKey,
    ]
    .into_iter()
    .filter(|method| descriptor.option(*method).is_some())
    // A key holds one address; a watched account, single-key or multisig,
    // takes a phrase.
    .filter(|method| {
        *method == WalletSetupMethod::ImportPhrase
            || (wallet.xpub.is_none() && wallet.multisig_policy.is_none())
    })
    .collect()
}

#[uniffi::export(async_runtime = "tokio")]
impl WalletService {
    /// The ways a watched wallet can be given its keys, for the setup page
    /// its Add Keys action opens; empty once it has them.
    pub async fn wallet_upgrade_methods(
        &self,
        wallet_id: String,
    ) -> Result<Vec<WalletSetupMethod>, SpectraBridgeError> {
        let wallet = self
            .wallet_state
            .read()
            .await
            .wallets
            .iter()
            .find(|wallet| wallet.id == wallet_id)
            .cloned()
            .ok_or_else(|| SpectraBridgeError::failure("Wallet removed"))?;
        Ok(upgrade_methods(&wallet))
    }

    /// What the wallet's page offers, with each action's note, and its
    /// network's capabilities and limits. Contacts nothing.
    pub async fn wallet_actions(
        &self,
        wallet_id: String,
    ) -> Result<WalletActions, SpectraBridgeError> {
        let wallet = self
            .wallet_state
            .read()
            .await
            .wallets
            .iter()
            .find(|wallet| wallet.id == wallet_id)
            .cloned()
            .ok_or_else(|| SpectraBridgeError::failure("Wallet removed"))?;
        let summary = self.wallet_setup_summary(wallet.chain_id).await;
        Ok(WalletActions {
            wallet_id,
            chain: wallet.chain_id,
            actions: offered_actions(&wallet)
                .into_iter()
                .map(|action| WalletActionOffer {
                    action,
                    section: action.section(),
                    note: action.note().to_string(),
                })
                .collect(),
            summary,
        })
    }
}

impl WalletService {
    /// The stored wallet an `action` runs for, with its network and address,
    /// or `refusal` where its page does not offer the action.
    pub(super) async fn action_wallet(
        &self,
        wallet_id: &str,
        action: WalletAction,
        refusal: &'static str,
    ) -> Result<(WalletState, Chain, String), SpectraBridgeError> {
        let wallet = self.stored_wallet(wallet_id).await?;
        if !offers(&wallet, action) {
            return Err(SpectraBridgeError::invalid(refusal));
        }
        let chain = wallet.chain_id;
        let address = wallet
            .address_on(chain)
            .ok_or_else(|| SpectraBridgeError::failure("Wallet has no address on this network"))?
            .to_string();
        Ok((wallet, chain, address))
    }
}

#[cfg(test)]
#[path = "tests/wallet_actions.rs"]
mod tests;
