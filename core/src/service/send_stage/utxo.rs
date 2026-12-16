//! Account UTXO sends on every network without a protocol stage of its own
//! (all but Litecoin's and Peercoin's): the outputs at every address the
//! wallet's account is known to hold, the largest spent first until they pay
//! the amount and the fee, change back to the wallet's own address, and each
//! input signed with its own address's key.
use super::*;
use crate::api::utxo::{Txid, UtxoInput};
use crate::send::account_utxo::{AccountProtocol, PreparedAccountTransfer};
use crate::send::payload::PreparedSubmission;
use crate::send::stages::{PreparedPayload, StoredSend, UtxoPreparedInput, UtxoSendSource};
use std::collections::{BTreeMap, BTreeSet};
use zeroize::Zeroizing;

/// One confirmed output at a wallet address, as its indexer reports it.
pub(super) struct AddressOutput {
    pub(super) txid: Txid,
    pub(super) vout: u32,
    pub(super) value: u64,
}

impl AddressOutput {
    /// An indexer's output, its txid refused unless it is one.
    fn read(txid: &str, vout: u32, value: u64) -> Result<Self, SpectraBridgeError> {
        Ok(Self {
            txid: txid
                .parse()
                .map_err(|_| SpectraBridgeError::invalid("The indexer reported an invalid txid"))?,
            vout,
            value,
        })
    }
}

/// The indexer an account UTXO network's outputs are read from.
pub(super) enum OutputReader {
    Utxo(crate::api::utxo::UtxoClient),
    Insight(InsightClient),
    Kaspa(KaspaClient),
}

impl OutputReader {
    pub(super) async fn new(
        service: &WalletService,
        chain: Chain,
    ) -> Result<Self, SpectraBridgeError> {
        let endpoints = || service.endpoints_for(chain, &[EndpointCapability::Utxo]);
        Ok(match chain.mainnet_counterpart() {
            Chain::Decred => Self::Insight(InsightClient::new(endpoints().await?)),
            Chain::Kaspa => Self::Kaspa(KaspaClient::new(endpoints().await?)),
            _ => Self::Utxo(
                service
                    .utxo_client(chain, &[EndpointCapability::Utxo])
                    .await?,
            ),
        })
    }

    /// The confirmed outputs paying `source` on `chain`. An unconfirmed
    /// output is not spent; nor is a coinbase or coinstake output short of
    /// its maturity, nor a Kaspa coinbase output, whose maturity the indexer
    /// does not say. Where a spend's signature would not commit to an
    /// output's amount, or staking rewards mature
    /// ([`Chain::reads_outputs_from_transactions`]), each output is read from
    /// its hash-verified transaction: an amount the indexer misstates is
    /// refused, and an output whose transaction pays another script than the
    /// address's (a reward paying its key) is passed over. A Kaspa output
    /// the indexer reports with another script is refused rather than signed
    /// for.
    pub(super) async fn confirmed(
        &self,
        chain: Chain,
        source: &UtxoSendSource,
    ) -> Result<Vec<AddressOutput>, SpectraBridgeError> {
        let verified = |outputs: Vec<crate::api::utxo::VerifiedOutput>| {
            outputs
                .into_iter()
                .filter(|output| {
                    output.confirmed
                        && output.mature
                        && output.input.script_pubkey == source.script_pubkey
                })
                .map(|output| AddressOutput {
                    txid: output.input.txid,
                    vout: output.input.vout,
                    value: output.input.value,
                })
                .collect()
        };
        Ok(match self {
            Self::Utxo(client) if chain.reads_outputs_from_transactions(&source.script_pubkey) => {
                verified(client.fetch_verified_outputs(&source.address).await?)
            }
            Self::Utxo(client) => client
                .fetch_utxos(&source.address)
                .await?
                .into_iter()
                .filter(|utxo| utxo.status.confirmed)
                .map(|utxo| AddressOutput::read(&utxo.txid, utxo.vout, utxo.value))
                .collect::<Result<_, _>>()?,
            Self::Insight(client) => {
                verified(client.fetch_verified_outputs(&source.address).await?)
            }
            Self::Kaspa(client) => {
                let mut outputs = Vec::new();
                for utxo in client.fetch_utxos(&source.address).await? {
                    if utxo.script_version != 0
                        || hex::decode(&utxo.script_pubkey_hex).ok().as_deref()
                            != Some(source.script_pubkey.as_slice())
                    {
                        return Err(SpectraBridgeError::invalid(
                            "Kaspa output does not pay its address's script",
                        ));
                    }
                    if !utxo.is_coinbase {
                        outputs.push(AddressOutput::read(
                            &utxo.txid,
                            utxo.vout,
                            utxo.value_sompi,
                        )?);
                    }
                }
                outputs
            }
        })
    }
}

