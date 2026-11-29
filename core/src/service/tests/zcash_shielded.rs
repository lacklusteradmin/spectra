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
    let (service, directory) = service().await;
    let wallet = imported(&service, Chain::Zcash, WalletSetupMethod::ImportPhrase).await;
    assert_eq!(shielded_account(&wallet).unwrap(), 0);
    assert_eq!(
        shielded_account(&at_path(&wallet, "m/44'/133'/5'/0/0")).unwrap(),
        5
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
    assert_eq!(shielded_account(&testnet).unwrap(), 0);
    assert!(shielded_account(&at_path(&testnet, "m/44'/133'/0'/0/0")).is_err());

    let mut custom = wallet.clone();
    custom.derivation_flags.hmac_key = true;
    assert!(shielded_account(&custom).is_err());
    let bitcoin = imported(&service, Chain::Bitcoin, WalletSetupMethod::ImportPhrase).await;
    assert_eq!(
        shielded_account(&bitcoin).unwrap_err().to_string(),
        "Only a Zcash wallet holds shielded funds."
    );
    std::fs::remove_dir_all(directory).unwrap();

    // The same address from its key, or watched: no seed, no account.
    for method in [
        WalletSetupMethod::ImportPrivateKey,
        WalletSetupMethod::WatchAddresses,
    ] {
        let (service, directory) = crate::derivation::setup::tests::service().await;
        let wallet = imported(&service, Chain::Zcash, method).await;
        assert_eq!(
            shielded_account(&wallet).unwrap_err().to_string(),
            "Shielded funds need a Zcash wallet restored from its seed phrase."
        );
        assert!(
            service
                .zcash_shielded_status(wallet.id.clone())
                .await
                .is_err()
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
}

/// Before its first sync a wallet has no shielded account: nothing is
/// spendable, the scan has not begun at its restore height, and nothing
/// counts toward its balance.
#[tokio::test]
async fn an_unsynced_wallet_holds_nothing_shielded() {
    let (service, directory) = service().await;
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
    std::fs::remove_dir_all(directory).unwrap();
}

/// The address a synced account shows is the reference implementation's for
/// its seed and account: Orchard and Sapling receivers, no transparent one.
#[test]
fn an_account_receives_at_its_reference_unified_address() {
    let vectors = vectors();
    let vector = &vectors["unified"]["vectors"][3];
    assert!(vector["p2pkh_bytes"].is_null() && vector["diversifier_index"] == 0);
    let network = Network::MainNetwork;
    let directory = std::env::temp_dir().join(crate::store::new_id());
    let path = directory.join("wallet.sqlite");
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
    std::fs::remove_dir_all(directory).unwrap();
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
