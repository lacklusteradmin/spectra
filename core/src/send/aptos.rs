//! APT: construct the BCS signing message locally and sign it. Reads and
//! submission are `api::aptos_rest`.

use super::bcs;
use crate::send::error::SendError;
use crate::send::keys::Ed25519Seed;
use sha3::{Digest, Sha3_256};

/// A transaction built and ready to sign: its signing message (the
/// RawTransaction prefix hash and its BCS) and the terms that message holds
/// which the send stages check again before signing.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct PreparedAptosTransfer {
    sender: [u8; 32],
    pub(crate) message: Vec<u8>,
    pub(crate) sequence: u64,
    pub(crate) max_gas: u64,
    pub(crate) gas_price: u64,
    pub(crate) expiration: u64,
    pub(crate) staking_public_key: Option<[u8; 32]>,
}

#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub(crate) fn prepare_transfer(
    from: &str,
    to: &str,
    amount: u64,
    sequence: u64,
    gas_price: u64,
    max_gas: u64,
    expiration: u64,
    chain_id: u8,
) -> Result<PreparedAptosTransfer, SendError> {
    prepare_token_transfer(
        from,
        to,
        amount,
        sequence,
        gas_price,
        max_gas,
        expiration,
        chain_id,
        "0x1::aptos_coin::AptosCoin",
    )
}

/// Coin types call `coin::transfer<T>`; fungible-asset metadata objects call
/// `primary_fungible_store::transfer<Metadata>`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare_token_transfer(
    from: &str,
    to: &str,
    amount: u64,
    sequence: u64,
    gas_price: u64,
    max_gas: u64,
    expiration: u64,
    chain_id: u8,
    identifier: &str,
) -> Result<PreparedAptosTransfer, SendError> {
    let sender = bcs::address(from)?;
    let recipient = bcs::address(to)?;
    if amount == 0 || gas_price == 0 || max_gas == 0 || expiration == 0 {
        return Err(SendError::Invalid(
            "invalid Aptos amount, gas or expiration".into(),
        ));
    }
    let mut message = Sha3_256::digest(b"APTOS::RawTransaction").to_vec();
    message.extend_from_slice(&sender);
    message.extend_from_slice(&sequence.to_le_bytes());
    message.push(2); // TransactionPayload::EntryFunction
    let one = bcs::address("0x1")?;
    message.extend_from_slice(&one);
    let (module, coin_type, arguments) = if identifier.contains("::") {
        (
            "coin",
            identifier,
            vec![recipient.to_vec(), amount.to_le_bytes().to_vec()],
        )
    } else {
        (
            "primary_fungible_store",
            "0x1::fungible_asset::Metadata",
            vec![
                bcs::address(identifier)?.to_vec(),
                recipient.to_vec(),
                amount.to_le_bytes().to_vec(),
            ],
        )
    };
    let parts: Vec<_> = coin_type.split("::").collect();
    let valid_name = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    if parts.len() != 3 || !valid_name(parts[1]) || !valid_name(parts[2]) {
        return Err(SendError::invalid("Invalid Aptos token type"));
    }
    bcs::bytes(module.as_bytes(), &mut message);
    bcs::bytes(b"transfer", &mut message);
    message.push(1); // one type argument
    message.push(7); // TypeTag::Struct
    message.extend_from_slice(&bcs::address(parts[0])?);
    bcs::bytes(parts[1].as_bytes(), &mut message);
    bcs::bytes(parts[2].as_bytes(), &mut message);
    message.push(0);
    bcs::uleb(arguments.len(), &mut message);
    for argument in &arguments {
        bcs::bytes(argument, &mut message);
    }
    message.extend_from_slice(&max_gas.to_le_bytes());
    message.extend_from_slice(&gas_price.to_le_bytes());
    message.extend_from_slice(&expiration.to_le_bytes());
    message.push(chain_id);
    Ok(PreparedAptosTransfer {
        sender,
        message,
        sequence,
        max_gas,
        gas_price,
        expiration,
        staking_public_key: None,
    })
}
impl PreparedAptosTransfer {
    /// RawTransaction's chain id is its final BCS byte.
    pub(crate) fn chain_id(&self) -> Option<u8> {
        self.message.last().copied()
    }

