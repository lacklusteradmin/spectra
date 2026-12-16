//! TRX/TRC-10/TRC-20: construct and sign locally against a block reference that
//! `api::tron_http` reads.
//! Wire schema: tronprotocol/protocol core/Tron.proto and contract/*.proto.

use super::leb128;
use crate::api::tron_http::{BlockReference, TokenCall, TronTransferCosts};
use crate::derivation::tron::tron_base58_to_evm_hex;
use crate::send::error::SendError;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The most energy a TRC-20 transfer may burn, in sun: the `fee_limit` every
/// token transfer is signed with.
pub(crate) const TRC20_FEE_LIMIT_SUN: u64 = 100_000_000;
/// The energy a TRC-20 transfer usually uses: a USDT transfer to an address
/// that holds USDT, which TRON's developer documentation puts at about
/// 64,000 ("Smart contract errors") and a mainnet node's constant call gave
/// as 64,285 (`audits/security/notes.md`). The Account page states it at the
/// network's energy price as what a token transfer burns without energy.
pub(crate) const TRC20_TYPICAL_ENERGY: u64 = 64_285;
/// A Tron address no key is known for, twenty bytes of a SHA-256 digest:
/// one holding none of any token, which a TRC-20 transfer is priced to
/// where no recipient is named yet.
pub(crate) const NEW_TOKEN_HOLDER: &str = "TXr1yKfs8KRxN8crvTWu72YdVkRohUQP76";

fn fee_overflow() -> SendError {
    SendError::invalid("Amount overflow")
}

/// What the network burns for a transaction of `bytes` bandwidth points
/// that creates no account: nothing when the sender's staked bandwidth, or
/// else its free bandwidth, covers all of it, and otherwise every point at
/// the network's price. One source pays for the whole transaction
/// (java-tron's `BandwidthProcessor.consume`).
///
/// Free bandwidth pays only while the network's shared pool of it,
/// `publicNetLimit` less `publicNetUsage`, covers the transaction too
/// (`BandwidthProcessor.useFreeNet`), and no node answer carries that pool:
/// `getaccountresource` answers an `AccountResourceMessage`, which has no
/// field for it, and `getchainparameters` does not list it. Where free
/// bandwidth is counted, [`bandwidth_burn_if_pool_spent`] is what the
/// transaction burns once the pool is spent, which its quote states.
pub(crate) fn bandwidth_burn(costs: &TronTransferCosts, bytes: u64) -> Result<u64, SendError> {
    let resources = &costs.resources;
    let staked = resources
        .staked_bandwidth_limit
        .saturating_sub(resources.staked_bandwidth_used);
    let free = resources
        .free_bandwidth_limit
        .saturating_sub(resources.free_bandwidth_used);
    if bytes <= staked || bytes <= free {
        return Ok(0);
    }
    resources
        .bandwidth_price_sun
        .checked_mul(bytes)
        .ok_or_else(fee_overflow)
}

/// What a transaction of `bytes` bandwidth points burns for them when the
/// network's shared pool of free bandwidth is spent as it lands, where
/// [`bandwidth_burn`] counts the sender's free bandwidth paying for them:
/// every point at the network's price. `None` where staked bandwidth pays
/// for them, or free bandwidth does not cover them and they are burned
/// anyway.
pub(crate) fn bandwidth_burn_if_pool_spent(
    costs: &TronTransferCosts,
    bytes: u64,
) -> Result<Option<u64>, SendError> {
    let resources = &costs.resources;
    let staked = resources
        .staked_bandwidth_limit
        .saturating_sub(resources.staked_bandwidth_used);
    let free = resources
        .free_bandwidth_limit
        .saturating_sub(resources.free_bandwidth_used);
    if bytes <= staked || bytes > free {
        return Ok(None);
    }
    bandwidth_at_full_price(costs, bytes).map(Some)
}

/// [`bandwidth_burn_if_pool_spent`] for a TRX transfer of `bytes`, and
/// `None` too where what [`native_burn`] prices does not rest on free
/// bandwidth: a transfer creating its recipient, which free bandwidth never
/// pays for, and one with no recipient named, priced as creating one,
/// unless its bandwidth would then burn more.
pub(crate) fn native_burn_if_pool_spent(
    costs: &TronTransferCosts,
    bytes: u64,
) -> Result<Option<u64>, SendError> {
    let Some(burn) = bandwidth_burn_if_pool_spent(costs, bytes)? else {
        return Ok(None);
    };
    Ok(match costs.recipient_activated {
        Some(true) => Some(burn),
        Some(false) => None,
        None => (burn > native_burn(costs, bytes)?).then_some(burn),
    })
}

