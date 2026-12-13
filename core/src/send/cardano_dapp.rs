//! A dApp's Cardano transaction, as CIP-30's `signTx` hands it over: read
//! for what it does to the wallet, and witnessed by the wallet's keys.
//!
//! A transaction's id is the hash of its body as the dApp encoded it, so
//! the body is hashed where it lies in the bytes and only read, never
//! re-encoded. The body is read field by field; one Spectra does not know,
//! a certificate other than a stake credential's, a vote or a proposal is
//! refused rather than signed unread. What the review needs beyond the
//! body is the value of each output it spends, which only the chain holds:
//! the caller resolves them, and [`DappTransaction::plan`] weighs them
//! against the keys the wallet signs with and the addresses it lists.

use crate::derivation::cardano::CardanoKeyPath;
use crate::registry::cardano_asset::CardanoAssetId;
use crate::send::cardano::CardanoDrep;
use crate::send::error::SendError;
use ciborium::Value;
use std::collections::BTreeMap;

fn invalid(message: &'static str) -> SendError {
    SendError::Invalid(message.into())
}

/// An output a transaction spends: its transaction's id and its index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct OutputReference {
    pub tx_hash: [u8; 32],
    pub index: u32,
}

impl OutputReference {
    /// `hash#index`, as Koios names an output.
    pub(crate) fn koios(&self) -> String {
        format!("{}#{}", hex::encode(self.tx_hash), self.index)
    }
}

/// A key's hash or a script's: what an address, a certificate or a reward
/// account names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Credential {
    Key([u8; 28]),
    Script([u8; 28]),
}

/// An output's address, as raw bytes, and what it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DappOutput {
    pub address: Vec<u8>,
    pub lovelace: u64,
    pub assets: BTreeMap<CardanoAssetId, u64>,
}

/// What a certificate does to the stake credential it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StakeChange {
    /// Registers it, paying the deposit the certificate names; `None` for
    /// the Shelley certificate, which pays the protocol's.
    Register { deposit: Option<u64> },
    /// Deregisters it, refunding the deposit the certificate names.
    Deregister { refund: Option<u64> },
    /// Delegates its stake to the pool of this key hash.
    DelegateStake { pool: [u8; 28] },
    /// Delegates its vote.
    DelegateVote { drep: CardanoDrep },
}

/// A stake credential's certificate: what it does, and whether the
/// credential must witness it. Only the Shelley registration needs no
/// witness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DappCertificate {
    pub credential: Credential,
    pub changes: Vec<StakeChange>,
    pub witnessed: bool,
}

/// A dApp's transaction, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DappTransaction {
    /// The hash of the body's own bytes: what every witness signs.
    pub id: [u8; 32],
    pub inputs: Vec<OutputReference>,
    pub collateral: Vec<OutputReference>,
    pub outputs: Vec<DappOutput>,
    pub collateral_return: Option<DappOutput>,
    pub total_collateral: Option<u64>,
    pub fee: u64,
    pub certificates: Vec<DappCertificate>,
    /// Each reward account, as raw bytes, and what it withdraws.
    pub withdrawals: Vec<(Vec<u8>, u64)>,
    /// Each asset minted, positive, or burned, negative.
    pub mint: BTreeMap<CardanoAssetId, i128>,
    pub required_signers: Vec<[u8; 28]>,
    pub network_id: Option<u64>,
    /// The CIP-20 message its metadata carries, its lines read together.
    pub message: Option<String>,
    /// Whether it runs Plutus scripts: it has redeemers, or its body names
    /// their data's hash.
    pub runs_scripts: bool,
}

// ── Reading CBOR

