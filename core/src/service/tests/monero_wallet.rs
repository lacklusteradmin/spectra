//! A Monero wallet's scan from its restore height, and the keys that never
//! leave the device: what the wallet reports before it has scanned, what a
//! sync refuses without sending anything but the daemon's own question, and
//! what a view key alone can do until its phrase is given.

use super::*;
use crate::derivation::import::{WalletImportCommit, WalletImportKind, WalletImportRequest};
use crate::secrets::backends::InMemorySecretStore;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};

const PASSWORD: &str = "monero-password";

fn fixture() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/monero-subaddresses.json"
    ))
    .unwrap()
}

fn commit(chain: Chain, kind: WalletImportKind, name: &str) -> WalletImportCommit {
    WalletImportCommit {
        password: None,
        request: WalletImportRequest {
            wallet_name: name.into(),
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

/// The fixture's phrase as a Monero wallet, sealed under `PASSWORD`, to
/// scan from `restore_height`.
fn phrase(restore_height: u64) -> WalletImportCommit {
    let mut phrase = commit(Chain::Monero, WalletImportKind::Phrase, "Phrase");
    phrase.seed_phrase = Some(fixture()["phrase"].as_str().unwrap().into());
    phrase.password = Some(PASSWORD.into());
    phrase.restore_height = Some(restore_height);
    phrase
}

/// A service whose Monero daemon is `daemon`.
async fn service(daemon: &MockServer) -> (Arc<WalletService>, crate::test_support::TempPath) {
    let service = WalletService::serving(vec![ChainEndpoints {
        capabilities: EndpointCapability::ALL.to_vec(),
        chain_id: Chain::Monero,
        endpoints: vec![daemon.uri()],
    }])
    .unwrap();
    service.set_secret_store(Arc::new(InMemorySecretStore::new()));
    let database = crate::test_support::temp_path("monero-wallet.sqlite");
    service.opened(database.string()).await.unwrap();
    (service, database)
}

/// A synchronized stagenet daemon.
async fn stagenet_daemon() -> MockServer {
    let daemon = MockServer::start().await;
    Mock::given(any())
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"nettype": "stagenet", "synchronized": true})),
        )
        .mount(&daemon)
        .await;
    daemon
}

/// Only a Monero wallet, or a Zcash wallet restored from its phrase, scans
/// from a restore height; any other import naming one is refused before
/// anything is stored.
#[tokio::test]
async fn only_a_scanning_wallet_takes_a_restore_height() {
    let daemon = MockServer::start().await;
    let (service, _database) = service(&daemon).await;
    let mut bitcoin = commit(Chain::Bitcoin, WalletImportKind::Phrase, "Bitcoin");
    bitcoin.seed_phrase = Some(crate::derivation::phrase::test_phrase(Chain::Bitcoin).into());
    bitcoin.restore_height = Some(1);
    let refused = service.import_wallets(bitcoin).await.unwrap_err();
    assert!(
        refused.to_string().contains(
            "Only Monero wallets, and Zcash wallets restored from a phrase or watched by a viewing key, take a restore height"
        ),
        "{refused}"
    );
    assert!(service.app_state().await.wallets.is_empty());
}

/// Before its first scan a wallet reports the restore height it will scan
/// from. A sync without the wallet's password, or against a daemon on
/// another network, refuses having asked the daemon nothing but `get_info`,
/// so no key reaches it, and leaves that report as it was.
#[tokio::test]
async fn a_sync_refused_sends_no_key_and_changes_nothing() {
    let daemon = stagenet_daemon().await;
    let (service, _database) = service(&daemon).await;
    service.network_checks.forget();
    let wallet = service
        .import_wallets(phrase(3_000_000))
        .await
        .unwrap()
        .wallets
        .remove(0);
    assert_eq!(wallet.restore_height, Some(3_000_000));
    let status = || service.monero_sync_status(wallet.id.clone());
    let before = status().await.unwrap().unwrap();
    assert_eq!(
        (
            before.scanned_height,
            before.target_height,
            before.complete,
            before.spends_known
        ),
        (3_000_000, 0, false, true)
    );
    for password in [None, Some("wrong".to_string())] {
        let refused = service
            .sync_monero_wallet(wallet.id.clone(), password)
            .await
            .unwrap_err();
        assert!(
            refused.to_string().to_lowercase().contains("password"),
            "{refused}"
        );
    }
    assert!(daemon.received_requests().await.unwrap().is_empty());
    let refused = service
        .sync_monero_wallet(wallet.id.clone(), Some(PASSWORD.into()))
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("wrong network"), "{refused}");
    let asked: Vec<_> = daemon
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|request| {
            (
                request.method.to_string(),
                request.url.path().to_string(),
                request.body.clone(),
            )
        })
        .collect();
    assert_eq!(asked, [("POST".into(), "/get_info".into(), b"{}".to_vec())]);
    assert_eq!(
        serde_json::to_value(status().await.unwrap()).unwrap(),
        serde_json::to_value(Some(before)).unwrap()
    );
}