/// How an account transfer's fee follows from its inputs and outputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::service) enum FeePolicy {
    /// The Bitcoin-format networks: the signed virtual size at a sat/vB rate
    /// (an exact decimal), rounded up once.
    Rate(String),
    /// The network's static fee per started kilobyte of the signed size:
    /// the legacy-format networks.
    PerKilobyte(u64),
    /// ZIP-317's conventional fee: 5,000 zatoshis for each logical action,
    /// at least two.
    Zip317,
    /// Decred: dcrd's default relay fee, 10 atoms per byte, and at least the
    /// network's static fee.
    Decred(u64),
    /// Kaspa: at least the transaction's mass in sompi, the minimum relay
    /// fee, and at least the network's static fee.
    Kaspa(u64),
    /// A Bitcoin child that pays for its unconfirmed parent: the rate (an
    /// exact sat/vB decimal) over the two together, less what the parent
    /// pays, and never below the network's floor over the child's own size.
    Package {
        rate: String,
        parent_vsize: u64,
        parent_fee: u64,
        floor: u64,
    },
}

/// The highest rate a spend pays, in the network's smallest unit per virtual
/// byte: the 0.10 BTC per 1,000 vB above which Bitcoin Core refuses to send
/// a transaction (`-maxfeerate`). An indexer's estimate is one server's
/// answer, and a mistyped rate is a number like any other; neither is
/// signed above it.
pub(in crate::service) const MAX_FEE_RATE: u64 = 10_000;

/// A spend's shape for sizing: its inputs' scripts and its outputs' script
/// lengths.
struct Shape<'a> {
    inputs: Vec<&'a [u8]>,
    outputs: Vec<usize>,
}

impl FeePolicy {
    /// An upper bound of the signed transaction's size in bytes, or virtual
    /// bytes where witnesses are discounted.
    fn size(&self, shape: &Shape<'_>) -> Result<u64, SpectraBridgeError> {
        let count = |n: usize| u64::try_from(n).map_err(SpectraBridgeError::invalid);
        let (overhead, per_input, per_output) = match self {
            Self::Rate(_) | Self::Package { .. } => {
                return Ok(crate::send::bitcoin::estimate_vsize(
                    shape.inputs.iter().copied(),
                    shape.outputs.iter().copied(),
                )?);
            }
            // Version, counts and locktime; outpoint, a 107-byte P2PKH
            // signature script and sequence; value and a 25-byte script.
            Self::PerKilobyte(_) => (10, 148, 34),
            Self::Zip317 => (40, 150, 34),
            // Prefix and witness halves of each input; a script version on
            // each output.
            Self::Decred(_) => (16, 166, 36),
            // rusty-kaspa's `transaction_estimated_serialized_size`, which
            // its mass is counted over and which is not the wire encoding:
            // version (2), both counts, lock time, gas and the payload's
            // length (8 each), subnetwork (20) and payload hash (32); an
            // outpoint (36), a script length (8), a 66-byte Schnorr
            // signature script and a sequence (8); a value (8), a script
            // version (2), a script length (8) and a 34-byte script.
            Self::Kaspa(_) => (94, 118, 52),
        };
        count(shape.inputs.len())?
            .checked_mul(per_input)
            .and_then(|size| {
                size.checked_add(count(shape.outputs.len()).ok()?.checked_mul(per_output)?)
            })
            .and_then(|size| size.checked_add(overhead))
            .ok_or_else(|| SpectraBridgeError::invalid("transaction size overflow"))
    }

