//! wallet2's Monero proofs, made and checked byte for byte as
//! monero-wallet-cli makes and checks them: a payment's `OutProofV2` (by the
//! sender, with the transaction key) or `InProofV2` (by the recipient, with
//! its view key), a transaction's `SpendProofV1`, a holding's
//! `ReserveProofV2`, and the signed key images `export_key_images` writes.
//!
//! The functions here take the transactions and ring members a daemon gave;
//! `service::monero_proofs` fetches them.

use crate::send::error::SendError;
use curve25519_dalek::{
    constants::ED25519_BASEPOINT_TABLE,
    edwards::{CompressedEdwardsY, EdwardsPoint},
    scalar::Scalar,
    traits::{Identity, IsIdentity},
};
use monero_wallet::{
    address::MoneroAddress,
    ed25519::{Commitment, CompressedPoint, Point, Scalar as MoneroScalar},
    primitives::keccak256,
    ring_signatures::RingSignature,
    ringct::{EncryptedAmount, RctBase},
    transaction::{Input, TransactionPrefix},
};
use zeroize::Zeroizing;

/// `c ‖ r`, as Monero writes a signature.
pub(crate) type Signature = [u8; 64];

const TX_PROOF_SEPARATOR: &[u8] = b"TXPROOF_V2";
const OUT_PROOF: &str = "OutProofV";
const IN_PROOF: &str = "InProofV";
const SPEND_PROOF: &str = "SpendProofV1";
const RESERVE_PROOF_V1: &str = "ReserveProofV1";
const RESERVE_PROOF_V2: &str = "ReserveProofV2";

fn hash_to_scalar(data: &[u8]) -> Scalar {
    Scalar::from_bytes_mod_order(keccak256(data))
}

fn random_scalar() -> Zeroizing<Scalar> {
    let mut wide = Zeroizing::new([0u8; 64]);
    rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, wide.as_mut());
    Zeroizing::new(Scalar::from_bytes_mod_order_wide(&wide))
}

fn point(bytes: &[u8; 32]) -> Option<EdwardsPoint> {
    CompressedEdwardsY(*bytes).decompress()
}

fn canonical(bytes: &[u8]) -> Option<Scalar> {
    Option::from(Scalar::from_canonical_bytes(bytes.try_into().ok()?))
}

fn bytes(point: EdwardsPoint) -> [u8; 32] {
    point.compress().to_bytes()
}

/// Monero's `hash_to_ec`: the point a key image of `key` is a multiple of.
pub(crate) fn key_image_generator(key: &[u8; 32]) -> EdwardsPoint {
    Point::biased_hash(*key).into()
}

/// `pubkey_clear_torsion`: the prime-order part of a point.
pub(crate) fn clear_torsion(point: EdwardsPoint) -> EdwardsPoint {
    point.mul_by_cofactor() * Scalar::from(8u8).invert()
}

/// What a payment or spend proof signs: `H(txid ‖ message)`.
pub(crate) fn transaction_message_hash(txid: &[u8; 32], message: &str) -> [u8; 32] {
    keccak256([txid.as_slice(), message.as_bytes()].concat())
}

/// `generate_signature`: a Schnorr signature by `secret` of `prefix`.
pub(crate) fn sign(prefix: &[u8; 32], secret: &Scalar) -> Signature {
    let public = bytes(secret * ED25519_BASEPOINT_TABLE);
    loop {
        let k = random_scalar();
        let commitment = bytes(&*k * ED25519_BASEPOINT_TABLE);
        let c = hash_to_scalar(&[prefix.as_slice(), &public, &commitment].concat());
        let r = *k - c * secret;
        if c != Scalar::ZERO && r != Scalar::ZERO {
            return signature(c, r);
        }
    }
}

/// `check_signature`.
pub(crate) fn verify(prefix: &[u8; 32], public: &[u8; 32], sig: &Signature) -> bool {
    let (Some(key), Some(c), Some(r)) =
        (point(public), canonical(&sig[..32]), canonical(&sig[32..]))
    else {
        return false;
    };
    if c == Scalar::ZERO {
        return false;
    }
    let commitment = EdwardsPoint::vartime_double_scalar_mul_basepoint(&c, &key, &r);
    if commitment.is_identity() {
        return false;
    }
    hash_to_scalar(&[prefix.as_slice(), public, &bytes(commitment)].concat()) == c
}

fn signature(c: Scalar, r: Scalar) -> Signature {
    let mut out = [0u8; 64];
    out[..32].copy_from_slice(c.as_bytes());
    out[32..].copy_from_slice(r.as_bytes());
    out
}

/// The points a payment proof binds: `R`, `A`, `B` (a subaddress's spend
/// key, `None` for a primary address) and `D`, the shared secret, which the
/// proof shows is `r·A` for the `r` with `R = r·G` (or `r·B`).
pub(crate) struct TxProofPoints {
    pub r: [u8; 32],
    pub a: [u8; 32],
    pub b: Option<[u8; 32]>,
    pub d: [u8; 32],
}

impl TxProofPoints {
    fn transcript(&self, x: &[u8; 32], y: &[u8; 32], prefix: &[u8; 32], version: u8) -> Vec<u8> {
        let mut data = [prefix.as_slice(), &self.d, x, y].concat();
        if version == 2 {
            data.extend(keccak256(TX_PROOF_SEPARATOR));
            data.extend(self.r);
            data.extend(self.a);
            data.extend(self.b.unwrap_or_default());
        }
        data
    }
}

