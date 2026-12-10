use super::*;
use crate::derivation::setup::tests::{fixture, service};
use crate::derivation::setup::{WalletSetupMethod, wallet_setup_descriptor};
use crate::service::SeedPhraseReveal;

/// Whether core performs `action` for the stored wallet, asked of the
/// operation itself rather than of the predicate that lists it. Nothing here
/// reaches a network.
async fn performs(service: &WalletService, wallet: &WalletState, action: WalletAction) -> bool {
    let id = wallet.id.clone();
    let chain = wallet.chain_id;
    match action {
        WalletAction::Send => service.send_identity_address(id, chain, None).await.is_ok(),
        WalletAction::Receive => {
            matches!(service.receive_address(id, chain, false).await, Ok(Some(_)))
        }
        WalletAction::Stake => service.staking_owner(&id, chain).await.is_ok(),
        WalletAction::ScanBlocks => {
            matches!(service.monero_sync_status(id).await, Ok(Some(_)))
        }
        // An empty file reaches the file check only in a view-only Monero
        // wallet.
        WalletAction::ImportKeyImages => service
            .import_monero_key_images(id, Vec::new())
            .await
            .is_err_and(|error| error.to_string().contains("not a Monero key image file")),
        // A transaction ID is read only once the wallet's Monero keys are.
        WalletAction::Proofs => service
            .monero_transaction_proof(id, "zz".into(), String::new(), String::new())
            .await
            .is_err_and(|error| error.to_string().contains("Not a Monero transaction ID")),
        // Only a multisig wallet keeps PSBTs.
        WalletAction::Multisig => service.multisig_sessions(id).await.is_ok(),
        // Some network takes the copy; the copy's own test asks every one.
        WalletAction::AddToNetwork => {
            let targets = service.wallet_copy_targets(id.clone()).await.unwrap();
            match targets.first() {
                Some(target) => service
                    .preview_wallet_copy(crate::service::WalletCopyCommit {
                        source_wallet_id: id,
                        chain: *target,
                        wallet_name: String::new(),
                        password: None,
                        derivation_path: None,
                        restore_height: None,
                        ton_wallet_version: None,
                    })
                    .await
                    .is_ok(),
                None => false,
            }
        }
        WalletAction::ExportKeys => {
            let kinds = service.wallet_key_exports(id.clone()).await.unwrap();
            let mut exported = !kinds.is_empty();
            for kind in kinds {
                exported &= service
                    .export_wallet_key(id.clone(), kind, None)
                    .await
                    .is_ok();
            }
            exported
        }
        // Listing reads the network, which a test has none of: only the
        // refusal of a one-address wallet is an answer here.
        WalletAction::Coins => !matches!(
            service.wallet_coins(id).await,
            Err(crate::error::SpectraBridgeError::InvalidInput { .. })
        ),
        // Listing reads an indexer; a test asks only whether a wallet is
        // refused as not an EVM one.
        WalletAction::TokenApprovals => {
            chain.is_evm()
                || !service
                    .wallet_token_approvals(id)
                    .await
                    .is_err_and(|error| error.to_string().contains("Only an EVM wallet"))
        }
        // The status is read from the wallet's own shielded database.
        WalletAction::ShieldedFunds => service.zcash_shielded_status(id).await.is_ok(),
        // The status is read from the wallet's own scan cache.
        WalletAction::MwebFunds => service.litecoin_mweb_status(id).await.is_ok(),
        // The inventory is an indexer's; a test asks only whether a wallet
        // is refused as neither an EVM, a Cardano nor a Bitcoin one.
        WalletAction::Nfts => {
            chain.holds_nfts()
                || !service.wallet_nfts(id).await.is_err_and(|error| {
                    error
                        .to_string()
                        .contains("Only an EVM, Cardano or Bitcoin wallet")
                })
        }
        // Whether the page is connected is core's own record: a refusal is
        // the wallet's, not the network's.
        WalletAction::Dapps => !matches!(
            service
                .dapp_request(
                    id,
                    "https://dapp.example".into(),
                    r#"{"id":1,"method":"isEnabled"}"#.into(),
                )
                .await,
            DappReply::Answer { json } if json.contains("does not connect to dapps")
        ),
        // The account is read from a node; a test asks only for the refusal
        // of a network whose account is a balance, and of a Cardano address
        // with no stake key.
        WalletAction::NetworkAccount => {
            !service
                .wallet_network_account(id)
                .await
                .is_err_and(|error| {
                    let error = error.to_string();
                    error.contains("holds only its balance") || error.contains("names no stake key")
                })
        }
        // The list is an indexer's; a test asks only for the refusal of a
        // network no service lists.
        WalletAction::HeldTokens => !service
            .wallet_held_tokens(id)
            .await
            .is_err_and(|error| error.to_string().contains("No service lists")),
        WalletAction::TokenAccounts => !service
            .wallet_empty_token_accounts(id)
            .await
            .is_err_and(|error| error.to_string().contains("Only a Solana wallet")),
        // The lines are read from a node; a test asks only for the refusal
        // of a network that keeps none.
        WalletAction::TrustLines => {
            matches!(chain.mainnet_counterpart(), Chain::Xrp | Chain::Stellar)
                || !service
                    .wallet_trust_lines(id)
                    .await
                    .is_err_and(|error| error.to_string().contains("keeps trust lines"))
        }
        WalletAction::GetTestCoins => chain
            .faucet_url()
            .is_some_and(|url| url.starts_with("https://")),
        WalletAction::CoinObjects => !service
            .wallet_coin_objects(id)
            .await
            .is_err_and(|error| error.to_string().contains("Only a Sui wallet")),
        WalletAction::AccessKeys => !service
            .wallet_access_keys(id)
            .await
            .is_err_and(|error| error.to_string().contains("Only a NEAR account")),
        WalletAction::TokenStorage => !service
            .wallet_token_storage(id)
            .await
            .is_err_and(|error| error.to_string().contains("Only a NEAR account")),
        WalletAction::SignMessage => service
            .sign_wallet_message(id, "proof".into(), None)
            .await
            .is_ok(),
        // Checking needs only the address's scheme; signing it needs a key
        // the watched wallet does not have.
        WalletAction::VerifyMessage => {
            matches!(service.wallet_message_scheme(id.clone()).await, Ok(Some(_)))
                && service
                    .sign_wallet_message(id, "proof".into(), None)
                    .await
                    .is_err()
        }
        WalletAction::RevealPhrase => matches!(
            service.reveal_seed_phrase(id, None),
            Ok(SeedPhraseReveal::Phrase { .. })
        ),
        WalletAction::OpenInExplorer => wallet
            .address_on(chain)
            .and_then(|address| {
                crate::catalog::explorers::address_explorer_link(chain, address.into())
            })
            .is_some_and(|link| link.url.contains(wallet.address_on(chain).unwrap())),
        // The phrase every fixture derives from holds the watched address
        // or account; the import bound to the wallet would upgrade it.
        WalletAction::AddKeys => {
            let mut commit = fixture(chain, WalletSetupMethod::ImportPhrase);
            commit.upgrade_wallet_id = Some(id);
            service
                .preview_wallet_import(commit)
                .await
                .is_ok_and(|preview| preview.upgrades_wallet.as_ref() == Some(&wallet.name))
        }
        // Reading a wallet's history is a query over what is stored; a
        // name and a deletion are state commands every wallet takes.
        WalletAction::History => true,
        WalletAction::Rename => service
            .apply_state_command(StateCommand::RenameWallet {
                wallet_id: id,
                name: "Renamed".into(),
            })
            .await
            .is_ok(),
        WalletAction::Delete => true,
    }
}