/// The byte just past the CBOR item at `at`, nested at most `depth` deep.
fn item_end(bytes: &[u8], at: usize, depth: usize) -> Option<usize> {
    if depth > 64 {
        return None;
    }
    let initial = *bytes.get(at)?;
    let (major, info) = (initial >> 5, initial & 0x1f);
    let read = |len: usize| -> Option<u64> {
        let slice = bytes.get(at + 1..at + 1 + len)?;
        Some(slice.iter().fold(0u64, |n, byte| n << 8 | u64::from(*byte)))
    };
    let (argument, mut next) = match info {
        0..=23 => (u64::from(info), at + 1),
        24 => (read(1)?, at + 2),
        25 => (read(2)?, at + 3),
        26 => (read(4)?, at + 5),
        27 => (read(8)?, at + 9),
        31 if (2..=5).contains(&major) => {
            let mut item = at + 1;
            loop {
                if *bytes.get(item)? == 0xff {
                    return Some(item + 1);
                }
                item = item_end(bytes, item, depth + 1)?;
                if major == 5 {
                    item = item_end(bytes, item, depth + 1)?;
                }
            }
        }
        _ => return None,
    };
    match major {
        0 | 1 | 7 => Some(next),
        2 | 3 => next
            .checked_add(usize::try_from(argument).ok()?)
            .filter(|end| *end <= bytes.len()),
        4 | 5 => {
            let items = if major == 5 { 2 } else { 1 };
            for _ in 0..argument.checked_mul(items)? {
                next = item_end(bytes, next, depth + 1)?;
            }
            Some(next)
        }
        6 => item_end(bytes, next, depth + 1),
        _ => None,
    }
}

fn decode(bytes: &[u8]) -> Result<Value, SendError> {
    ciborium::from_reader(bytes).map_err(|_| invalid("A transaction is hex CBOR"))
}

/// A set, with or without tag 258.
fn untagged(value: &Value) -> &Value {
    match value {
        Value::Tag(258, inner) => inner,
        value => value,
    }
}

fn array(value: &Value) -> Result<&[Value], SendError> {
    untagged(value)
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("A transaction field is not the array it should be"))
}

fn map(value: &Value) -> Result<&[(Value, Value)], SendError> {
    value
        .as_map()
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("A transaction field is not the map it should be"))
}

fn integer(value: &Value) -> Result<i128, SendError> {
    value
        .as_integer()
        .map(i128::from)
        .ok_or_else(|| invalid("A transaction field is not the number it should be"))
}

fn unsigned(value: &Value) -> Result<u64, SendError> {
    u64::try_from(integer(value)?).map_err(|_| invalid("A transaction amount is out of range"))
}

fn bytes(value: &Value) -> Result<&[u8], SendError> {
    value
        .as_bytes()
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("A transaction field is not the bytes it should be"))
}

fn hash<const N: usize>(value: &Value) -> Result<[u8; N], SendError> {
    bytes(value)?
        .try_into()
        .map_err(|_| invalid("A transaction hash has the wrong length"))
}

fn references(value: &Value) -> Result<Vec<OutputReference>, SendError> {
    array(value)?
        .iter()
        .map(|input| match array(input)? {
            [tx_hash, index] => Ok(OutputReference {
                tx_hash: hash(tx_hash)?,
                index: u32::try_from(unsigned(index)?)
                    .map_err(|_| invalid("An input's index is out of range"))?,
            }),
            _ => Err(invalid("An input is a transaction id and an index")),
        })
        .collect()
}

/// A multi-asset map, `{policy: {name: quantity}}`, each quantity read by
/// `quantity`.
fn multiasset<T>(
    value: &Value,
    quantity: impl Fn(&Value) -> Result<T, SendError>,
) -> Result<BTreeMap<CardanoAssetId, T>, SendError> {
    let mut assets = BTreeMap::new();
    for (policy, names) in map(value)? {
        let policy: [u8; 28] = hash(policy)?;
        for (name, amount) in map(names)? {
            let name = bytes(name)?;
            if name.len() > 32 {
                return Err(invalid("An asset name is longer than 32 bytes"));
            }
            let id = CardanoAssetId {
                policy,
                name: name.to_vec(),
            };
            if assets.insert(id, quantity(amount)?).is_some() {
                return Err(invalid("A transaction names an asset twice"));
            }
        }
    }
    Ok(assets)
}

