//! CIP-113 programmable tokens on Cardano: the deployment a network's tokens
//! live under, a holder's smart wallet address, and the registry node that
//! makes a policy programmable.
//!
//! A programmable token is a native token held at an address whose payment
//! credential is the deployment's `programmableLogicBase` script and whose
//! stake credential is its owner's. A wallet's smart wallet takes the
//! wallet's own payment credential as that stake credential, as CIP-113
//! recommends, so it follows from the wallet's address alone. A policy is
//! programmable when the deployment's registry holds a node for it: a UTxO
//! at the registry script, marked by an NFT of the registry's policy named
//! by the token's policy, whose inline datum is the node.

use crate::derivation::error::DerivationError;

/// One deployment: the `programmableLogicBase` script hash, every smart
/// wallet's payment credential, and the registry's script hash, which is
/// both the policy of its node NFTs and the address its nodes sit at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Deployment {
    #[serde(deserialize_with = "hash28")]
    pub logic_base: [u8; 28],
    #[serde(deserialize_with = "hash28")]
    pub registry: [u8; 28],
}

fn hash28<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<[u8; 28], D::Error> {
    let text = <String as serde::Deserialize>::deserialize(deserializer)?;
    hex::decode(&text)
        .ok()
        .filter(|_| text == text.to_ascii_lowercase())
        .and_then(|bytes| <[u8; 28]>::try_from(bytes).ok())
        .ok_or_else(|| serde::de::Error::custom("a script hash is 56 lowercase hex digits"))
}

impl crate::registry::Chain {
    /// The CIP-113 deployment this network's programmable tokens live
    /// under, on a network that lists the `CIP-113` standard.
    pub(crate) fn cip113_deployment(self) -> Option<&'static Deployment> {
        crate::catalog::chains::declared(self).cip113.as_ref()
    }
}

impl Deployment {
    /// The smart wallet of `address`'s owner: this deployment's
    /// `programmableLogicBase` script as payment credential and the
    /// address's own payment credential, key or script, as stake credential
    /// (CIP-19 type 1, or 3 for a script). `None` for an address with no
    /// Shelley payment credential: Byron and reward addresses.
    pub(crate) fn smart_wallet_address(
        &self,
        address: &str,
    ) -> Result<Option<String>, DerivationError> {
        let mainnet = address.starts_with("addr1");
        if !mainnet && !address.starts_with("addr_test1") {
            return Ok(None);
        }
        let data = crate::derivation::cardano::decode_cardano_addr_bytes(address)?;
        let header = *data
            .first()
            .ok_or_else(|| DerivationError::invalid("Empty Cardano address"))?;
        let (kind, network) = (header >> 4, header & 0x0f);
        let length_fits = match kind {
            0..=3 => data.len() == 57,
            4 | 5 => data.len() > 29,
            6 | 7 => data.len() == 29,
            _ => return Ok(None),
        };
        if !length_fits || (network == 1) != mainnet {
            return Err(DerivationError::invalid("Invalid Cardano address"));
        }
        let owner_is_script = kind & 1 == 1;
        let mut payload = Vec::with_capacity(57);
        payload.push(if owner_is_script { 3 << 4 } else { 1 << 4 } | network);
        payload.extend_from_slice(&self.logic_base);
        payload.extend_from_slice(&data[1..29]);
        let hrp = bech32::Hrp::parse(if mainnet { "addr" } else { "addr_test" })
            .map_err(DerivationError::invalid)?;
        bech32::encode::<bech32::Bech32>(hrp, &payload)
            .map(Some)
            .map_err(DerivationError::invalid)
    }

    /// The address every node of this deployment's registry sits at: the
    /// registry script's enterprise address.
    pub(crate) fn registry_address(&self, mainnet: bool) -> Result<String, DerivationError> {
        crate::derivation::cardano::script_enterprise_address(&self.registry, mainnet)
    }
}

/// A credential a registry node names: a key's hash or a script's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Credential {
    Key(Vec<u8>),
    Script(Vec<u8>),
}

impl Credential {
    /// The empty key credential, which no withdrawal can name: the logic it
    /// stands for can never run.
    fn is_none(&self) -> bool {
        matches!(self, Self::Key(hash) if hash.is_empty())
    }
}

/// A registry node's datum: a registered policy and the logic its issuer
/// attached to it, in CIP-113's field order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RegistryNode {
    pub key: [u8; 28],
    pub transfer_logic: Credential,
    pub third_party_logic: Credential,
    /// The policy of the NFT that marks the token's global state, when its
    /// logic keeps one.
    pub global_state: Option<[u8; 28]>,
}

impl RegistryNode {
    /// Decode a node from its inline datum's CBOR: constructor 0 of `key`,
    /// `next`, the minting, transfer, third-party and unfracking logic
    /// credentials, and the global state's policy, empty when there is none.
    pub(crate) fn decode(cbor: &[u8]) -> Result<Self, String> {
        let value: ciborium::Value =
            ciborium::from_reader(cbor).map_err(|error| format!("registry node CBOR: {error}"))?;
        let fields = constructor(&value, 0).ok_or("registry node: not constructor 0")?;
        let [
            key,
            _next,
            _minting,
            transfer,
            third_party,
            _unfracking,
            global_state,
        ] = fields
        else {
            return Err("registry node: expected seven fields".into());
        };
        let bytes = |field: &ciborium::Value| field.as_bytes().cloned();
        let key = bytes(key)
            .and_then(|key| <[u8; 28]>::try_from(key).ok())
            .ok_or("registry node: key is not a policy")?;
        let global_state = match bytes(global_state).ok_or("registry node: global state")? {
            empty if empty.is_empty() => None,
            policy => Some(
                <[u8; 28]>::try_from(policy).map_err(|_| "registry node: global state policy")?,
            ),
        };
        Ok(Self {
            key,
            transfer_logic: credential(transfer)?,
            third_party_logic: credential(third_party)?,
            global_state,
        })
    }

    /// Whether the token's issuer can act on a holding without its holder:
    /// a third-party logic any transaction can name.
    pub(crate) fn third_party_actions(&self) -> bool {
        !self.third_party_logic.is_none()
    }

    /// What the token's issuer can do with it, as a holder should read
    /// before taking it: one sentence for the front ends to translate.
    pub(crate) fn terms(&self) -> Vec<&'static str> {
        let mut terms = vec!["Its issuer's script decides every transfer of it."];
        if self.global_state.is_some() {
            terms.push("That script also reads state its issuer keeps and can change.");
        }
        terms.push(if self.third_party_actions() {
            "Its issuer's script can move or remove it from any holder without the holder's signature."
        } else {
            "No one can move it from a holder without the holder's signature."
        });
        terms
    }
}

/// The fields of Plutus data constructor `index` (tags 121 to 127).
fn constructor(value: &ciborium::Value, index: u64) -> Option<&[ciborium::Value]> {
    match value {
        ciborium::Value::Tag(tag, inner) if *tag == 121 + index => {
            inner.as_array().map(Vec::as_slice)
        }
        _ => None,
    }
}

fn credential(value: &ciborium::Value) -> Result<Credential, String> {
    let hash = |fields: &[ciborium::Value]| match fields {
        [ciborium::Value::Bytes(hash)] if hash.is_empty() || hash.len() == 28 => Some(hash.clone()),
        _ => None,
    };
    constructor(value, 0)
        .and_then(hash)
        .map(Credential::Key)
        .or_else(|| constructor(value, 1).and_then(hash).map(Credential::Script))
        .ok_or_else(|| "registry node: invalid credential".into())
}

#[cfg(test)]
#[path = "tests/cip113.rs"]
mod tests;
