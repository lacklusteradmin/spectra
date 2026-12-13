//! Payment codes both ways: what a scanned one asks for — whom to pay, and
//! the amount and memo it names — and the one a receiving wallet shows to
//! ask for an amount, written so this reader reads it back unchanged.
//!
//! A QR code is rarely a bare address. Wallets encode BIP-21 and its
//! descendants — `bitcoin:bc1q…?amount=0.1`, EIP-681's `ethereum:0x…@1`,
//! Solana Pay, SEP-7's `web+stellar:pay?destination=…`, `ton://transfer/EQ…`
//! — and a scanner that keeps only the address makes the payer retype the
//! amount and, worse, an exchange's deposit tag. What the code names is read
//! against the network and the asset being sent, and refused when it asks
//! for something else: a token's code is not a payment in the network's
//! coin, and a code pinned to another EVM chain is not a payment on this one.

use crate::error::SpectraBridgeError;
use crate::registry::{Chain, PaymentMemoKind, PaymentUriFormat};
use crate::send::flow::normalize_address;
use crate::send::payment_memo::PaymentMemo;
use crate::validation::address::validate_address;

/// A scanned code read for the composer.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ScannedPayment {
    /// The recipient, in the form the store and the signer keep.
    pub address: String,
    /// The amount the code asks for, a decimal in whole units of the asset
    /// being sent. Absent when the code names none, or names it in a coin
    /// other than the one selected.
    pub amount: Option<String>,
    /// The destination tag or memo the code asks for, where the network
    /// takes one; a ZIP-321 code's text memo to a shielded recipient.
    pub memo: Option<PaymentMemo>,
    /// The payments a ZIP-321 code asks for after the first, in the same
    /// transaction and in its order, each with its amount and text memo.
    /// Empty for every other code.
    pub further_payments: Vec<crate::send::SendPayment>,
}

/// Read `payload` as a payment on `chain` of the asset `token_contract`
/// names (the network's coin when `None`).
///
/// The chain is required and there is no fallback: there is no address
/// without a chain to judge it against, and the camera's string never reaches
/// the send field unchecked.
#[uniffi::export]
pub fn read_scanned_payment(
    chain: Chain,
    token_contract: Option<String>,
    payload: String,
) -> Result<ScannedPayment, SpectraBridgeError> {
    let code = PaymentCode::parse(&payload);
    if let Some(scanned) = zip321(chain, &code)? {
        return Ok(scanned);
    }
    // A parameter that does not decode may be the tag or memo the payee
    // credits the payment by; paying without it is not what the code asks.
    if code.unreadable {
        return Err(SpectraBridgeError::invalid(
            "The scanned code has a parameter Spectra cannot read.",
        ));
    }
    let request = code.request(chain)?;
    let address = recipient(chain, &request)?;
    let selected = crate::catalog::tokens::normalize_token_identifier(token_contract, chain);
    let amount = match (&request.token, &selected) {
        (Some(asked), Some(selected))
            if crate::catalog::tokens::normalize_token_identifier(Some(asked.clone()), chain)
                .as_ref()
                == Some(selected) =>
        {
            request.amount
        }
        (Some(_), _) => {
            return Err(SpectraBridgeError::invalid(
                "The scanned code asks to be paid in another asset than the one selected.",
            ));
        }
        // The amount is in the network's coin; it says nothing of a token.
        (None, Some(_)) => None,
        (None, None) => request.amount,
    };
    Ok(ScannedPayment {
        address,
        amount,
        memo: memo(chain, &code)?,
        further_payments: Vec::new(),
    })
}

/// The address alone in a scanned code, for a field that takes an address
/// rather than a payment — a contact, an NFT's or a pool's recipient. The
/// code's amount, memo and asset are not this field's to apply, so they are
/// neither read nor refused; its network still must be `chain`.
#[uniffi::export]
pub fn read_scanned_address(chain: Chain, payload: String) -> Result<String, SpectraBridgeError> {
    let code = PaymentCode::parse(&payload);
    if let Some(scanned) = zip321(chain, &code)? {
        return Ok(scanned.address);
    }
    recipient(chain, &code.request(chain)?)
}

/// A ZIP-321 code read as librustzcash reads it, every payment on `chain`'s
/// network: `None` where `chain` does not speak ZIP-321 or the code is not in
/// its scheme. A memo that is not text, and a further payment without an
/// amount, are refused rather than dropped.
fn zip321(chain: Chain, code: &PaymentCode) -> Result<Option<ScannedPayment>, SpectraBridgeError> {
    if chain.payment_uri_format() != Some(PaymentUriFormat::Zip321)
        || code.scheme.as_deref() != Some("zcash")
    {
        return Ok(None);
    }
    // The scheme is case-insensitive; the parser reads it in lower case.
    let uri = format!("zcash:{}", &code.whole["zcash:".len()..]);
    let request = zip321::TransactionRequest::from_uri(&uri).map_err(|_| {
        SpectraBridgeError::invalid(
            "The scanned code is not a ZIP-321 payment request Spectra can read.",
        )
    })?;
    let mut payments = request.payments().values().map(|payment| {
        let address = normalize_address(chain, &payment.recipient_address().encode());
        if !is_valid(chain, &address) {
            return Err(SpectraBridgeError::refused(
                "The scanned code asks for a payment on another network than %@.",
                [chain.chain_display_name()],
            ));
        }
        let amount = payment
            .amount()
            .map(u64::from)
            .filter(|zatoshis| *zatoshis > 0)
            .map(|zatoshis| {
                crate::amount::decimal::from_units(
                    u128::from(zatoshis),
                    chain.native_decimals().into(),
                )
            });
        let memo = match payment
            .memo()
            .map(|bytes| zcash_protocol::memo::Memo::try_from(bytes.clone()))
        {
            None | Some(Ok(zcash_protocol::memo::Memo::Empty)) => None,
            Some(Ok(zcash_protocol::memo::Memo::Text(text))) => {
                Some(text.to_string()).filter(|text| !text.is_empty())
            }
            Some(_) => {
                return Err(SpectraBridgeError::invalid(
                    "The scanned code asks for a memo that is not text, which Spectra cannot send.",
                ));
            }
        };
        Ok((address, amount, memo))
    });
    let (address, amount, memo) = payments.next().transpose()?.ok_or_else(|| {
        SpectraBridgeError::refused(
            "The scanned code holds no %@ address.",
            [chain.chain_display_name()],
        )
    })?;
    let further_payments = payments
        .map(|payment| {
            let (address, amount, memo) = payment?;
            let amount = amount.ok_or_else(|| {
                SpectraBridgeError::invalid(
                    "The scanned code asks for several payments, one of them without an amount.",
                )
            })?;
            Ok(crate::send::SendPayment {
                address,
                amount,
                memo,
            })
        })
        .collect::<Result<Vec<_>, SpectraBridgeError>>()?;
    Ok(Some(ScannedPayment {
        address,
        amount,
        memo: memo.map(|value| PaymentMemo {
            kind: PaymentMemoKind::MemoText,
            value,
        }),
        further_payments,
    }))
}

