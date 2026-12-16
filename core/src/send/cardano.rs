//! Cardano send: ADA and native assets from the wallet's addresses, as one
//! transaction model. Coin selection spends any unspent output, assets
//! included; the change returns every asset the inputs carried that the
//! transfer does not send; every output holds the protocol's minimum ADA for
//! its size; the fee is the protocol's linear fee for the signed size, with
//! a witness for each address the inputs come from. A transfer may carry a
//! CIP-20 message. A staking transaction carries the stake key's
//! certificates and reward withdrawal, and the stake key's witness. A
//! minimal CBOR encoder and the extended-key witnesses.

use crate::api::koios::CardanoProtocolParams;
use crate::registry::cardano_asset::CardanoAssetId;
use crate::send::error::SendError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Some quantity of one native asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CardanoAssetAmount {
    /// `policy.name`, as `CardanoAssetId::identifier` writes it.
    pub asset: String,
    pub quantity: u64,
}

/// An unspent output the transaction spends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CardanoInput {
    /// The address holding it, whose payment key witnesses its spend.
    pub address: String,
    /// Where under the wallet's account that key is; `None` for the
    /// wallet's own address, or a script's.
    pub path: Option<crate::derivation::cardano::CardanoKeyPath>,
    pub tx_hash: String,
    pub tx_index: u32,
    pub lovelace: u64,
    pub assets: Vec<CardanoAssetAmount>,
}

/// An output the transaction creates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CardanoOutput {
    /// Bech32.
    pub address: String,
    pub lovelace: u64,
    pub assets: Vec<CardanoAssetAmount>,
}

/// A transfer as reviewed: its inputs, the recipient's output and then the
/// change, if any, its fee and TTL; when it spends a native script's
/// outputs, that script; and its CIP-20 message, if any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PreparedCardanoTransaction {
    pub inputs: Vec<CardanoInput>,
    pub outputs: Vec<CardanoOutput>,
    pub fee: u64,
    pub ttl: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<CardanoScriptSpend>,
    /// The CIP-20 message's lines, metadata label 674's `msg`, as signed;
    /// empty for none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub message: Vec<String>,
    /// What it does with the wallet's stake key, for a staking transaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staking: Option<CardanoStaking>,
}

/// A staking transaction's certificates and reward withdrawal, all of the
/// one stake key the wallet's address names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CardanoStaking {
    /// The stake key's hash, hex: the credential each certificate names
    /// and the reward account withdrawn from.
    pub stake_key_hash: String,
    pub is_mainnet: bool,
    pub certificates: Vec<CardanoCertificate>,
    /// The rewards withdrawn, in lovelace; zero for none.
    pub withdrawal: u64,
}

/// A Conway certificate of the stake key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum CardanoCertificate {
    /// `reg_cert`: registers the key, paying `deposit`.
    Register { deposit: u64 },
    /// `unreg_cert`: deregisters it, refunding `refund`, the deposit its
    /// registration paid.
    Deregister { refund: u64 },
    /// `stake_delegation`: delegates its stake to the pool of this key
    /// hash, hex.
    DelegateStake { pool: String },
    /// `vote_deleg_cert`: delegates its vote.
    DelegateVote { drep: CardanoDrep },
}

/// Where a stake key's vote goes: a DRep's key or script, or one of the two
/// predefined DReps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum CardanoDrep {
    /// Its key hash, hex.
    Key(String),
    /// Its script hash, hex.
    Script(String),
    AlwaysAbstain,
    AlwaysNoConfidence,
}

impl CardanoDrep {
    /// The id Koios and CIP-129 name it by: `drep1…` with a header byte
    /// (0x22 a key, 0x23 a script), or a predefined DRep's name. CIP-105's
    /// 28-byte `drep1…` key ids and `drep_script1…` are read too.
    pub(crate) fn parse(id: &str) -> Result<Self, SendError> {
        match id {
            "drep_always_abstain" => return Ok(Self::AlwaysAbstain),
            "drep_always_no_confidence" => return Ok(Self::AlwaysNoConfidence),
            _ => {}
        }
        let invalid = || SendError::invalid("Not a DRep id");
        let (hrp, data) = bech32::decode(id).map_err(|_| invalid())?;
        match (hrp.as_str(), data.as_slice()) {
            ("drep", [0x22, hash @ ..]) if hash.len() == 28 => Ok(Self::Key(hex::encode(hash))),
            ("drep", [0x23, hash @ ..]) if hash.len() == 28 => Ok(Self::Script(hex::encode(hash))),
            ("drep", hash) if hash.len() == 28 => Ok(Self::Key(hex::encode(hash))),
            ("drep_script", hash) if hash.len() == 28 => Ok(Self::Script(hex::encode(hash))),
            _ => Err(invalid()),
        }
    }

    /// The id Koios reports for it: CIP-129's, or a predefined DRep's name.
    pub(crate) fn id(&self) -> Result<String, SendError> {
        let (header, hash) = match self {
            Self::AlwaysAbstain => return Ok("drep_always_abstain".into()),
            Self::AlwaysNoConfidence => return Ok("drep_always_no_confidence".into()),
            Self::Key(hash) => (0x22, hash),
            Self::Script(hash) => (0x23, hash),
        };
        let hash = hex::decode(hash).map_err(|_| refused("Not a DRep id"))?;
        bech32::encode::<bech32::Bech32>(
            bech32::Hrp::parse("drep").expect("valid hrp"),
            &[[header].as_slice(), &hash].concat(),
        )
        .map_err(|_| refused("Not a DRep id"))
    }
}