/// `generate_tx_proof` (version 2).
pub(crate) fn tx_proof(
    prefix: &[u8; 32],
    points: &TxProofPoints,
    secret: &Scalar,
) -> Result<Signature, SendError> {
    let invalid = || SendError::invalid("Not a valid Monero proof key");
    let a = point(&points.a).ok_or_else(invalid)?;
    let base = match &points.b {
        Some(b) => Some(point(b).ok_or_else(invalid)?),
        None => None,
    };
    point(&points.r).ok_or_else(invalid)?;
    point(&points.d).ok_or_else(invalid)?;
    let k = random_scalar();
    let x = match base {
        Some(b) => bytes(*k * b),
        None => bytes(&*k * ED25519_BASEPOINT_TABLE),
    };
    let y = bytes(*k * a);
    let c = hash_to_scalar(&points.transcript(&x, &y, prefix, 2));
    Ok(signature(c, *k - c * secret))
}

/// `check_tx_proof`, of either version.
pub(crate) fn check_tx_proof(
    prefix: &[u8; 32],
    points: &TxProofPoints,
    sig: &Signature,
    version: u8,
) -> bool {
    let (Some(r_point), Some(a), Some(d), Some(c), Some(r)) = (
        point(&points.r),
        point(&points.a),
        point(&points.d),
        canonical(&sig[..32]),
        canonical(&sig[32..]),
    ) else {
        return false;
    };
    let x = match &points.b {
        Some(b) => {
            let Some(b) = point(b) else {
                return false;
            };
            c * r_point + r * b
        }
        None => EdwardsPoint::vartime_double_scalar_mul_basepoint(&c, &r_point, &r),
    };
    let y = c * d + r * a;
    hash_to_scalar(&points.transcript(&bytes(x), &bytes(y), prefix, version)) == c
}

/// `generate_ring_signature`: `secret` signs `prefix` as the owner of
/// `ring[index]`, whose key image is `image`.
pub(crate) fn ring_sign(
    prefix: &[u8; 32],
    image: &[u8; 32],
    ring: &[[u8; 32]],
    secret: &Scalar,
    index: usize,
) -> Result<Vec<Signature>, SendError> {
    let invalid = || SendError::invalid("Not a valid Monero ring");
    let key_image = point(image).ok_or_else(invalid)?;
    if index >= ring.len() || bytes(secret * ED25519_BASEPOINT_TABLE) != ring[index] {
        return Err(invalid());
    }
    let mut sigs = vec![(Scalar::ZERO, Scalar::ZERO); ring.len()];
    let mut transcript = prefix.to_vec();
    let mut sum = Scalar::ZERO;
    let k = random_scalar();
    for (i, member) in ring.iter().enumerate() {
        let hashed = key_image_generator(member);
        if i == index {
            transcript.extend(bytes(&*k * ED25519_BASEPOINT_TABLE));
            transcript.extend(bytes(*k * hashed));
        } else {
            let (c, r) = (*random_scalar(), *random_scalar());
            let key = point(member).ok_or_else(invalid)?;
            transcript.extend(bytes(EdwardsPoint::vartime_double_scalar_mul_basepoint(
                &c, &key, &r,
            )));
            transcript.extend(bytes(r * hashed + c * key_image));
            sum += c;
            sigs[i] = (c, r);
        }
    }
    let c = hash_to_scalar(&transcript) - sum;
    sigs[index] = (c, *k - c * secret);
    Ok(sigs.into_iter().map(|(c, r)| signature(c, r)).collect())
}

/// `check_ring_signature`.
pub(crate) fn ring_verify(
    prefix: &[u8; 32],
    image: &[u8; 32],
    ring: &[[u8; 32]],
    sigs: &[Signature],
) -> bool {
    if ring.len() != sigs.len() || ring.is_empty() {
        return false;
    }
    let raw: Vec<u8> = sigs.concat();
    let Ok(signature) = RingSignature::read(ring.len(), &mut raw.as_slice()) else {
        return false;
    };
    let ring: Vec<CompressedPoint> = ring.iter().map(|key| CompressedPoint::from(*key)).collect();
    signature.verify(prefix, &ring, &CompressedPoint::from(*image))
}

/// The key image of the output `key` whose one-time secret is `secret`.
pub(crate) fn key_image(key: &[u8; 32], secret: &Scalar) -> [u8; 32] {
    bytes(secret * key_image_generator(key))
}

/// Whether `image` is a key image a transaction could carry: on the curve,
/// in the prime-order subgroup and not the identity.
pub(crate) fn valid_key_image(image: &[u8; 32]) -> bool {
    point(image).is_some_and(|point| point.is_torsion_free() && !point.is_identity())
}

/// Monero base58 of `data`, which [`crate::derivation::monero::monero_base58_decode`]
/// reads back.
fn base58(data: &[u8]) -> String {
    crate::derivation::monero::monero_base58_encode(data)
}

fn unbase58<const N: usize>(text: &str) -> Option<[u8; N]> {
    crate::derivation::monero::monero_base58_decode(text)?
        .try_into()
        .ok()
}