    /// The RawTransaction BCS the message signs.
    fn raw(&self) -> Result<&[u8], SendError> {
        self.message
            .get(32..)
            .filter(|_| self.message[..32] == Sha3_256::digest(b"APTOS::RawTransaction")[..])
            .ok_or_else(|| SendError::invalid("Invalid Aptos signing message"))
    }

    /// The SignedTransaction BCS: the RawTransaction the message signs, then
    /// an Ed25519 authenticator (0) with its public key and signature.
    fn signed_transaction(&self, public: &[u8], signature: &[u8]) -> Result<Vec<u8>, SendError> {
        let mut signed = self.raw()?.to_vec();
        signed.push(0);
        bcs::bytes(public, &mut signed);
        bcs::bytes(signature, &mut signed);
        Ok(signed)
    }

    /// The transaction as a simulation takes it: signed by `public` with an
    /// all-zero signature, which a node executes without checking.
    pub(crate) fn simulation(&self, public: &[u8; 32]) -> Result<Vec<u8>, SendError> {
        self.signed_transaction(public, &[0; 64])
    }

    /// The transaction as a simulation takes it without its signer's key:
    /// a `SingleSender` authenticator (4) holding no account authenticator
    /// (4). A node simulates it as the sender would send it, paying its own
    /// gas, and skips only the authentication key check.
    pub(crate) fn unsigned_simulation(&self) -> Result<Vec<u8>, SendError> {
        let mut body = self.raw()?.to_vec();
        body.extend([4, 4]);
        Ok(body)
    }

    /// The transaction as a simulation takes it with its gas paid by
    /// nobody: a `FeePayer` authenticator (3), the sender's and the fee
    /// payer's holding no account authenticator (4), no secondary signers,
    /// and fee payer `0x0`. A node skips the gas payment of a simulation
    /// whose fee payer is `0x0`, so what the sender holds does not limit
    /// the gas it measures.
    pub(crate) fn sponsored_simulation(&self) -> Result<Vec<u8>, SendError> {
        let mut body = self.raw()?.to_vec();
        body.extend([3, 4, 0, 0]);
        body.extend([0; 32]);
        body.push(4);
        Ok(body)
    }

    /// The SignedTransaction BCS a node takes, and the hash it lands under:
    /// SHA3 of the `APTOS::Transaction` prefix, `Transaction::UserTransaction`
    /// (0) and the signed BCS.
    pub(crate) fn sign(self, key: &Ed25519Seed) -> Result<(Vec<u8>, String), SendError> {
        let public = key.public_key();
        let address: [u8; 32] = Sha3_256::new()
            .chain_update(public)
            .chain_update([0])
            .finalize()
            .into();
        if self.sender != address {
            return Err(SendError::Invalid(
                "Aptos sender does not match signing seed".into(),
            ));
        }
        let signed = self.signed_transaction(&public, &key.sign(&self.message))?;
        let hash = Sha3_256::new()
            .chain_update(Sha3_256::digest(b"APTOS::Transaction"))
            .chain_update([0])
            .chain_update(&signed)
            .finalize();
        Ok((signed, format!("0x{}", hex::encode(hash))))
    }
}