/// A stake pool's key hash from its `pool1…` id.
pub(crate) fn pool_key_hash(pool: &str) -> Result<String, SendError> {
    match bech32::decode(pool) {
        Ok((hrp, hash)) if hrp.as_str() == "pool" && hash.len() == 28 => Ok(hex::encode(hash)),
        _ => Err(SendError::invalid("Not a stake pool id")),
    }
}

/// A 28-byte hash from hex, CBOR bytes.
fn hash28(hash: &str) -> Result<Vec<u8>, SendError> {
    match hex::decode(hash) {
        Ok(bytes) if bytes.len() == 28 => Ok(cbor_bytes(&bytes)),
        _ => Err(refused("A Cardano key hash is 28 bytes")),
    }
}

impl CardanoStaking {
    /// The deposits it pays and the refunds it takes, in lovelace.
    fn deposits(&self) -> Result<(u64, u64), SendError> {
        let (mut paid, mut refunded) = (0u64, 0u64);
        for certificate in &self.certificates {
            match certificate {
                CardanoCertificate::Register { deposit } => {
                    paid = paid
                        .checked_add(*deposit)
                        .ok_or_else(|| refused("Deposit overflow"))?
                }
                CardanoCertificate::Deregister { refund } => {
                    refunded = refunded
                        .checked_add(*refund)
                        .ok_or_else(|| refused("Deposit overflow"))?
                }
                _ => {}
            }
        }
        Ok((paid, refunded))
    }

    /// The reward account, `0xe0 | network` and the stake key's hash.
    fn reward_account(&self) -> Result<Vec<u8>, SendError> {
        let hash = hex::decode(&self.stake_key_hash)
            .ok()
            .filter(|hash| hash.len() == 28)
            .ok_or_else(|| refused("A Cardano key hash is 28 bytes"))?;
        Ok([[0xe0 | u8::from(self.is_mainnet)].as_slice(), &hash].concat())
    }

    fn encode_certificates(&self) -> Result<Vec<u8>, SendError> {
        let credential = cbor_array(&[cbor_uint(0), hash28(&self.stake_key_hash)?]);
        let certificates = self
            .certificates
            .iter()
            .map(|certificate| {
                Ok(match certificate {
                    CardanoCertificate::Register { deposit } => {
                        cbor_array(&[cbor_uint(7), credential.clone(), cbor_uint(*deposit)])
                    }
                    CardanoCertificate::Deregister { refund } => {
                        cbor_array(&[cbor_uint(8), credential.clone(), cbor_uint(*refund)])
                    }
                    CardanoCertificate::DelegateStake { pool } => {
                        cbor_array(&[cbor_uint(2), credential.clone(), hash28(pool)?])
                    }
                    CardanoCertificate::DelegateVote { drep } => {
                        let drep = match drep {
                            CardanoDrep::Key(hash) => cbor_array(&[cbor_uint(0), hash28(hash)?]),
                            CardanoDrep::Script(hash) => cbor_array(&[cbor_uint(1), hash28(hash)?]),
                            CardanoDrep::AlwaysAbstain => cbor_array(&[cbor_uint(2)]),
                            CardanoDrep::AlwaysNoConfidence => cbor_array(&[cbor_uint(3)]),
                        };
                        cbor_array(&[cbor_uint(9), credential.clone(), drep])
                    }
                })
            })
            .collect::<Result<Vec<_>, SendError>>()?;
        Ok(cbor_tagged_set(&certificates))
    }
}

/// The metadata label CIP-20 messages are written under.
const MESSAGE_LABEL: u64 = 674;

/// The most bytes of UTF-8 one CIP-20 line holds: the ledger's limit on a
/// metadata string.
pub(crate) const MESSAGE_LINE_BYTES: usize = 64;

/// `text` as CIP-20 lines: each at most 64 bytes, split between
/// characters. None for empty text.
pub(crate) fn message_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for character in text.chars() {
        if line.len() + character.len_utf8() > MESSAGE_LINE_BYTES {
            lines.push(std::mem::take(&mut line));
        }
        line.push(character);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The lines of the longest message a memo's limit admits, for a quote that
/// never falls short: no text within it encodes longer, as each line but the
/// last holds at least 61 bytes.
fn longest_message() -> Vec<String> {
    let limit = crate::registry::Chain::Cardano
        .memo_text_limit()
        .unwrap_or_default();
    vec!["x".repeat(MESSAGE_LINE_BYTES); limit.div_ceil(MESSAGE_LINE_BYTES - 3)]
}

/// What spending a native script's outputs adds: the script, which the
/// witness set carries; how many keys may sign, which the fee is sized for;
/// and the first slot the spend is valid in, where the script names one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CardanoScriptSpend {
    /// The script's CBOR, hex.
    pub script: String,
    pub signers: usize,
    pub validity_start: Option<u64>,
}

/// What a transfer delivers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CardanoTransfer {
    Ada(u64),
    Asset {
        asset: CardanoAssetId,
        quantity: u64,
    },
}

