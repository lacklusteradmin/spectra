// Pure-logic helpers backing the send flow: address validation and
// normalization, EVM chain context, risk evaluation.
//
// Every function here is a pure transform with no platform dependencies.

use crate::registry::Chain;
use crate::validation::address::validate_address;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct EvmReceiptClassification {
    pub is_confirmed: bool,
    pub is_failed: bool,
    pub block_number: Option<i64>,
    pub cost: Option<crate::store::EvmReceiptCost>,
}

/// Whether `address` is one a send on `chain` can go to.
#[uniffi::export]
pub fn is_valid_send_address(chain: Chain, address: String) -> bool {
    // Normalized first, as `AddAddressBookEntry` does: on Sui a 64-hex address
    // typed without its `0x` prefix is invalid raw and valid once
    // `AddressNormalization::LowercaseHexPrefixed` has added the prefix.
    // Answering about the normalized form makes the two orders agree by
    // construction, and it is the form that gets stored and sent either way.
    // A silent payment address (BIP-352) is one a Bitcoin send pays, though
    // it names no output of its own.
    validate_address(chain, &normalize_address(chain, &address)).is_valid
        || super::silent_payment::parse(chain, &address).is_some()
}

/// The spelling core stores and sends an address in; it normalizes wherever
/// it resolves or binds a destination.
pub(crate) fn normalize_address(chain: Chain, address: &str) -> String {
    use crate::registry::AddressNormalization;
    let t = address.trim();
    // An EVM address folds to lowercase only once its EIP-55 checksum has
    // been read: lowercasing first discarded the checksum, so every caller
    // that normalizes before validating — a typed destination, an ENS answer,
    // an address book entry — accepted a mistyped mixed-case address, and a
    // send to it reaches an address nobody holds a key for. One that fails
    // stays as typed, which validation then refuses. XDC's `xdc` spelling
    // folds to `0x` here too, a VeChainThor address carries the same
    // checksum, and a Hedera account's HIP-15 checksum is
    // dropped the same way, once read. A Starknet address's checksum case,
    // like EIP-55's, is read before it folds to its padded lowercase.
    if chain.is_evm() || chain.is_vechain() || chain.is_starknet() || chain.is_hedera() {
        let validated = validate_address(chain, t);
        return match validated.normalized_value {
            Some(normalized) if validated.is_valid => normalized,
            _ => t.to_string(),
        };
    }
    match chain.address_normalization() {
        // Bech32 and CashAddr are case-insensitive but written in one case;
        // an all-uppercase form (a QR code's) is the same address, and its
        // lowercase is the canonical spelling. Base58 is case-sensitive, and
        // lowercasing one never yields a valid address, so the check below
        // leaves those untouched.
        AddressNormalization::None => {
            let lower = t.to_ascii_lowercase();
            let all_upper = !t.bytes().any(|b| b.is_ascii_lowercase());
            if all_upper && lower != t && validate_address(chain, &lower).is_valid {
                lower
            } else {
                t.to_string()
            }
        }
        AddressNormalization::Lowercase => t.to_lowercase(),
        AddressNormalization::Uppercase => t.to_ascii_uppercase(),
        AddressNormalization::LowercaseHexPrefixed => {
            let l = t.to_lowercase();
            if l.starts_with("0x") {
                l
            } else {
                format!("0x{l}")
            }
        }
        AddressNormalization::HexFelt => crate::derivation::starknet::parse_felt(t).map_or_else(
            || t.to_lowercase(),
            |felt| crate::derivation::starknet::felt_hex(&felt),
        ),
    }
}