    fn fee(&self, shape: &Shape<'_>) -> Result<u64, SpectraBridgeError> {
        let size = self.size(shape)?;
        let overflow = || SpectraBridgeError::invalid("fee overflow");
        Ok(match self {
            Self::Rate(rate) => super::litecoin::fee_for_vsize(rate, size)?,
            Self::Package {
                rate,
                parent_vsize,
                parent_fee,
                floor,
            } => super::litecoin::fee_for_vsize(
                rate,
                size.checked_add(*parent_vsize).ok_or_else(overflow)?,
            )?
            .saturating_sub(*parent_fee)
            .max(size.checked_mul(*floor).ok_or_else(overflow)?),
            Self::PerKilobyte(per_kilobyte) => size
                .div_ceil(1_000)
                .checked_mul(*per_kilobyte)
                .ok_or_else(overflow)?,
            Self::Zip317 => {
                let actions = shape.inputs.len().max(shape.outputs.len()).max(2);
                u64::try_from(actions)
                    .ok()
                    .and_then(|actions| actions.checked_mul(5_000))
                    .ok_or_else(overflow)?
            }
            Self::Decred(floor) => size.checked_mul(10).ok_or_else(overflow)?.max(*floor),
            Self::Kaspa(floor) => {
                // rusty-kaspa's compute mass: a gram per byte, ten per byte of
                // each output's script and its version, and a thousand per
                // signature operation.
                let scripts = shape
                    .outputs
                    .iter()
                    .try_fold(0u64, |sum, len| {
                        sum.checked_add(u64::try_from(*len).ok()? + 2)
                    })
                    .ok_or_else(overflow)?;
                let sig_ops = u64::try_from(shape.inputs.len()).map_err(|_| overflow())?;
                size.checked_add(scripts.checked_mul(10).ok_or_else(overflow)?)
                    .and_then(|mass| mass.checked_add(sig_ops.checked_mul(1_000)?))
                    .ok_or_else(overflow)?
                    .max(*floor)
            }
        })
    }

    /// Whether nodes relay a spend of `inputs` paying `outputs`: on Kaspa,
    /// one whose KIP-9 storage mass is within the standard limit.
    fn admits(&self, inputs: &[u64], outputs: &[u64]) -> bool {
        match self {
            Self::Kaspa(_) => crate::send::kaspa::storage_mass(inputs, outputs)
                .is_some_and(|mass| mass <= crate::send::kaspa::MAXIMUM_STANDARD_MASS),
            _ => true,
        }
    }
}

/// The smallest output the network relays: a recipient amount below it is
/// refused, and change below it joins the fee rather than standing as an
/// output.
pub(in crate::service) fn change_dust(chain: Chain) -> Result<u64, SpectraBridgeError> {
    Ok(chain.relay_dust_threshold()?)
}

/// The `OP_RETURN` output's script a send's `memo` adds on `chain`, as the
/// build writes it: none without a memo or where payments carry none, and
/// the longest the network takes for a memo the build would refuse.
fn memo_output(
    chain: Chain,
    memo: Option<&crate::send::payment_memo::PaymentMemo>,
) -> Option<Vec<u8>> {
    let memo = memo?;
    crate::send::bitcoin::op_return_script(chain, memo)
        .ok()
        .or_else(|| {
            let longest = crate::send::payment_memo::PaymentMemo {
                kind: crate::registry::PaymentMemoKind::MemoText,
                value: "m".repeat(chain.memo_text_limit()?),
            };
            crate::send::bitcoin::op_return_script(chain, &longest).ok()
        })
}

/// The selected inputs, the fee and the change of a spend of `amount`.
pub(in crate::service) struct Selection {
    pub(in crate::service) inputs: Vec<UtxoPreparedInput>,
    pub(in crate::service) fee: u64,
    pub(in crate::service) change: u64,
}