/// A phrase wallet and a view-only wallet both hand out the primary
/// address without the password: the view key is stored beside the
/// wallet. A view-only wallet knows nothing it spends, until its phrase
/// gives it its spend key in place, keeping its id and name.
#[tokio::test]
async fn a_view_key_receives_without_a_password_and_its_phrase_upgrades_it_in_place() {
    let daemon = MockServer::start().await;
    let (service, _database) = service(&daemon).await;
    let fixture = fixture();
    let mainnet = &fixture["networks"][0];
    let primary = mainnet["primary"].as_str().unwrap();
    let held = service
        .import_wallets(phrase(3_000_000))
        .await
        .unwrap()
        .wallets
        .remove(0);
    assert_eq!(
        service
            .receive_address(held.id.clone(), Chain::Monero, true)
            .await
            .unwrap()
            .as_deref(),
        Some(primary)
    );
    service
        .apply_state_command(StateCommand::RemoveWallet { wallet_id: held.id })
        .await
        .unwrap();

    let mut view = commit(
        Chain::Monero,
        WalletImportKind::WatchViewKey {
            address: Some(primary.into()),
            view_key: mainnet["private_view_key"].as_str().unwrap().into(),
        },
        "View",
    );
    view.restore_height = Some(3_000_000);
    let watched = service
        .import_wallets(view)
        .await
        .unwrap()
        .wallets
        .remove(0);
    assert!(watched.signing.is_watch_only());
    assert_eq!(
        service
            .receive_address(watched.id.clone(), Chain::Monero, true)
            .await
            .unwrap()
            .as_deref(),
        Some(primary)
    );
    let status = service
        .monero_sync_status(watched.id.clone())
        .await
        .unwrap()
        .unwrap();
    assert!(!status.spends_known && status.used_subaddresses.is_empty());

    let outcome = service.import_wallets(phrase(3_000_000)).await.unwrap();
    assert!(outcome.upgraded);
    let upgraded = &outcome.wallets[0];
    assert_eq!(
        (upgraded.id.as_str(), upgraded.name.as_str()),
        (watched.id.as_str(), "View")
    );
    assert!(!upgraded.signing.is_watch_only());
    assert_eq!(service.app_state().await.wallets.len(), 1);
    assert!(
        service
            .monero_sync_status(watched.id)
            .await
            .unwrap()
            .unwrap()
            .spends_known
    );
    assert!(daemon.received_requests().await.unwrap().is_empty());
}