/// The encoded length of a 32-byte key and a 64-byte signature.
const KEY_TEXT: usize = 44;
const SIGNATURE_TEXT: usize = 88;

/// Who made a payment proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PaymentProofKind {
    /// The sender, with the transaction key.
    Out,
    /// The recipient, with its view key.
    In,
}

/// A payment proof read from its text.
pub(crate) struct PaymentProof {
    pub kind: PaymentProofKind,
    pub version: u8,
    /// Each shared secret `D` and its signature: the transaction key's
    /// first, then each additional key's.
    pub signatures: Vec<([u8; 32], Signature)>,
}

impl PaymentProof {
    pub(crate) fn encode(&self) -> String {
        let mut text = match self.kind {
            PaymentProofKind::Out => format!("{OUT_PROOF}{}", self.version),
            PaymentProofKind::In => format!("{IN_PROOF}{}", self.version),
        };
        for (shared, sig) in &self.signatures {
            text.push_str(&base58(shared));
            text.push_str(&base58(sig));
        }
        text
    }

    pub(crate) fn decode(text: &str) -> Option<Self> {
        let text = text.trim();
        let (kind, rest) = if let Some(rest) = text.strip_prefix(OUT_PROOF) {
            (PaymentProofKind::Out, rest)
        } else {
            (PaymentProofKind::In, text.strip_prefix(IN_PROOF)?)
        };
        let version = match rest.get(..1)? {
            "1" => 1,
            "2" => 2,
            _ => return None,
        };
        let body = &rest[1..];
        let pair = KEY_TEXT + SIGNATURE_TEXT;
        if body.is_empty() || body.len() % pair != 0 {
            return None;
        }
        let signatures = body
            .as_bytes()
            .chunks(pair)
            .map(|chunk| {
                let chunk = std::str::from_utf8(chunk).ok()?;
                Some((
                    unbase58::<32>(&chunk[..KEY_TEXT])?,
                    unbase58::<64>(&chunk[KEY_TEXT..])?,
                ))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            kind,
            version,
            signatures,
        })
    }
}

/// A transaction's keys as its extra carries them: each main key (most
/// carry one) and the additional keys, one per output, where there are.
pub(crate) struct TransactionKeys {
    pub main: Vec<[u8; 32]>,
    pub additional: Vec<[u8; 32]>,
}

impl TransactionKeys {
    pub(crate) fn of(prefix: &TransactionPrefix) -> Result<Self, SendError> {
        let (main, additional) = monero_wallet::extra::Extra::read(&mut prefix.extra.as_slice())
            .ok()
            .and_then(|extra| extra.keys())
            .ok_or_else(|| SendError::invalid("The transaction carries no transaction key"))?;
        let encode = |keys: Vec<Point>| {
            keys.into_iter()
                .map(|key| key.compress().to_bytes())
                .collect()
        };
        Ok(Self {
            main: encode(main),
            additional: additional.map(encode).unwrap_or_default(),
        })
    }
}

/// What each of a transaction's outputs paying `address` holds, as
/// wallet2's `check_tx_key_helper` finds them: an output pays the address
/// when its key is `Hs(derivation ‖ i)·G + B` for the main derivation or
/// the output's additional one (`None` for one not to try).
pub(crate) fn received(
    prefix: &TransactionPrefix,
    base: Option<&RctBase>,
    main: Option<EdwardsPoint>,
    additional: &[Option<EdwardsPoint>],
    address: &MoneroAddress,
) -> Result<Vec<u64>, SendError> {
    let mut amounts = Vec::new();
    for (index, output) in prefix.outputs.iter().enumerate() {
        let shared = std::iter::once(main)
            .chain(std::iter::once(additional.get(index).copied().flatten()))
            .flatten()
            .map(|derivation| output_shared_secret(&derivation, index as u64))
            .find(|shared| {
                (shared * ED25519_BASEPOINT_TABLE + address.spend().into())
                    .compress()
                    .to_bytes()
                    == output.key.to_bytes()
            });
        let Some(shared) = shared else {
            continue;
        };
        amounts.push(output_amount(prefix, base, index, &shared)?);
    }
    Ok(amounts)
}

fn sum(amounts: &[u64]) -> Result<u64, SendError> {
    amounts.iter().try_fold(0u64, |total, amount| {
        total
            .checked_add(*amount)
            .ok_or_else(|| SendError::invalid("Monero amount overflow"))
    })
}

/// What `tx_key` and the additional keys prove each output paying
/// `address` in `tx` holds, as monero-wallet-cli's `check_tx_key` finds
/// them (it reports their sum): the derivation is `8·r·A` with the
/// address's view key `A`.
pub(crate) fn received_with_tx_key(
    tx: &monero_wallet::transaction::Transaction,
    tx_key: &[u8; 32],
    additional_keys: &[[u8; 32]],
    address: &MoneroAddress,
) -> Result<Vec<u64>, SendError> {
    let view: EdwardsPoint = address.view().into();
    let derive = |key: &[u8; 32]| {
        canonical(key)
            .map(|r| (r * view).mul_by_cofactor())
            .ok_or_else(|| SendError::invalid("Not a Monero transaction key"))
    };
    let main = derive(tx_key)?;
    let additional = additional_keys
        .iter()
        .map(|key| derive(key).map(Some))
        .collect::<Result<Vec<_>, _>>()?;
    let prefix = tx.prefix();
    if !additional.is_empty() && additional.len() != prefix.outputs.len() {
        return Err(SendError::invalid(
            "The additional keys do not match the transaction's outputs",
        ));
    }
    let base = match tx {
        monero_wallet::transaction::Transaction::V2 {
            proofs: Some(proofs),
            ..
        } => Some(&proofs.base),
        _ => None,
    };
    received(prefix, base, Some(main), &additional, address)
}