/// Spend every `forced` input (the coins the user chose, a replaced
/// transaction's inputs), then the largest candidates until they pay
/// `payments` (each output's script and value, in order) and the fee their
/// spend takes with a change output. Change too small to stand joins the
/// fee; a spend that pays nobody needs change that stands. `fixed_fee` is a
/// reviewed fee the spend must pay instead, which must not be below the
/// policy's. Either is refused above [`MAX_FEE_RATE`] over the size it is
/// priced at, a change output's included.
pub(in crate::service) fn select(
    forced: Vec<UtxoPreparedInput>,
    mut candidates: Vec<UtxoPreparedInput>,
    payments: &[(Vec<u8>, u64)],
    policy: &FeePolicy,
    change_script: &[u8],
    dust: u64,
    fixed_fee: Option<u64>,
) -> Result<Selection, SpectraBridgeError> {
    let amount = payments
        .iter()
        .try_fold(0u64, |sum, (_, value)| sum.checked_add(*value))
        .ok_or_else(|| SpectraBridgeError::invalid("payment total overflow"))?;
    candidates.sort_by(|a, b| {
        b.utxo
            .value
            .cmp(&a.utxo.value)
            .then_with(|| (a.utxo.txid, a.utxo.vout).cmp(&(b.utxo.txid, b.utxo.vout)))
    });
    let required = forced.len();
    let mut candidates: Vec<_> = forced.into_iter().chain(candidates).collect();
    let mut total = 0u64;
    let mut over_mass = false;
    for count in 1..=candidates.len() {
        total = total
            .checked_add(candidates[count - 1].utxo.value)
            .ok_or_else(|| SpectraBridgeError::invalid("input total overflow"))?;
        if count < required {
            continue;
        }
        let shape = Shape {
            inputs: candidates[..count]
                .iter()
                .map(|input| input.utxo.script_pubkey.as_slice())
                .collect(),
            outputs: payments
                .iter()
                .map(|(script, _)| script.len())
                .chain([change_script.len()])
                .collect(),
        };
        let minimum = policy.fee(&shape)?;
        let priced = match fixed_fee {
            Some(fee) if fee < minimum => {
                return Err(SpectraBridgeError::invalid(
                    "Network fee changed; build and review again",
                ));
            }
            Some(fee) => fee,
            None => minimum,
        };
        let Some(change) = amount
            .checked_add(priced)
            .and_then(|needed| total.checked_sub(needed))
        else {
            continue;
        };
        if payments.is_empty() && change < dust {
            continue;
        }
        let (fee, change) = if change < dust {
            (priced + change, 0)
        } else {
            (priced, change)
        };
        let values: Vec<u64> = candidates[..count]
            .iter()
            .map(|input| input.utxo.value)
            .collect();
        let outputs: Vec<u64> = payments
            .iter()
            .map(|(_, value)| *value)
            .chain((change > 0).then_some(change))
            .collect();
        // More inputs leave more change and weigh less against it.
        if !policy.admits(&values, &outputs) {
            over_mass = true;
            continue;
        }
        // The ceiling every UTXO network's rate is held to, whichever of
        // the rate, a reviewed fee or a parent's package set this one, over
        // the size it was priced at; change too small to stand that joins
        // it is not counted, as on Litecoin.
        if priced > MAX_FEE_RATE.saturating_mul(policy.size(&shape)?) {
            return Err(SpectraBridgeError::invalid("Invalid fee rate"));
        }
        candidates.truncate(count);
        return Ok(Selection {
            inputs: candidates,
            fee,
            change,
        });
    }
    Err(if over_mass {
        SpectraBridgeError::invalid(
            "Kaspa's storage mass limit refuses an output this small beside the coins it spends. Send more, or the whole balance.",
        )
    } else {
        crate::send::error::SendError::insufficient_funds().into()
    })
}

impl WalletService {
    /// Every confirmed output of the wallet's account on `chain` that a
    /// send may spend, each with the source address whose key spends it:
    /// none the user froze.
    pub(in crate::service) async fn account_inputs(
        &self,
        chain: Chain,
        wallet_id: &str,
    ) -> Result<Vec<UtxoPreparedInput>, SpectraBridgeError> {
        let sources = self.account_utxo_send_sources(wallet_id, chain).await?;
        let frozen = self.frozen_outpoints(wallet_id, chain).await?;
        Ok(self
            .inputs_paying(chain, sources)
            .await?
            .into_iter()
            .filter(|input| !frozen.contains(&(input.utxo.txid.to_string(), input.utxo.vout)))
            .collect())
    }

    /// Every confirmed output paying one of `sources`. Where outputs carry
    /// inscriptions and runes ([`Chain::carries_ordinals`]), only those the
    /// Ordinals indexer lists as carrying nothing else: an output it does
    /// not list is not spent, so an asset is never handed to a recipient or
    /// the fee.
    pub(in crate::service) async fn inputs_paying(
        &self,
        chain: Chain,
        sources: Vec<UtxoSendSource>,
    ) -> Result<Vec<UtxoPreparedInput>, SpectraBridgeError> {
        let reader = OutputReader::new(self, chain).await?;
        let ordinals = if chain.carries_ordinals() {
            Some(self.ordinals_client(chain).await?)
        } else {
            None
        };
        let mut inputs = Vec::new();
        let mut outpoints = BTreeSet::new();
        for source in sources {
            let confirmed = reader.confirmed(chain, &source).await?;
            let plain = match &ordinals {
                Some(client) if !confirmed.is_empty() => Some(
                    client
                        .fetch_plain_outpoints(&source.address)
                        .await?
                        .items
                        .into_iter()
                        .collect::<BTreeSet<_>>(),
                ),
                _ => None,
            };
            for output in confirmed {
                let null = output.txid.display_bytes() == [0; 32] && output.vout == u32::MAX;
                if output.value == 0 || null || !outpoints.insert((output.txid, output.vout)) {
                    return Err(SpectraBridgeError::invalid("Invalid or duplicate input"));
                }
                if plain
                    .as_ref()
                    .is_some_and(|plain| !plain.contains(&(output.txid, output.vout)))
                {
                    continue;
                }
                inputs.push(UtxoPreparedInput {
                    utxo: UtxoInput {
                        txid: output.txid,
                        vout: output.vout,
                        value: output.value,
                        script_pubkey: source.script_pubkey.clone(),
                    },
                    source: source.clone(),
                });
            }
        }
        Ok(inputs)
    }