#[test]
fn real_daemon_fixture_keeps_keys_local_and_binds_reviewed_content() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/monero-local.json")).unwrap();
    let private = crate::derivation::dispatch::derive_for_chain(
        crate::registry::Chain::Monero,
        crate::derivation::phrase::test_phrase(crate::registry::Chain::Monero),
        "",
        None,
        None,
        None,
        crate::derivation::types::Wants::ALL,
    )
    .unwrap()
    .private_key_hex
    .unwrap();
    let key = cache_key(
        fixture["wallet_id"].as_str().unwrap(),
        &hex::decode(&private).unwrap()[32..],
    );
    let wallet: LocalWallet = serde_json::from_str(
        &crate::secrets::seed_envelope::decrypt(
            fixture["cache"].as_str().unwrap().as_bytes(),
            &key,
        )
        .unwrap(),
    )
    .unwrap();
    let prepared: PreparedMoneroTransaction =
        serde_json::from_value(fixture["prepared"].clone()).unwrap();
    assert!(wallet.balance().unwrap() > prepared.payments[0].amount + prepared.fee);
    let raw = hex::decode(fixture["accepted_raw"].as_str().unwrap()).unwrap();
    let accepted = ::monero_wallet::transaction::Transaction::read(&mut raw.as_slice()).unwrap();
    assert_eq!(hex::encode(accepted.hash()), fixture["txid"]);
    let (raw, hash) = prepared.sign(&private, &key, &wallet).unwrap();
    let raw = hex::decode(raw).unwrap();
    let signed = ::monero_wallet::transaction::Transaction::read(&mut raw.as_slice()).unwrap();
    assert_eq!(hash, hex::encode(signed.hash()));
    assert_eq!(signed.prefix(), accepted.prefix());
    let mut changed = prepared.clone();
    changed.payments[0].amount += 1;
    assert!(changed.sign(&private, &key, &wallet).is_err());
    changed = prepared.clone();
    changed.payments[0].address.push('1');
    assert!(changed.sign(&private, &key, &wallet).is_err());
    changed = prepared.clone();
    changed.account = 1;
    assert!(changed.sign(&private, &key, &wallet).is_err());
    assert!(prepared.sign(&private, &[0; 32], &wallet).is_err());
    let mut spent = wallet.clone();
    for o in &mut spent.outputs {
        o.spent = true;
    }
    assert!(prepared.sign(&private, &key, &spent).is_err());
    let mut locked = wallet.clone();
    locked.next_height = locked.restore_height + 1;
    assert_eq!(locked.balance().unwrap(), 0);
    assert!(prepared.sign(&private, &key, &locked).is_err());
}

/// The key derived from the stored plan is the one the daemon-accepted
/// transaction was built with, and proves exactly the payment.
#[test]
fn the_tx_key_proves_the_payment_the_daemon_accepted() {
    use curve25519_dalek::{constants::ED25519_BASEPOINT_TABLE, scalar::Scalar as Dalek};
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/monero-local.json")).unwrap();
    let private = crate::derivation::dispatch::derive_for_chain(
        crate::registry::Chain::Monero,
        crate::derivation::phrase::test_phrase(crate::registry::Chain::Monero),
        "",
        None,
        None,
        None,
        crate::derivation::types::Wants::ALL,
    )
    .unwrap()
    .private_key_hex
    .unwrap();
    let key = cache_key(
        fixture["wallet_id"].as_str().unwrap(),
        &hex::decode(&private).unwrap()[32..],
    );
    let prepared: PreparedMoneroTransaction =
        serde_json::from_value(fixture["prepared"].clone()).unwrap();
    let (tx_key, additional_keys) = prepared.transaction_keys(&key, 0).unwrap();
    assert!(additional_keys.is_empty());
    let raw = hex::decode(fixture["accepted_raw"].as_str().unwrap()).unwrap();
    let accepted = ::monero_wallet::transaction::Transaction::read(&mut raw.as_slice()).unwrap();
    let paid = &prepared.payments[0];
    let recipient = MoneroAddress::from_str_with_unchecked_network(&paid.address).unwrap();
    // Its public half is the transaction's own key; no additional keys.
    let (keys, additional) =
        ::monero_wallet::extra::Extra::read(&mut accepted.prefix().extra.as_slice())
            .unwrap()
            .keys()
            .unwrap();
    assert!(additional.is_none());
    let r = Dalek::from_canonical_bytes(*tx_key).unwrap();
    let public = if recipient.is_subaddress() {
        r * recipient.spend().into()
    } else {
        &r * ED25519_BASEPOINT_TABLE
    };
    assert_eq!(keys[0].compress().to_bytes(), public.compress().to_bytes());
    // The fixture pays its own address: the payment and the change both
    // go to it, and the payment is one of them.
    assert_eq!(prepared.sender, paid.address);
    let received =
        crate::send::monero_proof::received_with_tx_key(&accepted, &tx_key, &[], &recipient)
            .unwrap();
    assert_eq!(received.len(), 2);
    assert!(received.contains(&paid.amount));
    // Another address received nothing, and another key proves nothing.
    let other_address = MoneroAddress::from_str_with_unchecked_network(
        "44AFFq5kSiGBoZ4NMDwYtN18obc8AemS33DBLWs3H7otXft3XjrpDtQGv7SqSsaBYBb98uNbr2VBBEt7f2wfn3RVGQBEP3A",
    )
    .unwrap();
    assert!(
        crate::send::monero_proof::received_with_tx_key(&accepted, &tx_key, &[], &other_address)
            .unwrap()
            .is_empty()
    );
    let mut other = *tx_key;
    other[0] ^= 1;
    assert!(
        crate::send::monero_proof::received_with_tx_key(&accepted, &other, &[], &recipient)
            .unwrap()
            .is_empty()
    );
}

