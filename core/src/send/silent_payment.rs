//! Silent payments (BIP-352), as a sender pays one: the address names a
//! scan key and a spend key, and the output paying it is a Taproot key that
//! only the sender's input keys and the recipient's scan key derive. The
//! sender learns that key only when it signs, so a reviewed transfer holds
//! [`PENDING_OUTPUT`] in the output's place and the address beside it.

use bitcoin::OutPoint;
use bitcoin::hashes::{Hash, HashEngine, sha256};
use bitcoin::secp256k1::{PublicKey, Scalar, Secp256k1, SecretKey, XOnlyPublicKey};

use crate::registry::Chain;
use crate::send::error::SendError;

/// A recipient's scan and spend keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SilentPaymentAddress {
    pub scan: PublicKey,
    pub spend: PublicKey,
}

/// The script a reviewed transfer holds where a silent payment's output
/// goes: a Taproot output (`OP_1 <32 bytes>`), the size the derived one has,
/// paying no key.
pub(crate) const PENDING_OUTPUT: [u8; 34] = {
    let mut script = [0u8; 34];
    script[0] = 0x51;
    script[1] = 0x20;
    script
};

/// Outputs one scan key's group can take: BIP-352's `K_max`, which bounds a
/// receiver's scan.
const MAX_PER_SCAN_KEY: usize = 2323;

/// `text` as a silent payment address on `chain`: bech32m under the
/// network's prefix (`sp` on Bitcoin, `tsp` on its test networks), version
/// 0 of exactly 66 bytes, or a later version below 31 read from its first
/// 66, each half a valid public key. `None` on any other text or network.
pub(crate) fn parse(chain: Chain, text: &str) -> Option<SilentPaymentAddress> {
    use bech32::primitives::decode::CheckedHrpstring;
    let hrp = chain.silent_payment_hrp()?;
    let mut checked = CheckedHrpstring::new::<bech32::Bech32m>(text.trim()).ok()?;
    if !checked.hrp().as_str().eq_ignore_ascii_case(hrp) {
        return None;
    }
    let version = checked.remove_witness_version()?.to_u8();
    let bytes: Vec<u8> = checked.byte_iter().collect();
    let keys = match version {
        0 if bytes.len() == 66 => &bytes[..],
        1..=30 if bytes.len() >= 66 => &bytes[..66],
        _ => return None,
    };
    Some(SilentPaymentAddress {
        scan: PublicKey::from_slice(&keys[..33]).ok()?,
        spend: PublicKey::from_slice(&keys[33..66]).ok()?,
    })
}

/// The output key paying each of `recipients`, in their order, from a
/// transaction spending `outpoints` (every input, eligible or not) whose
/// eligible inputs' keys are `keys`: each the key of the output it spends,
/// a Taproot one's (`true`) the tweaked output key. Refused when no key is
/// given, the keys sum to zero, or a scan key is paid more than
/// [`MAX_PER_SCAN_KEY`] times.
pub(crate) fn output_keys(
    outpoints: &[OutPoint],
    keys: &[(SecretKey, bool)],
    recipients: &[SilentPaymentAddress],
) -> Result<Vec<XOnlyPublicKey>, SendError> {
    let secp = Secp256k1::new();
    let refused = || SendError::invalid("These inputs cannot pay a silent payment address");
    // a = Σ aᵢ, each Taproot key negated to its even-Y form. A partial sum
    // may be zero; only the whole must not be.
    let mut sum: Option<SecretKey> = None;
    for (key, taproot) in keys {
        let key = if *taproot && key.x_only_public_key(&secp).1 == bitcoin::secp256k1::Parity::Odd {
            key.negate()
        } else {
            *key
        };
        sum = match sum {
            None => Some(key),
            Some(total) => total.add_tweak(&Scalar::from(key)).ok(),
        };
    }
    let sum = sum.ok_or_else(refused)?;
    let smallest = outpoints
        .iter()
        .map(bitcoin::consensus::serialize)
        .min()
        .ok_or_else(refused)?;
    let input_hash = tagged(
        "BIP0352/Inputs",
        &[&smallest, &sum.public_key(&secp).serialize()],
    );
    let input_hash = Scalar::from_be_bytes(input_hash).map_err(|_| refused())?;
    let shared_tweak = Scalar::from(sum.mul_tweak(&input_hash).map_err(|_| refused())?);
    let mut paid = vec![None; recipients.len()];
    let mut groups: Vec<(PublicKey, Vec<usize>)> = Vec::new();
    for (index, recipient) in recipients.iter().enumerate() {
        match groups.iter_mut().find(|(scan, _)| *scan == recipient.scan) {
            Some((_, members)) => members.push(index),
            None => groups.push((recipient.scan, vec![index])),
        }
    }
    for (scan, members) in groups {
        if members.len() > MAX_PER_SCAN_KEY {
            return Err(SendError::invalid(
                "A silent payment address can be paid at most 2323 times in one transaction",
            ));
        }
        let shared = scan
            .mul_tweak(&secp, &shared_tweak)
            .map_err(|_| refused())?;
        for (k, index) in members.into_iter().enumerate() {
            let k = u32::try_from(k).map_err(|_| refused())?;
            let tweak = tagged(
                "BIP0352/SharedSecret",
                &[&shared.serialize(), &k.to_be_bytes()],
            );
            let tweak = Scalar::from_be_bytes(tweak).map_err(|_| refused())?;
            let output = recipients[index]
                .spend
                .add_exp_tweak(&secp, &tweak)
                .map_err(|_| refused())?;
            paid[index] = Some(output.x_only_public_key().0);
        }
    }
    paid.into_iter()
        .map(|key| key.ok_or_else(refused))
        .collect()
}

/// BIP-340's tagged hash of `parts`.
fn tagged(tag: &str, parts: &[&[u8]]) -> [u8; 32] {
    let tag = sha256::Hash::hash(tag.as_bytes());
    let mut engine = sha256::Hash::engine();
    engine.input(tag.as_ref());
    engine.input(tag.as_ref());
    for part in parts {
        engine.input(part);
    }
    sha256::Hash::from_engine(engine).to_byte_array()
}

#[cfg(test)]
#[path = "tests/silent_payment.rs"]
mod tests;
