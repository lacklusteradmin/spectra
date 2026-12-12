use super::*;
use crate::derivation::setup::WalletSetupMethod;
use crate::derivation::setup::tests::{fixture, service};
use zcash_client_backend::data_api::chain::ChainState;
use zcash_primitives::block::BlockHash;

/// The wallet one import of the shared fixture stores.
async fn imported(service: &WalletService, chain: Chain, method: WalletSetupMethod) -> WalletState {
    let outcome = service
        .import_wallets(fixture(chain, method))
        .await
        .unwrap();
    outcome.wallets[0].clone()
}

/// `wallet` as if it had been imported at `path`.
fn at_path(wallet: &WalletState, path: &str) -> WalletState {
    let mut wallet = wallet.clone();
    wallet.derivation_path = Some(path.into());
    wallet
}

fn vectors() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/zcash-addresses.json")).unwrap()
}

/// The shielded account is the one the wallet's standard path names, so its
/// transparent receiver is the wallet's address; anything else has none.
#[tokio::test]
async fn the_shielded_account_is_the_one_the_standard_path_names() {
    let (service, _database) = service().await;
    let wallet = imported(&service, Chain::Zcash, WalletSetupMethod::ImportPhrase).await;
    assert_eq!(shielded_account(&wallet).unwrap(), ShieldedAccount::Seed(0));
    assert_eq!(
        shielded_account(&at_path(&wallet, "m/44'/133'/5'/0/0")).unwrap(),
        ShieldedAccount::Seed(5)
    );
    for path in [
        "m/44'/133'/0'/0/1",
        "m/44'/133'/0'/1/0",
        "m/44'/133'/0/0/0",
        "m/84'/133'/0'/0/0",
        "m/44'/1'/0'/0/0",
        "m/44'/133'/2147483648'/0/0",
        "m/44'/133'/0'/0",
    ] {
        assert!(shielded_account(&at_path(&wallet, path)).is_err(), "{path}");
    }
    let testnet = imported(
        &service,
        Chain::ZcashTestnet,
        WalletSetupMethod::ImportPhrase,
    )
    .await;
    assert_eq!(
        shielded_account(&testnet).unwrap(),
        ShieldedAccount::Seed(0)
    );
    assert!(shielded_account(&at_path(&testnet, "m/44'/133'/0'/0/0")).is_err());

    let bitcoin = imported(&service, Chain::Bitcoin, WalletSetupMethod::ImportPhrase).await;
    assert_eq!(
        shielded_account(&bitcoin).unwrap_err().to_string(),
        "Only a Zcash wallet holds shielded funds."
    );

    // The same address from its key, or watched: no seed, no account.
    for method in [
        WalletSetupMethod::ImportPrivateKey,
        WalletSetupMethod::WatchAddresses,
    ] {
        let (service, _database) = crate::derivation::setup::tests::service().await;
        let wallet = imported(&service, Chain::Zcash, method).await;
        assert_eq!(
            shielded_account(&wallet).unwrap_err().to_string(),
            "Shielded funds need a Zcash wallet restored from its seed phrase or watched by its viewing key."
        );
        assert!(
            service
                .zcash_shielded_status(wallet.id.clone())
                .await
                .is_err()
        );
    }
}

/// Before its first sync a wallet has no shielded account: nothing is
/// spendable, the scan has not begun at its restore height, and nothing
/// counts toward its balance.
#[tokio::test]
async fn an_unsynced_wallet_holds_nothing_shielded() {
    let (service, _database) = service().await;
    let wallet = imported(&service, Chain::Zcash, WalletSetupMethod::ImportPhrase).await;
    // Restored with no height: from Sapling's activation, the first block
    // a ZIP-32 key could receive at.
    assert_eq!(wallet.restore_height, Some(419_200));
    let status = service
        .zcash_shielded_status(wallet.id.clone())
        .await
        .unwrap();
    assert_eq!(
        status,
        ZcashShieldedStatus {
            wallet_id: wallet.id.clone(),
            ready: false,
            restore_height: 419_200,
            scanned_height: 419_199,
            chain_tip_height: 0,
            progress_permille: 0,
            unread_transactions: 0,
            complete: false,
            spendable: "0".into(),
            pending: "0".into(),
            shieldable: "0".into(),
            address: None,
        }
    );
    assert_eq!(
        service.zcash_shielded_total(&wallet.id).await.unwrap(),
        None
    );
}

