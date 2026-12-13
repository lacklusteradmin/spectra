use super::*;
use crate::send::polkadot::PreparedPolkadotTransaction;
use parity_scale_codec::{Compact, Decode, Encode};
use std::sync::{Arc, Mutex};
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::method};

pub(crate) fn fixture(chain: Chain) -> &'static [u8] {
    // Each runtime's V15 metadata, as `Metadata_metadata_at_version(15)`
    // answered it at a finalized block on the network's official node in
    // `core/data/endpoints.toml`, 2026-12-12.
    match chain {
        Chain::Polkadot => {
            include_bytes!("../../../tests/fixtures/asset-hub-polkadot-metadata.scale")
        }
        Chain::PolkadotWestend => {
            include_bytes!("../../../tests/fixtures/asset-hub-westend-metadata.scale")
        }
        Chain::Bittensor => {
            include_bytes!("../../../tests/fixtures/bittensor-finney-metadata.scale")
        }
        Chain::Kusama => include_bytes!("../../../tests/fixtures/asset-hub-kusama-metadata.scale"),
        Chain::Astar => include_bytes!("../../../tests/fixtures/astar-metadata.scale"),
        _ => panic!("fixture needs a Substrate chain"),
    }
}

/// The runtime version each metadata fixture was read at: spec name, spec
/// version and transaction version.
pub(crate) fn runtime_version_fixture(chain: Chain) -> (&'static str, u32, u32) {
    match chain {
        Chain::Polkadot => ("statemint", 2_007_001, 15),
        Chain::Kusama => ("statemine", 2_007_001, 15),
        Chain::PolkadotWestend => ("westmint", 1_026_003, 16),
        Chain::Astar => ("astar", 2_602, 3),
        Chain::Bittensor => ("node-subtensor", 502, 3),
        _ => panic!("fixture needs a Substrate chain"),
    }
}

/// `state_getRuntimeVersion`'s answer for the fixture's runtime.
pub(crate) fn runtime_version_result(chain: Chain) -> Value {
    let (name, spec, transaction) = runtime_version_fixture(chain);
    json!({"specName": name, "specVersion": spec, "transactionVersion": transaction})
}

/// `Metadata_metadata_at_version(15)`'s answer for the fixture's runtime:
/// `Some(OpaqueMetadata)`.
pub(crate) fn metadata_result(chain: Chain) -> Value {
    json!(format!(
        "0x{}",
        hex::encode(Some(fixture(chain).to_vec()).encode())
    ))
}

/// Whether a `state_call` asks for V15 metadata, as `metadata_at` does.
pub(crate) fn asks_for_metadata(body: &Value) -> bool {
    body["method"] == "state_call"
        && body["params"][0] == "Metadata_metadata_at_version"
        && body["params"][1] == "0x0f000000"
}

/// The metadata hash @polkadot-api/merkleize-metadata computes for the
/// fixture's runtime (`substrate-metadata-hashes.json`).
pub(crate) fn independent_metadata_hash(chain: Chain) -> [u8; 32] {
    let hashes: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/substrate-metadata-hashes.json"
    ))
    .unwrap();
    decode_hex(hashes[chain.str_id()]["metadataHash"].as_str().unwrap())
        .unwrap()
        .try_into()
        .unwrap()
}

pub(crate) fn runtime_fixture(chain: Chain) -> PolkadotRuntime {
    let metadata = metadata::Metadata::decode(fixture(chain)).unwrap();
    let (transfer_pallet, transfer_call, existential_deposit, extensions) =
        metadata.contract(chain).unwrap();
    let (spec_name, spec_version, transaction_version) = runtime_version_fixture(chain);
    PolkadotRuntime {
        spec_version,
        transaction_version,
        genesis_hash: chain.substrate_genesis_hash().unwrap().into(),
        metadata_hash: metadata
            .metadata_hash(chain, spec_name, spec_version)
            .unwrap(),
        transfer_pallet,
        transfer_call,
        existential_deposit,
        extensions,
    }
}