/// `Hs(derivation ‖ index)`, the scalar an output's key and amount are
/// derived with.
pub(crate) fn output_shared_secret(derivation: &EdwardsPoint, index: u64) -> Scalar {
    let mut hashed = bytes(*derivation).to_vec();
    super::leb128::write(index, &mut hashed);
    hash_to_scalar(&hashed)
}

/// What output `index` holds, its shared secret being `shared`: a
/// pre-RingCT output's plain amount, or a RingCT one's decrypted amount if
/// it opens the output's commitment and 0 if it does not, as wallet2's
/// `check_tx_key_helper` counts it.
pub(crate) fn output_amount(
    prefix: &TransactionPrefix,
    base: Option<&RctBase>,
    index: usize,
    shared: &Scalar,
) -> Result<u64, SendError> {
    let missing = || SendError::invalid("Monero output without an amount");
    if let Some(amount) = prefix.outputs.get(index).ok_or_else(missing)?.amount {
        return Ok(amount);
    }
    let base = base.ok_or_else(missing)?;
    let (mask, amount) = match base.encrypted_amounts.get(index).ok_or_else(missing)? {
        EncryptedAmount::Compact { amount } => {
            let pad = keccak256([b"amount".as_slice(), shared.as_bytes()].concat());
            let mut plain = [0u8; 8];
            for (byte, (value, key)) in plain.iter_mut().zip(amount.iter().zip(pad)) {
                *byte = value ^ key;
            }
            let mask = hash_to_scalar(&[b"commitment_mask".as_slice(), shared.as_bytes()].concat());
            (mask, u64::from_le_bytes(plain))
        }
        EncryptedAmount::Original { mask, amount } => {
            let once = hash_to_scalar(shared.as_bytes());
            let twice = hash_to_scalar(once.as_bytes());
            let mask = Scalar::from_bytes_mod_order(*mask) - once;
            let value = Scalar::from_bytes_mod_order(*amount) - twice;
            let value = value.as_bytes();
            if value[8..].iter().any(|byte| *byte != 0) {
                return Ok(0);
            }
            let mut plain = [0u8; 8];
            plain.copy_from_slice(&value[..8]);
            (mask, u64::from_le_bytes(plain))
        }
    };
    let commitment = base.commitments.get(index).ok_or_else(missing)?;
    let opened = Commitment::new(MoneroScalar::from(mask), amount)
        .commit()
        .compress();
    Ok(if opened.to_bytes() == commitment.to_bytes() {
        amount
    } else {
        0
    })
}

/// The derivation `8·D` a proof's shared secret `D` gives.
pub(crate) fn derivation(shared: &[u8; 32]) -> Option<EdwardsPoint> {
    point(shared).map(|point| point.mul_by_cofactor())
}

/// The payment proof the sender of `txid` makes for `address` with the
/// transaction key and its additional keys, refused unless the transaction
/// paid the address.
pub(crate) fn out_proof(
    txid: &[u8; 32],
    prefix: &TransactionPrefix,
    base: Option<&RctBase>,
    address: &MoneroAddress,
    message: &str,
    tx_key: &Scalar,
    additional: &[Zeroizing<Scalar>],
) -> Result<String, SendError> {
    let hash = transaction_message_hash(txid, message);
    let (a, b) = address_points(address);
    let mut signatures = Vec::with_capacity(1 + additional.len());
    for key in std::iter::once(tx_key).chain(additional.iter().map(|key| &**key)) {
        let d = bytes(key * point(&a).ok_or_else(|| SendError::invalid("Not a Monero address"))?);
        let r = match &b {
            Some(b) => {
                bytes(key * point(b).ok_or_else(|| SendError::invalid("Not a Monero address"))?)
            }
            None => bytes(key * ED25519_BASEPOINT_TABLE),
        };
        let sig = tx_proof(&hash, &TxProofPoints { r, a, b, d }, key)?;
        signatures.push((d, sig));
    }
    paid(prefix, base, &signatures, address)?;
    Ok(PaymentProof {
        kind: PaymentProofKind::Out,
        version: 2,
        signatures,
    }
    .encode())
}