fn refused(message: &'static str) -> SendError {
    SendError::Invalid(message.into())
}

/// Every asset in `amounts`, summed by asset, in a stable order.
fn tally(
    amounts: impl IntoIterator<Item = CardanoAssetAmount>,
) -> Result<BTreeMap<String, u64>, SendError> {
    let mut sums = BTreeMap::new();
    for amount in amounts {
        let sum: &mut u64 = sums.entry(amount.asset).or_default();
        *sum = sum
            .checked_add(amount.quantity)
            .ok_or_else(|| refused("Cardano native token quantity overflow"))?;
    }
    Ok(sums)
}

fn amounts(sums: &BTreeMap<String, u64>) -> Vec<CardanoAssetAmount> {
    sums.iter()
        .filter(|(_, quantity)| **quantity != 0)
        .map(|(asset, quantity)| CardanoAssetAmount {
            asset: asset.clone(),
            quantity: *quantity,
        })
        .collect()
}

/// An output's value: the coin alone, or `[coin, multiasset]` with policies
/// in byte order and each policy's names shortest first, as canonical CBOR
/// and the Cardano Serialization Library order them.
fn encode_value(lovelace: u64, assets: &[CardanoAssetAmount]) -> Result<Vec<u8>, SendError> {
    if assets.is_empty() {
        return Ok(cbor_uint(lovelace));
    }
    let mut policies: BTreeMap<[u8; 28], BTreeMap<(usize, Vec<u8>), u64>> = BTreeMap::new();
    for amount in assets {
        let id = CardanoAssetId::parse(&amount.asset)?;
        let names = policies.entry(id.policy).or_default();
        if names
            .insert((id.name.len(), id.name), amount.quantity)
            .is_some()
        {
            return Err(refused("A Cardano output names an asset twice"));
        }
    }
    let encoded = policies
        .into_iter()
        .map(|(policy, names)| {
            let names = names
                .into_iter()
                .map(|((_, name), quantity)| (cbor_bytes(&name), cbor_uint(quantity)))
                .collect::<Vec<_>>();
            (cbor_bytes(&policy), cbor_map(&names))
        })
        .collect::<Vec<_>>();
    Ok(cbor_array(&[cbor_uint(lovelace), cbor_map(&encoded)]))
}

/// `[address, value]`: the output form without a datum or script.
fn encode_output(output: &CardanoOutput) -> Result<Vec<u8>, SendError> {
    let address = crate::derivation::cardano::decode_cardano_addr_bytes(&output.address)?;
    Ok(cbor_array(&[
        cbor_bytes(&address),
        encode_value(output.lovelace, &output.assets)?,
    ]))
}

/// The ADA an output must hold: 160 bytes of overhead and the output's own
/// size, at the protocol's price per byte, for the output as it stands.
fn required_ada(output: &CardanoOutput, params: &CardanoProtocolParams) -> Result<u64, SendError> {
    let size = encode_output(output)?.len() as u64;
    (160 + size)
        .checked_mul(params.coins_per_utxo_byte)
        .ok_or_else(|| refused("Cardano minimum ADA overflow"))
}

/// The least ADA `address` can receive `assets` with: the requirement of an
/// output holding exactly that much, found as the Cardano Serialization
/// Library's `min_ada_for_output` finds it.
pub(crate) fn minimum_ada(
    address: &str,
    assets: &[CardanoAssetAmount],
    params: &CardanoProtocolParams,
) -> Result<u64, SendError> {
    let mut output = CardanoOutput {
        address: address.to_string(),
        lovelace: 0,
        assets: assets.to_vec(),
    };
    for _ in 0..3 {
        let required = required_ada(&output, params)?;
        if output.lovelace >= required {
            return Ok(required);
        }
        output.lovelace = required;
    }
    output.lovelace = u64::MAX;
    required_ada(&output, params)
}

impl PreparedCardanoTransaction {
    /// Choose inputs from `utxos` for `transfer` to `recipient`, returning
    /// the change to `sender`, under `params`.
    ///
    /// Inputs that hold the sent asset come first, largest first; then
    /// outputs of ADA alone, then outputs holding other assets, each largest
    /// first, until the outputs, their minimum ADA and the fee are covered.
    /// Change too small to stand as an output takes more inputs until it
    /// stands, and joins the fee only where none let it stand for less fee.
    pub(crate) fn plan(
        utxos: &[CardanoInput],
        params: &CardanoProtocolParams,
        sender: &str,
        recipient: &str,
        transfer: &CardanoTransfer,
        ttl: u64,
        script: Option<&CardanoScriptSpend>,
        message: &[String],
    ) -> Result<Self, SendError> {
        let recipient_output = match transfer {
            CardanoTransfer::Ada(lovelace) => {
                let output = CardanoOutput {
                    address: recipient.to_string(),
                    lovelace: *lovelace,
                    assets: Vec::new(),
                };
                let minimum = required_ada(&output, params)?;
                if *lovelace < minimum {
                    return Err(SendError::Invalid(crate::error::LocalizableMessage::new(
                        "A Cardano output holds at least %@ ADA",
                        [crate::amount::decimal::from_units(u128::from(minimum), 6)],
                    )));
                }
                output
            }
            CardanoTransfer::Asset { asset, quantity } => {
                if *quantity == 0 {
                    return Err(refused("Amount must be greater than zero"));
                }
                let assets = vec![CardanoAssetAmount {
                    asset: asset.identifier(),
                    quantity: *quantity,
                }];
                CardanoOutput {
                    address: recipient.to_string(),
                    lovelace: minimum_ada(recipient, &assets, params)?,
                    assets,
                }
            }
        };
        let sent_asset = match transfer {
            CardanoTransfer::Asset { asset, .. } => Some(asset.identifier()),
            CardanoTransfer::Ada(_) => None,
        };
        Self::select(
            utxos,
            params,
            sender,
            Some(&recipient_output),
            sent_asset.as_deref(),
            ttl,
            script,
            message,
            None,
        )
    }