/// The first candidate `chain` accepts, in the form the store keeps, once the
/// code's pinned network — if it names one — is `chain`.
fn recipient(chain: Chain, request: &PaymentRequest) -> Result<String, SpectraBridgeError> {
    let address = request
        .recipients
        .iter()
        .map(|candidate| normalize_address(chain, candidate))
        .find(|normalized| is_valid(chain, normalized))
        .ok_or_else(|| {
            SpectraBridgeError::refused(
                "The scanned code holds no %@ address.",
                [chain.chain_display_name()],
            )
        })?;
    if let Some(pinned) = request.evm_chain_id
        && chain.evm_chain_id().ok() != Some(pinned)
    {
        return Err(SpectraBridgeError::refused(
            "The scanned code asks for a payment on another network than %@.",
            [chain.chain_display_name()],
        ));
    }
    Ok(address)
}

/// Whether a receiving wallet on `chain` can ask for an amount in a code
/// other wallets read: the networks with a payment URI format.
#[uniffi::export]
pub fn payment_requests_supported(chain: Chain) -> bool {
    chain.payment_uri_format().is_some()
}

/// The payment code asking for `amount` of `chain`'s coin, and `memo`, at
/// `address`: what the receive page encodes in its QR code and shares.
///
/// The address must be `chain`'s and the amount a positive decimal within
/// the coin's precision; a memo must be one the network's payments carry. A
/// network with no format wallets read is refused rather than given one
/// only Spectra reads.
#[uniffi::export]
pub fn payment_request_uri(
    chain: Chain,
    address: String,
    amount: Option<String>,
    memo: Option<PaymentMemo>,
) -> Result<String, SpectraBridgeError> {
    let format = chain.payment_uri_format().ok_or_else(|| {
        SpectraBridgeError::refused(
            "%@ has no payment request format other wallets read. Share the address and the amount instead.",
            [chain.chain_display_name()],
        )
    })?;
    let address = normalize_address(chain, &address);
    if !is_valid(chain, &address) {
        return Err(SpectraBridgeError::refused(
            "That is not a %@ address.",
            [chain.chain_display_name()],
        ));
    }
    let decimals = u32::from(chain.native_decimals());
    let units = match amount
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        None => None,
        Some(text) => Some(
            crate::amount::input::parse_raw_amount(text, decimals)
                .ok()
                .filter(|units| *units > 0)
                .ok_or_else(|| {
                    SpectraBridgeError::refused(
                        "Enter an amount of %@ above zero, to its precision.",
                        [chain.coin_symbol()],
                    )
                })?,
        ),
    };
    let whole = units.map(|units| crate::amount::decimal::from_units(units, decimals));
    if format == PaymentUriFormat::Zip321 {
        return zip321_request(chain, &address, units, memo);
    }
    let memo = memo.map(|memo| memo.validated(chain)).transpose()?;
    let mut params: Vec<(&str, String)> = Vec::new();
    let head = match format {
        PaymentUriFormat::Bip21(scheme) => {
            params.extend(whole.map(|whole| ("amount", whole)));
            // A CashAddr address carries its scheme already.
            if address.starts_with(&format!("{scheme}:")) {
                address.clone()
            } else {
                format!("{scheme}:{address}")
            }
        }
        PaymentUriFormat::Eip681 => {
            params.extend(units.map(|units| ("value", units.to_string())));
            let id = chain.evm_chain_id().map_err(SpectraBridgeError::failure)?;
            format!("ethereum:{address}@{id}")
        }
        PaymentUriFormat::SolanaPay => {
            params.extend(whole.map(|whole| ("amount", whole)));
            format!("solana:{address}")
        }
        PaymentUriFormat::Xrpl => {
            params.extend(whole.map(|whole| ("amount", whole)));
            format!("ripple:{address}")
        }
        PaymentUriFormat::Sep7 => {
            params.push(("destination", address.clone()));
            params.extend(whole.map(|whole| ("amount", whole)));
            "web+stellar:pay".to_string()
        }
        PaymentUriFormat::MoneroUri => {
            params.extend(whole.map(|whole| ("tx_amount", whole)));
            format!("monero:{address}")
        }
        PaymentUriFormat::TonTransfer => {
            params.extend(units.map(|units| ("amount", units.to_string())));
            format!("ton://transfer/{address}")
        }
        PaymentUriFormat::Zip321 => unreachable!("written by zip321_request"),
    };
    match (&memo, format) {
        (None, _) => {}
        (Some(memo), PaymentUriFormat::Xrpl) => params.push(("dt", memo.value.clone())),
        (Some(memo), PaymentUriFormat::TonTransfer) => params.push(("text", memo.value.clone())),
        (Some(memo), PaymentUriFormat::Sep7) => {
            params.push(("memo", memo.value.clone()));
            params.push((
                "memo_type",
                match memo.kind {
                    PaymentMemoKind::MemoId => "MEMO_ID",
                    _ => "MEMO_TEXT",
                }
                .to_string(),
            ));
        }
        (Some(_), _) => {
            return Err(SpectraBridgeError::refused(
                "A %@ payment request carries no memo.",
                [chain.chain_display_name()],
            ));
        }
    }
    if params.is_empty() {
        return Ok(head);
    }
    let query = params
        .iter()
        .map(|(key, value)| format!("{key}={}", percent_encoded(value)))
        .collect::<Vec<_>>()
        .join("&");
    Ok(format!("{head}?{query}"))
}