/// The payment proof the recipient `address` (the wallet's own) makes with
/// its view key `view`, refused unless the transaction paid it.
pub(crate) fn in_proof(
    txid: &[u8; 32],
    prefix: &TransactionPrefix,
    base: Option<&RctBase>,
    address: &MoneroAddress,
    message: &str,
    view: &Scalar,
) -> Result<String, SendError> {
    let hash = transaction_message_hash(txid, message);
    let keys = TransactionKeys::of(prefix)?;
    let (a, b) = address_points(address);
    let cleared = |key: &[u8; 32]| point(key).map(clear_torsion);
    let shared = |key: EdwardsPoint| bytes(view * key);
    let receives = |d: &[u8; 32]| {
        received(prefix, base, derivation(d), &[], address)
            .is_ok_and(|amounts| amounts.iter().any(|amount| *amount > 0))
    };
    // The first key, unless another main key is the one that paid.
    let mut main =
        cleared(&keys.main[0]).ok_or_else(|| SendError::invalid("Not a Monero transaction key"))?;
    if !receives(&shared(main))
        && let Some(found) = keys.main[1..]
            .iter()
            .filter_map(cleared)
            .find(|key| receives(&shared(*key)))
    {
        main = found;
    }
    let mut signatures = Vec::with_capacity(1 + keys.additional.len());
    for key in std::iter::once(Some(main)).chain(keys.additional.iter().map(cleared)) {
        let key = key.ok_or_else(|| SendError::invalid("Not a Monero transaction key"))?;
        let d = shared(key);
        let sig = tx_proof(
            &hash,
            &TxProofPoints {
                r: a,
                a: bytes(key),
                b,
                d,
            },
            view,
        )?;
        signatures.push((d, sig));
    }
    paid(prefix, base, &signatures, address)?;
    Ok(PaymentProof {
        kind: PaymentProofKind::In,
        version: 2,
        signatures,
    }
    .encode())
}

fn address_points(address: &MoneroAddress) -> ([u8; 32], Option<[u8; 32]>) {
    let a = address.view().compress().to_bytes();
    let b = address
        .is_subaddress()
        .then(|| address.spend().compress().to_bytes());
    (a, b)
}

fn paid(
    prefix: &TransactionPrefix,
    base: Option<&RctBase>,
    signatures: &[([u8; 32], Signature)],
    address: &MoneroAddress,
) -> Result<(), SendError> {
    let additional: Vec<Option<EdwardsPoint>> =
        signatures[1..].iter().map(|(d, _)| derivation(d)).collect();
    if sum(&received(
        prefix,
        base,
        derivation(&signatures[0].0),
        &additional,
        address,
    )?)? == 0
    {
        return Err(SendError::invalid(
            "This transaction paid that address nothing",
        ));
    }
    Ok(())
}

/// What a payment proof shows `address` received in the transaction, or
/// `None` if no signature in it holds.
pub(crate) fn check_payment_proof(
    txid: &[u8; 32],
    prefix: &TransactionPrefix,
    base: Option<&RctBase>,
    address: &MoneroAddress,
    message: &str,
    proof: &PaymentProof,
) -> Result<Option<u64>, SendError> {
    let keys = TransactionKeys::of(prefix)?;
    let out = proof.kind == PaymentProofKind::Out;
    let additional: Vec<[u8; 32]> = if out {
        keys.additional.clone()
    } else {
        keys.additional
            .iter()
            .map(|key| point(key).map_or(*key, |key| bytes(clear_torsion(key))))
            .collect()
    };
    if additional.len() + 1 != proof.signatures.len() {
        return Err(SendError::invalid(
            "The proof does not match the transaction's keys",
        ));
    }
    let hash = transaction_message_hash(txid, message);
    let (a, b) = address_points(address);
    let check = |key: &[u8; 32], (d, sig): &([u8; 32], Signature)| {
        let points = if out {
            TxProofPoints {
                r: *key,
                a,
                b,
                d: *d,
            }
        } else {
            TxProofPoints {
                r: a,
                a: *key,
                b,
                d: *d,
            }
        };
        check_tx_proof(&hash, &points, sig, proof.version)
    };
    let main_good = keys
        .main
        .iter()
        .filter(|key| !(out && **key == [0u8; 32]))
        .map(|key| {
            if out {
                *key
            } else {
                point(key).map_or(*key, |key| bytes(clear_torsion(key)))
            }
        })
        .any(|key| check(&key, &proof.signatures[0]));
    let additional_good: Vec<bool> = additional
        .iter()
        .zip(&proof.signatures[1..])
        .map(|(key, signed)| check(key, signed))
        .collect();
    if !main_good && !additional_good.iter().any(|good| *good) {
        return Ok(None);
    }
    let main = main_good
        .then(|| derivation(&proof.signatures[0].0))
        .flatten();
    let additional: Vec<Option<EdwardsPoint>> = additional_good
        .iter()
        .zip(&proof.signatures[1..])
        .map(|(good, (d, _))| good.then(|| derivation(d)).flatten())
        .collect();
    sum(&received(prefix, base, main, &additional, address)?).map(Some)
}

/// The rings a transaction's inputs sign over, as the global indexes of
/// their members, in input order.
pub(crate) fn rings(prefix: &TransactionPrefix) -> Vec<(Vec<u64>, [u8; 32])> {
    prefix
        .inputs
        .iter()
        .filter_map(|input| match input {
            Input::ToKey {
                key_offsets,
                key_image,
                ..
            } => {
                let mut index = 0u64;
                let absolute = key_offsets
                    .iter()
                    .map(|offset| {
                        index = index.saturating_add(*offset);
                        index
                    })
                    .collect();
                Some((absolute, key_image.to_bytes()))
            }
            Input::Gen(_) => None,
        })
        .collect()
}