/// A value: the coin alone, or `[coin, multiasset]`.
pub(crate) fn value(value: &Value) -> Result<(u64, BTreeMap<CardanoAssetId, u64>), SendError> {
    match value {
        Value::Array(parts) => match parts.as_slice() {
            [coin, assets] => Ok((unsigned(coin)?, multiasset(assets, unsigned)?)),
            _ => Err(invalid("A value is a coin and its assets")),
        },
        coin => Ok((unsigned(coin)?, BTreeMap::new())),
    }
}

/// `value` from its hex CBOR, as CIP-30 hands an amount over.
pub(crate) fn parse_value(
    hex_cbor: &str,
) -> Result<(u64, BTreeMap<CardanoAssetId, u64>), SendError> {
    let bytes = hex::decode(hex_cbor.trim()).map_err(|_| invalid("A value is hex CBOR"))?;
    if item_end(&bytes, 0, 0) != Some(bytes.len()) {
        return Err(invalid("A value is hex CBOR"));
    }
    value(&decode(&bytes)?)
}

/// An output in either form: `[address, value, ?datum hash]`, or
/// `{0: address, 1: value, ?2: datum, ?3: script}`.
fn output(value_: &Value) -> Result<DappOutput, SendError> {
    let (address, amount) = match value_ {
        Value::Array(parts) if (2..=3).contains(&parts.len()) => (&parts[0], &parts[1]),
        Value::Map(entries) => {
            let field = |key: u64| {
                entries
                    .iter()
                    .find(|(k, _)| integer(k).ok() == Some(i128::from(key)))
                    .map(|(_, v)| v)
            };
            (
                field(0).ok_or_else(|| invalid("An output has no address"))?,
                field(1).ok_or_else(|| invalid("An output has no value"))?,
            )
        }
        _ => return Err(invalid("An output is an array or a map")),
    };
    let (lovelace, assets) = value(amount)?;
    Ok(DappOutput {
        address: bytes(address)?.to_vec(),
        lovelace,
        assets,
    })
}

fn credential(value: &Value) -> Result<Credential, SendError> {
    match array(value)? {
        [kind, hash_] => match integer(kind)? {
            0 => Ok(Credential::Key(hash(hash_)?)),
            1 => Ok(Credential::Script(hash(hash_)?)),
            _ => Err(invalid("A credential is a key's or a script's")),
        },
        _ => Err(invalid("A credential is a key's or a script's")),
    }
}

fn drep(value: &Value) -> Result<CardanoDrep, SendError> {
    let parts = array(value)?;
    match (parts.first().map(integer).transpose()?, parts.get(1)) {
        (Some(0), Some(key)) => Ok(CardanoDrep::Key(hex::encode(hash::<28>(key)?))),
        (Some(1), Some(script)) => Ok(CardanoDrep::Script(hex::encode(hash::<28>(script)?))),
        (Some(2), None) => Ok(CardanoDrep::AlwaysAbstain),
        (Some(3), None) => Ok(CardanoDrep::AlwaysNoConfidence),
        _ => Err(invalid("A DRep is a key, a script or a predefined DRep")),
    }
}

/// A Conway certificate of a stake credential. Pool, committee and DRep
/// certificates need keys a wallet's account does not hold, and are
/// refused.
fn certificate(value: &Value) -> Result<DappCertificate, SendError> {
    let parts = array(value)?;
    let field = |index: usize| {
        parts
            .get(index)
            .ok_or_else(|| invalid("A certificate is missing a field"))
    };
    let kind = integer(field(0)?)?;
    let arity = match kind {
        0 | 1 => 2,
        2 | 7 | 8 | 9 => 3,
        10..=12 => 4,
        13 => 5,
        _ => {
            return Err(invalid(
                "Spectra does not sign pool, committee or DRep certificates",
            ));
        }
    };
    if parts.len() != arity {
        return Err(invalid("A certificate has the wrong number of fields"));
    }
    let pool = |index| -> Result<StakeChange, SendError> {
        Ok(StakeChange::DelegateStake {
            pool: hash(field(index)?)?,
        })
    };
    let vote = |index| -> Result<StakeChange, SendError> {
        Ok(StakeChange::DelegateVote {
            drep: drep(field(index)?)?,
        })
    };
    let register = |index| -> Result<StakeChange, SendError> {
        Ok(StakeChange::Register {
            deposit: Some(unsigned(field(index)?)?),
        })
    };
    let changes = match kind {
        0 => vec![StakeChange::Register { deposit: None }],
        1 => vec![StakeChange::Deregister { refund: None }],
        2 => vec![pool(2)?],
        7 => vec![register(2)?],
        8 => vec![StakeChange::Deregister {
            refund: Some(unsigned(field(2)?)?),
        }],
        9 => vec![vote(2)?],
        10 => vec![pool(2)?, vote(3)?],
        11 => vec![register(3)?, pool(2)?],
        12 => vec![register(3)?, vote(2)?],
        _ => vec![register(4)?, pool(2)?, vote(3)?],
    };
    Ok(DappCertificate {
        credential: credential(field(1)?)?,
        changes,
        witnessed: kind != 0,
    })
}