/// Heuristic: does the trimmed input look like an ENS name (`foo.eth`, no
/// spaces, not an 0x-prefixed hex address)?
///
/// Not exported: whether a name is looked up at all is
/// `Chain::resolves_ens_names`, and `WalletService::resolve_send_destination`
/// asks both questions together. A caller that could only ask this one had to
/// supply the other half itself.
pub(crate) fn is_ens_name_candidate(value: &str) -> bool {
    let normalized = value.trim().to_lowercase();
    normalized.ends_with(".eth") && !normalized.contains(' ') && !normalized.starts_with("0x")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EvmRecipientPreflightRequest {
    pub chain_id: crate::registry::Chain,
    pub holding_symbol: String,
    pub token_symbol: Option<String>,
    pub recipient_has_code: Option<bool>,
    pub token_has_code: Option<bool>,
}

/// A reason an EVM send's recipient or token contract looks wrong. Front ends
/// word each one.
///
/// A record with a free-string `code` before, which the app switched on with a
/// `default` that dropped anything it did not know; see
/// [`crate::send::flow::HighRiskSendWarning`] for why that is the wrong shape
/// for a warning.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, uniffi::Enum)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum EvmRecipientPreflightWarning {
    /// The recipient has contract code, so it may not be able to receive
    /// `symbol`.
    RecipientIsContract {
        chain_id: crate::registry::Chain,
        symbol: String,
    },
    /// The recipient's code could not be read.
    RecipientCodeUnknown { chain_id: crate::registry::Chain },
    /// The token contract has no code on this chain.
    TokenContractMissing {
        chain_id: crate::registry::Chain,
        token_symbol: String,
    },
    /// The token contract's code could not be read.
    TokenCodeUnknown {
        chain_id: crate::registry::Chain,
        token_symbol: String,
    },
}

/// Build warning codes for an EVM send's recipient + token contract checks.
/// Swift localizes the codes into user-facing strings.
/// Not exported: `WalletService::evm_recipient_preflight` is the entry point,
/// because the two contract-code probes it needs are core's own network calls.
pub fn evm_recipient_preflight_warnings(
    request: EvmRecipientPreflightRequest,
) -> Vec<EvmRecipientPreflightWarning> {
    let mut warnings = Vec::new();
    let chain_id = request.chain_id;
    match request.recipient_has_code {
        Some(true) => warnings.push(EvmRecipientPreflightWarning::RecipientIsContract {
            chain_id,
            symbol: request.holding_symbol,
        }),
        Some(false) => {}
        None => warnings.push(EvmRecipientPreflightWarning::RecipientCodeUnknown { chain_id }),
    }
    if let Some(token_symbol) = request.token_symbol {
        match request.token_has_code {
            Some(false) => warnings.push(EvmRecipientPreflightWarning::TokenContractMissing {
                chain_id,
                token_symbol,
            }),
            None => warnings.push(EvmRecipientPreflightWarning::TokenCodeUnknown {
                chain_id,
                token_symbol,
            }),
            Some(true) => {}
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ens_candidate_positive() {
        assert!(is_ens_name_candidate("vitalik.eth"));
        assert!(is_ens_name_candidate("  Foo.ETH  "));
    }

    #[test]
    fn ens_candidate_negative() {
        assert!(!is_ens_name_candidate("0xabc.eth"));
        assert!(!is_ens_name_candidate("foo .eth"));
        assert!(!is_ens_name_candidate("foo.com"));
    }
}

// ── FFI: high-risk send evaluation ──────────────────────────────────────────

/// A chain_id + address pair used in the high-risk send evaluation.
#[derive(Debug, Clone)]
pub struct HighRiskChainAddress {
    pub chain_id: crate::registry::Chain,
    pub address: String,
}

/// Typed input for high-risk send evaluation.
#[derive(Debug, Clone)]
pub struct HighRiskSendRequest {
    pub chain_id: crate::registry::Chain,
    pub symbol: String,
    /// Exact decimals.
    pub amount: String,
    pub holding_amount: String,
    pub destination_address: String,
    pub destination_input: String,
    pub used_ens_resolution: bool,
    /// The network of the wallet sending, which a send on another network
    /// contradicts.
    pub wallet_chain_id: Chain,
    pub address_book_entries: Vec<HighRiskChainAddress>,
    pub tx_addresses: Vec<HighRiskChainAddress>,
}

/// A reason a send looks risky. Front ends word each one; which ones exist,
/// and what each carries, are core's.
///
/// An enum, so a new reason is a compile error on every front end that has
/// not worded it — on the screen whose job is to show every reason to stop.
///
/// The serialized form keeps `code` beside each variant's fields, which is
/// what `spectra send quote` prints.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, uniffi::Enum)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum HighRiskSendWarning {
    /// The destination does not parse as an address on `chain`.
    InvalidFormat { chain: Chain },
    /// Neither the address book nor this wallet's history has sent here.
    NewAddress,
    /// An ENS `name` was resolved to `address`.
    EnsResolved { name: String, address: String },
    /// The send is `percent` of the `symbol` holding, at 25% or more.
    LargeSend { percent: u64, symbol: String },
    /// An ENS name on an EVM `chain` whose names do not resolve through ENS.
    EnsOffEthereum { chain: Chain },
    /// The holding's chain is not the wallet's.
    ChainMismatch,
}

#[cfg(test)]
impl HighRiskSendWarning {
    /// A stable name for each warning, for assertions.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidFormat { .. } => "invalid_format",
            Self::NewAddress => "new_address",
            Self::EnsResolved { .. } => "ens_resolved",
            Self::LargeSend { .. } => "large_send",
            Self::EnsOffEthereum { .. } => "ens_off_ethereum",
            Self::ChainMismatch => "chain_mismatch",
        }
    }
}