/// One input a spend proof signs: its ring's keys, the key image, and the
/// position and one-time secret of the wallet's output in the ring.
pub(crate) struct SignedInput {
    pub ring: Vec<[u8; 32]>,
    pub key_image: [u8; 32],
    pub index: usize,
    pub secret: Zeroizing<Scalar>,
}

pub(crate) fn spend_proof(
    txid: &[u8; 32],
    message: &str,
    inputs: &[SignedInput],
) -> Result<String, SendError> {
    let hash = transaction_message_hash(txid, message);
    let mut text = SPEND_PROOF.to_string();
    for input in inputs {
        for sig in ring_sign(
            &hash,
            &input.key_image,
            &input.ring,
            &input.secret,
            input.index,
        )? {
            text.push_str(&base58(&sig));
        }
    }
    Ok(text)
}

/// Whether `proof` signs each of the transaction's inputs over its ring:
/// `rings` holds each input's members' keys and key image, in input order.
pub(crate) fn check_spend_proof(
    txid: &[u8; 32],
    message: &str,
    rings: &[(Vec<[u8; 32]>, [u8; 32])],
    proof: &str,
) -> bool {
    let Some(body) = proof.trim().strip_prefix(SPEND_PROOF) else {
        return false;
    };
    let members: usize = rings.iter().map(|(ring, _)| ring.len()).sum();
    if members == 0 || body.len() != members * SIGNATURE_TEXT {
        return false;
    }
    let Some(sigs) = body
        .as_bytes()
        .chunks(SIGNATURE_TEXT)
        .map(|chunk| unbase58::<64>(std::str::from_utf8(chunk).ok()?))
        .collect::<Option<Vec<Signature>>>()
    else {
        return false;
    };
    let hash = transaction_message_hash(txid, message);
    let mut offset = 0;
    rings.iter().all(|(ring, image)| {
        let good = ring_verify(&hash, image, ring, &sigs[offset..offset + ring.len()]);
        offset += ring.len();
        good
    })
}

/// One output a reserve proof holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReserveEntry {
    pub txid: [u8; 32],
    pub index: u64,
    pub shared_secret: [u8; 32],
    pub key_image: [u8; 32],
    pub shared_secret_sig: Signature,
    pub key_image_sig: Signature,
}

/// A reserve proof: its outputs, and a signature by each spend key that
/// received them, the primary address's first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReserveProof {
    pub version: u8,
    pub entries: Vec<ReserveEntry>,
    pub spend_keys: Vec<([u8; 32], Signature)>,
}

impl ReserveProof {
    /// wallet2's binary archive of the entries and the spend keys' map,
    /// in Monero base58.
    pub(crate) fn encode(&self) -> String {
        let mut data = Vec::new();
        super::leb128::write(self.entries.len() as u64, &mut data);
        for entry in &self.entries {
            data.push(0); // VERSION_FIELD(0)
            data.extend(entry.txid);
            super::leb128::write(entry.index, &mut data);
            data.extend(entry.shared_secret);
            data.extend(entry.key_image);
            data.extend(entry.shared_secret_sig);
            data.extend(entry.key_image_sig);
        }
        super::leb128::write(self.spend_keys.len() as u64, &mut data);
        for (key, sig) in &self.spend_keys {
            data.push(2); // a pair is an array of two
            data.extend(key);
            data.extend(sig);
        }
        let header = if self.version == 1 {
            RESERVE_PROOF_V1
        } else {
            RESERVE_PROOF_V2
        };
        format!("{header}{}", base58(&data))
    }

    pub(crate) fn decode(text: &str) -> Option<Self> {
        let text = text.trim();
        let version = if text.starts_with(RESERVE_PROOF_V2) {
            2
        } else if text.starts_with(RESERVE_PROOF_V1) {
            1
        } else {
            return None;
        };
        let data =
            crate::derivation::monero::monero_base58_decode(&text[RESERVE_PROOF_V2.len()..])?;
        let mut rest = data.as_slice();
        let take = |rest: &mut &[u8], n: usize| -> Option<Vec<u8>> {
            let (head, tail) = (rest.get(..n)?.to_vec(), rest.get(n..)?);
            *rest = tail;
            Some(head)
        };
        let array = |rest: &mut &[u8], n: usize| -> Option<Vec<u8>> { take(rest, n) };
        let count = super::leb128::read(&mut rest).ok()?;
        let mut entries = Vec::new();
        for _ in 0..count {
            if super::leb128::read(&mut rest).ok()? != 0 {
                return None;
            }
            let txid = array(&mut rest, 32)?.try_into().ok()?;
            let index = super::leb128::read(&mut rest).ok()?;
            entries.push(ReserveEntry {
                txid,
                index,
                shared_secret: array(&mut rest, 32)?.try_into().ok()?,
                key_image: array(&mut rest, 32)?.try_into().ok()?,
                shared_secret_sig: array(&mut rest, 64)?.try_into().ok()?,
                key_image_sig: array(&mut rest, 64)?.try_into().ok()?,
            });
        }
        let keys = super::leb128::read(&mut rest).ok()?;
        let mut spend_keys = Vec::new();
        for _ in 0..keys {
            if super::leb128::read(&mut rest).ok()? != 2 {
                return None;
            }
            spend_keys.push((
                array(&mut rest, 32)?.try_into().ok()?,
                array(&mut rest, 64)?.try_into().ok()?,
            ));
        }
        rest.is_empty().then_some(Self {
            version,
            entries,
            spend_keys,
        })
    }
}