    /// A staking transaction from `utxos`: `staking`'s certificates and
    /// withdrawal, its deposits paid and its refunds and rewards returned to
    /// `sender` as change, under `params`.
    pub(crate) fn plan_staking(
        utxos: &[CardanoInput],
        params: &CardanoProtocolParams,
        sender: &str,
        ttl: u64,
        staking: CardanoStaking,
    ) -> Result<Self, SendError> {
        if staking.certificates.is_empty() && staking.withdrawal == 0 {
            return Err(refused("A staking transaction certifies or withdraws"));
        }
        Self::select(
            utxos,
            params,
            sender,
            None,
            None,
            ttl,
            None,
            &[],
            Some(&staking),
        )
    }

    /// Inputs that hold the sent asset first, largest first; then outputs of
    /// ADA alone, then outputs holding other assets, each largest first,
    /// until the transaction balances. Where the first inputs that balance
    /// can only pay their change into the fee, the next ones in that order
    /// are added until the change stands as an output, and that transaction
    /// is taken if its fee is less than paying the change away costs.
    fn select(
        utxos: &[CardanoInput],
        params: &CardanoProtocolParams,
        sender: &str,
        recipient: Option<&CardanoOutput>,
        sent_asset: Option<&str>,
        ttl: u64,
        script: Option<&CardanoScriptSpend>,
        message: &[String],
        staking: Option<&CardanoStaking>,
    ) -> Result<Self, SendError> {
        let holds = |input: &CardanoInput, asset: &str| {
            input
                .assets
                .iter()
                .filter(|amount| amount.asset == asset)
                .map(|amount| amount.quantity)
                .sum::<u64>()
        };
        let mut candidates: Vec<&CardanoInput> = utxos.iter().collect();
        candidates.sort_by_key(|input| {
            let tier = match sent_asset {
                Some(asset) if holds(input, asset) > 0 => 0,
                _ if input.assets.is_empty() => 1,
                _ => 2,
            };
            let size = match sent_asset {
                Some(asset) if tier == 0 => holds(input, asset),
                _ => input.lovelace,
            };
            (
                tier,
                std::cmp::Reverse(size),
                input.tx_hash.clone(),
                input.tx_index,
            )
        });
        let balance = |selected: &[CardanoInput]| {
            Self::balance(
                selected, recipient, sender, params, ttl, script, message, staking,
            )
        };
        let mut candidates = candidates.into_iter();
        let mut selected: Vec<CardanoInput> = Vec::new();
        let mut last_shortfall = None;
        let paid_away = loop {
            let Some(candidate) = candidates.next() else {
                return Err(match last_shortfall {
                    Some(Shortfall::Asset) | None if sent_asset.is_some() => {
                        SendError::InsufficientFunds("Insufficient token balance".into())
                    }
                    _ => SendError::insufficient_funds(),
                });
            };
            selected.push(candidate.clone());
            match balance(&selected)? {
                Ok(Balanced::Kept(transaction)) => return transaction.within_limits(params),
                Ok(Balanced::PaidAway(transaction)) => break transaction.within_limits(params)?,
                Err(shortfall) => last_shortfall = Some(shortfall),
            }
        };
        // Each further input only adds to the fee and to the size: the first
        // set that lets the change stand pays the least fee of any that do,
        // and where it is past a limit, so is every larger one.
        for candidate in candidates {
            selected.push(candidate.clone());
            if let Ok(Ok(Balanced::Kept(transaction))) = balance(&selected) {
                return Ok(match transaction.within_limits(params) {
                    Ok(transaction) if transaction.fee < paid_away.fee => transaction,
                    _ => paid_away,
                });
            }
        }
        Ok(paid_away)
    }

