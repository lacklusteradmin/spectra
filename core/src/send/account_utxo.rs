//! A transparent transfer spent from a wallet account's addresses, as it is
//! reviewed: each input with the source address whose key signs it, the
//! exact outputs, the fee, and the facts its network's signer needs. Signing
//! changes nothing of it: the keys are each input's own, checked against the
//! script the input pays.

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::payload::SignedPayload;
use super::stages::UtxoPreparedInput;
use super::zcash::ZcashNetworkUpgrade;
use crate::registry::Chain;
use crate::send::error::SendError;

/// How a network serializes and signs an account transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum AccountProtocol {
    /// Bitcoin's own transaction and signature hashes, which Qtum, Fractal
    /// Bitcoin and DigiByte keep: version 2, every input signalling
    /// replace-by-fee, P2PKH, nested and native P2WPKH and Taproot key-path
    /// inputs.
    Bitcoin,
    /// Version-1 P2PKH under the legacy hash (Dogecoin, Dash) or, with a
    /// fork id, BIP143 with SIGHASH_FORKID (Bitcoin Cash, Bitcoin SV, Bitcoin
    /// Gold, eCash).
    LegacyP2pkh { fork_id: Option<u32> },
    /// Zcash's transparent V5 transaction, mined below `expiry_height` under
    /// the network upgrade it was reviewed in.
    Zcash {
        expiry_height: u32,
        upgrade: ZcashNetworkUpgrade,
    },
    /// Decred's regular-tree transaction.
    Decred,
    /// Kaspa's version-0 transaction of Schnorr P2PK inputs.
    Kaspa,
}

impl AccountProtocol {
    /// The protocol `chain`'s account transfers use, with what is fixed for
    /// the network; Zcash's expiry and upgrade come from the network at build.
    pub(crate) fn for_chain(chain: Chain) -> Result<Self, SendError> {
        use crate::registry::UtxoTransfer;
        Ok(match chain.utxo_transfer() {
            Some(UtxoTransfer::Bitcoin) => Self::Bitcoin,
            Some(UtxoTransfer::LegacyP2pkh) => Self::LegacyP2pkh { fork_id: None },
            Some(UtxoTransfer::ForkId(fork_id)) => Self::LegacyP2pkh {
                fork_id: Some(fork_id),
            },
            Some(UtxoTransfer::Decred) => Self::Decred,
            Some(UtxoTransfer::Kaspa) => Self::Kaspa,
            // Zcash's comes from the network at build; Litecoin and Peercoin
            // build with stages of their own.
            Some(UtxoTransfer::Zcash | UtxoTransfer::Litecoin | UtxoTransfer::Peercoin) | None => {
                return Err(SendError::Invalid(
                    "This network has no account transfer protocol".into(),
                ));
            }
        })
    }
}

/// A reviewed transfer: the recipient's output first, then any change back
/// to the wallet's own address.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PreparedAccountTransfer {
    pub inputs: Vec<UtxoPreparedInput>,
    pub outputs: Vec<(Vec<u8>, u64)>,
    pub fee: u64,
    pub protocol: AccountProtocol,
    /// The outputs paying a silent payment address, in output order: each
    /// holds [`super::silent_payment::PENDING_OUTPUT`] until signing derives
    /// its key from the inputs'.
    pub silent_payments: Vec<SilentPaymentOutput>,
}

/// An output paying a silent payment address (BIP-352).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SilentPaymentOutput {
    pub output: usize,
    pub address: String,
}

/// What signing produced: the payload broadcast takes, and the transaction
/// hash where it is known before the network says.
pub(crate) struct SignedAccountTransfer {
    pub payload: super::payload::SignedPayload,
    pub transaction_hash: Option<String>,
}

impl PreparedAccountTransfer {
    /// The transfer's own arithmetic: inputs on distinct outpoints, each
    /// paying its source's script, and the inputs' total exactly the outputs'
    /// plus the fee.
    pub(crate) fn validate(&self) -> Result<(), SendError> {
        if self.inputs.is_empty() || self.outputs.is_empty() {
            return Err(SendError::Invalid(
                "transfer must have inputs and outputs".into(),
            ));
        }
        let mut outpoints = std::collections::HashSet::new();
        for input in &self.inputs {
            if input.utxo.script_pubkey != input.source.script_pubkey
                || !outpoints.insert((&input.utxo.txid, input.utxo.vout))
            {
                return Err(SendError::Invalid("Invalid prepared input".into()));
            }
        }
        let total_in = self
            .inputs
            .iter()
            .try_fold(0u64, |sum, input| sum.checked_add(input.utxo.value));
        let total_out = self
            .outputs
            .iter()
            .try_fold(self.fee, |sum, (_, value)| sum.checked_add(*value));
        if total_in.is_none() || total_in != total_out {
            return Err(SendError::Invalid(
                "Inputs do not pay the outputs and fee".into(),
            ));
        }
        // Exactly the silent payments' outputs wait for their keys, and only
        // Bitcoin's signer derives them.
        let pending = self
            .outputs
            .iter()
            .enumerate()
            .filter(|(_, (script, _))| *script == super::silent_payment::PENDING_OUTPUT)
            .map(|(index, _)| index);
        if !pending.eq(self.silent_payments.iter().map(|payment| payment.output))
            || (!self.silent_payments.is_empty() && self.protocol != AccountProtocol::Bitcoin)
        {
            return Err(SendError::Invalid("Invalid silent payment output".into()));
        }
        Ok(())
    }