/// A ZIP-321 request for one payment, written by librustzcash: a text memo
/// only to a shielded recipient, in base64url.
fn zip321_request(
    chain: Chain,
    address: &str,
    units: Option<u128>,
    memo: Option<PaymentMemo>,
) -> Result<String, SpectraBridgeError> {
    let recipient = zcash_address::ZcashAddress::try_from_encoded(address).map_err(|_| {
        SpectraBridgeError::refused("That is not a %@ address.", [chain.chain_display_name()])
    })?;
    let amount = units
        .map(|units| {
            u64::try_from(units)
                .ok()
                .and_then(|units| zcash_protocol::value::Zatoshis::from_u64(units).ok())
                .ok_or_else(|| {
                    SpectraBridgeError::refused(
                        "Enter an amount of %@ above zero, to its precision.",
                        [chain.coin_symbol()],
                    )
                })
        })
        .transpose()?;
    let memo = match memo {
        None => None,
        Some(PaymentMemo {
            kind: PaymentMemoKind::MemoText,
            value,
        }) if !value.is_empty() => Some(
            zcash_protocol::memo::MemoBytes::from_bytes(value.as_bytes())
                .map_err(|_| SpectraBridgeError::invalid("A memo is at most 512 bytes."))?,
        ),
        Some(_) => {
            return Err(SpectraBridgeError::refused(
                "A %@ payment request carries no memo.",
                [chain.chain_display_name()],
            ));
        }
    };
    let payment = zip321::Payment::new(recipient, amount, memo, None, None, Vec::new())
        .map_err(|_| SpectraBridgeError::invalid("A memo reaches only a shielded recipient."))?;
    zip321::TransactionRequest::new(vec![payment])
        .map(|request| request.to_uri())
        .map_err(|error| SpectraBridgeError::failure(error.to_string()))
}

/// A query value with everything but the unreserved characters escaped.
fn percent_encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn is_valid(chain: Chain, address: &str) -> bool {
    validate_address(chain, address).is_valid
}

/// A payload split into its parts, without yet judging any of them.
struct PaymentCode {
    /// The payload, trimmed.
    whole: String,
    /// Lowercased, when the payload has one.
    scheme: Option<String>,
    /// What follows the scheme, up to the query: an address, or EIP-681's
    /// `address@chain/function`, or SEP-7's operation.
    target: String,
    /// The query's parameters, percent-decoded, in order.
    params: Vec<(String, String)>,
    /// A parameter's name or value is not valid percent-encoding, so what
    /// it asked for is unknown.
    unreadable: bool,
}

/// What a code asks for once its scheme has been read.
struct PaymentRequest {
    /// The substrings that could be the recipient, most literal first.
    recipients: Vec<String>,
    /// The token the code asks to be paid in, as the code spells it.
    token: Option<String>,
    /// EIP-155 chain id an EIP-681 code is pinned to.
    evm_chain_id: Option<u64>,
    /// The amount, already a whole-unit decimal.
    amount: Option<String>,
}

impl PaymentCode {
    fn parse(payload: &str) -> Self {
        let whole = payload.trim().to_string();
        let (head, query) = match whole.split_once('?') {
            Some((head, query)) => (head, query.split('#').next().unwrap_or(query)),
            None => (whole.split('#').next().unwrap_or(&whole), ""),
        };
        let (scheme, target) = match head.split_once(':') {
            // `scheme:` is letters, digits, `+`, `-` and `.`; anything else
            // before a colon is not a scheme (a TON raw address `0:abc…`).
            Some((scheme, rest))
                if scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                    && scheme
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) =>
            {
                (
                    Some(scheme.to_ascii_lowercase()),
                    rest.trim_start_matches('/'),
                )
            }
            _ => (None, head),
        };
        let decoded: Vec<Option<(String, String)>> = query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .map(|(key, value)| Some((percent_decoded(key)?, percent_decoded(value)?)))
            .collect();
        let unreadable = decoded.iter().any(Option::is_none);
        let params = decoded.into_iter().flatten().collect();
        let target = target.to_string();
        Self {
            whole,
            scheme,
            target,
            params,
            unreadable,
        }
    }

    /// The first parameter of any of `names`.
    fn param(&self, names: &[&str]) -> Option<&str> {
        self.params
            .iter()
            .find(|(key, _)| names.contains(&key.as_str()))
            .map(|(_, value)| value.trim())
            .filter(|value| !value.is_empty())
    }

    fn request(&self, chain: Chain) -> Result<PaymentRequest, SpectraBridgeError> {
        // A code in another network's payment scheme asks for that network's
        // coin, even where its address is spelled as this network's:
        // `bitcoin:` scanned for Fractal Bitcoin, `dogecoin:D…` for DigiByte.
        if let Some(scheme) = self.scheme.as_deref() {
            let speaks = |network: Chain| match network.payment_uri_format() {
                Some(PaymentUriFormat::Bip21(own)) => own == scheme,
                Some(PaymentUriFormat::Zip321) => scheme == "zcash",
                _ => false,
            };
            if !speaks(chain) && Chain::all().any(speaks) {
                return Err(SpectraBridgeError::refused(
                    "The scanned code asks for a payment on another network than %@.",
                    [chain.chain_display_name()],
                ));
            }
        }
        match self.scheme.as_deref() {
            Some("ethereum") => self.eip681(chain),
            Some("web+stellar") => Ok(PaymentRequest {
                recipients: self
                    .param(&["destination"])
                    .map(str::to_string)
                    .into_iter()
                    .collect(),
                token: self
                    .param(&["asset_code"])
                    .zip(self.param(&["asset_issuer"]))
                    .map(|(code, issuer)| format!("{code}:{issuer}")),
                evm_chain_id: None,
                amount: self.whole_units(&["amount"])?,
            }),
            // TON's `amount` is in nanotons. With a `jetton` it is in that
            // jetton's own smallest units, whose places the code does not
            // say, so it is not read: scaled as nanotons, a 6-place
            // jetton's amount would be a thousandth of what was asked.
            Some("ton") => {
                let token = self.param(&["jetton"]).map(str::to_string);
                Ok(PaymentRequest {
                    recipients: self.candidates(),
                    amount: match token {
                        Some(_) => None,
                        None => self.base_units(&["amount"], chain)?,
                    },
                    token,
                    evm_chain_id: None,
                })
            }
            // ARC-26: `amount` is in microAlgos. A code naming an `asset`
            // asks for an Algorand Standard Asset, which Spectra does not
            // send.
            Some("algorand") => {
                if self.param(&["asset"]).is_some() {
                    return Err(SpectraBridgeError::invalid(
                        "The scanned code asks to be paid in another asset than the one selected.",
                    ));
                }
                Ok(PaymentRequest {
                    recipients: self.candidates(),
                    token: None,
                    evm_chain_id: None,
                    amount: self.base_units(&["amount"], chain)?,
                })
            }
            _ => Ok(PaymentRequest {
                recipients: self.candidates(),
                // Solana Pay names an SPL token by its mint.
                token: self.param(&["spl-token"]).map(str::to_string),
                evm_chain_id: None,
                // Monero's `tx_amount`; BIP-21's and the rest's `amount`.
                amount: self.whole_units(&["amount", "tx_amount"])?,
            }),
        }
    }

    /// EIP-681: `ethereum:[pay-]<address>[@<chain id>][/<function>]?…`. A
    /// plain payment's `value` is in wei. A token `transfer` is addressed to
    /// the token's contract, and pays the `address` parameter — reading the
    /// contract as the recipient would send the funds to the token itself.
    fn eip681(&self, chain: Chain) -> Result<PaymentRequest, SpectraBridgeError> {
        let target = self.target.strip_prefix("pay-").unwrap_or(&self.target);
        let (contract_and_chain, function) = match target.split_once('/') {
            Some((head, function)) => (head, Some(function.trim_end_matches('/'))),
            None => (target, None),
        };
        let (contract, evm_chain_id) = match contract_and_chain.split_once('@') {
            Some((address, id)) => (
                address,
                Some(id.trim().parse::<u64>().map_err(|_| {
                    SpectraBridgeError::invalid(
                        "The scanned code names a network Spectra cannot read.",
                    )
                })?),
            ),
            None => (contract_and_chain, None),
        };
        match function {
            None | Some("") => Ok(PaymentRequest {
                recipients: vec![contract.to_string()],
                token: None,
                evm_chain_id,
                amount: self.base_units(&["value"], chain)?,
            }),
            Some("transfer") => Ok(PaymentRequest {
                recipients: self
                    .param(&["address"])
                    .map(str::to_string)
                    .into_iter()
                    .collect(),
                token: Some(contract.to_string()),
                evm_chain_id,
                // `uint256` counts the token's base units, whose decimals
                // the code does not carry.
                amount: None,
            }),
            Some(_) => Err(SpectraBridgeError::invalid(
                "The scanned code asks for a contract call, not a payment.",
            )),
        }
    }

    /// The substrings of the payload that could be an address, most literal
    /// first.
    ///
    /// Deliberately a candidate list rather than one grammar per scheme: the
    /// payload comes from a camera and the schemes differ per chain, so
    /// refusing what does not parse as one grammar refuses more real codes
    /// than it prevents. Every candidate is validated against the chain
    /// before it is used, which is what makes a loose split safe.
    fn candidates(&self) -> Vec<String> {
        fn push(candidates: &mut Vec<String>, value: &str) {
            let value = value.trim();
            if !value.is_empty() && !candidates.iter().any(|c| c == value) {
                candidates.push(value.to_string());
            }
        }
        let mut candidates = Vec::new();
        if self.whole.is_empty() {
            return candidates;
        }
        push(&mut candidates, &self.whole);
        push(&mut candidates, &self.target);
        // `ton://transfer/EQ…` puts the address in a path segment.
        for segment in self.target.split('/') {
            push(&mut candidates, segment);
        }
        candidates
    }

    /// A whole-unit decimal amount: BIP-21's `amount=0.1`.
    fn whole_units(&self, names: &[&str]) -> Result<Option<String>, SpectraBridgeError> {
        let Some(text) = self.param(names) else {
            return Ok(None);
        };
        // At its own precision: the asset's is checked where it is typed.
        let places = text
            .split_once('.')
            .map_or(0, |(_, fraction)| fraction.len());
        let units = u32::try_from(places)
            .ok()
            .and_then(|places| crate::amount::input::parse_raw_amount(text, places).ok())
            .ok_or_else(unreadable_amount)?;
        Ok((units > 0).then(|| text.to_string()))
    }

    /// An amount in the network coin's base units — wei, nanotons — as a
    /// whole-unit decimal. EIP-681 writes large values as `2.014e18`.
    fn base_units(
        &self,
        names: &[&str],
        chain: Chain,
    ) -> Result<Option<String>, SpectraBridgeError> {
        let Some(text) = self.param(names) else {
            return Ok(None);
        };
        let units = integer_with_exponent(text).ok_or_else(unreadable_amount)?;
        Ok((units > 0)
            .then(|| crate::amount::decimal::from_units(units, chain.native_decimals().into())))
    }
}