/// What a TRX transfer of `bytes` burns besides its amount. To an account on
/// the network, its bandwidth. To one that is not, the network's activation
/// fee (`getCreateNewAccountFeeInSystemContract`), and `getCreateAccountFee`
/// in place of the bandwidth unless staked bandwidth covers `bytes` ×
/// `getCreateNewAccountBandwidthRate`: free bandwidth does not pay for
/// creating an account. With no recipient named, the more of the two.
pub(crate) fn native_burn(costs: &TronTransferCosts, bytes: u64) -> Result<u64, SendError> {
    let existing = bandwidth_burn(costs, bytes)?;
    let resources = &costs.resources;
    let staked = resources
        .staked_bandwidth_limit
        .saturating_sub(resources.staked_bandwidth_used);
    let creation = if bytes
        .checked_mul(costs.create_account_bandwidth_rate)
        .is_some_and(|points| points <= staked)
    {
        0
    } else {
        costs.create_account_fee_sun
    };
    let new = creation
        .checked_add(costs.activation_fee_sun)
        .ok_or_else(fee_overflow)?;
    Ok(match costs.recipient_activated {
        Some(true) => existing,
        Some(false) => new,
        None => existing.max(new),
    })
}

/// What the network burns for `bytes` bandwidth points when no staked or
/// free bandwidth pays for them: every point at `getTransactionFee`. The most
/// [`bandwidth_burn`] can come to while the network's price holds, however
/// the account's bandwidth is spent.
pub(crate) fn bandwidth_at_full_price(
    costs: &TronTransferCosts,
    bytes: u64,
) -> Result<u64, SendError> {
    costs
        .resources
        .bandwidth_price_sun
        .checked_mul(bytes)
        .ok_or_else(fee_overflow)
}

/// The most [`native_burn`] can come to while the network's prices hold,
/// however the account's bandwidth is spent: to an account on the network,
/// its bandwidth at full price; to one that is not, or none named, the more
/// of that and the fees for creating it with no staked bandwidth paying
/// (`getCreateAccountFee` and `getCreateNewAccountFeeInSystemContract`), as
/// the recipient may be created meanwhile.
pub(crate) fn native_burn_at_full_price(
    costs: &TronTransferCosts,
    bytes: u64,
) -> Result<u64, SendError> {
    let bandwidth = bandwidth_at_full_price(costs, bytes)?;
    if costs.recipient_activated == Some(true) {
        return Ok(bandwidth);
    }
    let new = costs
        .create_account_fee_sun
        .checked_add(costs.activation_fee_sun)
        .ok_or_else(fee_overflow)?;
    Ok(bandwidth.max(new))
}

/// The most a TRX transfer can send: the largest amount that the balance
/// covers with what its transfer burns, zero when none is. `size` measures
/// the transfer of an amount, which grows with the amount's varint, so each
/// varint length is priced on its own.
pub(crate) fn native_maximum(
    costs: &TronTransferCosts,
    size: impl Fn(u64) -> Result<u64, SendError>,
) -> Result<u64, SendError> {
    let mut maximum = 0;
    for length in 1..=9u32 {
        let least = if length == 1 {
            1
        } else {
            1u64 << (7 * (length - 1))
        };
        if least > costs.balance_sun {
            break;
        }
        let most = ((1u64 << (7 * length)) - 1).min(i64::MAX as u64);
        let burn = native_burn(costs, size(least)?)?;
        if let Some(room) = costs.balance_sun.checked_sub(burn)
            && room >= least
        {
            maximum = room.min(most);
        }
    }
    Ok(maximum)
}