/// Typed high-risk send evaluation.
///
/// Not exported: `WalletService::high_risk_send_reasons` is the entry point,
/// because the address book and the send history this reads are core's.
pub fn evaluate_high_risk_send_reasons(request: HighRiskSendRequest) -> Vec<HighRiskSendWarning> {
    let chain = request.chain_id;
    let mut warnings: Vec<HighRiskSendWarning> = Vec::new();

    // 1. Address format validation.
    //
    // Asked of the normalized address, because that is the form the store
    // keeps and the send transmits, and `is_valid_send_address` — the other
    // caller of this same question — already asks it that way. This asked the
    // raw string: on Sui a 64-hex address typed without its `0x` is valid once
    // `AddressNormalization::LowercaseHexPrefixed` has added the prefix, so
    // the composer accepted it, the store accepted it, and this stood beside
    // them calling it `invalid_format`. One question, one form, one answer.
    if !is_valid_send_address(chain, request.destination_address.clone()) {
        warnings.push(HighRiskSendWarning::InvalidFormat { chain });
    }

    // The chain's own normalization is the comparison form, and nothing more
    // is applied on top of it. A blanket `to_lowercase()` stood here: correct
    // for the chains whose rule is already `Lowercase`, and wrong for every
    // chain whose rule is `None` — "case and shape are significant", as
    // `AddressNormalization` puts it. On Bitcoin and Solana two base58 strings
    // differing only in case are two different addresses, so folding them
    // together let a lookalike of an address in the book pass as one already
    // seen, and the `new_address` warning — the one that catches a swapped
    // destination — did not fire.
    let norm_dest = normalize_address(chain, &request.destination_address);

    // 2. New address detection.
    let has_address_book = request
        .address_book_entries
        .iter()
        .any(|e| e.chain_id == chain && normalize_address(chain, &e.address) == norm_dest);
    let has_tx_history = request
        .tx_addresses
        .iter()
        .any(|e| e.chain_id == chain && normalize_address(chain, &e.address) == norm_dest);
    if !has_address_book && !has_tx_history {
        warnings.push(HighRiskSendWarning::NewAddress);
    }

    // 3. ENS resolution warning.
    if request.used_ens_resolution {
        warnings.push(HighRiskSendWarning::EnsResolved {
            name: request.destination_input.clone(),
            address: request.destination_address.clone(),
        });
    }

    // 4. Large send percentage (≥25 % of holding balance).
    // A share shown as a whole percent: approximate on purpose, from exact
    // amounts.
    let holding = crate::amount::decimal::to_f64(&request.holding_amount);
    if holding > 0.0 {
        let ratio = crate::amount::decimal::to_f64(&request.amount) / holding;
        if ratio >= 0.25 {
            let pct = (ratio * 100.0).round() as u64;
            warnings.push(HighRiskSendWarning::LargeSend {
                percent: pct,
                symbol: request.symbol.clone(),
            });
        }
    }

    // 5. ENS resolves on Ethereum; on another EVM chain the address a name
    // resolved to is worth a second look. No check guesses a family from a
    // destination's first letters: every caller has had the destination
    // accepted by the chain's own address rule first, so such a guess could
    // only flag valid input — an ENS name, or a Solana address beginning `T`.
    if chain.is_evm()
        && chain.mainnet_counterpart() != Chain::Ethereum
        && is_ens_name_candidate(&request.destination_input.to_lowercase())
    {
        warnings.push(HighRiskSendWarning::EnsOffEthereum { chain });
    }

    // 6. Wallet-chain context mismatch.
    if request.wallet_chain_id != chain {
        warnings.push(HighRiskSendWarning::ChainMismatch);
    }

    warnings
}