    /// The Ordinals indexer of a network whose outputs carry inscriptions
    /// and runes. None configured is a refusal: a spend chosen without one
    /// could hand an asset to the fee.
    pub(in crate::service) async fn ordinals_client(
        &self,
        chain: Chain,
    ) -> Result<crate::api::unisat_open_api::UnisatOpenApiClient, SpectraBridgeError> {
        let urls = self
            .api_endpoints(
                chain,
                crate::api::endpoint::EndpointApi::UnisatOpenApi,
                &[EndpointCapability::Ordinals],
            )
            .await?;
        if urls.is_empty() {
            return Err(SpectraBridgeError::failure(
                "No Ordinals indexer is enabled for this network, so Spectra cannot tell which coins carry inscriptions or runes",
            ));
        }
        Ok(crate::api::unisat_open_api::UnisatOpenApiClient::new(
            std::sync::Arc::new(urls),
            chain,
        ))
    }

    /// The fee rule a spend on `chain` follows: on the Bitcoin-format
    /// networks the reviewed rate or the network's current one, never below
    /// the network's minimum nor above [`MAX_FEE_RATE`]; else the network's
    /// own.
    pub(in crate::service) async fn account_fee_policy(
        &self,
        chain: Chain,
        rate: Option<&str>,
    ) -> Result<FeePolicy, SpectraBridgeError> {
        let static_fee = || fee_or_static(chain, None);
        let floor = chain.min_fee_rate().unwrap_or(0);
        Ok(match chain.mainnet_counterpart() {
            Chain::Bitcoin | Chain::Qtum | Chain::FractalBitcoin | Chain::Digibyte => {
                FeePolicy::Rate(match rate {
                    Some(rate) => crate::amount::decimal::canonical(rate)
                        .filter(|rate| {
                            rate != "0"
                                && !rate.starts_with('-')
                                && crate::amount::decimal::to_f64(rate) >= floor as f64
                                && crate::amount::decimal::to_f64(rate) <= MAX_FEE_RATE as f64
                        })
                        .ok_or_else(|| SpectraBridgeError::invalid("Invalid fee rate"))?,
                    None if !chain.reads_indexer_fee_rate() => floor.to_string(),
                    None => {
                        let rate = self.bitcoin_fee_rate(chain).await?.sats_per_vbyte;
                        if !rate.is_finite() || rate <= 0.0 || rate > MAX_FEE_RATE as f64 {
                            return Err(SpectraBridgeError::failure("Invalid fee rate"));
                        }
                        // Whole sat/vB, rounded up: the rate the review states.
                        (rate.ceil() as u64).max(floor).to_string()
                    }
                })
            }
            Chain::Zcash => FeePolicy::Zip317,
            Chain::Decred => FeePolicy::Decred(static_fee()?),
            Chain::Kaspa => FeePolicy::Kaspa(static_fee()?),
            _ => FeePolicy::PerKilobyte(static_fee()?),
        })
    }

    /// The protocol a transfer on `chain` signs under, read from the network
    /// where it changes: Zcash's expiry and network upgrade, so the reviewed
    /// transaction cannot span an upgrade.
    pub(super) async fn account_protocol(
        &self,
        chain: Chain,
    ) -> Result<AccountProtocol, SpectraBridgeError> {
        if chain.utxo_transfer() != Some(crate::registry::UtxoTransfer::Zcash) {
            return Ok(AccountProtocol::for_chain(chain)?);
        }
        let (height, branch) = self.zcash_blockbook(chain).await?.zcash_context().await?;
        Ok(AccountProtocol::Zcash {
            expiry_height: chain.zcash_expiry_height(height)?,
            upgrade: crate::send::zcash::ZcashNetworkUpgrade {
                version_group_id: 0x26a7_270a,
                consensus_branch_id: branch,
            },
        })
    }

    async fn zcash_blockbook(&self, chain: Chain) -> Result<BlockbookClient, SpectraBridgeError> {
        Ok(BlockbookClient::new(
            self.endpoints_for(
                chain,
                &[EndpointCapability::Verification, EndpointCapability::Utxo],
            )
            .await?,
            chain,
        ))
    }