/// The energy the token call in `costs` uses, refused when the call fails
/// or the energy is worth more than `fee_limit` lets the transfer burn: the
/// network stops the call there and burns the fee all the same.
///
/// java-tron gives a call the caller's staked energy left and what its
/// balance buys, together held to `fee_limit` at the network's price
/// (`VMActuator.getAccountEnergyLimitWithFixRatio`), plus the deployer's
/// share where the contract's `consume_user_resource_percent` is under 100:
/// the least of that share, the contract's `origin_energy_limit` and the
/// deployer's staked energy left (`getTotalEnergyLimitWithFixRatio`). That
/// staked energy is spent by every call of the deployer's contracts, so it
/// may be none when the transfer lands, and the limit is applied as if the
/// caller paid for all of the energy.
pub(crate) fn token_energy(
    chain: crate::registry::Chain,
    costs: &TronTransferCosts,
    fee_limit: u64,
) -> Result<u64, SendError> {
    let energy = match costs.token_call {
        Some(TokenCall::Uses(energy)) => energy,
        Some(TokenCall::Fails) => {
            return Err(SendError::refused(
                "The token contract refuses this transfer: sent, it would fail and still burn its fee.",
                [] as [&str; 0],
            ));
        }
        None => return Err(SendError::invalid("Tron energy estimate missing")),
    };
    let price = costs.resources.energy_price_sun;
    if price == 0 {
        return Err(SendError::invalid("Invalid Tron fee parameter"));
    }
    let worth = u128::from(energy) * u128::from(price);
    if worth > u128::from(fee_limit) {
        let coin =
            |sun: u128| crate::amount::decimal::from_units(sun, u32::from(chain.native_decimals()));
        return Err(SendError::refused(
            "This transfer would use energy worth %@ %@, more than the %@ %@ a token transfer may burn.",
            [
                coin(worth),
                chain.coin_symbol().to_string(),
                coin(u128::from(fee_limit)),
                chain.coin_symbol().to_string(),
            ],
        ));
    }
    Ok(energy)
}

/// What a TRC-20 transfer of `bytes` whose call uses `energy` burns: its
/// bandwidth, and the energy beyond what the account's staked and delegated
/// energy covers, at the network's price. The sender is taken to pay for
/// all of the energy: a deployer's share comes from its staked energy left
/// when the transfer lands ([`token_energy`]), which nothing reserves. What
/// its balance must hold is [`token_funds_required`].
pub(crate) fn token_burn(
    costs: &TronTransferCosts,
    bytes: u64,
    energy: u64,
) -> Result<u64, SendError> {
    let resources = &costs.resources;
    let held = resources.energy_limit.saturating_sub(resources.energy_used);
    energy
        .saturating_sub(held)
        .checked_mul(resources.energy_price_sun)
        .and_then(|burn| burn.checked_add(bandwidth_burn(costs, bytes).ok()?))
        .ok_or_else(fee_overflow)
}

/// The TRX a TRC-20 transfer of `bytes` whose call uses `energy` must hold
/// to land as priced: what it burns ([`token_burn`]) and, where free
/// bandwidth alone pays for its bandwidth, that bandwidth at full price too
/// ([`bandwidth_burn_if_pool_spent`]), which it burns once the network's
/// shared pool of free bandwidth is spent.
///
/// java-tron burns a transaction's bandwidth, and a multi-signature fee,
/// before its call runs (`Manager.processTransaction`), and `VMActuator`
/// gives the call the staked energy left and what the balance left after
/// those buys (`getAccountEnergyLimitWithFixRatio`). A balance that pays
/// the bandwidth but not then the energy lands a call that runs out of
/// energy and burns what is left, the tokens unmoved. A TRX transfer needs
/// no such reserve: one whose balance then falls short of its amount is
/// dropped unsent, and nothing is burned.
pub(crate) fn token_funds_required(
    costs: &TronTransferCosts,
    bytes: u64,
    energy: u64,
) -> Result<u64, SendError> {
    let reserve = bandwidth_burn_if_pool_spent(costs, bytes)?.unwrap_or(0);
    token_burn(costs, bytes, energy)?
        .checked_add(reserve)
        .ok_or_else(fee_overflow)
}

/// The bandwidth `transfer` from `from` takes, signed under `permission_id`
/// with a timestamp of `timestamp_ms`: its size before a block is read, as
/// a block reference's own fields are of fixed size.
pub(crate) fn measure(
    from: &str,
    transfer: Transfer<'_>,
    permission_id: u8,
    timestamp_ms: u64,
) -> Result<u64, SendError> {
    let mut id = [0; 32];
    id[..8].copy_from_slice(&1u64.to_be_bytes());
    let block = BlockReference {
        number: 1,
        id,
        timestamp_ms,
    };
    prepare_transfer_under(from, transfer, block, permission_id, 60_000)?.bandwidth_bytes()
}

pub(crate) enum Transfer<'a> {
    Native {
        to: &'a str,
        amount: u64,
    },
    Trc10 {
        asset_id: &'a str,
        to: &'a str,
        amount: u64,
    },
    Token {
        contract: &'a str,
        to: &'a str,
        amount: u128,
        fee_limit: u64,
    },
}