/// Each action's place in [`WalletAction::ALL`]. A new action does not
/// compile here until it has one, so the list cannot leave an action out, as
/// it once left three.
fn position(action: WalletAction) -> usize {
    match action {
        WalletAction::Send => 0,
        WalletAction::Multisig => 1,
        WalletAction::Receive => 2,
        WalletAction::History => 3,
        WalletAction::OpenInExplorer => 4,
        WalletAction::AddKeys => 5,
        WalletAction::Stake => 6,
        WalletAction::ScanBlocks => 7,
        WalletAction::ImportKeyImages => 8,
        WalletAction::Proofs => 9,
        WalletAction::Coins => 10,
        WalletAction::HeldTokens => 11,
        WalletAction::TokenApprovals => 12,
        WalletAction::Nfts => 13,
        WalletAction::Dapps => 14,
        WalletAction::ShieldedFunds => 15,
        WalletAction::MwebFunds => 16,
        WalletAction::NetworkAccount => 17,
        WalletAction::AccessKeys => 18,
        WalletAction::TokenStorage => 19,
        WalletAction::CoinObjects => 20,
        WalletAction::TokenAccounts => 21,
        WalletAction::TrustLines => 22,
        WalletAction::GetTestCoins => 23,
        WalletAction::SignMessage => 24,
        WalletAction::VerifyMessage => 25,
        WalletAction::AddToNetwork => 26,
        WalletAction::Rename => 27,
        WalletAction::RevealPhrase => 28,
        WalletAction::ExportKeys => 29,
        WalletAction::Delete => 30,
    }
}

#[test]
fn the_page_order_holds_every_action() {
    for (index, action) in WalletAction::ALL.into_iter().enumerate() {
        assert_eq!(position(action), index, "{action:?}");
    }
}

