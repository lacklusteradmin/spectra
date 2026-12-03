use super::*;
use crate::registry::Chain;

fn vectors() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/cip113.json")).unwrap()
}

fn deployment(chain: &str) -> &'static Deployment {
    Chain::from_str_id(chain)
        .unwrap()
        .cip113_deployment()
        .unwrap()
}

#[test]
fn each_network_names_the_audited_deployment() {
    let vectors = vectors();
    for (chain, expected) in vectors["deployments"].as_object().unwrap() {
        assert_eq!(
            hex::encode(deployment(chain).logic_base),
            expected["logic_base"].as_str().unwrap(),
            "{chain}"
        );
    }
    assert_eq!(
        hex::encode(deployment("cardano").registry),
        "484e733d122af44e6101988bcc47ed261a7af5c43c797e89d60e3075"
    );
}

#[test]
fn a_smart_wallet_is_the_owners_payment_credential_under_the_logic_base() {
    let vectors = vectors();
    let example = &vectors["cip_example"];
    let preview = Deployment {
        logic_base: hex::decode(example["logic_base"].as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap(),
        registry: [0; 28],
    };
    assert_eq!(
        preview
            .smart_wallet_address(example["address"].as_str().unwrap())
            .unwrap()
            .as_deref(),
        example["printed"].as_str()
    );
    for vector in vectors["phrase_vectors"]
        .as_array()
        .unwrap()
        .iter()
        .chain(vectors["address_vectors"].as_array().unwrap())
    {
        let chain = vector["chain"].as_str().unwrap();
        let address = vector["address"].as_str().unwrap();
        assert_eq!(
            deployment(chain).smart_wallet_address(address).unwrap(),
            vector["smart_wallet"].as_str().map(str::to_string),
            "{address}"
        );
    }
}

#[test]
fn a_smart_wallet_refuses_an_address_of_another_network_or_shape() {
    let mainnet = deployment("cardano");
    // A Byron address has no Shelley payment credential to name.
    assert_eq!(
        mainnet
            .smart_wallet_address("Ae2tdPwUPEZFRbyhz3cpfC2CumGzNkFBN2L42rcUc2yjQpEkxDbkPodpMAi")
            .unwrap(),
        None
    );
    let vectors = vectors();
    let address = vectors["phrase_vectors"][0]["address"].as_str().unwrap();
    let mut bytes = crate::derivation::cardano::decode_cardano_addr_bytes(address).unwrap();
    // A mainnet header under the testnet prefix.
    let hrp = bech32::Hrp::parse("addr_test").unwrap();
    let mismatched = bech32::encode::<bech32::Bech32>(hrp, &bytes).unwrap();
    assert!(mainnet.smart_wallet_address(&mismatched).is_err());
    // A base address one byte short.
    bytes.pop();
    let short =
        bech32::encode::<bech32::Bech32>(bech32::Hrp::parse("addr").unwrap(), &bytes).unwrap();
    assert!(mainnet.smart_wallet_address(&short).is_err());
}

#[test]
fn a_registry_node_decodes_as_plutus_data() {
    for vector in vectors()["registry_nodes"].as_array().unwrap() {
        let node =
            RegistryNode::decode(&hex::decode(vector["datum"].as_str().unwrap()).unwrap()).unwrap();
        let credential = |expected: &serde_json::Value| {
            let hash = hex::decode(expected["hash"].as_str().unwrap()).unwrap();
            match expected["kind"].as_str().unwrap() {
                "key" => Credential::Key(hash),
                _ => Credential::Script(hash),
            }
        };
        let output = vector["output"].as_str().unwrap();
        assert_eq!(
            hex::encode(node.key),
            vector["key"].as_str().unwrap(),
            "{output}"
        );
        assert_eq!(
            node.transfer_logic,
            credential(&vector["transfer_logic"]),
            "{output}"
        );
        assert_eq!(
            node.third_party_logic,
            credential(&vector["third_party_logic"]),
            "{output}"
        );
        assert_eq!(
            node.global_state.map(hex::encode),
            vector["global_state"].as_str().map(str::to_string),
            "{output}"
        );
    }
}

#[test]
fn a_registry_node_refuses_another_shape() {
    let datum = hex::decode(vectors()["registry_nodes"][0]["datum"].as_str().unwrap()).unwrap();
    // The origin node's key is empty, so it registers no policy.
    let origin = hex::decode(
        "d8799f40581c01c24df7941f8b5856762fcc8aa0bb61a8c24f0911ed6aef474034d0d8799f40ffd8799f40ffd8799f40ffd8799f40ff40ff",
    )
    .unwrap();
    assert!(RegistryNode::decode(&origin).is_err());
    // Constructor 1 is not a node.
    let mut other = datum.clone();
    other[1] = 0x7a;
    assert!(RegistryNode::decode(&other).is_err());
    assert!(RegistryNode::decode(&datum[..datum.len() - 1]).is_err());
}

#[test]
fn a_nodes_terms_say_what_its_issuer_can_do() {
    let node = |third_party: Credential, global_state: Option<[u8; 28]>| RegistryNode {
        key: [1; 28],
        transfer_logic: Credential::Script(vec![2; 28]),
        third_party_logic: third_party,
        global_state,
    };
    assert_eq!(
        node(Credential::Script(vec![3; 28]), Some([4; 28])).terms(),
        [
            "Its issuer's script decides every transfer of it.",
            "That script also reads state its issuer keeps and can change.",
            "Its issuer's script can move or remove it from any holder without the holder's signature.",
        ]
    );
    assert_eq!(
        node(Credential::Key(Vec::new()), None).terms(),
        [
            "Its issuer's script decides every transfer of it.",
            "No one can move it from a holder without the holder's signature.",
        ]
    );
}

#[test]
fn only_cip113_networks_list_the_standard_and_none_sends_it() {
    for chain in Chain::all() {
        let lists = chain.allows_token_standard(crate::registry::TokenStandard::Cip113);
        assert_eq!(chain.cip113_deployment().is_some(), lists, "{chain:?}");
        assert!(!chain.sends_token_standard(crate::registry::TokenStandard::Cip113));
    }
}