#[derive(Clone)]
struct State {
    genesis: String,
    nonce: u64,
    fee: u128,
    free: u128,
}

async fn node(chain: Chain) -> (SubstrateClient, Arc<Mutex<State>>, MockServer) {
    let state = Arc::new(Mutex::new(State {
        genesis: chain.substrate_genesis_hash().unwrap().into(),
        nonce: 7,
        fee: 8_758_355,
        free: 100_000_000_000,
    }));
    let server = MockServer::start().await;
    let copy = state.clone();
    Mock::given(method("POST"))
        .respond_with(move |request: &Request| {
            let body: Value = serde_json::from_slice(&request.body).unwrap();
            let live = copy.lock().unwrap();
            let result = match body["method"].as_str().unwrap() {
                "chain_getBlockHash" if body["params"][0] == 0 => json!(live.genesis),
                "chain_getBlockHash" | "chain_getFinalizedHead" => {
                    json!(format!("0x{}", "11".repeat(32)))
                }
                "chain_getHeader" => json!({"number":"0x64"}),
                "state_call" if asks_for_metadata(&body) => metadata_result(chain),
                "state_getRuntimeVersion" => runtime_version_result(chain),
                "system_accountNextIndex" => json!(live.nonce),
                "payment_queryInfo" => json!({"partialFee":live.fee.to_string()}),
                "state_getStorage" => {
                    let mut bytes = vec![0; 16];
                    let width = chain.substrate_balance_bytes().unwrap();
                    bytes.extend(&live.free.to_le_bytes()[..width]);
                    bytes.extend(vec![0; 2 * width + 16]);
                    json!(format!("0x{}", hex::encode(bytes)))
                }
                method => panic!("unexpected RPC {method}"),
            };
            ResponseTemplate::new(200)
                .set_body_json(json!({"jsonrpc":"2.0","id":1,"result":result}))
        })
        .mount(&server)
        .await;
    (
        SubstrateClient::new(Arc::new(vec![server.uri()])),
        state,
        server,
    )
}

#[test]
fn live_metadata_contracts_select_asset_hub_calls_and_deposits() {
    for (chain, ed) in [
        (Chain::Polkadot, 100_000_000),
        (Chain::PolkadotWestend, 1_000_000_000),
    ] {
        let runtime = runtime_fixture(chain);
        assert_eq!((runtime.transfer_pallet, runtime.transfer_call), (10, 3));
        assert_eq!(runtime.existential_deposit, ed);
        assert!(
            runtime
                .extensions
                .contains(&PolkadotExtension::MetadataHash)
        );
    }
}

#[tokio::test]
async fn wrong_relay_genesis_is_refused_before_balance_or_nonce() {
    for chain in Chain::all().filter(|chain| chain.is_substrate()) {
        let (client, live, server) = node(chain).await;
        live.lock().unwrap().genesis =
            "0x91b171bb158e2d3848fa23a9f1c25182fb8e20313b2c1eb49219da7a70ce90c3".into();
        assert!(
            client
                .fetch_balance(chain, &[0; 32])
                .await
                .unwrap_err()
                .to_string()
                .contains("wrong Substrate")
        );
        let requests = server.received_requests().await.unwrap();
        assert!(requests.iter().all(
            |r| serde_json::from_slice::<Value>(&r.body).unwrap()["method"] == "chain_getBlockHash"
        ));
    }
}