    /// Build a transfer of `amount` to the request's recipient from the
    /// wallet's account, its change to `sender`, the wallet's own address.
    pub(super) async fn prepare_account_transfer(
        &self,
        chain: Chain,
        request: &crate::send::SendExecutionRequest,
        sender: &str,
        amount: u64,
    ) -> Result<PreparedPayload, SpectraBridgeError> {
        if self
            .stored_wallet(&request.wallet_id)
            .await?
            .multisig_policy
            .is_some()
        {
            return Err(SpectraBridgeError::invalid(
                "A multisig wallet spends from its Multisig page, where its signers sign.",
            ));
        }
        // Every script before any provider read.
        let dust = change_dust(chain)?;
        let mut payments = Vec::new();
        let mut silent_payments = Vec::new();
        let mut pay = |address: &str, value: u64| -> Result<(), SpectraBridgeError> {
            let (script, silent) = crate::send::account_utxo::payment_script(chain, address)?;
            if let Some(address) = silent {
                silent_payments.push(crate::send::account_utxo::SilentPaymentOutput {
                    output: payments.len(),
                    address,
                });
            }
            payments.push((script, value));
            Ok(())
        };
        pay(&request.to_address, amount)?;
        let decimals = u32::from(chain.native_decimals());
        for payment in &request.additional_payments {
            let value = u64::try_from(crate::amount::input::parse_raw_amount(
                &payment.amount,
                decimals,
            )?)
            .map_err(|_| SpectraBridgeError::invalid("Amount exceeds protocol range"))?;
            pay(&payment.address, value)?;
        }
        if payments.iter().any(|(_, value)| *value < dust) {
            return Err(SpectraBridgeError::invalid(
                "The amount is below the network's dust threshold",
            ));
        }
        if let Some(memo) = &request.memo {
            payments.push((crate::send::bitcoin::op_return_script(chain, memo)?, 0));
        }
        let change_script = crate::send::account_utxo::source_script(chain, sender)?;
        let chosen = request
            .coins
            .iter()
            .map(|coin| {
                coin.txid
                    .parse::<Txid>()
                    .map(|txid| (txid, coin.vout))
                    .map_err(|_| SpectraBridgeError::invalid("Invalid txid"))
            })
            .collect::<Result<BTreeSet<_>, _>>()?;
        if chosen.len() != request.coins.len() {
            return Err(SpectraBridgeError::invalid("A coin is chosen twice"));
        }
        let protocol = self.account_protocol(chain).await?;
        let policy = self
            .account_fee_policy(chain, request.fee_rate_svb.as_deref())
            .await?;
        let mut inputs = self.account_inputs(chain, &request.wallet_id).await?;
        let mut forced = Vec::new();
        if !chosen.is_empty() {
            let frozen = self.frozen_outpoints(&request.wallet_id, chain).await?;
            if chosen
                .iter()
                .any(|(txid, vout)| frozen.contains(&(txid.to_string(), *vout)))
            {
                return Err(SpectraBridgeError::invalid(
                    "A chosen coin is frozen; thaw it to spend it",
                ));
            }
            forced = std::mem::take(&mut inputs);
            forced.retain(|input| chosen.contains(&(input.utxo.txid, input.utxo.vout)));
            if forced.len() != chosen.len() {
                return Err(SpectraBridgeError::invalid(
                    "A chosen coin is spent, unconfirmed, not this wallet's, or carries an inscription or a rune",
                ));
            }
        }
        if chain.mainnet_counterpart() == Chain::Zcash {
            let total = inputs
                .iter()
                .try_fold(0u64, |sum, input| sum.checked_add(input.utxo.value));
            if total.is_none_or(|total| total > 21_000_000 * 100_000_000) {
                return Err(SpectraBridgeError::invalid(
                    "Zcash inputs exceed the available money range",
                ));
            }
        }
        let selection = select(
            forced,
            inputs,
            &payments,
            &policy,
            &change_script,
            dust,
            request.fee_sat,
        )?;
        let mut outputs = payments;
        if selection.change > 0 {
            outputs.push((change_script, selection.change));
        }
        let prepared = PreparedAccountTransfer {
            inputs: selection.inputs,
            outputs,
            fee: selection.fee,
            protocol,
            silent_payments,
        };
        prepared.validate()?;
        Ok(PreparedPayload::AccountTransfer(prepared))
    }