// ── Chain predicates ──────────────────────────────────────────────

// A nonempty `eth_getCode` result (anything other than "0x" or "0x0")
// indicates deployed bytecode.

pub fn evm_has_contract_code(code: String) -> bool {
    let trimmed = code.trim();
    !trimmed.is_empty()
        && !trimmed.eq_ignore_ascii_case("0x")
        && !trimmed.eq_ignore_ascii_case("0x0")
}

#[derive(Debug, Clone)]
pub struct EvmReplacementFeeBump {
    pub max_fee_gwei: String,
    pub priority_fee_gwei: String,
}

/// Fees for a replacement of a transaction that offered `pending`: each 20%
/// over the pending transaction's, rounded up to a whole wei, and never below
/// the network's current estimate or 0.1 gwei. A node refuses a replacement
/// that does not raise both fees by its minimum bump (10% on geth), however
/// the market moved since. `None` when an estimate is not a gwei decimal.
pub fn evm_replacement_fee_bump(
    estimate_max_fee_gwei: &str,
    estimate_priority_fee_gwei: &str,
    pending: &crate::api::evm_json_rpc::EvmFeeEstimate,
) -> Option<EvmReplacementFeeBump> {
    const FLOOR_WEI: u128 = 100_000_000;
    let bump = |estimate_gwei: &str, pending_wei: u128| -> Option<String> {
        let estimate = crate::amount::decimal::to_units(estimate_gwei, 9)?;
        let bumped = pending_wei.checked_mul(12)?.div_ceil(10);
        Some(crate::amount::decimal::from_units(
            bumped.max(estimate).max(FLOOR_WEI),
            9,
        ))
    };
    Some(EvmReplacementFeeBump {
        max_fee_gwei: bump(estimate_max_fee_gwei, pending.max_fee_per_gas_wei)?,
        priority_fee_gwei: bump(estimate_priority_fee_gwei, pending.priority_fee_wei)?,
    })
}

#[cfg(test)]
mod flow_helpers_tests {
    use super::*;
    use crate::api::evm_json_rpc::EvmFeeEstimate;

    /// The validator is the registry's, so every mainnet has addresses the
    /// send flow accepts.
    #[test]
    fn every_evm_chain_accepts_an_evm_address() {
        let evm = "0x9858EfFD232B4033E47d90003D41EC34EcaEda94";
        for chain in crate::registry::Chain::mainnets().filter(|c| c.is_evm()) {
            assert!(
                is_valid_send_address(chain, evm.to_string()),
                "{chain} must accept a valid EVM address"
            );
        }

        // Still rejects what it should.
        assert!(!is_valid_send_address(
            crate::registry::Chain::Polygon,
            "not-an-address".to_string()
        ));
    }