#[cfg(test)]
mod trc10_vectors {
    use super::*;

    #[test]
    fn trc10_raw_hash_and_signature_match_official_tronweb() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/trc10-send-vectors.json"))
                .unwrap();
        let owner = fixture["owner"].as_str().unwrap();
        let to = fixture["receiver"].as_str().unwrap();
        let key = hex::decode(fixture["key"].as_str().unwrap()).unwrap();
        let block = || BlockReference {
            number: fixture["block"]["number"].as_u64().unwrap(),
            id: hex::decode(fixture["block"]["id"].as_str().unwrap())
                .unwrap()
                .try_into()
                .unwrap(),
            timestamp_ms: fixture["block"]["timestamp_ms"].as_u64().unwrap(),
        };
        for vector in fixture["vectors"].as_array().unwrap() {
            let prepared = prepare_transfer(
                owner,
                Transfer::Trc10 {
                    asset_id: vector["asset_id"].as_str().unwrap(),
                    to,
                    amount: vector["amount"].as_str().unwrap().parse().unwrap(),
                },
                block(),
            )
            .unwrap();
            assert!(prepared.bandwidth_bytes().unwrap() < 512);
            let (raw, signatures) = split_signed(&prepared.sign(&key).unwrap());
            assert_eq!(hex::encode(&raw), vector["raw"].as_str().unwrap());
            assert_eq!(prepared.txid(), vector["txid"].as_str().unwrap());
            assert_eq!(
                signatures,
                [hex::decode(vector["signature"].as_str().unwrap()).unwrap()]
            );
        }
        for (asset_id, amount, receiver) in [
            ("1002000", 0, to),
            ("1002000", i64::MAX as u64 + 1, to),
            ("1002000", 1, owner),
            ("001002000", 1, to),
            ("a1002000", 1, to),
        ] {
            assert!(
                prepare_transfer(
                    owner,
                    Transfer::Trc10 {
                        asset_id,
                        to: receiver,
                        amount
                    },
                    block()
                )
                .is_err()
            );
        }
    }
}

/// A transaction built and ready to sign: its `raw_data` bytes, and what
/// places them in time and under a permission.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct PreparedTronTransfer {
    owner: [u8; 21],
    pub(crate) raw: Vec<u8>,
    pub(crate) reference: RawReference,
}

fn address(value: &str) -> Result<[u8; 21], SendError> {
    let hex = tron_base58_to_evm_hex(value)?;
    let mut out = [0x41; 21];
    let bytes = hex::decode(hex).map_err(|_| SendError::Invalid("invalid Tron address".into()))?;
    if bytes.len() != 20 {
        return Err(SendError::Invalid("invalid Tron address length".into()));
    }
    out[1..].copy_from_slice(&bytes);
    Ok(out)
}
fn bytes(field: u64, value: &[u8], out: &mut Vec<u8>) {
    leb128::write(field * 8 + 2, out);
    leb128::write(value.len() as u64, out);
    out.extend_from_slice(value);
}
fn integer(field: u64, value: u64, out: &mut Vec<u8>) {
    if value != 0 {
        leb128::write(field * 8, out);
        leb128::write(value, out);
    }
}
fn positive_i64(value: u64) -> Result<(), SendError> {
    if value == 0 || value > i64::MAX as u64 {
        return Err(SendError::Invalid(
            "Tron value must be positive and fit int64".into(),
        ));
    }
    Ok(())
}

/// A transfer under the owner's permission, expiring a minute after its
/// block: what a test builds as an ordinary send.
#[cfg(test)]
pub(crate) fn prepare_transfer(
    from: &str,
    transfer: Transfer<'_>,
    block: BlockReference,
) -> Result<PreparedTronTransfer, SendError> {
    prepare_transfer_under(from, transfer, block, 0, 60_000)
}

/// A transfer signed under the account's permission `permission_id` (0,
/// the owner's, is what a transaction without one names), expiring
/// `lifetime_ms` after its timestamp.
pub(crate) fn prepare_transfer_under(
    from: &str,
    transfer: Transfer<'_>,
    block: BlockReference,
    permission_id: u8,
    lifetime_ms: u64,
) -> Result<PreparedTronTransfer, SendError> {
    positive_i64(block.timestamp_ms)?;
    if block.id[..8] != block.number.to_be_bytes() {
        return Err(SendError::Invalid(
            "Tron block id disagrees with block number".into(),
        ));
    }
    let expiration = block
        .timestamp_ms
        .checked_add(lifetime_ms)
        .filter(|n| *n <= i64::MAX as u64)
        .ok_or_else(|| SendError::Invalid("Tron expiration overflow".into()))?;
    let reference = RawReference {
        ref_bytes: block.number.to_be_bytes()[6..]
            .try_into()
            .expect("two bytes"),
        ref_hash: block.id[8..16].try_into().expect("eight bytes"),
        expiration,
        timestamp: block.timestamp_ms,
        permission_id,
    };
    encode(from, transfer, &reference)
}