#[tokio::test]
async fn asset_hub_signing_uses_genesis_and_all_current_extensions_and_rechecks_funds() {
    let (client, live, _server) = node(Chain::Polkadot).await;
    let key = [7u8; 32];
    let pair = schnorrkel::MiniSecretKey::from_bytes(&key)
        .unwrap()
        .expand_to_keypair(schnorrkel::ExpansionMode::Ed25519);
    let sender = crate::derivation::primitives::encode_ss58(&pair.public.to_bytes(), 0);
    let prepared = crate::send::polkadot::prepare_transfer(
        &client,
        Chain::Polkadot,
        &sender,
        &sender,
        10_000_000_000,
    )
    .await
    .unwrap();
    let raw = prepared.sign(&key, &pair.public.to_bytes()).unwrap();
    let mut bytes = raw.as_slice();
    let length = Compact::<u32>::decode(&mut bytes).unwrap().0 as usize;
    assert_eq!(length, bytes.len());
    assert_eq!(&bytes[..2], &[0x84, 0]);
    assert_eq!(bytes[2..34], pair.public.to_bytes());
    assert_eq!(bytes[34], 1);
    let signature = schnorrkel::Signature::from_bytes(&bytes[35..99]).unwrap();
    let mut expected = vec![10, 3, 0];
    expected.extend(pair.public.to_bytes());
    expected.extend(Compact(10_000_000_000u128).encode());
    expected.extend([0, 28, 0, 0, 1]); // immortal, nonce 7, zero tip, None asset, metadata hash enabled
    expected.extend(2_007_001u32.to_le_bytes());
    expected.extend(15u32.to_le_bytes());
    let genesis = hex::decode(
        Chain::Polkadot
            .substrate_genesis_hash()
            .unwrap()
            .trim_start_matches("0x"),
    )
    .unwrap();
    expected.extend(&genesis);
    expected.extend(&genesis);
    expected.push(1); // Some(metadata hash)
    expected.extend(independent_metadata_hash(Chain::Polkadot));
    assert_eq!(prepared.signing_payload().unwrap(), expected);
    pair.public
        .verify_simple(b"substrate", &expected, &signature)
        .unwrap();
    let uniform = schnorrkel::MiniSecretKey::from_bytes(&key)
        .unwrap()
        .expand_to_keypair(schnorrkel::ExpansionMode::Uniform);
    let mut uniform_prepared = prepared.clone();
    uniform_prepared.sender = uniform.public.to_bytes();
    let uniform_raw = uniform_prepared
        .sign(&key, &uniform.public.to_bytes())
        .unwrap();
    let (_, uniform_body) = {
        let mut body = uniform_raw.as_slice();
        let length = Compact::<u32>::decode(&mut body).unwrap();
        (length, body)
    };
    let signature = schnorrkel::Signature::from_bytes(&uniform_body[35..99]).unwrap();
    uniform
        .public
        .verify_simple(
            b"substrate",
            &uniform_prepared.signing_payload().unwrap(),
            &signature,
        )
        .unwrap();
    assert_eq!(&bytes[99..104], &[0, 28, 0, 0, 1]);
    assert!(prepared.sign(&[8; 32], &pair.public.to_bytes()).is_err());
    // A soft junction's 64-byte expanded key signs as its own account, and
    // as no other.
    let (soft, _) = crate::derivation::substrate_path::derive(
        &key,
        schnorrkel::ExpansionMode::Ed25519,
        &crate::derivation::substrate_path::parse("//polkadot/0").unwrap(),
    )
    .unwrap();
    let soft_public = soft.to_public().to_bytes();
    let mut soft_prepared = prepared.clone();
    soft_prepared.sender = soft_public;
    let soft_raw = soft_prepared.sign(&soft.to_bytes(), &soft_public).unwrap();
    let mut soft_body = soft_raw.as_slice();
    Compact::<u32>::decode(&mut soft_body).unwrap();
    assert_eq!(soft_body[2..34], soft_public);
    schnorrkel::PublicKey::from_bytes(&soft_public)
        .unwrap()
        .verify_simple(
            b"substrate",
            &soft_prepared.signing_payload().unwrap(),
            &schnorrkel::Signature::from_bytes(&soft_body[35..99]).unwrap(),
        )
        .unwrap();
    assert!(
        prepared
            .sign(&soft.to_bytes(), &pair.public.to_bytes())
            .is_err()
    );
    prepared
        .validate_for_signing(&client, Chain::Polkadot, &sender)
        .await
        .unwrap();
    live.lock().unwrap().fee += 1;
    assert!(
        prepared
            .validate_for_signing(&client, Chain::Polkadot, &sender)
            .await
            .unwrap_err()
            .to_string()
            .contains("fee increased")
    );
    live.lock().unwrap().fee -= 1;
    live.lock().unwrap().free =
        prepared.amount + prepared.fee + prepared.runtime.existential_deposit - 1;
    assert!(
        prepared
            .validate_for_signing(&client, Chain::Polkadot, &sender)
            .await
            .unwrap_err()
            .to_string()
            .contains("Insufficient")
    );
    live.lock().unwrap().nonce = u64::from(u32::MAX) + 1;
    assert!(client.fetch_nonce(&sender).await.is_err());
    live.lock().unwrap().nonce = 7;
    live.lock().unwrap().free = 1u128 << 100;
    let large = crate::send::polkadot::prepare_transfer(
        &client,
        Chain::Polkadot,
        &sender,
        &sender,
        u128::from(u64::MAX) + 1,
    )
    .await
    .unwrap();
    let payload = large.signing_payload().unwrap();
    let mut encoded_amount = &payload[35..];
    assert_eq!(
        Compact::<u128>::decode(&mut encoded_amount).unwrap().0,
        u128::from(u64::MAX) + 1
    );
}