    /// The transaction these inputs make, or what they lack.
    fn balance(
        inputs: &[CardanoInput],
        recipient: Option<&CardanoOutput>,
        sender: &str,
        params: &CardanoProtocolParams,
        ttl: u64,
        script: Option<&CardanoScriptSpend>,
        message: &[String],
        staking: Option<&CardanoStaking>,
    ) -> Result<Result<Balanced, Shortfall>, SendError> {
        let overflow = || refused("Cardano input value overflow");
        let held = tally(inputs.iter().flat_map(|input| input.assets.clone()))?;
        let mut change_assets = held.clone();
        for amount in recipient.iter().flat_map(|output| &output.assets) {
            let left = change_assets.entry(amount.asset.clone()).or_default();
            match left.checked_sub(amount.quantity) {
                Some(rest) => *left = rest,
                None => return Ok(Err(Shortfall::Asset)),
            }
        }
        let change_assets = amounts(&change_assets);
        let (paid, refunded) = staking
            .map(CardanoStaking::deposits)
            .transpose()?
            .unwrap_or_default();
        let lovelace = inputs
            .iter()
            .try_fold(0u64, |sum, input| sum.checked_add(input.lovelace))
            .and_then(|sum| sum.checked_add(refunded))
            .and_then(|sum| sum.checked_add(staking.map_or(0, |staking| staking.withdrawal)))
            .ok_or_else(overflow)?;
        let spent = recipient
            .map_or(0, |output| output.lovelace)
            .checked_add(paid)
            .ok_or_else(overflow)?;
        let Some(available) = lovelace.checked_sub(spent) else {
            return Ok(Err(Shortfall::Ada));
        };
        let transaction = |outputs: Vec<CardanoOutput>, fee: u64| Self {
            inputs: inputs.to_vec(),
            outputs,
            fee,
            ttl,
            script: script.cloned(),
            message: message.to_vec(),
            staking: staking.cloned(),
        };
        let mut fee = 0u64;
        for _ in 0..16 {
            let Some(change) = available.checked_sub(fee) else {
                return Ok(Err(Shortfall::Ada));
            };
            let change_output = CardanoOutput {
                address: sender.to_string(),
                lovelace: change,
                assets: change_assets.clone(),
            };
            let stands = change > 0 && change >= required_ada(&change_output, params)?;
            let transaction = match recipient {
                // Too little to stand as an output: it joins the fee.
                Some(recipient) if change_assets.is_empty() && !stands => {
                    transaction(vec![recipient.clone()], available)
                }
                _ if stands => transaction(
                    recipient
                        .into_iter()
                        .cloned()
                        .chain([change_output])
                        .collect(),
                    fee,
                ),
                // The change holds assets but not the ADA to carry them, or
                // a staking transaction's change cannot stand.
                _ => return Ok(Err(Shortfall::Ada)),
            };
            let required = transaction.minimum_fee(params)?;
            if transaction.fee >= required {
                return Ok(Ok(if stands {
                    Balanced::Kept(transaction)
                } else {
                    Balanced::PaidAway(transaction)
                }));
            }
            if !stands {
                return Ok(Err(Shortfall::Ada));
            }
            fee = required;
        }
        Err(refused("Cardano fee did not settle"))
    }

    /// The addresses the inputs come from, each once, in input order.
    pub(crate) fn input_addresses(&self) -> Vec<&str> {
        let mut addresses: Vec<&str> = Vec::new();
        for input in &self.inputs {
            if !addresses.contains(&input.address.as_str()) {
                addresses.push(&input.address);
            }
        }
        addresses
    }

    /// Stand-in witnesses for sizing: one for each address the inputs come
    /// from, or every key a script spend may carry, and the stake key's for
    /// a staking transaction.
    fn sizing_witnesses(&self) -> Vec<([u8; 32], [u8; 64])> {
        let count = match &self.script {
            Some(spend) => spend.signers.max(1),
            None => self.input_addresses().len().max(1),
        } + usize::from(self.staking.is_some());
        vec![([0; 32], [0; 64]); count]
    }

    /// The protocol's fee for this transaction signed by every key it may
    /// carry.
    pub(crate) fn minimum_fee(&self, params: &CardanoProtocolParams) -> Result<u64, SendError> {
        let size = self.encode_signed(&self.sizing_witnesses())?.len() as u64;
        params
            .fee_per_byte
            .checked_mul(size)
            .and_then(|fee| fee.checked_add(params.fee_fixed))
            .ok_or_else(|| refused("Cardano fee overflow"))
    }

    /// Refuse what the ledger would: an output short of its minimum ADA or
    /// whose value is too large, a transaction past the size limit, or
    /// value and assets that do not balance.
    pub(crate) fn within_limits(self, params: &CardanoProtocolParams) -> Result<Self, SendError> {
        for output in &self.outputs {
            if output.lovelace < required_ada(output, params)? {
                return Err(refused("A Cardano output holds less than its minimum ADA"));
            }
            if encode_value(output.lovelace, &output.assets)?.len() as u64 > params.max_value_size {
                return Err(refused(
                    "A Cardano output would hold more assets than one output can",
                ));
            }
        }
        if self.encode_signed(&self.sizing_witnesses())?.len() as u64 > params.max_tx_size {
            return Err(refused(
                "The Cardano transaction would be too large; send from fewer outputs",
            ));
        }
        if self.fee < self.minimum_fee(params)? {
            return Err(refused("The Cardano fee is below the protocol's minimum"));
        }
        self.conserves()?;
        Ok(self)
    }