fn unreadable_amount() -> SpectraBridgeError {
    SpectraBridgeError::invalid("The scanned code's amount is not a number Spectra can read.")
}

/// `1500`, `1.5e3` or `15e2` as the integer it writes; `None` for a
/// fraction, a sign or anything else.
fn integer_with_exponent(text: &str) -> Option<u128> {
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<u32>().ok()?),
        None => (text, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let fraction = fraction.trim_end_matches('0');
    let shift = exponent.checked_sub(u32::try_from(fraction.len()).ok()?)?;
    let digits = crate::amount::input::parse_raw_amount(&format!("{whole}{fraction}"), 0).ok()?;
    digits.checked_mul(10u128.checked_pow(shift)?)
}

/// `%XX` escapes and `+` for a space, as a query writes them; `None` when the
/// escapes do not decode to UTF-8.
fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                let hex = text.get(index + 1..index + 3)?;
                decoded.push(u8::from_str_radix(hex, 16).ok()?);
                index += 3;
            }
            b'+' => {
                decoded.push(b' ');
                index += 1;
            }
            byte => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(decoded).ok()
}

/// The tag or memo the code asks for, on a network whose payments carry one:
/// XRP's `dt`, SEP-7's `memo` with its `memo_type`, a TON transfer's `text`,
/// a Cosmos SDK or Hedera code's `memo`.
/// A memo of a kind Spectra cannot send is refused rather than dropped, since
/// a deposit without it is lost to the account that shares the address; so
/// is a TON transfer's `bin` message body or `init` state.
fn memo(chain: Chain, code: &PaymentCode) -> Result<Option<PaymentMemo>, SpectraBridgeError> {
    let memo = match chain.mainnet_counterpart() {
        Chain::Ton => {
            if code.param(&["bin", "init"]).is_some() {
                return Err(SpectraBridgeError::invalid(
                    "The scanned code asks for a message body Spectra cannot send.",
                ));
            }
            code.param(&["text"]).map(|value| PaymentMemo {
                kind: PaymentMemoKind::Comment,
                value: value.to_string(),
            })
        }
        Chain::Xrp => code.param(&["dt", "tag"]).map(|value| PaymentMemo {
            kind: PaymentMemoKind::DestinationTag,
            value: value.to_string(),
        }),
        Chain::Stellar => match code.param(&["memo"]) {
            None => None,
            Some(value) => {
                let kind = match code.param(&["memo_type"]) {
                    None | Some("MEMO_TEXT") => PaymentMemoKind::MemoText,
                    Some("MEMO_ID") => PaymentMemoKind::MemoId,
                    Some(other) => {
                        return Err(SpectraBridgeError::refused(
                            "The scanned code asks for a %@ memo, which Spectra cannot send.",
                            [other],
                        ));
                    }
                };
                Some(PaymentMemo {
                    kind,
                    value: value.to_string(),
                })
            }
        },
        // Solana Pay: a `reference` goes into the transfer as an account
        // key and a `memo` as a Memo instruction, and the payee finds the
        // payment by them. A Spectra transfer carries neither.
        Chain::Solana => {
            if code.param(&["reference", "memo"]).is_some() {
                return Err(SpectraBridgeError::invalid(
                    "The scanned code asks for a reference or memo on the payment, which Spectra cannot attach.",
                ));
            }
            None
        }
        // ARC-26's `xnote` is a note the payer sends as written; its
        // `note` is the payer's to change or drop.
        Chain::Algorand => {
            if code.param(&["xnote"]).is_some() {
                return Err(SpectraBridgeError::invalid(
                    "The scanned code asks for a note on the payment, which Spectra cannot attach.",
                ));
            }
            None
        }
        // Monero's URI scheme names a payment ID to send beside the address.
        // A transfer here carries none; an integrated address holds its
        // own.
        Chain::Monero => {
            if code.param(&["tx_payment_id"]).is_some() {
                return Err(SpectraBridgeError::invalid(
                    "The scanned code asks for a payment ID, which Spectra cannot attach.",
                ));
            }
            None
        }
        // A Cosmos SDK or Hedera transaction's memo and a Cardano
        // transaction's message, which an exchange reads to credit a
        // deposit.
        Chain::Hedera | Chain::Cardano => text_memo(code),
        cosmos if cosmos.is_cosmos() => text_memo(code),
        _ => None,
    };
    memo.map(|memo| memo.validated(chain))
        .transpose()
        .map_err(Into::into)
}