#[test]
fn keep_alive_reductions_follow_runtime_freeze_and_reserve_rules() {
    let balance = SubstrateBalance {
        free: 100,
        reserved: 10,
        frozen: 40,
    };
    assert_eq!(balance.keep_alive_spendable(20), 70);
    assert_eq!(balance.keep_alive_spendable(50), 50);
    let prepared = PreparedPolkadotTransaction {
        runtime: runtime_fixture(Chain::PolkadotWestend),
        sender: [0; 32],
        call_data: crate::send::polkadot::native_transfer_call(
            &runtime_fixture(Chain::PolkadotWestend),
            &[1; 32],
            u128::MAX,
        ),
        nonce: u32::MAX,
        amount: u128::MAX,
        asset: None,
        fee: 1,
        finalized_number: 0,
    };
    assert!(!prepared.fee_extrinsic().unwrap().is_empty());
}

#[tokio::test]
async fn finney_signing_uses_runtime_call_extensions_and_balance_width() {
    let (client, live, _server) = node(Chain::Bittensor).await;
    let key = [7u8; 32];
    let pair = schnorrkel::MiniSecretKey::from_bytes(&key)
        .unwrap()
        .expand_to_keypair(schnorrkel::ExpansionMode::Ed25519);
    let sender = crate::derivation::primitives::encode_ss58(&pair.public.to_bytes(), 42);
    let prepared = crate::send::polkadot::prepare_transfer(
        &client,
        Chain::Bittensor,
        &sender,
        &sender,
        1_000_000_000,
    )
    .await
    .unwrap();
    assert_eq!(prepared.runtime.existential_deposit, 500);
    let raw = prepared.sign(&key, &pair.public.to_bytes()).unwrap();
    let mut body = raw.as_slice();
    let length = Compact::<u32>::decode(&mut body).unwrap().0 as usize;
    assert_eq!(length, body.len());
    assert_eq!(&body[99..106], &[0, 28, 0, 1, 5, 3, 0]); // immortal, nonce, tip, metadata mode, call
    let payload = prepared.signing_payload().unwrap();
    pair.public
        .verify_simple(
            b"substrate",
            &payload,
            &schnorrkel::Signature::from_bytes(&body[35..99]).unwrap(),
        )
        .unwrap();
    // Some(metadata hash) ends AdditionalSigned.
    assert_eq!(payload[payload.len() - 33], 1);
    assert_eq!(
        payload[payload.len() - 32..],
        independent_metadata_hash(Chain::Bittensor)
    );
    prepared
        .validate_for_submission(&client, Chain::Bittensor)
        .await
        .unwrap();
    live.lock().unwrap().fee += 1;
    assert!(
        prepared
            .validate_for_submission(&client, Chain::Bittensor)
            .await
            .is_err()
    );
    live.lock().unwrap().genesis = Chain::Polkadot.substrate_genesis_hash().unwrap().into();
    assert!(
        client
            .polkadot_context(Chain::Bittensor)
            .await
            .unwrap_err()
            .to_string()
            .contains("wrong Substrate")
    );
    assert!(
        crate::send::polkadot::prepare_transfer(
            &client,
            Chain::Bittensor,
            &sender,
            &sender,
            u128::from(u64::MAX) + 1
        )
        .await
        .is_err()
    );
}