    /// Inputs, the rewards withdrawn and the deposits refunded equal
    /// outputs, the fee and the deposits paid, in ADA; inputs equal outputs
    /// in every asset.
    pub(crate) fn conserves(&self) -> Result<(), SendError> {
        let (paid, refunded) = self
            .staking
            .as_ref()
            .map(CardanoStaking::deposits)
            .transpose()?
            .unwrap_or_default();
        let withdrawn = self
            .staking
            .as_ref()
            .map_or(0, |staking| staking.withdrawal);
        let lovelace_in = self
            .inputs
            .iter()
            .try_fold(0u64, |sum, input| sum.checked_add(input.lovelace))
            .and_then(|sum| sum.checked_add(refunded))
            .and_then(|sum| sum.checked_add(withdrawn));
        let lovelace_out = self
            .outputs
            .iter()
            .try_fold(self.fee, |sum, output| sum.checked_add(output.lovelace))
            .and_then(|sum| sum.checked_add(paid));
        let assets_in = tally(self.inputs.iter().flat_map(|input| input.assets.clone()))?;
        let assets_out = tally(self.outputs.iter().flat_map(|output| output.assets.clone()))?;
        if lovelace_in.is_none()
            || lovelace_in != lovelace_out
            || amounts(&assets_in) != amounts(&assets_out)
        {
            return Err(refused(
                "The Cardano transaction does not return every input's value",
            ));
        }
        Ok(())
    }

    fn encode_body(&self) -> Result<Vec<u8>, SendError> {
        let inputs = self
            .inputs
            .iter()
            .map(|input| {
                let hash = hex::decode(&input.tx_hash)
                    .map_err(|e| SendError::Invalid(format!("input txid: {e}").into()))?;
                if hash.len() != 32 {
                    return Err(SendError::Invalid(
                        "input txid must contain exactly 32 bytes".into(),
                    ));
                }
                Ok(cbor_array(&[
                    cbor_bytes(&hash),
                    cbor_uint(u64::from(input.tx_index)),
                ]))
            })
            .collect::<Result<Vec<_>, SendError>>()?;
        let outputs = self
            .outputs
            .iter()
            .map(encode_output)
            .collect::<Result<Vec<_>, SendError>>()?;
        // {0: inputs, 1: outputs, 2: fee, 3: ttl, 4: certificates,
        // 5: withdrawals, 7: auxiliary data hash, 8: validity start}
        let mut entries = vec![
            (cbor_uint(0), cbor_tagged_set(&inputs)),
            (cbor_uint(1), cbor_array(&outputs)),
            (cbor_uint(2), cbor_uint(self.fee)),
            (cbor_uint(3), cbor_uint(self.ttl)),
        ];
        if let Some(staking) = &self.staking {
            if !staking.certificates.is_empty() {
                entries.push((cbor_uint(4), staking.encode_certificates()?));
            }
            if staking.withdrawal > 0 {
                entries.push((
                    cbor_uint(5),
                    cbor_map(&[(
                        cbor_bytes(&staking.reward_account()?),
                        cbor_uint(staking.withdrawal),
                    )]),
                ));
            }
        }
        if let Some(auxiliary) = self.auxiliary_data() {
            entries.push((
                cbor_uint(7),
                cbor_bytes(&crate::derivation::primitives::blake2b::<32>(&[&auxiliary])),
            ));
        }
        if let Some(start) = self.script.as_ref().and_then(|spend| spend.validity_start) {
            entries.push((cbor_uint(8), cbor_uint(start)));
        }
        Ok(cbor_map(&entries))
    }

    /// The CIP-20 message as auxiliary data, `{674: {"msg": [line, …]}}`;
    /// `None` without one.
    pub(crate) fn auxiliary_data(&self) -> Option<Vec<u8>> {
        (!self.message.is_empty()).then(|| {
            let lines: Vec<Vec<u8>> = self.message.iter().map(|line| cbor_text(line)).collect();
            cbor_map(&[(
                cbor_uint(MESSAGE_LABEL),
                cbor_map(&[(cbor_text("msg"), cbor_array(&lines))]),
            )])
        })
    }

    /// The message as its lines read together.
    pub(crate) fn memo(&self) -> Option<String> {
        (!self.message.is_empty()).then(|| self.message.concat())
    }

    /// The body, CBOR: what each witness signs the hash of.
    #[cfg(test)]
    pub(crate) fn body(&self) -> Result<Vec<u8>, SendError> {
        self.encode_body()
    }

    /// `{0: [[vkey, signature], …]}`, and a script spend's `1: [script]`.
    pub(crate) fn witness_set(
        &self,
        witnesses: &[([u8; 32], [u8; 64])],
    ) -> Result<Vec<u8>, SendError> {
        let mut entries = vec![(cbor_uint(0), vkey_witnesses(witnesses))];
        if let Some(spend) = &self.script {
            let script =
                hex::decode(&spend.script).map_err(|_| refused("A Cardano script is hex CBOR"))?;
            entries.push((cbor_uint(1), cbor_tagged_set(&[script])));
        }
        Ok(cbor_map(&entries))
    }

    /// `[body, witness set, true, auxiliary data or null]`.
    pub(crate) fn encode_signed(
        &self,
        witnesses: &[([u8; 32], [u8; 64])],
    ) -> Result<Vec<u8>, SendError> {
        Ok(cbor_array(&[
            self.encode_body()?,
            self.witness_set(witnesses)?,
            cbor_bool(true),
            self.auxiliary_data().unwrap_or_else(cbor_null),
        ]))
    }

    /// The transaction's id: the hash of its body.
    pub(crate) fn transaction_hash(&self) -> Result<[u8; 32], SendError> {
        Ok(crate::derivation::primitives::blake2b::<32>(&[
            &self.encode_body()?
        ]))
    }