    /// Sign a reviewed account transfer: each input still the wallet's,
    /// unspent and as reviewed, signed with its source's key, and on Zcash
    /// the network still before the reviewed expiry and upgrade.
    pub(super) async fn sign_account_transfer(
        &self,
        chain: Chain,
        stored: &StoredSend,
        signer: &crate::service::send_identity::ResolvedSendIdentity,
    ) -> Result<PreparedSubmission, SpectraBridgeError> {
        let PreparedPayload::AccountTransfer(prepared) = &stored.prepared else {
            return Err(SpectraBridgeError::invalid("Expected an account transfer"));
        };
        prepared.validate()?;
        if let AccountProtocol::Zcash {
            expiry_height,
            upgrade,
        } = prepared.protocol
        {
            let (height, branch) = self.zcash_blockbook(chain).await?.zcash_context().await?;
            if height >= expiry_height || branch != upgrade.consensus_branch_id {
                return Err(SpectraBridgeError::failure(
                    "Zcash transaction expired or consensus changed; build and review again",
                ));
            }
        }
        self.validate_inscription_transfer(stored).await?;
        let pending = self.pending_inputs(stored).await?;
        let keys = self
            .unspent_input_keys(chain, &prepared.inputs, signer, &pending)
            .await?;
        let signed = prepared.sign(chain, &keys)?;
        Ok(PreparedSubmission {
            payload: signed.payload,
            transaction_hash: signed.transaction_hash,
            nonce: None,
        })
    }

    /// The key of each reviewed input, after reading again that it is still
    /// the wallet's, unspent and of the reviewed amount; or, for one in
    /// `pending`, after its own checks found it still spendable while
    /// unconfirmed ([`WalletService::pending_inputs`]).
    pub(in crate::service) async fn unspent_input_keys(
        &self,
        chain: Chain,
        inputs: &[UtxoPreparedInput],
        signer: &crate::service::send_identity::ResolvedSendIdentity,
        pending: &BTreeSet<(Txid, u32)>,
    ) -> Result<Vec<Zeroizing<Vec<u8>>>, SpectraBridgeError> {
        let by_address: BTreeMap<&str, _> = signer
            .account_utxo_sources
            .iter()
            .map(|key| (key.source.address.as_str(), key))
            .collect();
        let reader = OutputReader::new(self, chain).await?;
        let mut current: BTreeMap<String, Vec<AddressOutput>> = BTreeMap::new();
        let mut outpoints = BTreeSet::new();
        let mut keys = Vec::with_capacity(inputs.len());
        for input in inputs {
            let key = by_address
                .get(input.source.address.as_str())
                .filter(|key| key.source == input.source)
                .ok_or_else(|| {
                    SpectraBridgeError::invalid("Input source changed; build and review again")
                })?;
            if input.utxo.script_pubkey != input.source.script_pubkey
                || !outpoints.insert((input.utxo.txid, input.utxo.vout))
            {
                return Err(SpectraBridgeError::invalid("Invalid or duplicate input"));
            }
            if pending.contains(&(input.utxo.txid, input.utxo.vout)) {
                keys.push(Zeroizing::new(hex::decode(key.private_key_hex.as_str())?));
                continue;
            }
            if !current.contains_key(&input.source.address) {
                let outputs = reader.confirmed(chain, &input.source).await?;
                current.insert(input.source.address.clone(), outputs);
            }
            if !current[&input.source.address].iter().any(|output| {
                output.txid == input.utxo.txid
                    && output.vout == input.utxo.vout
                    && output.value == input.utxo.value
            }) {
                return Err(SpectraBridgeError::failure(
                    "Input changed or was spent; build and review again",
                ));
            }
            keys.push(Zeroizing::new(hex::decode(key.private_key_hex.as_str())?));
        }
        Ok(keys)
    }