/// A code's `memo` parameter as a text memo.
fn text_memo(code: &PaymentCode) -> Option<PaymentMemo> {
    code.param(&["memo"]).map(|value| PaymentMemo {
        kind: PaymentMemoKind::MemoText,
        value: value.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BTC: &str = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
    const EVM: &str = "0x9858EfFD232B4033E47d90003D41EC34EcaEda94";
    const TOKEN: &str = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48";
    const XRP: &str = "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh";

    fn read(chain: Chain, payload: &str) -> Result<ScannedPayment, SpectraBridgeError> {
        read_scanned_payment(chain, None, payload.to_string())
    }

    /// The shapes a wallet actually puts in a QR code.
    #[test]
    fn payment_uris_reduce_to_the_address_they_carry() {
        let cases = [
            (Chain::Bitcoin, BTC.to_string(), BTC),
            (Chain::Bitcoin, format!("bitcoin:{BTC}"), BTC),
            (
                Chain::Bitcoin,
                format!("bitcoin:{BTC}?amount=0.1&label=Shop"),
                BTC,
            ),
            (Chain::Bitcoin, format!("  {BTC}  "), BTC),
            (Chain::Ethereum, format!("ethereum:{EVM}"), EVM),
            (Chain::Ethereum, format!("ethereum:pay-{EVM}@1"), EVM),
            (Chain::Ethereum, format!("wc://x/{EVM}"), EVM),
        ];
        for (chain, payload, expected) in cases {
            assert_eq!(
                read(chain, &payload).map(|p| p.address).ok(),
                Some(normalize_address(chain, expected)),
                "{chain} did not read {payload}"
            );
        }
    }

    /// An ARC-26 code's `amount` is in microAlgos, not ALGO: read as whole
    /// units, a code asking for one ALGO filled in a million. One naming an
    /// `asset` asks for an Algorand Standard Asset and is refused.
    #[test]
    fn an_algorand_code_asks_in_microalgos() {
        let address = "HNVCPPGOW2SC2YVDVDICU3YNONSTEFLXDXREHJR2YBEKDC2Z3IUZSC6YGI";
        let asked = read(
            Chain::Algorand,
            &format!("algorand://{address}?amount=1500000"),
        )
        .unwrap();
        assert_eq!(asked.address, address);
        assert_eq!(asked.amount.as_deref(), Some("1.5"));
        let bare = read(Chain::Algorand, &format!("algorand://{address}")).unwrap();
        assert_eq!(bare.amount, None);
        for refused in [
            format!("algorand://{address}?amount=1.5"),
            format!("algorand://{address}?amount=150&asset=31566704"),
        ] {
            assert!(read(Chain::Algorand, &refused).is_err(), "{refused}");
        }
    }

    /// Fractal Bitcoin's addresses are Bitcoin's and DigiByte's `D…` are
    /// Dogecoin's: a code in the other network's scheme is refused, the
    /// bare address read. eCash's address carries its scheme.
    #[test]
    fn a_code_in_another_networks_scheme_is_refused() {
        assert!(read(Chain::FractalBitcoin, &format!("bitcoin:{BTC}?amount=1")).is_err());
        assert_eq!(read(Chain::FractalBitcoin, BTC).unwrap().address, BTC);
        assert!(
            read(
                Chain::Litecoin,
                "bitcoin:3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy"
            )
            .is_err()
        );
        let doge = "DG1KhhBKpsyWXTakHNezaDQ34focsXjN1i";
        assert!(read(Chain::Digibyte, &format!("dogecoin:{doge}")).is_err());
        assert_eq!(
            read(Chain::Digibyte, &format!("digibyte:{doge}?amount=2"))
                .unwrap()
                .amount
                .as_deref(),
            Some("2")
        );
        let ecash = "ecash:qrwzys2q6xq98vwz0kjn6ulu5m6yljr5fyc909kalg";
        assert!(read(Chain::Ecash, &format!("{ecash}?amount=12.34")).is_ok());
        assert!(read(Chain::BitcoinCash, ecash).is_err());
        assert_eq!(
            payment_request_uri(Chain::Ecash, ecash.into(), Some("12.34".into()), None).unwrap(),
            format!("{ecash}?amount=12.34")
        );
        assert!(
            payment_request_uri(Chain::FractalBitcoin, BTC.into(), Some("1".into()), None).is_err()
        );
    }

    #[test]
    fn peercoin_payment_uris_validate_the_selected_network() {
        for (chain, other, address) in [
            (
                Chain::Peercoin,
                Chain::PeercoinTestnet,
                "PDFtxCFhnxaZk8JBYxazZvRdLr2GdVrLzm",
            ),
            (
                Chain::PeercoinTestnet,
                Chain::Peercoin,
                "mkBg6GwqZ4XdYQ72vTEqiwfgb6T6WRSDm5",
            ),
        ] {
            let payload = format!("peercoin:{address}?amount=1.123456&label=Peercoin");
            assert_eq!(read(chain, &payload).unwrap().address, address);
            assert!(read(other, &payload).is_err());
        }
    }

    /// The returned address is the stored form, not the scanned one.
    #[test]
    fn the_address_comes_back_in_the_form_the_store_keeps() {
        assert_eq!(
            read(Chain::Ethereum, &format!("ethereum:{EVM}"))
                .unwrap()
                .address,
            EVM.to_lowercase()
        );
        let bare_sui = "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef";
        assert_eq!(
            read(Chain::Sui, &format!("sui:{bare_sui}"))
                .unwrap()
                .address,
            format!("0x{bare_sui}")
        );
    }

    /// Nothing that is not an address on the named chain survives.
    #[test]
    fn a_payload_with_no_address_for_this_chain_is_refused() {
        for payload in [
            "",
            "   ",
            "not-an-address",
            "https://example.com/pay?to=someone",
            BTC,
        ] {
            assert!(
                read(Chain::Ethereum, payload).is_err(),
                "Ethereum accepted {payload}"
            );
        }
    }

    #[test]
    fn the_amount_comes_back_in_whole_units() {
        let bitcoin = read(
            Chain::Bitcoin,
            &format!("bitcoin:{BTC}?amount=0.1&label=Shop"),
        )
        .unwrap();
        assert_eq!(bitcoin.amount.as_deref(), Some("0.1"));
        // EIP-681 counts wei, and writes large values with an exponent.
        for value in ["1500000000000000000", "1.5e18", "15e17"] {
            let ether = read(Chain::Ethereum, &format!("ethereum:{EVM}@1?value={value}")).unwrap();
            assert_eq!(ether.amount.as_deref(), Some("1.5"), "value={value}");
        }
        assert!(read(Chain::Ethereum, &format!("ethereum:{EVM}?value=1.5")).is_err());
        assert!(read(Chain::Bitcoin, &format!("bitcoin:{BTC}?amount=-1")).is_err());
        // Zero asks for nothing.
        assert_eq!(
            read(Chain::Bitcoin, &format!("bitcoin:{BTC}?amount=0"))
                .unwrap()
                .amount,
            None
        );
    }

    /// A token transfer is addressed to the token's contract and pays its
    /// `address` parameter. Reading the contract as the recipient sent the
    /// funds to the token itself.
    #[test]
    fn an_eip681_token_transfer_pays_its_address_parameter() {
        let payload = format!("ethereum:{TOKEN}@1/transfer?address={EVM}&uint256=1000000");
        let paid =
            read_scanned_payment(Chain::Ethereum, Some(TOKEN.to_lowercase()), payload.clone())
                .unwrap();
        assert_eq!(paid.address, EVM.to_lowercase());
        assert_eq!(paid.amount, None);
        // The network's coin is not the token the code asks for.
        assert!(read(Chain::Ethereum, &payload).is_err());
        // A contract call that is not a transfer is not a payment.
        assert!(
            read(
                Chain::Ethereum,
                &format!("ethereum:{TOKEN}/approve?address={EVM}")
            )
            .is_err()
        );
    }

    #[test]
    fn a_code_pinned_to_another_evm_chain_is_refused() {
        assert!(read(Chain::Ethereum, &format!("ethereum:{EVM}@137")).is_err());
        assert!(read(Chain::Ethereum, &format!("ethereum:{EVM}@1")).is_ok());
    }

    /// A coin amount says nothing of a token: the address is kept and the
    /// amount left for the payer.
    #[test]
    fn a_coin_amount_is_not_a_token_amount() {
        let paid = read_scanned_payment(
            Chain::Ethereum,
            Some(TOKEN.into()),
            format!("ethereum:{EVM}?value=1e18"),
        )
        .unwrap();
        assert_eq!(paid.address, EVM.to_lowercase());
        assert_eq!(paid.amount, None);
    }

    /// A Cosmos SDK or Hedera code's memo comes with the address, as an
    /// exchange's deposit code gives it. What a payee finds a payment by
    /// and Spectra cannot attach is refused, not dropped: Solana Pay's
    /// reference and memo, ARC-26's required note.
    #[test]
    fn a_memo_is_read_or_refused_never_dropped() {
        let cosmos = "cosmos19rl4cm2hmr8afy4kldpxz3fka4jguq0auqdal4";
        let paid = read(Chain::CosmosHub, &format!("cosmos:{cosmos}?memo=104857600")).unwrap();
        assert_eq!(paid.address, cosmos);
        assert_eq!(
            paid.memo,
            Some(PaymentMemo {
                kind: PaymentMemoKind::MemoText,
                value: "104857600".into()
            })
        );
        assert_eq!(read(Chain::CosmosHub, cosmos).unwrap().memo, None);
        let hedera = read(Chain::Hedera, "0.0.1234?memo=deposit%207").unwrap();
        assert_eq!(hedera.memo.map(|memo| memo.value), Some("deposit 7".into()));

        let solana = "7EcDhSYGxXyscszYEp35KHN8vvw3svAuLKTzXwCFLtV";
        let reference = "5t6gQ7Mnr3mmsFYquFGwgEKokq9wrrUgCpwWab93LmLL";
        assert_eq!(
            read(
                Chain::Solana,
                &format!("solana:{solana}?amount=1&label=Shop")
            )
            .unwrap()
            .amount
            .as_deref(),
            Some("1")
        );
        for asked in [format!("reference={reference}"), "memo=order%2042".into()] {
            let error = read(Chain::Solana, &format!("solana:{solana}?amount=1&{asked}"))
                .unwrap_err()
                .to_string();
            assert!(error.contains("reference or memo"), "{error}");
        }

        let algorand = "GD64YIY3TWGDMCNPP553DZPPR6LDUSFQOIJVFDPPXWEG3FVOJCCDBBHU5A";
        assert!(
            read(
                Chain::Algorand,
                &format!("algorand://{algorand}?note=thanks")
            )
            .is_ok()
        );
        let error = read(
            Chain::Algorand,
            &format!("algorand://{algorand}?xnote=order42"),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("note on the payment"), "{error}");

        let cardano = "addr1qy8ac7qqy0vtulyl7wntmsxc6wex80gvcyjy33qffrhm7sh927ysx5sftuw0dlft05dz3c7revpf7jx0xnlcjz3g69mq4afdhv";
        let paid = read(Chain::Cardano, &format!("web+cardano:{cardano}?memo=7731")).unwrap();
        assert_eq!(paid.memo.map(|memo| memo.value), Some("7731".into()));

        let monero = "44AFFq5kSiGBoZ4NMDwYtN18obc8AemS33DBLWs3H7otXft3XjrpDtQGv7SqSsaBYBb98uNbr2VBBEt7f2wfn3RVGQBEP3A";
        assert!(read(Chain::Monero, &format!("monero:{monero}?tx_amount=1")).is_ok());
        let error = read(
            Chain::Monero,
            &format!("monero:{monero}?tx_payment_id={}", "ab".repeat(32)),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("payment ID"), "{error}");
    }

    /// A parameter that is not valid percent-encoding may be the tag the
    /// payee credits the payment by. The code is refused, not paid without
    /// it; a field that takes the address alone still reads it.
    #[test]
    fn a_parameter_that_does_not_decode_refuses_the_code() {
        for payload in [
            format!("ripple:{XRP}?dt=12%"),
            format!("ripple:{XRP}?amount=1&d%zzt=12"),
            format!("ripple:{XRP}?label=%ff"),
        ] {
            let error = read(Chain::Xrp, &payload).unwrap_err().to_string();
            assert!(error.contains("cannot read"), "{payload}: {error}");
            assert_eq!(read_scanned_address(Chain::Xrp, payload).unwrap(), XRP);
        }
        assert!(read(Chain::Xrp, &format!("ripple:{XRP}?dt=12&label=a%20b")).is_ok());
    }

    #[test]
    fn a_destination_tag_or_memo_comes_with_the_address() {
        let xrp = read(Chain::Xrp, &format!("ripple:{XRP}?amount=25&dt=123456")).unwrap();
        assert_eq!(xrp.amount.as_deref(), Some("25"));
        assert_eq!(
            xrp.memo,
            Some(PaymentMemo {
                kind: PaymentMemoKind::DestinationTag,
                value: "123456".into()
            })
        );
        assert!(read(Chain::Xrp, &format!("ripple:{XRP}?dt=tag")).is_err());

        let stellar = "GDRXE2BQUC3AZNPVFSCEZ76NJ3WWL25FYFK6RGZGIEKWE4SOOHSUJUJ6";
        let text = read(
            Chain::Stellar,
            &format!("web+stellar:pay?destination={stellar}&amount=12.5&memo=order%20%2342"),
        )
        .unwrap();
        assert_eq!(text.address, stellar);
        assert_eq!(text.amount.as_deref(), Some("12.5"));
        assert_eq!(
            text.memo,
            Some(PaymentMemo {
                kind: PaymentMemoKind::MemoText,
                value: "order #42".into()
            })
        );
        let id = read(
            Chain::Stellar,
            &format!("web+stellar:pay?destination={stellar}&memo=9001&memo_type=MEMO_ID"),
        )
        .unwrap();
        assert_eq!(id.memo.map(|m| m.kind), Some(PaymentMemoKind::MemoId));
        assert!(
            read(
                Chain::Stellar,
                &format!("web+stellar:pay?destination={stellar}&memo=AAAA&memo_type=MEMO_HASH"),
            )
            .is_err()
        );
        let ton = "UQBVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVR7q";
        let comment = read(
            Chain::Ton,
            &format!("ton://transfer/{ton}?amount=1500000000&text=deposit%20104729"),
        )
        .unwrap();
        assert_eq!(comment.amount.as_deref(), Some("1.5"));
        assert_eq!(
            comment.memo,
            Some(PaymentMemo {
                kind: PaymentMemoKind::Comment,
                value: "deposit 104729".into()
            })
        );
        // A jetton code's amount is in the jetton's units, not nanotons,
        // and is not read as either.
        let jetton = "0:b113a994b5024a16719f69139328eb759596c38a25f59028b146fecdc3621dfe";
        let asked = read_scanned_payment(
            Chain::Ton,
            Some(jetton.into()),
            format!("ton://transfer/{ton}?jetton={jetton}&amount=1000000"),
        )
        .unwrap();
        assert_eq!(asked.amount, None);
        for refused in [
            format!("ton://transfer/{ton}?bin=te6cckEBAQEAAgAAAEysuc0%3D"),
            format!("ton://transfer/{ton}?init=te6cckEBAQEAAgAAAEysuc0%3D&text=x"),
            format!("ton://transfer/{ton}?text={}", "x".repeat(124)),
        ] {
            assert!(read(Chain::Ton, &refused).is_err(), "{refused}");
        }
        // A network without memos ignores the parameter.
        assert_eq!(
            read(Chain::Bitcoin, &format!("bitcoin:{BTC}?memo=x"))
                .unwrap()
                .memo,
            None
        );
    }

    /// A field that takes an address takes a token transfer's recipient, not
    /// its contract, and leaves the amount alone; another network is still
    /// refused.
    #[test]
    fn an_address_field_reads_the_recipient_alone() {
        let transfer = format!("ethereum:{TOKEN}@1/transfer?address={EVM}&uint256=1000000");
        assert_eq!(
            read_scanned_address(Chain::Ethereum, transfer).unwrap(),
            EVM.to_lowercase()
        );
        assert_eq!(
            read_scanned_address(Chain::Bitcoin, format!("bitcoin:{BTC}?amount=1")).unwrap(),
            BTC
        );
        assert!(read_scanned_address(Chain::Ethereum, format!("ethereum:{EVM}@137")).is_err());
        assert!(read_scanned_address(Chain::Ethereum, BTC.into()).is_err());
    }

    /// Every request the receive page can show reads back through the
    /// scanner as the address, amount and memo it was made from.
    #[test]
    fn a_payment_request_reads_back_as_itself() {
        let stellar = "GDRXE2BQUC3AZNPVFSCEZ76NJ3WWL25FYFK6RGZGIEKWE4SOOHSUJUJ6";
        let cases: Vec<(Chain, &str, &str, Option<PaymentMemo>)> = vec![
            (Chain::Bitcoin, BTC, "0.015", None),
            (Chain::Ethereum, EVM, "1.5", None),
            (Chain::Base, EVM, "0.25", None),
            (
                Chain::Xrp,
                XRP,
                "25",
                Some(PaymentMemo {
                    kind: PaymentMemoKind::DestinationTag,
                    value: "123".into(),
                }),
            ),
            (
                Chain::Stellar,
                stellar,
                "12.5",
                Some(PaymentMemo {
                    kind: PaymentMemoKind::MemoText,
                    value: "order #42".into(),
                }),
            ),
            (
                Chain::Stellar,
                stellar,
                "1",
                Some(PaymentMemo {
                    kind: PaymentMemoKind::MemoId,
                    value: "9001".into(),
                }),
            ),
            (
                Chain::Ton,
                "UQBVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVR7q",
                "2.5",
                Some(PaymentMemo {
                    kind: PaymentMemoKind::Comment,
                    value: "deposit 104729 / é".into(),
                }),
            ),
        ];
        for (chain, address, amount, memo) in cases {
            let uri = payment_request_uri(chain, address.into(), Some(amount.into()), memo.clone())
                .unwrap();
            let read = read_scanned_payment(chain, None, uri.clone()).unwrap();
            assert_eq!(read.address, normalize_address(chain, address), "{uri}");
            assert_eq!(read.amount.as_deref(), Some(amount), "{uri}");
            assert_eq!(read.memo, memo, "{uri}");
        }
        // Without an amount the code is the address in the network's scheme.
        assert_eq!(
            payment_request_uri(Chain::Bitcoin, BTC.into(), None, None).unwrap(),
            format!("bitcoin:{BTC}")
        );
    }

    #[test]
    fn a_payment_request_refuses_what_it_cannot_say() {
        // No format other wallets read.
        assert!(!payment_requests_supported(Chain::Tron));
        assert!(payment_request_uri(Chain::Tron, "TQ".into(), Some("1".into()), None).is_err());
        // Not this network's address, no amount above zero, past precision.
        assert!(payment_request_uri(Chain::Ethereum, BTC.into(), Some("1".into()), None).is_err());
        assert!(payment_request_uri(Chain::Bitcoin, BTC.into(), Some("0".into()), None).is_err());
        assert!(
            payment_request_uri(Chain::Bitcoin, BTC.into(), Some("0.000000001".into()), None)
                .is_err()
        );
        // A memo where payments carry none.
        let tag = PaymentMemo {
            kind: PaymentMemoKind::DestinationTag,
            value: "1".into(),
        };
        assert!(
            payment_request_uri(Chain::Bitcoin, BTC.into(), Some("1".into()), Some(tag)).is_err()
        );
    }

    /// ZIP-321's own examples read as the payments they ask for, and its
    /// invalid ones are refused.
    #[test]
    fn zip321_codes_read_as_the_zip_gives_them() {
        let vectors: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/zcash-zip321.json")).unwrap();
        let payment = |value: &serde_json::Value| crate::send::SendPayment {
            address: value["address"].as_str().unwrap().into(),
            amount: value["amount"].as_str().unwrap().into(),
            memo: value["memo"].as_str().map(str::to_string),
        };
        for case in vectors["valid"].as_array().unwrap() {
            let uri = case["uri"].as_str().unwrap();
            let scanned = read(Chain::ZcashTestnet, uri).unwrap();
            let expected: Vec<_> = case["payments"]
                .as_array()
                .unwrap()
                .iter()
                .map(payment)
                .collect();
            let first = &expected[0];
            assert_eq!(scanned.address, first.address, "{uri}");
            assert_eq!(scanned.amount.as_ref(), Some(&first.amount), "{uri}");
            assert_eq!(
                scanned.memo.map(|memo| (memo.kind, memo.value)),
                first
                    .memo
                    .clone()
                    .map(|memo| (PaymentMemoKind::MemoText, memo)),
                "{uri}"
            );
            assert_eq!(scanned.further_payments, expected[1..], "{uri}");
            // The address field reads the first recipient alone.
            assert_eq!(
                read_scanned_address(Chain::ZcashTestnet, uri.into()).unwrap(),
                first.address
            );
            // A testnet code is not a mainnet payment.
            assert!(super::read_scanned_payment(Chain::Zcash, None, uri.into()).is_err());
        }
        for case in vectors["invalid"].as_array().unwrap() {
            let uri = case["uri"].as_str().unwrap();
            assert!(read(Chain::ZcashTestnet, uri).is_err(), "{}", case["why"]);
        }
    }

    /// A Zcash request reads back as itself, its memo in base64url, and
    /// refuses a memo to a transparent recipient; a further payment needs an
    /// amount, and a memo that is not text is refused rather than dropped.
    #[test]
    fn a_zcash_request_is_written_as_zip321() {
        const SAPLING: &str = "ztestsapling10yy2ex5dcqkclhc7z7yrnjq2z6feyjad56ptwlfgmy77dmaqqrl9gyhprdx59qgmsnyfska2kez";
        const TRANSPARENT: &str = "tmEZhbWHTpdKMw5it8YDspUXSMGQyFwovpU";
        let memo = PaymentMemo {
            kind: PaymentMemoKind::MemoText,
            value: "order #42 / é".into(),
        };
        let uri = payment_request_uri(
            Chain::ZcashTestnet,
            SAPLING.into(),
            Some("0.789".into()),
            Some(memo.clone()),
        )
        .unwrap();
        assert_eq!(
            uri,
            format!("zcash:{SAPLING}?amount=0.789&memo=b3JkZXIgIzQyIC8gw6k")
        );
        let scanned = read(Chain::ZcashTestnet, &uri).unwrap();
        assert_eq!(
            (
                scanned.address.as_str(),
                scanned.amount.as_deref(),
                scanned.memo
            ),
            (SAPLING, Some("0.789"), Some(memo.clone()))
        );
        assert_eq!(
            payment_request_uri(Chain::ZcashTestnet, TRANSPARENT.into(), None, None).unwrap(),
            format!("zcash:{TRANSPARENT}")
        );
        assert!(
            payment_request_uri(
                Chain::ZcashTestnet,
                TRANSPARENT.into(),
                Some("1".into()),
                Some(memo)
            )
            .is_err()
        );
        // The scheme is read in any case; Bitcoin does not read a Zcash code.
        assert!(
            read(
                Chain::ZcashTestnet,
                &format!("ZCASH:{TRANSPARENT}?amount=1")
            )
            .is_ok()
        );
        assert!(read(Chain::Bitcoin, &format!("zcash:{BTC}")).is_err());
        assert!(
            read(
                Chain::ZcashTestnet,
                &format!("zcash:?address={TRANSPARENT}&amount=1&address.1={SAPLING}")
            )
            .is_err()
        );
        // A memo whose first byte is 0xFF is not text.
        let binary = zip321::memo_to_base64(
            &zcash_protocol::memo::MemoBytes::from_bytes(&[0xff, 1, 2]).unwrap(),
        );
        assert!(
            read(
                Chain::ZcashTestnet,
                &format!("zcash:{SAPLING}?memo={binary}")
            )
            .is_err()
        );
    }

    #[test]
    fn integers_with_exponents() {
        assert_eq!(integer_with_exponent("1500"), Some(1500));
        assert_eq!(integer_with_exponent("1.5e3"), Some(1500));
        assert_eq!(integer_with_exponent("1.50e1"), Some(15));
        assert_eq!(integer_with_exponent("1.55e1"), None);
        assert_eq!(integer_with_exponent("-1"), None);
        assert_eq!(integer_with_exponent("1e40"), None);
    }
}