    /// The signed transaction, as CBOR hex: `keys` holds one signing key
    /// and its public key for each address the inputs come from, each that
    /// address's payment key, and then a staking transaction's stake key.
    pub(crate) fn sign(&self, keys: &[(&[u8; 64], [u8; 32])]) -> Result<String, SendError> {
        self.conserves()?;
        let mut hashes = self
            .input_addresses()
            .into_iter()
            .map(payment_key_hash)
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(staking) = &self.staking {
            hashes.push(
                hex::decode(&staking.stake_key_hash)
                    .ok()
                    .and_then(|hash| hash.try_into().ok())
                    .ok_or_else(|| refused("A Cardano key hash is 28 bytes"))?,
            );
        }
        if keys.len() != hashes.len() {
            return Err(refused(
                "A Cardano spend signs once for each address it spends from and its stake key",
            ));
        }
        let hash = self.transaction_hash()?;
        let mut witnesses = Vec::with_capacity(keys.len());
        for (key_hash, (signing_key, verification_key)) in hashes.into_iter().zip(keys) {
            if key_hash != crate::derivation::cardano::verification_key_hash(verification_key) {
                return Err(refused("A Cardano key is not its address's payment key"));
            }
            let signature =
                crate::derivation::ed25519_extended::sign(signing_key, verification_key, &hash)?;
            witnesses.push((*verification_key, signature));
        }
        Ok(hex::encode(self.encode_signed(&witnesses)?))
    }

    /// What a native-asset transfer carries beyond the asset: the minimum
    /// ADA its output holds, which the recipient keeps.
    pub(crate) fn terms(&self, decimals: u32) -> Option<crate::send::stages::AssetTransferTerms> {
        let recipient = self.outputs.first()?;
        let sent = recipient.assets.first()?;
        let amount = crate::amount::decimal::from_units(u128::from(sent.quantity), decimals);
        Some(crate::send::stages::AssetTransferTerms {
            debited: amount.clone(),
            received: amount,
            fee: "0".into(),
            hook_program: None,
            carried_native: Some(crate::amount::decimal::from_units(
                u128::from(recipient.lovelace),
                6,
            )),
            recipient_registration: None,
        })
    }
}

/// The fee and the most ADA a send from `utxos` can deliver: everything but
/// the fee and, where the outputs hold native assets, the minimum ADA their
/// change keeps. The fee is priced for a base-address recipient, the longest
/// a Shelley recipient is, and the longest message a memo holds, so the build
/// never needs more.
pub(crate) fn ada_preview(
    utxos: &[CardanoInput],
    params: &CardanoProtocolParams,
    sender: &str,
) -> Result<(u64, u64), SendError> {
    let total = utxos
        .iter()
        .try_fold(0u64, |sum, input| sum.checked_add(input.lovelace))
        .ok_or_else(|| refused("Cardano input value overflow"))?;
    let held = amounts(&tally(utxos.iter().flat_map(|input| input.assets.clone()))?);
    let recipient = longest_recipient(sender)?;
    let keep = if held.is_empty() {
        0
    } else {
        minimum_ada(sender, &held, params)?
    };
    let mut fee = 0u64;
    for _ in 0..16 {
        let max = total.saturating_sub(keep).saturating_sub(fee);
        let mut outputs = vec![CardanoOutput {
            address: recipient.clone(),
            lovelace: max,
            assets: Vec::new(),
        }];
        if !held.is_empty() {
            outputs.push(CardanoOutput {
                address: sender.to_string(),
                lovelace: keep,
                assets: held.clone(),
            });
        }
        let required = PreparedCardanoTransaction {
            inputs: utxos.to_vec(),
            outputs,
            fee,
            ttl: u64::from(u32::MAX),
            script: None,
            message: longest_message(),
            staking: None,
        }
        .minimum_fee(params)?;
        if required <= fee {
            return Ok((fee, max));
        }
        fee = required;
    }
    Err(refused("Cardano fee did not settle"))
}

/// The payment key hash a Shelley key address names (CIP-19 types 0, 2, 4
/// and 6); refused for a script's or any other address.
fn payment_key_hash(address: &str) -> Result<[u8; 28], SendError> {
    let data = crate::derivation::cardano::decode_cardano_addr_bytes(address)?;
    match data.first().map(|header| header >> 4) {
        Some(0 | 2 | 4 | 6) if data.len() >= 29 => {
            Ok(data[1..29].try_into().expect("checked length"))
        }
        _ => Err(refused("A Cardano input address has no payment key")),
    }
}

/// A base address on `sender`'s network: the longest a Shelley recipient's
/// is, so a quote for it never falls short.
fn longest_recipient(sender: &str) -> Result<String, SendError> {
    let hrp = if sender.starts_with("addr_test") {
        "addr_test"
    } else {
        "addr"
    };
    bech32::encode::<bech32::Bech32>(
        bech32::Hrp::parse(hrp).expect("valid hrp"),
        &[[0x01].as_slice(), &[0xff; 56]].concat(),
    )
    .map_err(|_| refused("Cardano address encoding"))
}