/// The `delegation_pool` entry function a staking action calls.
pub(crate) fn delegation_function(
    action: crate::staking::StakingAction,
) -> Result<&'static str, SendError> {
    match action {
        crate::staking::StakingAction::Stake => Ok("add_stake"),
        crate::staking::StakingAction::Unstake => Ok("unlock"),
        crate::staking::StakingAction::Withdraw => Ok("withdraw"),
        _ => Err(SendError::invalid(
            "Aptos delegation rewards compound into stake",
        )),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare_delegation(
    from: &str,
    pool: &str,
    amount: u64,
    sequence: u64,
    gas_price: u64,
    max_gas: u64,
    expiration: u64,
    chain_id: u8,
    action: crate::staking::StakingAction,
) -> Result<PreparedAptosTransfer, SendError> {
    let function = delegation_function(action)?;
    if amount == 0 || gas_price == 0 || max_gas == 0 || expiration == 0 {
        return Err(SendError::invalid(
            "Invalid Aptos delegation amount, gas or expiration",
        ));
    }
    let sender = bcs::address(from)?;
    let pool = bcs::address(pool)?;
    let mut message = Sha3_256::digest(b"APTOS::RawTransaction").to_vec();
    message.extend_from_slice(&sender);
    message.extend_from_slice(&sequence.to_le_bytes());
    message.push(2);
    message.extend_from_slice(&bcs::address("0x1")?);
    bcs::bytes(b"delegation_pool", &mut message);
    bcs::bytes(function.as_bytes(), &mut message);
    message.push(0); // no type arguments
    message.push(2);
    bcs::bytes(&pool, &mut message);
    bcs::bytes(&amount.to_le_bytes(), &mut message);
    message.extend_from_slice(&max_gas.to_le_bytes());
    message.extend_from_slice(&gas_price.to_le_bytes());
    message.extend_from_slice(&expiration.to_le_bytes());
    message.push(chain_id);
    Ok(PreparedAptosTransfer {
        sender,
        message,
        sequence,
        max_gas,
        gas_price,
        expiration,
        staking_public_key: None,
    })
}

/// A RawTransaction or SignedTransaction this module encodes, read back for a
/// test's loopback node: an entry-function call whose type arguments are
/// structs without type parameters.
#[cfg(test)]
#[derive(Debug)]
pub(crate) struct DecodedAptosTransaction {
    pub sender: [u8; 32],
    pub sequence: u64,
    pub function: String,
    /// Each struct type argument, as `0x<address>::<module>::<name>`.
    pub type_arguments: Vec<String>,
    pub arguments: Vec<Vec<u8>>,
    pub max_gas: u64,
    pub gas_price: u64,
    pub expiration: u64,
    /// The Ed25519 public key and signature of a signed transaction.
    pub authenticator: Option<([u8; 32], Vec<u8>)>,
    /// The fee payer of a simulation whose gas another account pays.
    pub fee_payer: Option<[u8; 32]>,
}

#[cfg(test)]
pub(crate) fn decode(bytes: &[u8]) -> DecodedAptosTransaction {
    struct Reader<'a>(&'a [u8]);
    impl<'a> Reader<'a> {
        fn take(&mut self, n: usize) -> &'a [u8] {
            let (out, rest) = self.0.split_at(n);
            self.0 = rest;
            out
        }
        fn byte(&mut self) -> u8 {
            self.take(1)[0]
        }
        fn u64(&mut self) -> u64 {
            u64::from_le_bytes(self.take(8).try_into().unwrap())
        }
        fn uleb(&mut self) -> usize {
            let (mut value, mut shift) = (0usize, 0);
            loop {
                let byte = self.byte();
                value |= usize::from(byte & 0x7f) << shift;
                if byte & 0x80 == 0 {
                    return value;
                }
                shift += 7;
            }
        }
        fn vector(&mut self) -> &'a [u8] {
            let len = self.uleb();
            self.take(len)
        }
        fn text(&mut self) -> String {
            String::from_utf8(self.vector().to_vec()).unwrap()
        }
    }
    let mut r = Reader(bytes);
    let sender: [u8; 32] = r.take(32).try_into().unwrap();
    let sequence = r.u64();
    assert_eq!(r.byte(), 2, "an entry function");
    let address = hex::encode(r.take(32));
    let address = address.trim_start_matches('0');
    let function = format!("0x{address}::{}::{}", r.text(), r.text());
    let type_arguments = (0..r.uleb())
        .map(|_| {
            assert_eq!(r.byte(), 7, "a struct type argument");
            let address = hex::encode(r.take(32));
            let name = format!(
                "0x{}::{}::{}",
                address.trim_start_matches('0'),
                r.text(),
                r.text()
            );
            assert_eq!(r.uleb(), 0, "no type parameters");
            name
        })
        .collect();
    let arguments = (0..r.uleb()).map(|_| r.vector().to_vec()).collect();
    let max_gas = r.u64();
    let gas_price = r.u64();
    let expiration = r.u64();
    r.byte(); // chain id
    let (mut authenticator, mut fee_payer) = (None, None);
    if !r.0.is_empty() {
        match r.byte() {
            0 => {
                let public: [u8; 32] = r.vector().try_into().unwrap();
                authenticator = Some((public, r.vector().to_vec()));
            }
            4 => assert_eq!(r.byte(), 4, "no account authenticator"),
            3 => {
                assert_eq!(r.take(3), [4, 0, 0], "a sender alone, unauthenticated");
                fee_payer = Some(r.take(32).try_into().unwrap());
                assert_eq!(r.byte(), 4, "an unauthenticated fee payer");
            }
            other => panic!("authenticator {other}"),
        }
        assert!(r.0.is_empty(), "one authenticator");
    }
    DecodedAptosTransaction {
        sender,
        sequence,
        function,
        type_arguments,
        arguments,
        max_gas,
        gas_price,
        expiration,
        authenticator,
        fee_payer,
    }
}