fn fixture_wallet() -> LocalWallet {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/monero-local.json")).unwrap();
    let private = crate::derivation::dispatch::derive_for_chain(
        crate::registry::Chain::Monero,
        crate::derivation::phrase::test_phrase(crate::registry::Chain::Monero),
        "",
        None,
        None,
        None,
        crate::derivation::types::Wants::ALL,
    )
    .unwrap()
    .private_key_hex
    .unwrap();
    let key = cache_key(
        fixture["wallet_id"].as_str().unwrap(),
        &hex::decode(&private).unwrap()[32..],
    );
    serde_json::from_str(
        &crate::secrets::seed_envelope::decrypt(
            fixture["cache"].as_str().unwrap().as_bytes(),
            &key,
        )
        .unwrap(),
    )
    .unwrap()
}

/// More outputs than one transaction can spend: the most it spends is as
/// many as fit under the relay rule's size limit, with the fee bound for
/// those, and one more is refused.
#[test]
fn one_transaction_spends_at_most_what_fits_the_size_limit() {
    use crate::send::monero_local::{fee_bound, most_at_once};
    let wallet = fixture_wallet();
    let output = wallet.unlocked().unwrap().remove(0);
    let address = MoneroAddress::from_str_with_unchecked_network(&wallet.sender).unwrap();
    let rate = ::monero_wallet::interface::prelude::FeeRate::new(20_000, 10_000).unwrap();
    let change = ::monero_wallet::send::Change::fingerprintable(Some(address));
    let payments = [(address, 1)];
    // Distinct outputs, as monero-wallet takes no input twice: the
    // fixture's, each with another key.
    let bytes = output.serialize();
    let key = output.key().compress().to_bytes();
    let at = bytes.windows(32).position(|w| w == key).unwrap();
    let many: Vec<_> = (1..=400_u64)
        .map(|i| {
            use curve25519_dalek::{constants::ED25519_BASEPOINT_TABLE, scalar::Scalar};
            let mut changed = bytes.clone();
            let point = &Scalar::from(i) * ED25519_BASEPOINT_TABLE;
            changed[at..at + 32].copy_from_slice(&point.compress().to_bytes());
            ::monero_wallet::WalletOutput::read(&mut changed.as_slice()).unwrap()
        })
        .collect();
    let few = &many[..3];
    assert_eq!(
        most_at_once(rate, few, &payments, &change).unwrap(),
        (3, fee_bound(rate, few, &payments, change.clone()).unwrap())
    );
    let (most, bound) = most_at_once(rate, &many, &payments, &change).unwrap();
    assert!(1 < most && most < many.len(), "{most}");
    assert_eq!(
        bound,
        fee_bound(rate, &many[..most], &payments, change.clone()).unwrap()
    );
    assert!(fee_bound(rate, &many[..=most], &payments, change).is_err());
}

/// An output a pool transaction spends is not spendable while it waits.
#[test]
fn an_output_spent_in_the_pool_leaves_the_balance() {
    let mut wallet = fixture_wallet();
    let before = wallet.balance().unwrap();
    let spent = wallet
        .outputs
        .iter()
        .find(|o| !o.spent && o.key_image.is_some() && o.received_height + 10 <= wallet.next_height)
        .unwrap();
    let amount =
        ::monero_wallet::WalletOutput::read(&mut hex::decode(&spent.encoded).unwrap().as_slice())
            .unwrap()
            .commitment()
            .amount;
    wallet.pool_spent = vec![spent.key_image.clone().unwrap()];
    assert_eq!(wallet.balance().unwrap(), before - amount);
}