mod account_tests {
    use super::*;

    /// Records read from `rpc.polkadot.io` (the treasury, `u128` balances)
    /// and `entrypoint-finney.opentensor.ai` (`u64` balances), 2026-09-29.
    #[test]
    fn account_records_decode_at_each_chains_balance_width() {
        let treasury: [u8; 32] =
            hex::decode("6d6f646c70792f74727372790000000000000000000000000000000000000000")
                .unwrap()
                .try_into()
                .unwrap();
        assert_eq!(
            system_account_key(&treasury),
            "0x26aa394eea5630e07c48ae0c9558cef7b99d880ec681799c0cf30e8886371da95ecffd7b6c0f78751baa9d281e0bfa3a6d6f646c70792f74727372790000000000000000000000000000000000000000"
        );
        let polkadot = hex::decode("000000000000000001000000000000001a8ea401a31900000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000080").unwrap();
        assert_eq!(
            decode_account_info(&polkadot, 16).unwrap(),
            SubstrateBalance {
                free: 28_187_897_925_146,
                reserved: 0,
                frozen: 0
            }
        );
        let bittensor = hex::decode("88ff1000000000000100000000000000a006fe05000000000000000000000000000000000000000000000000000000000000000000000080").unwrap();
        assert_eq!(
            decode_account_info(&bittensor, 8).unwrap(),
            SubstrateBalance {
                free: 100_533_920,
                reserved: 0,
                frozen: 0
            }
        );
        // Read at the wrong width, either record is refused, not misread.
        assert!(decode_account_info(&polkadot, 8).is_err());
        assert!(decode_account_info(&bittensor, 16).is_err());
    }

    /// The treasury's records read at one finalized block from every
    /// configured Kusama Asset Hub and Astar endpoint on 2026-11-24, which
    /// all answered these bytes; both networks hold `u128` balances.
    #[test]
    fn kusama_and_astar_records_decode_at_u128() {
        let kusama = hex::decode("00000000010000000100000001000000ec25ba5a6621e60d0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000080").unwrap();
        let astar = hex::decode("00000000000000000100000018000000d47a5540c1c4f177c73afc0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000080").unwrap();
        for (chain, record, free) in [
            (Chain::Kusama, &kusama, 1_001_524_690_629_043_692u128),
            (Chain::Astar, &astar, 304_926_883_343_869_153_836_890_836),
        ] {
            assert_eq!(
                decode_account_info(record, chain.substrate_balance_bytes().unwrap()).unwrap(),
                SubstrateBalance {
                    free,
                    reserved: 0,
                    frozen: 0
                },
                "{chain}"
            );
            assert!(decode_account_info(record, 8).is_err());
        }
    }

    #[test]
    fn frozen_funds_beyond_the_reserve_are_not_transferable() {
        let staked = SubstrateBalance {
            free: 100,
            reserved: 10,
            frozen: 40,
        };
        assert_eq!(staked.transferable(), 70);
        let covered = SubstrateBalance {
            free: 100,
            reserved: 50,
            frozen: 40,
        };
        assert_eq!(covered.transferable(), 100);
    }
}