/// The most ADA a send of `asset` carries to its recipient: the minimum for
/// the largest quantity at the longest address.
pub(crate) fn token_send_ada(
    sender: &str,
    asset: &str,
    params: &CardanoProtocolParams,
) -> Result<u64, SendError> {
    minimum_ada(
        &longest_recipient(sender)?,
        &[CardanoAssetAmount {
            asset: asset.to_string(),
            quantity: u64::MAX,
        }],
        params,
    )
}

/// What a selection of inputs lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shortfall {
    Asset,
    Ada,
}

/// The transaction a selection of inputs makes.
enum Balanced {
    /// Its change, if any, stands as an output.
    Kept(PreparedCardanoTransaction),
    /// Its change, too small to stand as an output, is in the fee.
    PaidAway(PreparedCardanoTransaction),
}

/// The set of vkey witnesses, `[[vkey, signature], …]` under tag 258.
fn vkey_witnesses(witnesses: &[([u8; 32], [u8; 64])]) -> Vec<u8> {
    let vkeys: Vec<Vec<u8>> = witnesses
        .iter()
        .map(|(vkey, signature)| cbor_array(&[cbor_bytes(vkey), cbor_bytes(signature)]))
        .collect();
    cbor_tagged_set(&vkeys)
}

/// A witness set of vkey witnesses alone, `{0: [[vkey, signature], …]}`.
pub(crate) fn vkey_witness_set(witnesses: &[([u8; 32], [u8; 64])]) -> Vec<u8> {
    cbor_map(&[(cbor_uint(0), vkey_witnesses(witnesses))])
}

/// An unspent output as CIP-30 hands it to a dApp, `[[txid, index],
/// [address, value]]`.
pub(crate) fn encode_unspent_output(input: &CardanoInput) -> Result<Vec<u8>, SendError> {
    let hash = hex::decode(&input.tx_hash)
        .ok()
        .filter(|hash| hash.len() == 32)
        .ok_or_else(|| SendError::Invalid("input txid must contain exactly 32 bytes".into()))?;
    Ok(cbor_array(&[
        cbor_array(&[cbor_bytes(&hash), cbor_uint(u64::from(input.tx_index))]),
        encode_output(&CardanoOutput {
            address: input.address.clone(),
            lovelace: input.lovelace,
            assets: input.assets.clone(),
        })?,
    ]))
}

/// What `inputs` hold together, as a value: CIP-30's balance.
pub(crate) fn encode_balance(inputs: &[CardanoInput]) -> Result<Vec<u8>, SendError> {
    let lovelace = inputs
        .iter()
        .try_fold(0u64, |sum, input| sum.checked_add(input.lovelace))
        .ok_or_else(|| SendError::Invalid("Cardano balance overflow".into()))?;
    encode_value(
        lovelace,
        &amounts(&tally(
            inputs.iter().flat_map(|input| input.assets.clone()),
        )?),
    )
}

// ── Minimal CBOR encoder

fn cbor_uint(n: u64) -> Vec<u8> {
    if n <= 23 {
        vec![n as u8]
    } else if n <= 0xff {
        vec![0x18, n as u8]
    } else if n <= 0xffff {
        let mut v = vec![0x19];
        v.extend_from_slice(&(n as u16).to_be_bytes());
        v
    } else if n <= 0xffff_ffff {
        let mut v = vec![0x1a];
        v.extend_from_slice(&(n as u32).to_be_bytes());
        v
    } else {
        let mut v = vec![0x1b];
        v.extend_from_slice(&n.to_be_bytes());
        v
    }
}

fn cbor_bytes(data: &[u8]) -> Vec<u8> {
    let mut out = cbor_len_prefix(2, data.len());
    out.extend_from_slice(data);
    out
}

fn cbor_text(text: &str) -> Vec<u8> {
    let mut out = cbor_len_prefix(3, text.len());
    out.extend_from_slice(text.as_bytes());
    out
}

fn cbor_array(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = cbor_len_prefix(4, items.len());
    for item in items {
        out.extend_from_slice(item);
    }
    out
}

fn cbor_tagged_set(items: &[Vec<u8>]) -> Vec<u8> {
    // Tag 258 = finite set
    let mut out = vec![0xd9, 0x01, 0x02];
    out.extend_from_slice(&cbor_array(items));
    out
}

fn cbor_map(entries: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut out = cbor_len_prefix(5, entries.len());
    for (k, v) in entries {
        out.extend_from_slice(k);
        out.extend_from_slice(v);
    }
    out
}

fn cbor_bool(b: bool) -> Vec<u8> {
    vec![if b { 0xf5 } else { 0xf4 }]
}

fn cbor_null() -> Vec<u8> {
    vec![0xf6]
}

fn cbor_len_prefix(major: u8, len: usize) -> Vec<u8> {
    let major = major << 5;
    if len <= 23 {
        vec![major | len as u8]
    } else if len <= 0xff {
        vec![major | 24, len as u8]
    } else if len <= 0xffff {
        let mut v = vec![major | 25];
        v.extend_from_slice(&(len as u16).to_be_bytes());
        v
    } else {
        let mut v = vec![major | 26];
        v.extend_from_slice(&(len as u32).to_be_bytes());
        v
    }
}

#[cfg(test)]
#[path = "tests/cardano.rs"]
mod tests;