    #[test]
    fn evm_has_contract_code_variants() {
        assert!(!evm_has_contract_code("0x".to_string()));
        assert!(!evm_has_contract_code("0X0".to_string()));
        assert!(!evm_has_contract_code("   0x ".to_string()));
        assert!(!evm_has_contract_code(String::new()));
        assert!(evm_has_contract_code("0x60806040".to_string()));
    }

    fn pending(max_fee_gwei: &str, priority_fee_gwei: &str) -> EvmFeeEstimate {
        EvmFeeEstimate {
            max_fee_per_gas_wei: crate::amount::decimal::to_units(max_fee_gwei, 9).unwrap(),
            priority_fee_wei: crate::amount::decimal::to_units(priority_fee_gwei, 9).unwrap(),
        }
    }

    #[test]
    fn evm_bump_refuses_what_is_not_a_fee() {
        let fees = pending("1", "1");
        assert!(evm_replacement_fee_bump(" ", "2", &fees).is_none());
        assert!(evm_replacement_fee_bump("1.0000000001", "2", &fees).is_none());
    }

    /// Each fee is 20% over the pending transaction's, to the wei, even when
    /// the network's estimate has fallen below it since. (The bump was taken
    /// over a fresh estimate, so after the market fell a replacement offered
    /// less than its node's minimum bump and was refused.)
    #[test]
    fn evm_bump_is_over_the_pending_fees() {
        let r = evm_replacement_fee_bump("2", "1", &pending("5.0", "2.5")).unwrap();
        assert_eq!(r.max_fee_gwei, "6");
        assert_eq!(r.priority_fee_gwei, "3");
        // 20% of 1 wei rounds up, never down to the same fee.
        let r = evm_replacement_fee_bump("1", "1", &pending("1.000000001", "1.000000001")).unwrap();
        assert_eq!(r.max_fee_gwei, "1.200000002");
    }

    /// An estimate above the bumped fee is what the replacement offers.
    #[test]
    fn evm_bump_never_falls_below_the_estimate() {
        let r = evm_replacement_fee_bump("40", "4", &pending("10", "1")).unwrap();
        assert_eq!(r.max_fee_gwei, "40");
        assert_eq!(r.priority_fee_gwei, "4");
    }

    #[test]
    fn evm_bump_respects_floor() {
        let r = evm_replacement_fee_bump("0.01", "0.01", &pending("0.01", "0.01")).unwrap();
        assert_eq!(r.max_fee_gwei, "0.1");
        assert_eq!(r.priority_fee_gwei, "0.1");
    }
}

#[cfg(test)]
mod validating_and_normalising_cannot_disagree {
    use super::{
        HighRiskSendRequest, evaluate_high_risk_send_reasons, is_valid_send_address,
        normalize_address,
    };
    use crate::registry::Chain;

    fn high_risk_codes(chain_id: crate::registry::Chain, destination: &str) -> Vec<String> {
        evaluate_high_risk_send_reasons(HighRiskSendRequest {
            chain_id,
            symbol: "SUI".to_string(),
            amount: "1".into(),
            holding_amount: "1000".into(),
            destination_address: destination.to_string(),
            destination_input: destination.to_string(),
            used_ens_resolution: false,
            wallet_chain_id: chain_id,
            address_book_entries: vec![],
            tx_addresses: vec![],
        })
        .into_iter()
        .map(|warning| warning.code().to_string())
        .collect()
    }

    /// A VeChainThor address is read with its EIP-55 checksum before it
    /// folds to lowercase, as an EVM one is. Folded first, one with a
    /// letter's case changed, which is what a mistyped or corrupted address
    /// looks like, passed as valid, and VET sent to it is lost.
    #[test]
    fn a_vechain_address_keeps_its_checksum_until_it_is_read() {
        let valid = "0x742d35Cc6634C0532925a3b844Bc454e4438f44e";
        let corrupted = "0x742d35cC6634C0532925a3b844Bc454e4438f44e";
        for chain in [Chain::Vechain, Chain::Ethereum] {
            assert!(is_valid_send_address(chain, valid.into()), "{chain}");
            assert_eq!(normalize_address(chain, valid), valid.to_lowercase());
            assert!(!is_valid_send_address(chain, corrupted.into()), "{chain}");
            assert_eq!(normalize_address(chain, corrupted), corrupted);
            assert!(
                high_risk_codes(chain, corrupted).contains(&"invalid_format".to_string()),
                "{chain}"
            );
        }
    }