/// The address a synced account shows is the reference implementation's for
/// its seed and account: Orchard and Sapling receivers, no transparent one.
#[test]
fn an_account_receives_at_its_reference_unified_address() {
    let vectors = vectors();
    let vector = &vectors["unified"]["vectors"][3];
    assert!(vector["p2pkh_bytes"].is_null() && vector["diversifier_index"] == 0);
    let network = Network::MainNetwork;
    let path = crate::test_support::temp_path("wallet.sqlite");
    let mut db = open_zcash_db(&path, network).unwrap();
    assert_eq!(unified_address(&db, &network).unwrap(), None);
    let seed = hex::decode(vector["root_seed"].as_str().unwrap()).unwrap();
    let account = u32::try_from(vector["account"].as_u64().unwrap()).unwrap();
    db.import_account_hd(
        "Spectra",
        &secrecy::SecretVec::new(seed),
        zip32::AccountId::try_from(account).unwrap(),
        &AccountBirthday::from_parts(
            ChainState::empty(BlockHeight::from_u32(3_430_000), BlockHash([0; 32])),
            None,
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        unified_address(&db, &network).unwrap().as_deref(),
        vector["unified_addr"].as_str()
    );
    let status = status_of(&db, &network, "wallet", 3_430_001).unwrap();
    assert!(status.ready);
    assert_eq!(status.address.as_deref(), vector["unified_addr"].as_str());
    assert_eq!(
        (status.spendable.as_str(), status.pending.as_str()),
        ("0", "0")
    );
    assert!(shielded_history(&path, Chain::Zcash).unwrap().is_empty());
}

/// An ephemeral address is asked about only once its own time has come, the
/// one due longest first, and is then left until a later time. A sync that
/// asked about them together would show a server they are one wallet's.
#[test]
fn an_ephemeral_address_is_checked_alone_when_its_time_comes() {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let network = Network::MainNetwork;
    let path = crate::test_support::temp_path("wallet.sqlite");
    let mut db = open_zcash_db(&path, network).unwrap();
    db.import_account_hd(
        "Spectra",
        &secrecy::SecretVec::new(vec![7; 32]),
        zip32::AccountId::ZERO,
        &AccountBirthday::from_parts(
            ChainState::empty(BlockHeight::from_u32(3_430_000), BlockHash([0; 32])),
            None,
        ),
        None,
    )
    .unwrap();
    db.update_chain_tip(BlockHeight::from_u32(3_430_200))
        .unwrap();
    let conn = rusqlite::Connection::open(&path).unwrap();
    let times = || {
        conn.prepare(
            "SELECT cached_transparent_receiver_address, transparent_receiver_next_check_time
             FROM addresses WHERE key_scope = ?1 ORDER BY transparent_child_index",
        )
        .unwrap()
        .query_map([EPHEMERAL_KEY_SCOPE], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<i64>>(1)?))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
    };
    let set = |address: &str, time: i64| {
        conn.execute(
            "UPDATE addresses SET transparent_receiver_next_check_time = ?1
             WHERE cached_transparent_receiver_address = ?2",
            rusqlite::params![time, address],
        )
        .unwrap();
    };
    let encoded = |check: &TransactionsInvolvingAddress| {
        zcash_keys::encoding::AddressCodec::encode(&check.address(), &network)
    };

    // Before any is scheduled none is due, and each gets a time of its own
    // ahead.
    assert!(times().iter().all(|(_, time)| time.is_none()));
    let before = SystemTime::now() - Duration::from_secs(5);
    assert!(due_ephemeral_check(&mut db, before).unwrap().is_none());
    let scheduled = times();
    assert_eq!(scheduled.len(), 10);
    let floor = before.duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
    assert!(
        scheduled
            .iter()
            .all(|(_, time)| time.is_some_and(|time| time > floor)),
        "{scheduled:?}"
    );
    assert!(due_ephemeral_check(&mut db, before).unwrap().is_none());
    assert_eq!(times(), scheduled);

    // Two whose times have passed: the one due longest is asked about, and
    // what the server reports there is recorded as seen unspent at the tip,
    // which is what lets a TEX payment's stranded value be shielded.
    set(&scheduled[3].0, 2_000);
    set(&scheduled[6].0, 1_000);
    let first = due_ephemeral_check(&mut db, SystemTime::now())
        .unwrap()
        .unwrap();
    assert_eq!(encoded(&first), scheduled[6].0);
    let unspent = crate::api::lightwalletd::GetAddressUtxosReply {
        address: scheduled[6].0.clone(),
        txid: vec![9; 32],
        index: 0,
        script: zcash_transparent::address::Script::from(first.address().script())
            .0
            .0,
        value_zat: 40_010_000,
        height: 3_430_050,
    };
    record_ephemeral_check(&mut db, &first, vec![unspent]).unwrap();
    assert_eq!(
        conn.query_row(
            "SELECT address, value_zat, max_observed_unspent_height
             FROM transparent_received_outputs",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ),
        Ok((scheduled[6].0.clone(), 40_010_000_i64, Some(3_430_200_u32)))
    );

    // Asked about, it waits for a later time, and the other is next.
    let second = due_ephemeral_check(&mut db, SystemTime::now())
        .unwrap()
        .unwrap();
    assert_eq!(encoded(&second), scheduled[3].0);
    record_ephemeral_check(&mut db, &second, Vec::new()).unwrap();
    assert!(due_ephemeral_check(&mut db, before).unwrap().is_none());
    let after = times();
    assert!(after[3].1.unwrap() > floor && after[6].1.unwrap() > floor);
    for index in [0, 1, 2, 4, 5, 7, 8, 9] {
        assert_eq!(after[index], scheduled[index]);
    }
}

/// With no lightwalletd server among the network's endpoints there is
/// nothing to scan from: the sync is refused and the wallet stays unsynced.
#[tokio::test]
async fn a_sync_with_no_lightwalletd_server_is_refused() {
    let service = crate::service::loopback_service::open().await;
    let wallet = service
        .import(fixture(Chain::Zcash, WalletSetupMethod::ImportPhrase))
        .await;
    service
        .apply_state_command(StateCommand::SetAppSetting {
            update: crate::store::state::AppSettingUpdate::CustomEndpointsOnly {
                chain_id: Chain::Zcash,
                value: true,
            },
        })
        .await
        .unwrap();
    let refusal = service
        .sync_zcash_shielded(wallet.clone(), None)
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(
        refusal,
        "Zcash needs a lightwalletd server to scan shielded funds. Add one for it."
    );
    assert!(!service.zcash_shielded_status(wallet).await.unwrap().ready);
}

/// The transparent inputs' amounts and scripts, which ZIP 244 signs over and
/// a transaction does not carry.
#[derive(Clone, Debug)]
struct Spent {
    amounts: Vec<zcash_protocol::value::Zatoshis>,
    scripts: Vec<zcash_transparent::address::Script>,
}

impl zcash_transparent::bundle::Authorization for Spent {
    type ScriptSig = zcash_transparent::address::Script;
}

impl zcash_transparent::sighash::TransparentAuthorizingContext for Spent {
    fn input_amounts(&self) -> Vec<zcash_protocol::value::Zatoshis> {
        self.amounts.clone()
    }
    fn input_scriptpubkeys(&self) -> Vec<zcash_transparent::address::Script> {
        self.scripts.clone()
    }
}

struct WithSpent;

impl zcash_primitives::transaction::Authorization for WithSpent {
    type TransparentAuth = Spent;
    type SaplingAuth = sapling_crypto::bundle::Authorized;
    type OrchardAuth = orchard::bundle::Authorized;
}

/// A transaction shielding a transparent output into Ironwood, mined under
/// NU7 (`zcash-nu7-transactions.json`): core reads the network's txid,
/// branch and expiry from its bytes, and its input's signature verifies over
/// the V6 digest librustzcash signs a shielding with.
#[test]
fn a_mainnet_nu7_shielding_reads_and_verifies_as_the_network_does() {
    use zcash_primitives::transaction::sighash::{PrecomputedSighashData, SignableInput};
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/zcash-nu7-transactions.json"
    ))
    .unwrap();
    let vector = &fixture["shielding"];
    let network = Chain::Zcash.zcash_network().unwrap();
    let raw_hex = vector["hex"].as_str().unwrap();
    let raw = hex::decode(raw_hex).unwrap();
    assert_eq!(
        zcash_txid(&network, &raw).unwrap(),
        vector["txid"].as_str().unwrap()
    );
    assert_eq!(
        u64::from(zcash_expiry_height(&network, raw_hex).unwrap()),
        vector["expiry_height"].as_u64().unwrap()
    );
    let tx = read_transaction(&network, &raw).unwrap();
    let height = u32::try_from(vector["height"].as_u64().unwrap()).unwrap();
    assert_eq!(u32::from(tx.consensus_branch_id()), 0x7719_0ad9);
    assert_eq!(
        Chain::Zcash.zcash_consensus_branch(height),
        Ok(u32::from(tx.consensus_branch_id()))
    );
    assert!(tx.ironwood_bundle().is_some());

    let spent = vector["spent"].as_array().unwrap();
    let scripts: Vec<_> = spent
        .iter()
        .map(|output| {
            zcash_transparent::address::Script(zcash_script::script::Code(
                hex::decode(output["script_pubkey"].as_str().unwrap()).unwrap(),
            ))
        })
        .collect();
    let context = Spent {
        amounts: spent
            .iter()
            .map(|output| {
                zcash_protocol::value::Zatoshis::from_u64(output["value"].as_u64().unwrap())
                    .unwrap()
            })
            .collect(),
        scripts: scripts.clone(),
    };
    let script_sigs: Vec<Vec<u8>> = tx
        .transparent_bundle()
        .unwrap()
        .vin
        .iter()
        .map(|input| input.script_sig().0.0.clone())
        .collect();
    assert_eq!(script_sigs.len(), spent.len());
    let data = tx.into_data().map_bundles::<WithSpent>(
        |bundle| {
            bundle.map(|bundle| zcash_transparent::bundle::Bundle {
                vin: bundle
                    .vin
                    .iter()
                    .map(|input| {
                        zcash_transparent::bundle::TxIn::from_parts(
                            input.prevout().clone(),
                            input.script_sig().clone(),
                            input.sequence(),
                        )
                    })
                    .collect(),
                vout: bundle.vout.clone(),
                authorization: context.clone(),
            })
        },
        |sapling| sapling,
        |orchard| orchard,
    );
    let sighashes = PrecomputedSighashData::new(data);
    let secp = secp256k1::Secp256k1::verification_only();
    for (index, script_sig) in script_sigs.iter().enumerate() {
        let length = usize::from(script_sig[0]);
        let (signature, hash_type) = script_sig[1..1 + length].split_at(length - 1);
        let public = &script_sig[2 + length..];
        let signable = zcash_transparent::sighash::SignableInput::from_parts(
            sighashes.tx().transparent_bundle().unwrap(),
            zcash_transparent::sighash::SighashType::parse(hash_type[0]).unwrap(),
            index,
            &scripts[index],
            &scripts[index],
            context.amounts[index],
        )
        .unwrap();
        let digest = sighashes.signature_hash(&SignableInput::Transparent(signable));
        secp.verify_ecdsa(
            &secp256k1::Message::from_digest(*digest.as_ref()),
            &secp256k1::ecdsa::Signature::from_der(signature).unwrap(),
            &secp256k1::PublicKey::from_slice(public).unwrap(),
        )
        .unwrap();
    }
}