/// What places a transaction in time and under a permission, beside its
/// contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct RawReference {
    pub ref_bytes: [u8; 2],
    pub ref_hash: [u8; 8],
    pub expiration: u64,
    pub timestamp: u64,
    pub permission_id: u8,
}

/// The transaction's `raw_data` bytes.
pub(crate) fn encode(
    from: &str,
    transfer: Transfer<'_>,
    reference: &RawReference,
) -> Result<PreparedTronTransfer, SendError> {
    encode_with_json(from, transfer, reference).map(|(prepared, _)| prepared)
}

/// The transaction's `raw_data` bytes and the JSON TronWeb reads them as,
/// fields in protobuf order, for a multisig session's signers to exchange.
pub(crate) fn encode_with_json(
    from: &str,
    transfer: Transfer<'_>,
    reference: &RawReference,
) -> Result<(PreparedTronTransfer, Value), SendError> {
    let owner = address(from)?;
    positive_i64(reference.timestamp)?;
    positive_i64(reference.expiration)?;
    let mut value = Vec::new();
    bytes(1, &owner, &mut value);
    let (kind, name, parameter, fee) = match transfer {
        Transfer::Native { to, amount } => {
            positive_i64(amount)?;
            let to = address(to)?;
            bytes(2, &to, &mut value);
            integer(3, amount, &mut value);
            (
                1,
                "TransferContract",
                json!({"owner_address":hex::encode(owner),"to_address":hex::encode(to),"amount":amount}),
                0,
            )
        }
        Transfer::Trc10 {
            asset_id,
            to,
            amount,
        } => {
            crate::api::tron_http::validate_asset_id(asset_id)
                .map_err(|error| SendError::Invalid(error.to_string().into()))?;
            positive_i64(amount)?;
            let to = address(to)?;
            if owner == to {
                return Err(SendError::Invalid(
                    "TRC-10 cannot transfer to its sender".into(),
                ));
            }
            // TransferAssetContract's field layout differs from TransferContract.
            value.clear();
            bytes(1, asset_id.as_bytes(), &mut value);
            bytes(2, &owner, &mut value);
            bytes(3, &to, &mut value);
            integer(4, amount, &mut value);
            (
                2,
                "TransferAssetContract",
                json!({"asset_name":hex::encode(asset_id),"owner_address":hex::encode(owner),"to_address":hex::encode(to),"amount":amount}),
                0,
            )
        }
        Transfer::Token {
            contract,
            to,
            amount,
            fee_limit,
        } => {
            if amount == 0 {
                return Err(SendError::Invalid(
                    "Tron token amount must be positive".into(),
                ));
            }
            positive_i64(fee_limit)?;
            let contract = address(contract)?;
            let to = address(to)?;
            let mut data = vec![0xa9, 0x05, 0x9c, 0xbb];
            data.extend_from_slice(&[0; 12]);
            data.extend_from_slice(&to[1..]);
            data.extend_from_slice(&[0; 16]);
            data.extend_from_slice(&amount.to_be_bytes());
            bytes(2, &contract, &mut value);
            bytes(4, &data, &mut value);
            (
                31,
                "TriggerSmartContract",
                json!({"owner_address":hex::encode(owner),"contract_address":hex::encode(contract),"data":hex::encode(data)}),
                fee_limit,
            )
        }
    };
    let type_url = format!("type.googleapis.com/protocol.{name}");
    let mut any = Vec::new();
    bytes(1, type_url.as_bytes(), &mut any);
    bytes(2, &value, &mut any);
    let mut contract = Vec::new();
    integer(1, kind, &mut contract);
    bytes(2, &any, &mut contract);
    integer(5, u64::from(reference.permission_id), &mut contract);
    let mut raw = Vec::new();
    bytes(1, &reference.ref_bytes, &mut raw);
    bytes(4, &reference.ref_hash, &mut raw);
    integer(8, reference.expiration, &mut raw);
    bytes(11, &contract, &mut raw);
    integer(14, reference.timestamp, &mut raw);
    integer(18, fee, &mut raw);
    let mut contract_json =
        json!({"type":name,"parameter":{"type_url":type_url,"value":parameter}});
    if reference.permission_id != 0 {
        contract_json["Permission_id"] = json!(reference.permission_id);
    }
    let mut raw_json = json!({"ref_block_bytes":hex::encode(reference.ref_bytes),"ref_block_hash":hex::encode(reference.ref_hash),"expiration":reference.expiration,"timestamp":reference.timestamp,"contract":[contract_json]});
    if fee != 0 {
        raw_json["fee_limit"] = json!(fee);
    }
    let body = json!({"visible":false,"raw_data":raw_json,"raw_data_hex":hex::encode(&raw),"txID":hex::encode(Sha256::digest(&raw))});
    Ok((
        PreparedTronTransfer {
            owner,
            raw,
            reference: *reference,
        },
        body,
    ))
}