/// The CIP-20 message in auxiliary data of any era's form: label 674's
/// `msg`, its lines read together.
fn message(auxiliary: &Value) -> Option<String> {
    let metadata = match auxiliary {
        Value::Map(entries) => entries,
        Value::Array(parts) => parts.first()?.as_map()?,
        Value::Tag(259, inner) => inner
            .as_map()?
            .iter()
            .find(|(key, _)| integer(key).ok() == Some(0))?
            .1
            .as_map()?,
        _ => return None,
    };
    let entry = metadata
        .iter()
        .find(|(label, _)| integer(label).ok() == Some(674))?
        .1
        .as_map()?;
    let lines = entry
        .iter()
        .find(|(key, _)| key.as_text() == Some("msg"))?
        .1
        .as_array()?;
    lines
        .iter()
        .map(|line| line.as_text().map(str::to_owned))
        .collect::<Option<Vec<_>>>()
        .map(|lines| lines.concat())
}

impl DappTransaction {
    /// Read a transaction from its hex CBOR: `[body, witness set, ?valid,
    /// auxiliary data or null]`.
    pub(crate) fn parse(hex_cbor: &str) -> Result<Self, SendError> {
        let raw = hex::decode(hex_cbor.trim()).map_err(|_| invalid("A transaction is hex CBOR"))?;
        let not_one = || invalid("A transaction is an array of its body, witnesses and metadata");
        let count = match raw.first() {
            Some(0x83) => 3,
            Some(0x84) => 4,
            _ => return Err(not_one()),
        };
        let mut spans = Vec::with_capacity(count);
        let mut at = 1;
        for _ in 0..count {
            let end = item_end(&raw, at, 0).ok_or_else(not_one)?;
            spans.push(&raw[at..end]);
            at = end;
        }
        if at != raw.len() {
            return Err(not_one());
        }
        let body_bytes = spans[0];
        let auxiliary_bytes = spans[count - 1];
        let body = decode(body_bytes)?;
        let witnesses = decode(spans[1])?;
        let auxiliary = decode(auxiliary_bytes)?;
        if count == 4 && decode(spans[2])?.as_bool() != Some(true) {
            return Err(invalid("A transaction marked invalid cannot be signed"));
        }

        let mut transaction = Self {
            id: crate::derivation::primitives::blake2b::<32>(&[body_bytes]),
            inputs: vec![],
            collateral: vec![],
            outputs: vec![],
            collateral_return: None,
            total_collateral: None,
            fee: 0,
            certificates: vec![],
            withdrawals: vec![],
            mint: BTreeMap::new(),
            required_signers: vec![],
            network_id: None,
            message: None,
            runs_scripts: false,
        };
        let mut seen = std::collections::BTreeSet::new();
        let mut auxiliary_hash = None;
        let mut fee = None;
        for (key, field) in map(&body)? {
            let key = unsigned(key)?;
            if !seen.insert(key) {
                return Err(invalid("A transaction body names a field twice"));
            }
            match key {
                0 => transaction.inputs = references(field)?,
                1 => {
                    transaction.outputs =
                        array(field)?.iter().map(output).collect::<Result<_, _>>()?
                }
                2 => fee = Some(unsigned(field)?),
                // The validity interval and reference inputs: no value
                // moves and no key signs for them.
                3 | 8 | 18 => {}
                4 => {
                    transaction.certificates = array(field)?
                        .iter()
                        .map(certificate)
                        .collect::<Result<_, _>>()?
                }
                5 => {
                    transaction.withdrawals = map(field)?
                        .iter()
                        .map(|(account, amount)| Ok((bytes(account)?.to_vec(), unsigned(amount)?)))
                        .collect::<Result<_, SendError>>()?
                }
                7 => auxiliary_hash = Some(hash::<32>(field)?),
                9 => {
                    transaction.mint = multiasset(field, integer)?;
                    if transaction.mint.values().any(|quantity| *quantity == 0) {
                        return Err(invalid("A transaction mints none of an asset"));
                    }
                }
                11 => transaction.runs_scripts = true,
                13 => transaction.collateral = references(field)?,
                14 => {
                    transaction.required_signers = array(field)?
                        .iter()
                        .map(hash::<28>)
                        .collect::<Result<_, _>>()?
                }
                15 => transaction.network_id = Some(unsigned(field)?),
                16 => transaction.collateral_return = Some(output(field)?),
                17 => transaction.total_collateral = Some(unsigned(field)?),
                19 | 20 => {
                    return Err(invalid(
                        "Spectra does not sign governance votes or proposals",
                    ));
                }
                _ => return Err(invalid("A transaction field Spectra does not read")),
            }
        }
        transaction.fee = fee.ok_or_else(|| invalid("A transaction body names its fee"))?;
        if transaction.inputs.is_empty() {
            return Err(invalid("A transaction spends at least one input"));
        }
        if witnesses
            .as_map()
            .is_some_and(|entries| entries.iter().any(|(key, _)| integer(key).ok() == Some(5)))
        {
            transaction.runs_scripts = true;
        }
        match (auxiliary.is_null(), auxiliary_hash) {
            (true, None) => {}
            (false, Some(named))
                if named == crate::derivation::primitives::blake2b::<32>(&[auxiliary_bytes]) =>
            {
                transaction.message = message(&auxiliary);
            }
            _ => {
                return Err(invalid(
                    "The transaction's metadata is not the one its body names",
                ));
            }
        }
        Ok(transaction)
    }
}