/// The descriptor is honest: on every network and for every way a wallet
/// can be added there, each action it lists is one core performs for that
/// wallet, and each it leaves out is one core refuses.
#[tokio::test]
async fn every_listed_action_is_performed_and_every_other_refused() {
    for chain in Chain::all() {
        let (service, _database) = service().await;
        for option in wallet_setup_descriptor(chain).options {
            if option.method == WalletSetupMethod::CreatePhrase {
                continue;
            }
            let outcome = service
                .import_wallets(fixture(chain, option.method))
                .await
                .unwrap_or_else(|error| panic!("{chain} {:?}: {error}", option.method));
            let wallet = outcome.wallets[0].clone();
            let offered = service.wallet_actions(wallet.id.clone()).await.unwrap();
            assert_eq!(offered.chain, chain);
            assert_eq!(offered.summary.chain, chain);
            for action in WalletAction::ALL {
                let listed = offered.actions.iter().any(|offer| offer.action == action);
                assert_eq!(
                    listed,
                    performs(&service, &wallet, action).await,
                    "{chain} {:?} {action:?}",
                    option.method
                );
            }
            service
                .apply_state_command(StateCommand::RemoveWallet {
                    wallet_id: wallet.id,
                })
                .await
                .unwrap();
        }
    }
}

/// A watch-only wallet lists nothing that needs its key. Its empty token
/// accounts are read from its address; closing them is refused.
#[tokio::test]
async fn a_watched_wallet_lists_only_what_needs_no_key() {
    let (service, _database) = service().await;
    let outcome = service
        .import_wallets(fixture(Chain::Solana, WalletSetupMethod::WatchAddresses))
        .await
        .unwrap();
    let actions: Vec<_> = service
        .wallet_actions(outcome.wallets[0].id.clone())
        .await
        .unwrap()
        .actions
        .into_iter()
        .map(|offer| offer.action)
        .collect();
    assert_eq!(
        actions,
        [
            WalletAction::Receive,
            WalletAction::History,
            WalletAction::OpenInExplorer,
            WalletAction::AddKeys,
            WalletAction::Stake,
            WalletAction::HeldTokens,
            WalletAction::TokenAccounts,
            WalletAction::VerifyMessage,
            WalletAction::AddToNetwork,
            WalletAction::Rename,
            WalletAction::Delete,
        ]
    );
}

#[tokio::test]
async fn a_removed_wallet_has_no_actions() {
    let (service, _database) = service().await;
    assert!(service.wallet_actions("missing".into()).await.is_err());
}

#[test]
fn every_action_has_a_sentence_and_a_section() {
    for action in WalletAction::ALL {
        let note = action.note();
        assert!(note.ends_with('.'), "{action:?}");
        assert!(note.starts_with(char::is_uppercase), "{action:?}");
        let _ = action.section();
    }
}

/// An import bound to a watched wallet gives that wallet its keys, keeping
/// its id and name, or is refused and stores nothing: a secret holding
/// another address, a watch, and a wallet that already signs.
#[tokio::test]
async fn a_bound_import_upgrades_its_wallet_or_is_refused() {
    let (service, _database) = service().await;
    let watched = service
        .import_wallets(fixture(Chain::Ethereum, WalletSetupMethod::WatchAddresses))
        .await
        .unwrap()
        .wallets[0]
        .clone();
    let bound = |phrase: &str| {
        let mut commit = fixture(Chain::Ethereum, WalletSetupMethod::ImportPhrase);
        commit.seed_phrase = Some(phrase.into());
        commit.upgrade_wallet_id = Some(watched.id.clone());
        commit
    };
    let other = "legal winner thank year wave sausage worth useful legal winner thank yellow";
    assert!(service.import_wallets(bound(other)).await.is_err());
    let mut watch = fixture(Chain::Ethereum, WalletSetupMethod::WatchAddresses);
    watch.upgrade_wallet_id = Some(watched.id.clone());
    assert!(service.import_wallets(watch).await.is_err());
    let state = service.app_state().await;
    assert_eq!(state.wallets.len(), 1);
    assert!(state.wallets[0].signing.is_watch_only());
    assert_eq!(
        service
            .wallet_upgrade_methods(watched.id.clone())
            .await
            .unwrap(),
        [
            WalletSetupMethod::ImportPhrase,
            WalletSetupMethod::ImportPrivateKey
        ]
    );

    let phrase = crate::derivation::setup::tests::phrase(Chain::Ethereum);
    let outcome = service.import_wallets(bound(phrase)).await.unwrap();
    assert!(outcome.upgraded);
    assert_eq!(outcome.wallets[0].id, watched.id);
    assert_eq!(outcome.wallets[0].name, watched.name);
    assert!(
        service
            .wallet_upgrade_methods(watched.id.clone())
            .await
            .unwrap()
            .is_empty()
    );
    // It signs now, so a second bound import has nothing to give it.
    assert!(service.import_wallets(bound(phrase)).await.is_err());
    assert_eq!(service.app_state().await.wallets.len(), 1);
}