#[cfg(test)]
#[path = "tests/tron.rs"]
mod tests;

/// A signed transaction's `raw_data` and signatures, read back for a test.
#[cfg(test)]
pub(crate) fn split_signed(signed: &[u8]) -> (Vec<u8>, Vec<Vec<u8>>) {
    let (mut raw, mut signatures, mut rest) = (Vec::new(), Vec::new(), signed);
    while let [tag, tail @ ..] = rest {
        let (mut length, mut read) = (0usize, 0usize);
        for (index, byte) in tail.iter().enumerate() {
            length |= usize::from(byte & 0x7f) << (7 * index);
            read = index + 1;
            if byte & 0x80 == 0 {
                break;
            }
        }
        let value = tail[read..read + length].to_vec();
        match tag {
            0x0a => raw = value,
            0x12 => signatures.push(value),
            other => panic!("unexpected field tag {other}"),
        }
        rest = &tail[read + length..];
    }
    (raw, signatures)
}

/// A signed `Transaction`: its `raw_data` (1) and each signature (2), in
/// protobuf, as `/wallet/broadcasthex` takes it.
pub(crate) fn signed_transaction(raw: &[u8], signatures: &[[u8; 65]]) -> Vec<u8> {
    let mut signed = Vec::new();
    bytes(1, raw, &mut signed);
    for signature in signatures {
        bytes(2, signature, &mut signed);
    }
    signed
}

impl PreparedTronTransfer {
    /// Protobuf Transaction with one 65-byte signature, plus java-tron's
    /// MAX_RESULT_SIZE_IN_TX bandwidth reservation. No TRC-10 VM energy.
    pub(crate) fn bandwidth_bytes(&self) -> Result<u64, SendError> {
        let mut encoded = Vec::new();
        bytes(1, &self.raw, &mut encoded);
        bytes(2, &[0; 65], &mut encoded);
        u64::try_from(encoded.len() + 64)
            .map_err(|_| SendError::Invalid("Tron transaction size overflow".into()))
    }

    /// The transaction id: SHA-256 of `raw`, in hex.
    pub(crate) fn txid(&self) -> String {
        hex::encode(Sha256::digest(&self.raw))
    }

    /// When the network stops taking it, in Unix milliseconds.
    pub(crate) fn expiration(&self) -> u64 {
        self.reference.expiration
    }

    /// The signed `Transaction`, in protobuf.
    pub(crate) fn sign(&self, key: &[u8]) -> Result<Vec<u8>, SendError> {
        use secp256k1::{Message, PublicKey, Secp256k1, SecretKey};
        use sha3::Keccak256;
        let secp = Secp256k1::new();
        let secret = SecretKey::from_slice(key)
            .map_err(|_| SendError::Invalid("invalid Tron signing key".into()))?;
        let public = PublicKey::from_secret_key(&secp, &secret).serialize_uncompressed();
        if self.owner[1..] != Keccak256::digest(&public[1..])[12..] {
            return Err(SendError::Invalid(
                "Tron sender does not match signing key".into(),
            ));
        }
        let hash: [u8; 32] = Sha256::digest(&self.raw).into();
        let (recovery, signature) = secp
            .sign_ecdsa_recoverable(&Message::from_digest(hash), &secret)
            .serialize_compact();
        let mut sig = [0; 65];
        sig[..64].copy_from_slice(&signature);
        sig[64] = recovery.to_i32() as u8 + 27;
        Ok(signed_transaction(&self.raw, &[sig]))
    }
}