    /// Sign with `keys`, one per input in order, on `chain`.
    pub(crate) fn sign(
        &self,
        chain: Chain,
        keys: &[Zeroizing<Vec<u8>>],
    ) -> Result<SignedAccountTransfer, SendError> {
        self.validate()?;
        if keys.len() != self.inputs.len() {
            return Err(SendError::Invalid("one key per input".into()));
        }
        let outputs = self.signed_outputs(chain, keys)?;
        let utxos = self.inputs.iter().map(|input| &input.utxo);
        let raw_hex = |raw: Vec<u8>| {
            let raw = hex::encode(raw);
            SignedAccountTransfer {
                transaction_hash: crate::send::payload::bitcoin_transaction_id(&raw),
                payload: SignedPayload::Hex(raw),
            }
        };
        Ok(match self.protocol {
            AccountProtocol::Bitcoin => raw_hex(super::bitcoin::sign_inputs(
                &utxos
                    .zip(keys)
                    .map(|(utxo, key)| super::bitcoin::SigningInput {
                        utxo,
                        private_key: key,
                    })
                    .collect::<Vec<_>>(),
                &outputs,
                bitcoin::transaction::Version::TWO,
                bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME,
            )?),
            AccountProtocol::LegacyP2pkh { fork_id } => raw_hex(super::legacy_p2pkh::sign(
                &utxos
                    .zip(keys)
                    .map(|(utxo, key)| super::legacy_p2pkh::LegacyInput {
                        utxo,
                        private_key: key,
                    })
                    .collect::<Vec<_>>(),
                &self.outputs,
                fork_id,
            )?),
            AccountProtocol::Zcash {
                expiry_height,
                upgrade,
            } => {
                let utxos: Vec<_> = utxos.cloned().collect();
                let keys: Vec<&[u8]> = keys.iter().map(|key| key.as_slice()).collect();
                let (raw, txid) = super::zcash::sign_transaction(
                    &utxos,
                    &keys,
                    &self.outputs,
                    expiry_height,
                    upgrade,
                )?;
                SignedAccountTransfer {
                    payload: SignedPayload::Hex(hex::encode(raw)),
                    transaction_hash: Some(txid),
                }
            }
            AccountProtocol::Decred => SignedAccountTransfer {
                payload: SignedPayload::Hex(hex::encode(super::decred::sign(
                    &utxos
                        .zip(keys)
                        .map(|(utxo, key)| super::decred::DecredSigningInput {
                            utxo,
                            private_key: key,
                        })
                        .collect::<Vec<_>>(),
                    &self.outputs,
                )?)),
                transaction_hash: None,
            },
            AccountProtocol::Kaspa => SignedAccountTransfer {
                payload: SignedPayload::Kaspa(super::kaspa::sign(
                    &utxos
                        .zip(keys)
                        .map(|(utxo, key)| super::kaspa::KaspaSigningInput {
                            utxo,
                            private_key: key,
                        })
                        .collect::<Vec<_>>(),
                    &self.outputs,
                )?),
                transaction_hash: None,
            },
        })
    }