// ── Weighing it against the wallet

/// An address's header type, as CIP-19 numbers it.
fn address_type(address: &[u8]) -> Option<u8> {
    address.first().map(|header| header >> 4)
}

/// A Shelley address's network: 1 mainnet, 0 a test network. `None` for a
/// Byron address, whose network its attributes name.
fn address_network(address: &[u8]) -> Option<u8> {
    let kind = address_type(address)?;
    (kind <= 7 || kind == 14 || kind == 15).then(|| address[0] & 0x0f)
}

/// The credential an address's payment part, or a reward account, names.
/// `None` for a Byron address.
pub(crate) fn payment_credential(address: &[u8]) -> Option<Credential> {
    let kind = address_type(address)?;
    let hash: [u8; 28] = address.get(1..29)?.try_into().ok()?;
    match kind {
        0 | 2 | 4 | 6 | 14 => Some(Credential::Key(hash)),
        1 | 3 | 5 | 7 | 15 => Some(Credential::Script(hash)),
        _ => None,
    }
}

/// A key the wallet signs with.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DappSigner {
    /// The payment key of one of its addresses, at its path; `None` for
    /// the wallet's own address, which its own key signs for.
    Payment {
        address: Vec<u8>,
        path: Option<CardanoKeyPath>,
    },
    /// Its account's stake key.
    Stake,
}

/// What the wallet holds: each of its addresses, as raw bytes, with its
/// key's path; its stake key's hash; and whether it holds that key's
/// secret, which only a phrase wallet's account does.
pub(crate) struct DappWallet {
    pub addresses: Vec<(Vec<u8>, Option<CardanoKeyPath>)>,
    pub stake_key_hash: Option<[u8; 28]>,
    pub signs_stake: bool,
    pub is_mainnet: bool,
}