/// What a reserve proof signs: `H(message ‖ spend ‖ view ‖ key images)`.
pub(crate) fn reserve_message_hash(
    message: &str,
    address: &MoneroAddress,
    key_images: impl Iterator<Item = [u8; 32]>,
) -> [u8; 32] {
    let mut data = message.as_bytes().to_vec();
    data.extend(address.spend().compress().to_bytes());
    data.extend(address.view().compress().to_bytes());
    for image in key_images {
        data.extend(image);
    }
    keccak256(data)
}

/// One output a reserve proof is made for, with what signs for it.
pub(crate) struct ReserveOutput {
    pub txid: [u8; 32],
    pub index: u64,
    pub key: [u8; 32],
    /// The transaction key that derived the output, torsion cleared.
    pub tx_key: [u8; 32],
    pub key_image: [u8; 32],
    pub secret: Zeroizing<Scalar>,
}

/// A reserve proof of `outputs`, for the primary address `address` with
/// its view key and each receiving subaddress's spend secret.
pub(crate) fn reserve_proof(
    address: &MoneroAddress,
    view: &Scalar,
    message: &str,
    outputs: &[ReserveOutput],
    spend_secrets: &[Zeroizing<Scalar>],
) -> Result<String, SendError> {
    let hash = reserve_message_hash(message, address, outputs.iter().map(|o| o.key_image));
    let a = address.view().compress().to_bytes();
    let mut entries = Vec::with_capacity(outputs.len());
    for output in outputs {
        let tx_key = point(&output.tx_key)
            .ok_or_else(|| SendError::invalid("Not a Monero transaction key"))?;
        let shared_secret = bytes(view * tx_key);
        let shared_secret_sig = tx_proof(
            &hash,
            &TxProofPoints {
                r: a,
                a: output.tx_key,
                b: None,
                d: shared_secret,
            },
            view,
        )?;
        let key_image_sig = ring_sign(&hash, &output.key_image, &[output.key], &output.secret, 0)?
            .pop()
            .ok_or_else(|| SendError::invalid("Not a valid Monero ring"))?;
        entries.push(ReserveEntry {
            txid: output.txid,
            index: output.index,
            shared_secret,
            key_image: output.key_image,
            shared_secret_sig,
            key_image_sig,
        });
    }
    let spend_keys = spend_secrets
        .iter()
        .map(|secret| {
            (
                bytes(&**secret * ED25519_BASEPOINT_TABLE),
                sign(&hash, secret),
            )
        })
        .collect();
    Ok(ReserveProof {
        version: 2,
        entries,
        spend_keys,
    }
    .encode())
}

/// A reserve proof's output as the chain holds it.
pub(crate) struct ReservedOutput<'a> {
    pub prefix: &'a TransactionPrefix,
    pub base: Option<&'a RctBase>,
    pub in_pool: bool,
    /// Whether the daemon has seen the key image spent, in a block or its
    /// pool.
    pub spent: bool,
}