    /// The third caller of the same question: the high-risk check validates
    /// the normalised address, as the composer and the store do. Both orders,
    /// one answer.
    #[test]
    fn the_high_risk_check_asks_the_same_question_the_composer_does() {
        let bare = "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef";
        for form in [
            bare.to_string(),
            normalize_address(crate::registry::Chain::Sui, bare),
        ] {
            assert!(is_valid_send_address(
                crate::registry::Chain::Sui,
                form.clone()
            ));
            assert!(
                !high_risk_codes(crate::registry::Chain::Sui, &form)
                    .contains(&"invalid_format".to_string()),
                "{form} validates but was flagged invalid_format"
            );
        }
    }

    /// Case folding is the chain's decision, not this comparison's.
    ///
    /// A blanket `to_lowercase()` sat on top of `normalize_address` here. On
    /// EVM that is a no-op — the rule is already `Lowercase` — but on a chain
    /// whose rule is `None` it makes two different base58 addresses compare
    /// equal, so an address that merely *looks* like one in the book passed as
    /// already-seen and the `new_address` warning did not fire.
    #[test]
    fn a_case_sensitive_chain_does_not_fold_a_lookalike_into_a_known_address() {
        use super::{HighRiskChainAddress, HighRiskSendRequest};

        // A real Solana address, and the same string with one letter recased —
        // a different address, and base58 says so.
        let known = "9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM";
        let lookalike = "9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWm";
        assert_ne!(known, lookalike);

        let codes = |destination: &str| {
            evaluate_high_risk_send_reasons(HighRiskSendRequest {
                chain_id: crate::registry::Chain::Solana,
                symbol: "SOL".to_string(),
                amount: "1".into(),
                holding_amount: "1000".into(),
                destination_address: destination.to_string(),
                destination_input: destination.to_string(),
                used_ens_resolution: false,
                wallet_chain_id: crate::registry::Chain::Solana,
                address_book_entries: vec![HighRiskChainAddress {
                    chain_id: crate::registry::Chain::Solana,
                    address: known.to_string(),
                }],
                tx_addresses: vec![],
            })
            .into_iter()
            .map(|warning| warning.code().to_string())
            .collect::<Vec<_>>()
        };

        assert!(
            !codes(known).contains(&"new_address".to_string()),
            "the address in the book is not a new address"
        );
        assert!(
            codes(lookalike).contains(&"new_address".to_string()),
            "a different address that differs only in case is still a new address"
        );
    }

    /// The chains that *do* fold case keep folding it: this is the registry's
    /// rule being applied, not case sensitivity being imposed everywhere.
    #[test]
    fn an_evm_address_still_matches_the_book_in_any_case() {
        use super::{HighRiskChainAddress, HighRiskSendRequest};

        let stored = "0x742d35Cc6634C0532925a3b844Bc454e4438f44e";
        let typed = stored.to_uppercase().replace("0X", "0x");
        assert_ne!(stored, typed);

        let codes = evaluate_high_risk_send_reasons(HighRiskSendRequest {
            chain_id: crate::registry::Chain::Ethereum,
            symbol: "ETH".to_string(),
            amount: "1".into(),
            holding_amount: "1000".into(),
            destination_address: typed.clone(),
            destination_input: typed,
            used_ens_resolution: false,
            wallet_chain_id: crate::registry::Chain::Ethereum,
            address_book_entries: vec![HighRiskChainAddress {
                chain_id: crate::registry::Chain::Ethereum,
                address: stored.to_string(),
            }],
            tx_addresses: vec![],
        })
        .into_iter()
        .map(|warning| warning.code().to_string())
        .collect::<Vec<_>>();

        assert!(
            !codes.contains(&"new_address".to_string()),
            "EVM folds case, so this is the address already in the book: {codes:?}"
        );
    }