    /// What a send of `amount` from the wallet's account would spend and
    /// cost, and the most it can send: the outputs it would select, their
    /// fee, whether change stands, and the size it is sized at. The fee and
    /// the maximum are priced as [`select`] prices the build: with the
    /// output `memo` adds ([`memo_output`]) and with a change output, which
    /// a spend pays for whether or not its change stands.
    pub(in crate::service) async fn preview_account_send(
        &self,
        chain: Chain,
        wallet_id: &str,
        amount: &str,
        destination: &str,
        memo: Option<&crate::send::payment_memo::PaymentMemo>,
    ) -> Result<crate::send::preview_types::SendPreview, SpectraBridgeError> {
        let decimals = u32::from(chain.native_decimals());
        let amount = u64::try_from(crate::amount::input::parse_raw_amount(amount, decimals)?)
            .map_err(|_| SpectraBridgeError::invalid("Amount exceeds protocol range"))?;
        let sender = self
            .stored_wallet(wallet_id)
            .await?
            .address_on(chain)
            .map(str::to_string)
            .ok_or_else(|| SpectraBridgeError::invalid("wallet has no address on this network"))?;
        let change_script = crate::send::account_utxo::source_script(chain, &sender)?;
        let recipient_script = if destination.trim().is_empty() {
            change_script.clone()
        } else {
            crate::send::account_utxo::payment_script(chain, destination)?.0
        };
        let policy = self.account_fee_policy(chain, None).await?;
        let dust = change_dust(chain)?;
        let inputs = self.account_inputs(chain, wallet_id).await?;
        let total = inputs
            .iter()
            .try_fold(0u64, |sum, input| sum.checked_add(input.utxo.value))
            .ok_or_else(|| SpectraBridgeError::invalid("input total overflow"))?;
        let units = |raw: u64| crate::amount::decimal::from_units(u128::from(raw), decimals);
        let payments: Vec<(Vec<u8>, u64)> = std::iter::once((recipient_script, amount))
            .chain(memo_output(chain, memo).map(|script| (script, 0)))
            .collect();
        let paid: Vec<usize> = payments.iter().map(|(script, _)| script.len()).collect();
        let all_inputs = || {
            inputs
                .iter()
                .map(|input| input.utxo.script_pubkey.as_slice())
                .collect()
        };
        let all = Shape {
            inputs: all_inputs(),
            outputs: paid.clone(),
        };
        // Everything spent, priced with the change output the build prices
        // every spend with.
        let all_priced = Shape {
            inputs: all_inputs(),
            outputs: paid.iter().copied().chain([change_script.len()]).collect(),
        };
        let max_sendable = if inputs.is_empty() {
            0
        } else {
            total.saturating_sub(policy.fee(&all_priced)?)
        };
        let selection = (amount > 0)
            .then(|| {
                select(
                    Vec::new(),
                    inputs.clone(),
                    &payments,
                    &policy,
                    &change_script,
                    dust,
                    None,
                )
            })
            .transpose()
            .ok()
            .flatten();
        let (count, fee, change, size) = match &selection {
            Some(selection) => {
                let mut outputs = paid.clone();
                if selection.change > 0 {
                    outputs.push(change_script.len());
                }
                let shape = Shape {
                    inputs: selection
                        .inputs
                        .iter()
                        .map(|input| input.utxo.script_pubkey.as_slice())
                        .collect(),
                    outputs,
                };
                (
                    selection.inputs.len(),
                    selection.fee,
                    selection.change > 0,
                    policy.size(&shape)?,
                )
            }
            // Nothing selected yet, or not enough to send the amount: the
            // fee of spending everything, which the affordability check
            // then refuses rather than this preview guessing.
            None if !inputs.is_empty() => (
                inputs.len(),
                policy.fee(&all_priced)?,
                false,
                policy.size(&all)?,
            ),
            None => (0, 0, false, 0),
        };
        let (rate, fee_basis) = match &policy {
            FeePolicy::Rate(rate) => (
                crate::amount::decimal::to_f64(rate).ceil() as u64,
                Some(crate::error::LocalizableMessage::new("%@ sat/vB", [rate])),
            ),
            _ => (0, None),
        };
        Ok(crate::send::preview_types::SendPreview {
            estimated_network_fee: units(fee),
            spendable_balance: units(total),
            max_sendable: units(max_sendable),
            fee_basis,
            estimated_transaction_bytes: Some(i64::try_from(size).unwrap_or(i64::MAX)),
            terms: crate::send::preview_types::SendFeeTerms::Utxo {
                fee_rate_sat_vb: rate,
                selected_input_count: i64::try_from(count).unwrap_or(i64::MAX),
                uses_change_output: change,
            },
        })
    }
}

/// The fee to sign with: whatever the preview settled on, and otherwise the
/// chain's own [`Chain::static_fee_units`] — which is where the fee the user
/// was shown comes from.
pub(in crate::service) fn fee_or_static(
    chain: crate::registry::Chain,
    fee: Option<u64>,
) -> Result<u64, SpectraBridgeError> {
    let fee = match fee {
        Some(fee) => fee,
        None => u64::try_from(
            chain
                .static_fee_units()
                .ok_or_else(|| SpectraBridgeError::failure("No fee available for this chain"))?,
        )
        .map_err(|_| SpectraBridgeError::failure("Fee exceeds protocol range"))?,
    };
    if fee == 0 {
        return Err(SpectraBridgeError::failure("Fee must be positive"));
    }
    Ok(fee)
}

#[cfg(test)]
#[path = "../tests/send_stage_utxo.rs"]
mod tests;