    /// The outputs as signed: each silent payment's pending output paying
    /// the Taproot key BIP-352 derives from every input's outpoint and key
    /// (a Taproot input's tweaked output key) and the recipient's keys.
    fn signed_outputs(
        &self,
        chain: Chain,
        keys: &[Zeroizing<Vec<u8>>],
    ) -> Result<Vec<(Vec<u8>, u64)>, SendError> {
        use bitcoin::key::TapTweak;
        use bitcoin::secp256k1::{Keypair, SECP256K1, SecretKey};
        let mut outputs = self.outputs.clone();
        if self.silent_payments.is_empty() {
            return Ok(outputs);
        }
        let recipients = self
            .silent_payments
            .iter()
            .map(|payment| {
                super::silent_payment::parse(chain, &payment.address)
                    .ok_or_else(|| SendError::invalid("Not a silent payment address"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let outpoints: Vec<bitcoin::OutPoint> = self
            .inputs
            .iter()
            .map(|input| bitcoin::OutPoint {
                txid: input.utxo.txid.into(),
                vout: input.utxo.vout,
            })
            .collect();
        let secrets = self
            .inputs
            .iter()
            .zip(keys)
            .map(|(input, key)| {
                let secret = SecretKey::from_slice(key).map_err(SendError::invalid)?;
                let script = &input.utxo.script_pubkey;
                let taproot = script.len() == 34 && script[..2] == [0x51, 0x20];
                Ok(if taproot {
                    let tweaked = Keypair::from_secret_key(SECP256K1, &secret)
                        .tap_tweak(SECP256K1, None)
                        .to_keypair();
                    (tweaked.secret_key(), true)
                } else {
                    (secret, false)
                })
            })
            .collect::<Result<Vec<_>, SendError>>()?;
        let derived = super::silent_payment::output_keys(&outpoints, &secrets, &recipients)?;
        for (payment, key) in self.silent_payments.iter().zip(derived) {
            let mut script = vec![0x51, 0x20];
            script.extend(key.serialize());
            outputs[payment.output].0 = script;
        }
        Ok(outputs)
    }
}

/// The script a reviewed transfer pays `address` with, and the address
/// again where it is a silent payment's: on a network that pays them,
/// [`super::silent_payment::PENDING_OUTPUT`], whose key signing derives.
pub(crate) fn payment_script(
    chain: Chain,
    address: &str,
) -> Result<(Vec<u8>, Option<String>), SendError> {
    if super::silent_payment::parse(chain, address).is_some() {
        return Ok((
            super::silent_payment::PENDING_OUTPUT.to_vec(),
            Some(address.trim().to_string()),
        ));
    }
    recipient_script(chain, address).map(|script| (script, None))
}

/// The script an address of a wallet's own account pays, as the account's
/// signer spends it: a key's P2PKH everywhere, its nested and native P2WPKH
/// and its Taproot key path where [`Chain::account_spends_witness`] says,
/// and a Schnorr P2PK on Kaspa. Any other script is refused.
pub(crate) fn source_script(chain: Chain, address: &str) -> Result<Vec<u8>, SendError> {
    use crate::derivation::utxo_address::{ParsedUtxoAddress, parse_utxo_address};
    match chain.mainnet_counterpart() {
        Chain::Zcash => {
            let script = super::zcash_stages::address_script(address, chain)?;
            if script.len() != 25 {
                return Err(SendError::Invalid("Zcash sender must be P2PKH".into()));
            }
            Ok(script)
        }
        Chain::Decred => super::decred::sender_script(chain, address),
        Chain::Kaspa => super::kaspa::sender_script(chain, address),
        _ => {
            let parsed = parse_utxo_address(chain, address)?;
            let supported = match &parsed {
                ParsedUtxoAddress::P2pkh(_) => true,
                ParsedUtxoAddress::P2sh(_) => chain.account_spends_witness(0),
                ParsedUtxoAddress::Witness {
                    version: 0,
                    program,
                } => chain.account_spends_witness(0) && program.len() == 20,
                ParsedUtxoAddress::Witness {
                    version: 1,
                    program,
                } => chain.account_spends_witness(1) && program.len() == 32,
                _ => false,
            };
            if !supported {
                return Err(SendError::Invalid(
                    "UTXO source script is unsupported by its chain's account signer".into(),
                ));
            }
            Ok(parsed.script_pubkey())
        }
    }
}

/// The script paying `address` on `chain`, refused before any provider read
/// when it is not one of the network's addresses.
pub(crate) fn recipient_script(chain: Chain, address: &str) -> Result<Vec<u8>, SendError> {
    if super::silent_payment::parse(chain, address).is_some() {
        return Err(SendError::invalid(
            "Only a send from one wallet's own keys pays a silent payment address",
        ));
    }
    match chain.mainnet_counterpart() {
        Chain::Zcash => super::zcash_stages::address_script(address, chain),
        Chain::Decred => super::decred::recipient_script(chain, address),
        Chain::Kaspa => super::kaspa::recipient_script(chain, address),
        _ => Ok(
            crate::derivation::utxo_address::parse_utxo_address(chain, address)?.script_pubkey(),
        ),
    }
}

#[cfg(test)]
#[path = "tests/account_utxo.rs"]
mod tests;