#[cfg(test)]
mod token_tests {
    use super::*;
    use serde_json::Value;
    #[test]
    fn token_transfers_match_official_sdk_signing_vectors() {
        let fixtures: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/token-send-vectors.json"))
                .unwrap();
        let key = Ed25519Seed::from_hex(&hex::encode([1u8; 32])).unwrap();
        for vector in fixtures["aptos"].as_array().unwrap() {
            let prepared = prepare_token_transfer(
                vector["sender"].as_str().unwrap(),
                &format!("0x{}", "22".repeat(32)),
                123456789,
                7,
                100,
                10000,
                1800000000,
                1,
                vector["asset"].as_str().unwrap(),
            )
            .unwrap();
            assert_eq!(
                hex::encode(&prepared.message),
                vector["message"].as_str().unwrap()
            );
            let (signed, hash) = prepared.sign(&key).unwrap();
            assert_eq!(hash, vector["transaction_hash"].as_str().unwrap());
            assert_eq!(
                hex::encode(&signed[signed.len() - 64..]),
                vector["signature"].as_str().unwrap()
            );
        }
    }

    /// Each simulation form is the RawTransaction followed by the
    /// authenticator `generateSignedTransactionForSimulation` of
    /// @aptos-labs/ts-sdk 5.1.1 writes for it: with no public key, with fee
    /// payer `0x0` and no keys, and with the signer's public key.
    #[test]
    fn simulation_bodies_match_the_official_sdk() {
        let fixtures: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/token-send-vectors.json"))
                .unwrap();
        let vector = &fixtures["aptos"][0];
        let key = Ed25519Seed::from_hex(&hex::encode([1u8; 32])).unwrap();
        let prepared = prepare_token_transfer(
            vector["sender"].as_str().unwrap(),
            &format!("0x{}", "22".repeat(32)),
            123456789,
            7,
            100,
            10000,
            1800000000,
            1,
            vector["asset"].as_str().unwrap(),
        )
        .unwrap();
        let raw = hex::encode(&prepared.message[32..]);
        let public = hex::encode(key.public_key());
        for (body, authenticator) in [
            (prepared.unsigned_simulation().unwrap(), "0404".to_string()),
            (
                prepared.sponsored_simulation().unwrap(),
                format!("03040000{}04", "00".repeat(32)),
            ),
            (
                prepared.simulation(&key.public_key()).unwrap(),
                format!("0020{public}40{}", "00".repeat(64)),
            ),
        ] {
            assert_eq!(hex::encode(body), format!("{raw}{authenticator}"));
        }
    }
}