/// What a reserve proof holds and how much of it is spent, or `None` when
/// a signature in it fails. `outputs` are the chain's transactions for its
/// entries, in order.
pub(crate) fn check_reserve_proof(
    address: &MoneroAddress,
    message: &str,
    proof: &ReserveProof,
    outputs: &[ReservedOutput<'_>],
) -> Result<Option<(u64, u64)>, SendError> {
    check_reserve_entries(address, proof)?;
    if outputs.len() != proof.entries.len() {
        return Err(SendError::invalid(
            "The reserve proof's transactions are missing",
        ));
    }
    let hash = reserve_message_hash(message, address, proof.entries.iter().map(|e| e.key_image));
    let a = address.view().compress().to_bytes();
    let (mut total, mut spent) = (0u64, 0u64);
    for (entry, output) in proof.entries.iter().zip(outputs) {
        if output.in_pool {
            return Err(SendError::invalid(
                "A transaction in the reserve proof is not yet mined",
            ));
        }
        let index = usize::try_from(entry.index).unwrap_or(usize::MAX);
        let key = output
            .prefix
            .outputs
            .get(index)
            .ok_or_else(|| {
                SendError::invalid("The reserve proof names an output the transaction lacks")
            })?
            .key
            .to_bytes();
        let keys = TransactionKeys::of(output.prefix)?;
        let cleared = |key: &[u8; 32]| point(key).map(|key| bytes(clear_torsion(key)));
        let signs = |tx_key: [u8; 32]| {
            check_tx_proof(
                &hash,
                &TxProofPoints {
                    r: a,
                    a: tx_key,
                    b: None,
                    d: entry.shared_secret,
                },
                &entry.shared_secret_sig,
                proof.version,
            )
        };
        let shared_good = keys.main.iter().filter_map(cleared).any(signs)
            || keys
                .additional
                .get(index)
                .and_then(cleared)
                .is_some_and(signs);
        if !shared_good || !ring_verify(&hash, &entry.key_image, &[key], &[entry.key_image_sig]) {
            return Ok(None);
        }
        let derivation = derivation(&entry.shared_secret)
            .ok_or_else(|| SendError::invalid("Not a Monero shared secret"))?;
        let shared = output_shared_secret(&derivation, entry.index);
        let output_key =
            point(&key).ok_or_else(|| SendError::invalid("Not a Monero output key"))?;
        let receiver = bytes(output_key - &shared * ED25519_BASEPOINT_TABLE);
        if !proof.spend_keys.iter().any(|(spend, _)| *spend == receiver) {
            return Err(SendError::invalid(
                "The address did not receive an output in the reserve proof",
            ));
        }
        let amount = output_amount(output.prefix, output.base, index, &shared)?;
        total = total
            .checked_add(amount)
            .ok_or_else(|| SendError::invalid("Monero amount overflow"))?;
        if output.spent {
            spent += amount;
        }
    }
    if !proof
        .spend_keys
        .iter()
        .all(|(key, sig)| verify(&hash, key, sig))
    {
        return Ok(None);
    }
    Ok(Some((total, spent)))
}

/// What a reserve proof is refused for before its transactions are
/// fetched: an output or key image listed twice, a key image no
/// transaction could carry, or no signature by the address's spend key.
pub(crate) fn check_reserve_entries(
    address: &MoneroAddress,
    proof: &ReserveProof,
) -> Result<(), SendError> {
    let mut images = std::collections::HashSet::new();
    let mut seen = std::collections::HashSet::new();
    for entry in &proof.entries {
        if !images.insert(entry.key_image) || !seen.insert((entry.txid, entry.index)) {
            return Err(SendError::invalid(
                "The reserve proof lists an output twice",
            ));
        }
        if !valid_key_image(&entry.key_image) {
            return Err(SendError::invalid(
                "The reserve proof holds an invalid key image",
            ));
        }
    }
    let spend = address.spend().compress().to_bytes();
    if !proof.spend_keys.iter().any(|(key, _)| *key == spend) {
        return Err(SendError::invalid(
            "The reserve proof is not for this address",
        ));
    }
    Ok(())
}

/// What `export_key_images` writes: the offset of the first output it
/// covers in the wallet's order, the account's keys, and each output's key
/// image with its signature.
pub(crate) struct SignedKeyImages {
    pub offset: u32,
    pub spend: [u8; 32],
    pub view: [u8; 32],
    pub images: Vec<([u8; 32], Signature)>,
}

const KEY_IMAGE_MAGIC: &[u8] = b"Monero key image export\x03";

/// Read a key-image file with the account's private view key: wallet2
/// encrypts it with ChaCha20 under `cn_slow_hash(view key)` and signs the
/// ciphertext with the view key.
pub(crate) fn read_key_images(file: &[u8], view: &Scalar) -> Result<SignedKeyImages, SendError> {
    let not_a_file = || SendError::invalid("This is not a Monero key image file");
    let ciphertext = file.strip_prefix(KEY_IMAGE_MAGIC).ok_or_else(not_a_file)?;
    if ciphertext.len() < 8 + 64 {
        return Err(not_a_file());
    }
    let (signed, sig) = ciphertext.split_at(ciphertext.len() - 64);
    let public = bytes(view * ED25519_BASEPOINT_TABLE);
    let sig: Signature = sig.try_into().map_err(|_| not_a_file())?;
    if !verify(&keccak256(signed), &public, &sig) {
        return Err(SendError::invalid(
            "This key image file was not written for this wallet",
        ));
    }
    let key = Zeroizing::new(cuprate_cryptonight::cryptonight_hash_v0(view.as_bytes()));
    let (iv, encrypted) = signed.split_at(8);
    let mut plain = Zeroizing::new(encrypted.to_vec());
    {
        use chacha20::cipher::{KeyIvInit, StreamCipher};
        let mut cipher = chacha20::ChaCha20Legacy::new(
            (&*key).into(),
            <&[u8; 8]>::try_from(iv).map_err(|_| not_a_file())?.into(),
        );
        cipher.apply_keystream(&mut plain);
    }
    const HEADER: usize = 4 + 64;
    const RECORD: usize = 32 + 64;
    if plain.len() < HEADER || !(plain.len() - HEADER).is_multiple_of(RECORD) {
        return Err(not_a_file());
    }
    let offset = u32::from_le_bytes(plain[..4].try_into().map_err(|_| not_a_file())?);
    let images = plain[HEADER..]
        .chunks(RECORD)
        .map(|record| {
            Ok((
                record[..32].try_into().map_err(|_| not_a_file())?,
                record[32..].try_into().map_err(|_| not_a_file())?,
            ))
        })
        .collect::<Result<Vec<_>, SendError>>()?;
    Ok(SignedKeyImages {
        offset,
        spend: plain[4..36].try_into().map_err(|_| not_a_file())?,
        view: plain[36..68].try_into().map_err(|_| not_a_file())?,
        images,
    })
}

/// Whether `sig` proves `image` is the key image of the output `key`:
/// `export_key_images` signs each image as a ring of one over itself.
pub(crate) fn key_image_signed(key: &[u8; 32], image: &[u8; 32], sig: &Signature) -> bool {
    valid_key_image(image) && ring_verify(image, image, &[*key], &[*sig])
}

/// The identity point's encoding, which no output key or key image is.
#[allow(dead_code)]
pub(crate) fn identity() -> [u8; 32] {
    bytes(EdwardsPoint::identity())
}

#[cfg(test)]
#[path = "tests/monero_proof.rs"]
mod tests;