impl DappWallet {
    /// Whether `address` is one the wallet lists, where an output comes back
    /// to it. The wallet reads and spends only these, so an output elsewhere
    /// under one of its keys counts as leaving it.
    fn holds(&self, address: &[u8]) -> bool {
        self.addresses.iter().any(|(owned, _)| owned == address)
    }

    /// The signer for a key hash: one of its addresses' payment keys, or its
    /// stake key.
    fn signer_for(&self, key: &[u8; 28]) -> Option<DappSigner> {
        if self.stake_key_hash.as_ref() == Some(key) {
            return self.signs_stake.then_some(DappSigner::Stake);
        }
        self.addresses
            .iter()
            .find(|(address, _)| payment_credential(address) == Some(Credential::Key(*key)))
            .map(|(address, path)| DappSigner::Payment {
                address: address.clone(),
                path: *path,
            })
    }
}

/// What a transaction does to the wallet, and the keys it signs with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DappPlan {
    /// Each key the wallet signs with, in a stable order.
    pub signers: Vec<DappSigner>,
    /// Whether keys other than the wallet's must sign too.
    pub others_sign: bool,
    /// In lovelace, what comes back to the wallet's addresses less what its
    /// keys give up: each input, reward withdrawal and deposit refund the
    /// wallet signs for. Negative when it pays.
    pub ada_change: i128,
    /// The same for each native asset whose amount changes.
    pub asset_changes: BTreeMap<CardanoAssetId, i128>,
    /// The outputs to addresses that are not the wallet's.
    pub outputs: Vec<DappOutput>,
    /// The ADA that the collateral inputs the wallet signs for lose if a
    /// script fails; `None` when it signs for none.
    pub collateral: Option<u64>,
    /// What its certificates do to the wallet's stake key.
    pub stake_changes: Vec<StakeChange>,
    /// The rewards it withdraws from the wallet's reward account.
    pub withdrawal: u64,
}