/// A history row shows a memo's text (ZIP-302): its UTF-8 up to the
/// padding, and nothing for an empty memo or one of arbitrary data.
#[test]
fn a_memo_shows_its_text_and_nothing_else() {
    let memo = |bytes: &[u8]| {
        zcash_protocol::memo::MemoBytes::from_bytes(bytes)
            .unwrap()
            .as_array()
            .to_vec()
    };
    assert_eq!(
        text_memo(&memo("thanks, 谢谢".as_bytes())).as_deref(),
        Some("thanks, 谢谢")
    );
    assert_eq!(
        text_memo(zcash_protocol::memo::MemoBytes::empty().as_array()),
        None
    );
    assert_eq!(text_memo(&memo(&[0xff, 1, 2, 3])), None);
    assert_eq!(text_memo(&memo(&[0xf5, 1])), None);
}

/// A wallet watched by its account's unified full viewing key holds that
/// account: the phrase wallet's transparent address and account key, a
/// shielded account it scans from its restore height, and no spending. A key
/// for the other network, an address beside it, and a key without the
/// account's three parts are refused.
#[tokio::test]
async fn a_viewing_key_watches_the_account_it_views() {
    let (seeding, _database) = service().await;
    let seeded = imported(&seeding, Chain::Zcash, WalletSetupMethod::ImportPhrase).await;
    let key = seeding
        .export_wallet_key(
            seeded.id.clone(),
            crate::service::WalletKeyKind::ZcashViewingKey,
            None,
        )
        .await
        .unwrap();
    assert!(key.value.starts_with("uview1"), "{}", key.value);
    assert_eq!(
        key.format.format,
        crate::derivation::setup::WalletSecretFormat::ZcashViewingKey
    );
    let (watching, _watching_database) = service().await;
    let mut commit = fixture(Chain::Zcash, WalletSetupMethod::WatchViewKey);
    commit.request.kind = crate::derivation::import::WalletImportKind::WatchViewKey {
        address: None,
        view_key: format!("  {}  ", key.value),
    };
    commit.restore_height = Some(3_000_000);
    let watched = watching
        .import_wallets(commit.clone())
        .await
        .unwrap()
        .wallets[0]
        .clone();
    assert_eq!(watched.signing, WalletSigning::WatchOnly);
    assert_eq!(
        (watched.address.as_deref(), watched.restore_height),
        (seeded.address.as_deref(), Some(3_000_000))
    );
    assert_eq!(
        crate::derivation::account_key::first_receive_address(
            Chain::Zcash,
            watched.xpub.as_deref().unwrap()
        )
        .unwrap(),
        seeded.address.clone().unwrap()
    );
    assert_eq!(
        shielded_account(&watched).unwrap(),
        ShieldedAccount::ViewingKey
    );
    // The key it is watched by exports as it was given, without a password.
    assert_eq!(
        watching
            .wallet_key_exports(watched.id.clone())
            .await
            .unwrap(),
        vec![crate::service::WalletKeyKind::ZcashViewingKey]
    );
    assert_eq!(
        watching
            .export_wallet_key(
                watched.id.clone(),
                crate::service::WalletKeyKind::ZcashViewingKey,
                None
            )
            .await
            .unwrap()
            .value,
        key.value
    );
    assert!(
        !watching
            .zcash_shielded_status(watched.id.clone())
            .await
            .unwrap()
            .ready
    );
    for refused in [
        watching
            .build_zcash_shielded_send(
                watched.id.clone(),
                vec![crate::send::SendPayment {
                    address: seeded.address.clone().unwrap(),
                    amount: "0.1".into(),
                    memo: None,
                }],
            )
            .await
            .unwrap_err(),
        watching
            .build_zcash_shielding(watched.id.clone())
            .await
            .unwrap_err(),
    ] {
        assert_eq!(refused.to_string(), "a watch-only wallet cannot send");
    }

    // Given its phrase, the watched wallet spends: its view-only shielded
    // database goes, to be made again from the seed from the height it was
    // watched from.
    let path = crate::wallet_db::zcash::zcash_db_path(
        &watching.bound_database().await.unwrap(),
        &watched.id,
    )
    .unwrap();
    crate::wallet_db::zcash::open_zcash_db(&path, zcash_protocol::consensus::Network::MainNetwork)
        .unwrap();
    assert!(path.exists());
    let mut phrase = fixture(Chain::Zcash, WalletSetupMethod::ImportPhrase);
    phrase.upgrade_wallet_id = Some(watched.id.clone());
    let upgraded = watching.import_wallets(phrase).await.unwrap();
    assert!(upgraded.upgraded);
    let upgraded = &upgraded.wallets[0];
    assert_eq!(
        (upgraded.id.as_str(), upgraded.restore_height),
        (watched.id.as_str(), Some(3_000_000))
    );
    assert_eq!(
        shielded_account(upgraded).unwrap(),
        ShieldedAccount::Seed(0)
    );
    assert!(!path.exists());

    let (other, _other_database) = service().await;
    let refused = |commit: crate::derivation::import::WalletImportCommit| {
        let other = other.clone();
        async move { other.import_wallets(commit).await.unwrap_err().to_string() }
    };
    let mut testnet = commit.clone();
    testnet.request.chain = Chain::ZcashTestnet;
    assert_eq!(
        refused(testnet).await,
        "That viewing key belongs to a different network."
    );
    let mut with_address = commit.clone();
    with_address.request.kind = crate::derivation::import::WalletImportKind::WatchViewKey {
        address: seeded.address.clone(),
        view_key: key.value.clone(),
    };
    assert_eq!(
        refused(with_address).await,
        "A Zcash viewing key names its own addresses."
    );
    // The account's Orchard part alone.
    let orchard_only = zcash_keys::keys::UnifiedFullViewingKey::decode(
        &zcash_protocol::consensus::Network::MainNetwork,
        &key.value,
    )
    .unwrap();
    let orchard_only = {
        use zcash_address::unified::Encoding;
        zcash_address::unified::Ufvk::try_from_items(
            zcash_address::unified::Revision::R0,
            vec![zcash_address::unified::Uitem::Data(
                zcash_address::unified::Fvk::Orchard(orchard_only.orchard().unwrap().to_bytes()),
            )],
        )
        .unwrap()
        .encode(&zcash_protocol::consensus::NetworkType::Main)
    };
    let mut partial = commit.clone();
    partial.request.kind = crate::derivation::import::WalletImportKind::WatchViewKey {
        address: None,
        view_key: orchard_only,
    };
    assert_eq!(
        refused(partial).await,
        "A Zcash viewing key is watched with its transparent, Sapling and Orchard parts."
    );
}