    /// It still says so when the address really is malformed.
    #[test]
    fn a_malformed_destination_is_still_flagged() {
        assert!(
            high_risk_codes(crate::registry::Chain::Sui, "definitely-not-an-address")
                .contains(&"invalid_format".to_string())
        );
    }

    /// The order a caller happens to use must not change the answer.
    ///
    /// `AddAddressBookEntry` normalizes and then validates; every Swift caller
    /// validated the raw string. On Sui those disagreed — a 64-hex address
    /// typed without its `0x` prefix is invalid raw and valid once
    /// `LowercaseHexPrefixed` has added the prefix — so the composer and the
    /// address book refused what the store would have accepted.
    #[test]
    fn a_sui_address_without_its_prefix_is_accepted_either_way() {
        let bare = "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef";
        let normalized = normalize_address(crate::registry::Chain::Sui, bare);
        assert!(normalized.starts_with("0x"), "{normalized}");
        assert!(is_valid_send_address(
            crate::registry::Chain::Sui,
            bare.to_string()
        ));
        assert!(is_valid_send_address(
            crate::registry::Chain::Sui,
            normalized
        ));
    }

    /// Every chain, both orders, one answer. Whitespace and case are part of
    /// what normalizing settles, so they are in the input here.
    #[test]
    fn no_chain_answers_differently_before_and_after_normalising() {
        for chain in Chain::mainnets() {
            for sample in [
                "  0x742d35Cc6634C0532925a3b844Bc454e4438f44e  ",
                "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef",
                "not-an-address",
                "",
            ] {
                let direct = is_valid_send_address(chain, sample.to_string());
                let after = is_valid_send_address(chain, normalize_address(chain, sample));
                assert_eq!(
                    direct, after,
                    "{chain} answers {direct} for {sample:?} and {after} once normalized"
                );
            }
        }
    }
}

#[cfg(test)]
mod high_risk_warning_shape {
    use super::{HighRiskSendRequest, HighRiskSendWarning, evaluate_high_risk_send_reasons};
    use crate::registry::Chain;

    fn warnings(chain_id: crate::registry::Chain, destination: &str) -> Vec<HighRiskSendWarning> {
        evaluate_high_risk_send_reasons(HighRiskSendRequest {
            chain_id,
            symbol: "X".to_string(),
            amount: "1".into(),
            holding_amount: "1000".into(),
            destination_address: destination.to_string(),
            destination_input: destination.to_string(),
            used_ens_resolution: false,
            wallet_chain_id: chain_id,
            address_book_entries: vec![],
            tx_addresses: vec![],
        })
    }

    /// Another network's address fails the chain's own address rule, and the
    /// chain it was raised on travels with the reason rather than being in
    /// its name.
    #[test]
    fn another_networks_address_is_an_invalid_format_that_names_its_chain() {
        for chain in [Chain::Tron, Chain::Solana, Chain::Xrp, Chain::Monero] {
            assert!(
                warnings(chain, "0x1111111111111111111111111111111111111111")
                    .contains(&HighRiskSendWarning::InvalidFormat { chain }),
                "{chain} did not flag an EVM-shaped destination"
            );
        }
    }

    /// The code stays in the serialized form beside the variant's fields.
    #[test]
    fn a_warning_serializes_with_its_code() {
        let warning = HighRiskSendWarning::LargeSend {
            percent: 40,
            symbol: "BTC".to_string(),
        };
        assert_eq!(
            serde_json::to_value(&warning).unwrap(),
            serde_json::json!({"code": "large_send", "percent": 40, "symbol": "BTC"})
        );
        assert_eq!(warning.code(), "large_send");
    }
}