impl DappTransaction {
    /// What the transaction does to `wallet`, with `resolved` the address
    /// and value of each output it spends or puts up as collateral.
    pub(crate) fn plan(
        &self,
        wallet: &DappWallet,
        resolved: &BTreeMap<OutputReference, DappOutput>,
    ) -> Result<DappPlan, SendError> {
        let network = u8::from(wallet.is_mainnet);
        let other_network = || invalid("The transaction is for another network");
        if self.network_id.is_some_and(|id| id != u64::from(network)) {
            return Err(other_network());
        }
        for address in self
            .outputs
            .iter()
            .chain(&self.collateral_return)
            .map(|output| &output.address)
            .chain(self.withdrawals.iter().map(|(account, _)| account))
        {
            if address_network(address).is_some_and(|id| id != network) {
                return Err(other_network());
            }
        }
        for (account, _) in &self.withdrawals {
            if !matches!(address_type(account), Some(14 | 15)) || account.len() != 29 {
                return Err(invalid("A withdrawal names a reward account"));
            }
        }

        let mut signers = std::collections::BTreeSet::new();
        let mut others_sign = false;
        // Whether the wallet witnesses `credential` with a key of its own.
        // What it signs for is what it gives up, so every debit below is
        // decided by this answer and nothing else.
        let mut signs = |credential: Option<Credential>| match credential {
            Some(Credential::Key(hash)) => match wallet.signer_for(&hash) {
                Some(signer) => {
                    signers.insert(signer);
                    true
                }
                None => {
                    others_sign = true;
                    false
                }
            },
            Some(Credential::Script(_)) => false,
            // A Byron address's bootstrap witness.
            None => {
                others_sign = true;
                false
            }
        };
        let resolve = |reference: &OutputReference| {
            resolved
                .get(reference)
                .ok_or_else(|| invalid("An input of the transaction is not on the chain"))
        };
        let mut ada_change: i128 = 0;
        let mut asset_changes: BTreeMap<CardanoAssetId, i128> = BTreeMap::new();
        for reference in &self.inputs {
            let input = resolve(reference)?;
            if signs(payment_credential(&input.address)) {
                ada_change -= i128::from(input.lovelace);
                for (asset, quantity) in &input.assets {
                    *asset_changes.entry(asset.clone()).or_default() -= i128::from(*quantity);
                }
            }
        }
        let mut collateral: Option<u64> = None;
        let mut collateral_assets: BTreeMap<CardanoAssetId, u64> = BTreeMap::new();
        for reference in &self.collateral {
            let input = resolve(reference)?;
            if signs(payment_credential(&input.address)) {
                collateral = Some(collateral.unwrap_or(0).saturating_add(input.lovelace));
                for (asset, quantity) in &input.assets {
                    let held = collateral_assets.entry(asset.clone()).or_default();
                    *held = held.saturating_add(*quantity);
                }
            }
        }
        let own_return = self
            .collateral_return
            .as_ref()
            .filter(|back| wallet.holds(&back.address));
        if let (Some(at_risk), Some(back)) = (&mut collateral, own_return) {
            *at_risk = at_risk.saturating_sub(back.lovelace);
        }
        // A failed script takes the collateral inputs whole and pays out the
        // collateral return alone. The review states the ADA at risk; tokens
        // on a collateral input of the wallet's that do not come back to it
        // would go with it unseen.
        if collateral_assets.iter().any(|(asset, quantity)| {
            own_return
                .and_then(|back| back.assets.get(asset))
                .copied()
                .unwrap_or(0)
                < *quantity
        }) {
            return Err(invalid(
                "The transaction's collateral would take tokens from this wallet; Spectra does not sign it.",
            ));
        }
        for signer in &self.required_signers {
            signs(Some(Credential::Key(*signer)));
        }
        let mut stake_changes = vec![];
        for certificate in &self.certificates {
            // A deregistration the wallet signs pays the wallet's deposit into
            // the transaction. A registration's deposit is not counted back:
            // it leaves the wallet's addresses.
            if certificate.witnessed && signs(Some(certificate.credential)) {
                for change in &certificate.changes {
                    if let StakeChange::Deregister { refund } = change {
                        // The Shelley certificate leaves the refund to the
                        // deposit the ledger recorded, which the transaction
                        // does not state.
                        let refund = refund.ok_or_else(|| {
                            invalid(
                                "The transaction deregisters a stake key of this wallet's without naming its refund; Spectra does not sign it.",
                            )
                        })?;
                        ada_change -= i128::from(refund);
                    }
                }
            }
            if Some(certificate.credential) == wallet.stake_key_hash.map(Credential::Key) {
                stake_changes.extend(certificate.changes.iter().cloned());
            }
        }
        let mut withdrawal = 0u64;
        for (account, amount) in &self.withdrawals {
            let credential = payment_credential(account);
            // Rewards the wallet's key withdraws are the wallet's ADA.
            if signs(credential) {
                ada_change -= i128::from(*amount);
            }
            if credential == wallet.stake_key_hash.map(Credential::Key) {
                withdrawal = withdrawal
                    .checked_add(*amount)
                    .ok_or_else(|| invalid("A transaction amount is out of range"))?;
            }
        }

        let mut outputs = vec![];
        for output in &self.outputs {
            if wallet.holds(&output.address) {
                ada_change += i128::from(output.lovelace);
                for (asset, quantity) in &output.assets {
                    *asset_changes.entry(asset.clone()).or_default() += i128::from(*quantity);
                }
            } else {
                outputs.push(output.clone());
            }
        }
        asset_changes.retain(|_, change| *change != 0);
        Ok(DappPlan {
            signers: signers.into_iter().collect(),
            others_sign,
            ada_change,
            asset_changes,
            outputs,
            collateral,
            stake_changes,
            withdrawal,
        })
    }
}

/// The witness set of `witnesses`, each a public key and its signature of
/// the transaction's id: `{0: [[vkey, signature], …]}`, what CIP-30's
/// `signTx` returns.
pub(crate) fn witness_set(witnesses: &[([u8; 32], [u8; 64])]) -> Vec<u8> {
    crate::send::cardano::vkey_witness_set(witnesses)
}

#[cfg(test)]
#[path = "tests/cardano_dapp.rs"]
mod tests;
