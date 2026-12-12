//! Built-in token registry.
//!
//! The source of truth is `core/data/tokens.toml` and, for the faucet coins,
//! `core/data/testnet-tokens.toml` — both embedded at compile time, and which
//! file a token sits in is checked against its networks. Call [`list_token_deployments`]
//! to get typed token entries for a given chain id string (or all chains when
//! the empty string `""` is passed), and [`built_in_known_tokens`] for one
//! entry per token with what it is and every network it is on.

use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

// Embedded at compile time — no bundle dependency at runtime.
static TOKENS_TOML: &str = include_str!("../../data/tokens.toml");
static TESTNET_TOKENS_TOML: &str = include_str!("../../data/testnet-tokens.toml");

/// Parse both tables and refuse dangling or ambiguous token references.
fn parse_token_file(file: &str) -> Result<TomlFile, String> {
    let parsed: TomlFile = toml::from_str(file).map_err(|e| e.to_string())?;
    let mut token_ids = std::collections::HashSet::new();
    for token in &parsed.tokens {
        if token.id.is_empty() || !token_ids.insert(token.id.as_str()) {
            return Err(format!("empty or duplicate token id {:?}", token.id));
        }
        let mut tags = token.tags.clone();
        tags.sort_unstable();
        tags.dedup();
        if tags.len() != token.tags.len() {
            return Err(format!("token {} repeats a tag", token.id));
        }
    }
    let mut deployed = std::collections::HashSet::new();
    for deployment in &parsed.deployments {
        if !token_ids.contains(deployment.token_id.as_str()) {
            return Err(format!(
                "unknown deployment token_id {:?}",
                deployment.token_id
            ));
        }
        deployed.insert(deployment.token_id.as_str());
    }
    for token in &parsed.tokens {
        if !deployed.contains(token.id.as_str()) {
            return Err(format!("token {} has no deployment", token.id));
        }
    }
    Ok(parsed)
}

fn embedded_token_file(file: &str, source: &str) -> TomlFile {
    parse_token_file(file)
        .unwrap_or_else(|e| panic!("{source} is embedded at compile time and must be valid: {e}"))
}

// ── Parsed TOML shape

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TomlFile {
    tokens: Vec<TomlToken>,
    deployments: Vec<TomlDeployment>,
}

/// Asset identity, independent of where it is deployed.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TomlToken {
    id: String,
    symbol: String,
    name: String,
    coingecko_id: String,
    coinpaprika_id: String,
    color: crate::catalog::chains::CatalogColor,
    artwork_name: String,
    tags: Vec<TokenTag>,
    /// What the coin is, for a reader. Required on a mainnet token; a test
    /// coin has none.
    #[serde(default)]
    description: String,
    /// How its supply is bounded, where the coin has a model to state.
    #[serde(default)]
    supply: String,
}

/// Where it lives, and what is true only there. Its catalog id is those facts
/// spelled one way, so the file does not carry one.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TomlDeployment {
    token_id: String,
    chain_id: crate::registry::Chain,
    /// The protocol a token is; absent for the network's own coin.
    #[serde(default)]
    standard: Option<crate::registry::TokenStandard>,
    #[serde(default)]
    contract: String,
    decimals: u32,
}

/// What kind of coin a token is, from a closed list.
///
/// A misspelt tag fails when the file loads instead of becoming a filter of
/// its own.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, uniffi::Enum,
)]
#[serde(rename_all = "lowercase")]
pub enum TokenTag {
    Stablecoin,
    Meme,
}

impl TokenTag {
    pub const ALL: [TokenTag; 2] = [TokenTag::Stablecoin, TokenTag::Meme];

    /// The spelling `tokens.toml` and the CLI use.
    pub fn as_str(self) -> &'static str {
        match self {
            TokenTag::Stablecoin => "stablecoin",
            TokenTag::Meme => "meme",
        }
    }
}

/// Every token tag, in the order a filter shows them.
#[uniffi::export]
pub fn list_token_tags() -> Vec<TokenTag> {
    TokenTag::ALL.to_vec()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct TokenDeploymentEntry {
    pub deployment_id: String,
    pub token_id: String,
    pub chain_id: crate::registry::Chain,
    pub name: String,
    pub symbol: String,
    /// The protocol a token is; `None` for the network's own coin, which has
    /// no `contract` either.
    pub token_standard: Option<crate::registry::TokenStandard>,
    pub contract: String,
    pub coingecko_id: String,
    pub coinpaprika_id: String,
    pub decimals: u32,
    pub tags: Vec<TokenTag>,
    /// `None` for a token the user added: the catalog has no colour for it.
    pub color: Option<crate::catalog::chains::CatalogColor>,
    pub artwork_name: String,
}

impl TokenDeploymentEntry {
    /// A zero-balance holding of this deployment.
    pub fn holding_template(&self) -> crate::store::wallet_domain::AssetHolding {
        crate::store::wallet_domain::AssetHolding {
            id: String::new(),
            name: self.name.clone(),
            symbol: self.symbol.clone(),
            coingecko_id: self.coingecko_id.clone(),
            chain_id: self.chain_id,
            token_standard: self.token_standard,
            contract_address: (!self.contract.is_empty()).then(|| self.contract.clone()),
            amount: "0".to_string(),
        }
        .identified()
    }

    pub fn is_native(&self) -> bool {
        self.token_standard.is_none()
    }
    pub fn matches_holding(&self, holding: &crate::store::wallet_domain::AssetHolding) -> bool {
        (self.is_native() || !self.contract.trim().is_empty())
            && self.chain_id == holding.chain_id
            && normalize_token_identifier(Some(self.contract.clone()), self.chain_id)
                == holding
                    .contract_address
                    .clone()
                    .and_then(|c| normalize_token_identifier(Some(c), holding.chain_id))
            && self.is_native() == holding.is_native()
            && self.token_standard == holding.token_standard
    }
}

// ── Static catalog

/// Both token files as written, parsed once: the deployments and the token
/// identities, prose included, are read from the same parse.
static FILES: LazyLock<(TomlFile, TomlFile)> = LazyLock::new(|| {
    (
        embedded_token_file(TOKENS_TOML, "tokens.toml"),
        embedded_token_file(TESTNET_TOKENS_TOML, "testnet-tokens.toml"),
    )
});

static CATALOG: LazyLock<Vec<TokenDeploymentEntry>> =
    LazyLock::new(|| load_catalog(&FILES.0, &FILES.1));

fn load_catalog(mainnet: &TomlFile, testnet: &TomlFile) -> Vec<TokenDeploymentEntry> {
    let mut identities = std::collections::HashSet::new();
    let mut protocol_identifiers = std::collections::HashSet::new();
    let files = [(mainnet, "mainnet"), (testnet, "testnet")];
    let mut tokens_by_id = std::collections::HashMap::new();
    for (file, environment) in &files {
        for token in &file.tokens {
            assert!(
                tokens_by_id.insert(token.id.as_str(), token).is_none(),
                "duplicate token id {}",
                token.id
            );
            // A mainnet coin says what it is; a test coin is its mainnet's
            // coin at no value and says nothing of its own.
            if *environment == "mainnet" {
                assert!(
                    !token.description.trim().is_empty(),
                    "token {} has no description",
                    token.id
                );
            } else {
                assert!(
                    token.description.is_empty() && token.supply.is_empty(),
                    "testnet token {} has a description",
                    token.id
                );
            }
        }
    }
    files
        .iter()
        .flat_map(|(file, environment)| file.deployments.iter().map(move |d| (*environment, d)))
        .map(|(environment, d)| {
            let t = tokens_by_id[d.token_id.as_str()];
            let network = crate::catalog::chains::declared(d.chain_id);
            let contract = match d.standard {
                None => {
                    assert!(
                        d.contract.is_empty(),
                        "native deployment {} has a contract",
                        d.token_id
                    );
                    String::new()
                }
                Some(standard) => validate_protocol_identifier(d.chain_id, standard, &d.contract)
                    .unwrap_or_else(|e| panic!("invalid deployment {}: {e}", d.token_id)),
            };
            // Derived, not declared: an id written beside the facts it
            // restates can disagree with them, and the file spelled 268 of
            // them for the build to check character by character.
            let id = deployment_id(d.chain_id, d.standard, &contract);
            assert!(
                identities.insert(id.clone()),
                "duplicate deployment id {id}"
            );
            assert!(d.decimals <= 38, "unsupported deployment precision");
            // Which file a token is in is a claim about its networks, so the
            // networks are what settles it.
            let network_environment = if network.mainnet.is_some() {
                "testnet"
            } else {
                "mainnet"
            };
            assert_eq!(
                network_environment, environment,
                "{id} is in the wrong token file"
            );
            assert!(
                environment != "testnet"
                    || (t.coingecko_id.is_empty() && t.coinpaprika_id.is_empty()),
                "testnet token has market identity"
            );
            assert!(
                environment != "testnet" || t.name.starts_with("Test "),
                "testnet token {} is not named as a test coin",
                t.id
            );
            if d.standard.is_some() {
                assert!(
                    protocol_identifiers.insert((
                        d.chain_id,
                        normalize_token_identifier(Some(d.contract.clone()), d.chain_id)
                    )),
                    "duplicate protocol identifier on {}: {}",
                    d.chain_id,
                    d.contract
                );
            }
            TokenDeploymentEntry {
                deployment_id: id,
                token_id: t.id.clone(),
                chain_id: d.chain_id,
                name: t.name.clone(),
                symbol: t.symbol.clone(),
                token_standard: d.standard,
                contract,
                coingecko_id: t.coingecko_id.clone(),
                coinpaprika_id: t.coinpaprika_id.clone(),
                decimals: d.decimals,
                tags: t.tags.clone(),
                color: Some(t.color),
                artwork_name: t.artwork_name.clone(),
            }
        })
        .collect()
}

/// Resolve an explicitly registered deployment, without guessing from a ticker.
pub fn deployment(id: &str) -> Option<&'static TokenDeploymentEntry> {
    CATALOG.iter().find(|t| t.deployment_id == id)
}

// ── Public API

/// Token entries on `chain`, or on every chain for `None`.
pub fn list_token_deployments(chain: Option<crate::registry::Chain>) -> Vec<TokenDeploymentEntry> {
    CATALOG
        .iter()
        .filter(|t| chain.is_none_or(|chain| t.chain_id == chain))
        .cloned()
        .collect()
}

/// Return a reference to the static catalog slice.
pub fn catalog() -> &'static [TokenDeploymentEntry] {
    &CATALOG
}

/// One token as Known Tokens lists it: what it is and every network it is on,
/// its native deployments among them.
#[derive(Debug, Clone, PartialEq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct KnownToken {
    pub token_id: String,
    pub name: String,
    pub symbol: String,
    pub coingecko_id: String,
    pub coinpaprika_id: String,
    /// `None` for a token the user added: the catalog has no colour for it.
    pub color: Option<crate::catalog::chains::CatalogColor>,
    pub artwork_name: String,
    pub tags: Vec<TokenTag>,
    /// What the coin is; empty for a test coin and for a token the user added.
    pub description: String,
    /// How its supply is bounded; empty where the catalog states no model.
    pub supply: String,
    /// The catalog ships it; the user cannot edit or delete it.
    pub is_built_in: bool,
    /// In the order the catalog lists them, the token's home network first.
    pub deployments: Vec<TokenDeploymentEntry>,
}

impl KnownToken {
    /// A token the user added: one deployment, and nothing the catalog says.
    pub fn custom(token: TokenDeploymentEntry) -> Self {
        Self {
            token_id: token.token_id.clone(),
            name: token.name.clone(),
            symbol: token.symbol.clone(),
            coingecko_id: token.coingecko_id.clone(),
            coinpaprika_id: token.coinpaprika_id.clone(),
            color: token.color,
            artwork_name: token.artwork_name.clone(),
            tags: token.tags.clone(),
            description: String::new(),
            supply: String::new(),
            is_built_in: false,
            deployments: vec![token],
        }
    }
}

static KNOWN: LazyLock<Vec<KnownToken>> = LazyLock::new(|| {
    let mut deployments: std::collections::HashMap<&str, Vec<TokenDeploymentEntry>> =
        std::collections::HashMap::new();
    // A contract deployment on a network that cannot host tokens is a data
    // mistake, and leaving it out is how it stays one.
    for entry in CATALOG
        .iter()
        .filter(|entry| entry.is_native() || entry.chain_id.hosts_tokens())
    {
        deployments
            .entry(entry.token_id.as_str())
            .or_default()
            .push(entry.clone());
    }
    let mut known: Vec<KnownToken> = FILES
        .0
        .tokens
        .iter()
        .chain(&FILES.1.tokens)
        .filter_map(|token| {
            Some(KnownToken {
                token_id: token.id.clone(),
                name: token.name.clone(),
                symbol: token.symbol.clone(),
                coingecko_id: token.coingecko_id.clone(),
                coinpaprika_id: token.coinpaprika_id.clone(),
                color: Some(token.color),
                artwork_name: token.artwork_name.clone(),
                tags: token.tags.clone(),
                description: token.description.clone(),
                supply: token.supply.clone(),
                is_built_in: true,
                deployments: deployments.remove(token.id.as_str())?,
            })
        })
        .collect();
    known.sort_by(|lhs, rhs| {
        lhs.symbol
            .cmp(&rhs.symbol)
            .then_with(|| lhs.token_id.cmp(&rhs.token_id))
    });
    known
});

/// Every token the catalog ships, test coins and native coins included, by
/// symbol and then token id.
pub fn built_in_known_tokens() -> &'static [KnownToken] {
    &KNOWN
}

// ── Token-id + endpoint URL normalization helpers ─────────────────

// Pure token-identifier + endpoint normalization helpers (string munging,
// URL validation, CSV parsing). No mutable state — testable in isolation.

/// Strip leading zeros from a `0x…` hex string, keeping at least one digit.
/// Returns the value unchanged if it doesn't start with `0x`.
fn strip_hex_leading_zeros(value: &str) -> String {
    if !value.starts_with("0x") {
        return value.to_string();
    }
    let hex_part = &value[2..];
    let significant: String = hex_part.chars().skip_while(|c| *c == '0').collect();
    format!(
        "0x{}",
        if significant.is_empty() {
            "0"
        } else {
            &significant
        }
    )
}

/// Canonicalize a `0x…` hex string: strip leading zeroes, keep at least one.
/// Unchanged if the prefix is not `0x`.
/// Internal: `normalize_aptos_token_identifier` calls it. Exported until its
/// Swift forwarder turned out to have no caller.
pub(crate) fn canonical_aptos_hex_address(value: String) -> String {
    strip_hex_leading_zeros(&value.to_ascii_lowercase())
}

/// Normalize an Aptos coin-type / identifier string: preserve type case, rewrite
/// every `0x…` hex run in place with [`canonical_aptos_hex_address`].
/// Internal: `normalize_token_identifier` is the one entry point, and it
/// dispatches here by chain.
pub(crate) fn normalize_aptos_token_identifier(value: String) -> String {
    let trimmed = value.trim().to_string();
    let first = trimmed.split("::").next().unwrap_or_default();
    let body = first
        .strip_prefix("0x")
        .or_else(|| first.strip_prefix("0X"))
        .unwrap_or(first);
    let trimmed =
        if !body.is_empty() && body.len() <= 64 && body.bytes().all(|b| b.is_ascii_hexdigit()) {
            format!(
                "{}{}",
                canonical_aptos_hex_address(format!("0x{body}")),
                &trimmed[first.len()..]
            )
        } else {
            trimmed
        };
    // An identifier is ASCII, and everything below indexes it by byte. Handing
    // back anything else untouched is what keeps those indices sound — and it
    // is why the copy loop can move one byte at a time without re-encoding.
    // Copying bytes as `char` did the Latin-1 thing to any multi-byte sequence
    // that reached it, silently rewriting the identifier rather than refusing.
    if !trimmed.is_ascii() || trimmed.is_empty() {
        return trimmed;
    }
    let bytes = trimmed.as_bytes();
    let mut out = String::with_capacity(trimmed.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"0x") {
            let start = i;
            let mut end = i + 2;
            while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                end += 1;
            }
            out.push_str(&canonical_aptos_hex_address(
                trimmed[start..end].to_string(),
            ));
            i = end;
        } else {
            // A slice, not a byte cast: correct by construction for the ASCII
            // this function has already established, and a compile error
            // rather than a corruption if that ever stops being true.
            out.push_str(&trimmed[i..i + 1]);
            i += 1;
        }
    }
    out
}

/// Canonicalize just a Sui package identifier: `0x…` with trimmed zeroes.
/// Internal: `normalize_sui_token_identifier` calls it.
pub(crate) fn normalize_sui_package_component(value: String) -> String {
    strip_hex_leading_zeros(&value.to_ascii_lowercase())
}

/// Normalize a Sui token identifier: preserve type case, split on `::`, canonicalize
/// the first (package) component, rejoin.
/// Internal: see `normalize_aptos_token_identifier`.
pub(crate) fn normalize_sui_token_identifier(value: String) -> String {
    let trimmed = value.trim().to_string();
    if trimmed.is_empty() {
        return String::new();
    }
    let parts: Vec<&str> = trimmed.split("::").collect();
    let first = match parts.first() {
        Some(p) => *p,
        None => return trimmed,
    };
    let normalized_package = normalize_sui_package_component(first.to_string());
    if parts.len() <= 1 {
        return normalized_package;
    }
    let mut out = normalized_package;
    for rest in &parts[1..] {
        out.push_str("::");
        out.push_str(rest);
    }
    out
}

/// Validate the deployment's own standard and identifier together. A chain's
/// protocol set is a capability, never a replacement for protocol identity.
pub fn validate_protocol_identifier(
    chain: crate::registry::Chain,
    standard: crate::registry::TokenStandard,
    identifier: &str,
) -> Result<String, crate::error::SpectraBridgeError> {
    use crate::error::SpectraBridgeError as E;
    use crate::registry::TokenStandard as S;
    if !chain.allows_token_standard(standard) {
        return Err(E::invalid("token protocol does not belong to network"));
    }
    let identifier = normalize_token_identifier(Some(identifier.into()), chain)
        .ok_or_else(|| E::invalid("protocol token requires an identifier"))?;
    let result = match standard {
        S::TrustLineToken => {
            return Ok(crate::registry::xrpl_amount::XrplIssue::parse(&identifier)?.identifier());
        }
        S::StellarAsset => {
            return Ok(
                crate::registry::stellar_asset::StellarAsset::parse(&identifier)?.identifier(),
            );
        }
        S::CardanoNativeToken | S::Cip113 => {
            return Ok(
                crate::registry::cardano_asset::CardanoAssetId::parse(&identifier)?.identifier(),
            );
        }
        // A contract, mint or account: an address on the token's own network.
        S::Erc20 | S::Bep20 | S::Arc20 | S::Spl | S::Trc20 | S::Tep74 | S::Nep141 | S::Vip180 => {
            crate::validation::address::validate_address(chain, &identifier)
        }
        // A fungible asset's metadata object, by its address alone. Unlike a
        // recipient it may be written without its leading zeros: the node
        // reads either spelling as the same object.
        S::Aip21 if identifier.contains("::") => {
            return Err(E::invalid("invalid token identifier for protocol"));
        }
        S::Aip21 => crate::validation::address::validate_aptos_token_type(&identifier),
        S::Trc10 => {
            let id = identifier
                .parse::<i64>()
                .ok()
                .filter(|id| *id > 0 && id.to_string() == identifier)
                .ok_or_else(|| E::invalid("invalid TRC-10 token ID"))?;
            return Ok(id.to_string());
        }
        S::Rune => {
            return crate::send::runes::RuneId::parse(&identifier)
                .map(|id| id.to_string())
                .ok_or_else(|| E::invalid("invalid rune ID"));
        }
        // Four bytes, or five for a self-minted token, matched without case.
        S::Brc20 => {
            return (matches!(identifier.len(), 4 | 5)
                && !identifier.chars().any(char::is_control))
            .then(|| identifier.to_lowercase())
            .ok_or_else(|| E::invalid("invalid BRC-20 ticker"));
        }
        // An `Assets` pallet id: a `u32`, in canonical decimal.
        S::AssetHubAsset => {
            let id = identifier
                .parse::<u32>()
                .ok()
                .filter(|id| id.to_string() == identifier)
                .ok_or_else(|| E::invalid("invalid Asset Hub asset ID"))?;
            return Ok(id.to_string());
        }
        S::SuiCoin => crate::validation::address::validate_sui_coin_type(&identifier),
        S::AptosCoin => {
            let components = identifier.split("::").collect::<Vec<_>>();
            let move_name = |s: &str| {
                !s.is_empty()
                    && s.bytes()
                        .next()
                        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
                    && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            };
            if components.len() != 3 || !move_name(components[1]) || !move_name(components[2]) {
                return Err(E::invalid("invalid Aptos coin type"));
            }
            crate::validation::address::validate_aptos_token_type(&identifier)
        }
    };
    if !result.is_valid {
        return Err(E::invalid("invalid token identifier for protocol"));
    }
    // Move type names and base58 identifiers are case-significant. Their
    // validator may case-fold only for checking; identity keeps their case.
    if standard == S::Aip21 {
        return normalize_token_identifier(result.normalized_value, chain)
            .ok_or_else(|| E::invalid("invalid token identifier for protocol"));
    }
    Ok(identifier)
}

/// The protocol a token named by `identifier` on `chain` is: the one the
/// caller named, or the one the identifier's shape says.
pub(crate) fn resolve_token_standard(
    chain: crate::registry::Chain,
    named: Option<crate::registry::TokenStandard>,
    identifier: &str,
) -> Result<crate::registry::TokenStandard, crate::error::SpectraBridgeError> {
    named
        .or_else(|| chain.token_standard_for_identifier(identifier))
        .ok_or_else(|| {
            crate::error::SpectraBridgeError::invalid("token protocol does not belong to network")
        })
}

/// Identity of a protocol deployment, with its actual standard validated.
pub fn protocol_deployment_id(
    chain: crate::registry::Chain,
    standard: crate::registry::TokenStandard,
    identifier: &str,
) -> Option<String> {
    let identifier = validate_protocol_identifier(chain, standard, identifier).ok()?;
    Some(deployment_id(chain, Some(standard), &identifier))
}

/// A deployment's id: `ethereum:native` for a network's own coin, and
/// `ethereum:erc-20:0xa0b8…` for a token — its network, its protocol and its
/// normalized identifier. The one place the format is spelled; `contract` is
/// already normalized, and ignored for the coin.
pub fn deployment_id(
    chain: crate::registry::Chain,
    standard: Option<crate::registry::TokenStandard>,
    contract: &str,
) -> String {
    match standard {
        None => format!("{chain}:native"),
        Some(standard) => format!("{chain}:{}:{contract}", standard.as_str().to_lowercase()),
    }
}

/// The deployment an NFT's history rows carry: chain, standard, collection
/// and token id, as `ethereum:erc-721:0xcontract:1234`. It names one token,
/// not an asset with a balance: no catalog entry, price or holding has it.
pub(crate) fn nft_deployment_id(
    chain: crate::registry::Chain,
    standard: crate::registry::NftStandard,
    contract: &str,
    token_id: &str,
) -> String {
    format!(
        "{}:{}:{}:{}",
        chain.str_id(),
        standard.label().to_lowercase(),
        contract.to_ascii_lowercase(),
        token_id
    )
}

/// What an NFT is called on screen: its collection and `#id`.
pub(crate) fn nft_display_name(collection: &str, token_id: &str) -> String {
    match collection.trim() {
        "" => format!("#{token_id}"),
        collection => format!("{collection} #{token_id}"),
    }
}

/// The symbol an NFT's amount is shown with: its collection's, or `NFT`.
pub(crate) fn nft_symbol(symbol: &str) -> String {
    match symbol.trim() {
        "" => "NFT".to_string(),
        symbol => symbol.to_string(),
    }
}

/// The canonical form of a token's contract address or identifier on a chain,
/// for grouping and equality.
///
/// Sui and Aptos have structured identifiers (`package::module::type`) with
/// their own canonicalisation; everything else is the trimmed value lowercased.
/// TON masters use the raw account address, independent of friendly routing
/// flags. The network flag is checked before it is discarded.
pub fn normalize_token_identifier(
    contract_address: Option<String>,
    chain: crate::registry::Chain,
) -> Option<String> {
    let raw = contract_address?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    use crate::registry::Chain;
    match chain.mainnet_counterpart() {
        Chain::Sui => Some(normalize_sui_token_identifier(trimmed.to_string())),
        Chain::Aptos => Some(normalize_aptos_token_identifier(trimmed.to_string())),
        Chain::Ton => {
            let address = crate::derivation::ton::parse_ton_address(trimmed)
                .ok()?
                .for_network(chain.is_testnet())
                .ok()?;
            Some(format!(
                "{}:{}",
                address.workchain,
                hex::encode(address.account_id)
            ))
        }
        Chain::Solana | Chain::Tron => Some(trimmed.to_string()),
        // A contract address is one felt, however many leading zeros it
        // was written with.
        Chain::Starknet => Some(
            crate::derivation::starknet::parse_felt(trimmed).map_or_else(
                || trimmed.to_lowercase(),
                |felt| crate::derivation::starknet::felt_hex(&felt),
            ),
        ),
        // Currency and asset codes are case-sensitive, and so is an XRP
        // issuer's base58; each has one canonical spelling when it parses.
        Chain::Xrp => Some(
            crate::registry::xrpl_amount::XrplIssue::parse(trimmed)
                .map(|issue| issue.identifier())
                .unwrap_or_else(|_| trimmed.to_string()),
        ),
        Chain::Stellar => Some(
            crate::registry::stellar_asset::StellarAsset::parse(trimmed)
                .map(|asset| asset.identifier())
                .unwrap_or_else(|_| trimmed.to_string()),
        ),
        Chain::Cardano => Some(
            crate::registry::cardano_asset::CardanoAssetId::parse(trimmed)
                .map(|asset| asset.identifier())
                .unwrap_or_else(|_| trimmed.to_lowercase()),
        ),
        _ => Some(trimmed.to_lowercase()),
    }
}

/// The entire built-in token catalog across every registered chain.
#[uniffi::export]
pub fn list_all_builtin_token_deployments() -> Vec<TokenDeploymentEntry> {
    list_token_deployments(None)
}

#[cfg(test)]
mod tests {
    #[test]
    fn display_decimals_use_known_deployment_or_custom_precision() {
        assert_eq!(
            super::token_display_decimals(Some("ethereum:native".into()), None),
            18
        );
        assert_eq!(
            super::token_display_decimals(Some("custom:unlisted".into()), Some(6)),
            6
        );
    }

    use super::*;

    /// The rule, not the symptom: a template is already what `canonicalize`
    /// would leave behind, so the two ways of getting an `AssetHolding` for a
    /// catalog token cannot drift apart again. `chain_id` is the field that
    /// did — the catalog's `network` is a str id and a stored holding's is a
    /// display name — and this checks every entry, so a catalog row spelled the
    /// other way fails here rather than on someone's screen.
    #[test]
    fn a_holding_template_is_already_canonical() {
        for token in catalog() {
            let template = token.holding_template();
            let mut canonical = template.clone();
            if canonical.canonicalize().is_err() {
                continue; // A chain the registry does not know; `network()` is None either way.
            }
            assert_eq!(
                template, canonical,
                "{} builds a template canonicalize would rewrite",
                token.deployment_id
            );
        }
    }

    /// The spelling itself, on the entry that reported it.
    #[test]
    fn a_native_template_names_its_chain_the_way_a_stored_holding_does() {
        let bitcoin = catalog()
            .iter()
            .find(|t| t.deployment_id == "bitcoin:native")
            .expect("the catalog lists bitcoin");
        assert_eq!(
            bitcoin.chain_id,
            crate::registry::Chain::Bitcoin,
            "the catalog stores a str id"
        );
        assert_eq!(
            bitcoin.holding_template().chain_id,
            crate::registry::Chain::Bitcoin
        );
        assert_eq!(
            bitcoin.holding_template().chain_id,
            crate::registry::Chain::Bitcoin
                .native_holding_template()
                .chain_id,
            "the two template builders agree"
        );
    }

    #[test]
    fn canonical_hex_strips_leading_zeros() {
        assert_eq!(canonical_aptos_hex_address("0x0000abcd".into()), "0xabcd");
        assert_eq!(canonical_aptos_hex_address("0x0".into()), "0x0");
        assert_eq!(canonical_aptos_hex_address("0x00000".into()), "0x0");
        assert_eq!(canonical_aptos_hex_address("nohex".into()), "nohex");
    }

    #[test]
    fn normalize_aptos_rewrites_embedded_hex() {
        assert_eq!(
            normalize_aptos_token_identifier("0x001::coin::USDC".into()),
            "0x1::coin::USDC"
        );
        assert_eq!(normalize_aptos_token_identifier("   ".into()), "");
    }

    #[test]
    fn normalize_sui_roundtrip() {
        assert_eq!(
            normalize_sui_token_identifier("0x0002::Foo::bar".into()),
            "0x2::Foo::bar"
        );
        assert_eq!(
            normalize_sui_token_identifier("plaintext".into()),
            "plaintext"
        );
    }

    /// One normalizer, keyed by the chain.
    ///
    /// TON is the arm worth stating: a jetton master address is
    /// case-significant base64, so the lowercase default would produce an
    /// address that does not resolve.
    #[test]
    fn token_identifier_normalisation_is_per_chain() {
        for chain in [
            crate::registry::Chain::Solana,
            crate::registry::Chain::SolanaDevnet,
            crate::registry::Chain::Tron,
            crate::registry::Chain::TronNile,
        ] {
            assert_eq!(
                normalize_token_identifier(Some(" AbCd ".into()), chain),
                Some("AbCd".into()),
                "{chain}"
            );
        }

        assert_eq!(
            normalize_token_identifier(Some("  ".into()), crate::registry::Chain::Ethereum),
            None
        );
        assert_eq!(
            normalize_token_identifier(None, crate::registry::Chain::Ethereum),
            None
        );
        assert_eq!(
            normalize_token_identifier(Some("0xABCDEF".into()), crate::registry::Chain::Ethereum),
            Some("0xabcdef".into())
        );
        assert_eq!(
            normalize_token_identifier(
                Some("0x0002::Foo::bar".into()),
                crate::registry::Chain::Sui
            ),
            Some("0x2::Foo::bar".into())
        );
        assert_eq!(
            normalize_token_identifier(
                Some("0x001::coin::USDC".into()),
                crate::registry::Chain::Aptos
            ),
            Some("0x1::coin::USDC".into())
        );
        assert_eq!(
            normalize_token_identifier(Some("  EQAbC  ".into()), crate::registry::Chain::Ton),
            None,
            "an invalid TON address has no identity"
        );
    }
}

#[cfg(test)]
mod tokens_and_deployments {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn ton_aliases_share_catalog_custom_and_stored_identity_after_network_validation() {
        use crate::registry::Chain;
        use base64::Engine;
        let friendly = |tag| {
            let mut bytes = vec![tag, 0];
            bytes.extend([0x22; 32]);
            let checksum = crate::derivation::primitives::crc16_xmodem(&bytes).to_be_bytes();
            bytes.extend(checksum);
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
        };
        let raw = format!("0:{}", "22".repeat(32));
        let id = protocol_deployment_id(Chain::Ton, crate::registry::TokenStandard::Tep74, &raw)
            .unwrap();
        for alias in [raw.clone(), friendly(0x11), friendly(0x51)] {
            assert_eq!(
                validate_protocol_identifier(
                    Chain::Ton,
                    crate::registry::TokenStandard::Tep74,
                    &alias
                )
                .unwrap(),
                raw
            );
            assert_eq!(
                protocol_deployment_id(Chain::Ton, crate::registry::TokenStandard::Tep74, &alias)
                    .unwrap(),
                id
            );
            let mut holding = crate::store::wallet_domain::AssetHolding {
                id: String::new(),
                name: "Jetton".into(),
                symbol: "J".into(),
                coingecko_id: String::new(),
                chain_id: Chain::Ton,
                token_standard: Some(crate::registry::TokenStandard::Tep74),
                contract_address: Some(alias),
                amount: "1".into(),
            };
            holding.canonicalize().unwrap();
            assert_eq!(holding.contract_address, Some(raw.clone()));
            assert_eq!(holding.deployment_id(), id);
        }
        assert!(
            validate_protocol_identifier(
                Chain::Ton,
                crate::registry::TokenStandard::Tep74,
                &friendly(0x91)
            )
            .is_err()
        );
        assert_eq!(
            validate_protocol_identifier(
                Chain::TonTestnet,
                crate::registry::TokenStandard::Tep74,
                &friendly(0x91)
            )
            .unwrap(),
            raw
        );
    }

    // References can precede the definitions and need not follow token order.
    const SAMPLE: &str = r#"
[[deployments]]
token_id = "ether"
chain_id = "ethereum"
decimals = 18

[[deployments]]
token_id = "usdc"
chain_id = "ethereum"
contract = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48"
standard = "ERC-20"
decimals = 6

[[tokens]]
id = "usdc"
symbol = "USDC"
name = "USD Coin"
coingecko_id = "usd-coin"
coinpaprika_id = "usdc-usd-coin"
color = "blue"
artwork_name = "usdc"
tags = []
description = "A coin."

[[tokens]]
id = "ether"
symbol = "ETH"
name = "Ether"
coingecko_id = "ethereum"
coinpaprika_id = "eth-ethereum"
color = "purple"
artwork_name = "ethereum"
tags = []
description = "A coin."
"#;

    fn empty_file() -> TomlFile {
        parse_token_file("tokens = []\ndeployments = []").unwrap()
    }

    #[test]
    fn protocol_deployments_on_one_network_own_their_standards() {
        use crate::registry::Chain;
        let mut file = parse_token_file(SAMPLE).unwrap();
        file.deployments[1].chain_id = Chain::Tron;
        file.deployments[1].standard = Some(crate::registry::TokenStandard::Trc20);
        file.deployments[1].contract = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t".into();
        let entries = load_catalog(&file, &empty_file());
        assert_eq!(
            entries[1].token_standard,
            Some(crate::registry::TokenStandard::Trc20)
        );
        assert!(Chain::Tron.allows_token_standard(crate::registry::TokenStandard::Trc10));
        assert_eq!(
            validate_protocol_identifier(
                Chain::Tron,
                crate::registry::TokenStandard::Trc10,
                "1002000"
            )
            .unwrap(),
            "1002000"
        );
        assert!(
            validate_protocol_identifier(
                Chain::Tron,
                crate::registry::TokenStandard::Trc20,
                "1002000"
            )
            .is_err()
        );
    }

    #[test]
    fn bittorrent_legacy_and_redenominated_deployments_have_distinct_identities() {
        let old = deployment("tron:trc-10:1002000").unwrap();
        let current = catalog()
            .iter()
            .find(|token| token.token_id == "bittorrent")
            .unwrap();
        assert_eq!(old.token_id, "bittorrent-old");
        assert_eq!(
            (old.token_standard, old.decimals),
            (Some(crate::registry::TokenStandard::Trc10), 6)
        );
        assert_eq!(
            (current.token_standard, current.decimals),
            (Some(crate::registry::TokenStandard::Trc20), 18)
        );
        assert_ne!(old.token_id, current.token_id);
        assert!(old.coingecko_id.is_empty() && old.coinpaprika_id.is_empty());
    }

    #[test]
    fn trc10_identifier_is_an_exact_positive_decimal_i64() {
        use crate::registry::Chain;
        for valid in ["1", "1002000", "9223372036854775807"] {
            for chain in [Chain::Tron, Chain::TronNile] {
                assert_eq!(
                    validate_protocol_identifier(
                        chain,
                        crate::registry::TokenStandard::Trc10,
                        valid
                    )
                    .unwrap(),
                    valid
                );
                assert_eq!(
                    chain.token_standard_for_identifier(valid),
                    Some(crate::registry::TokenStandard::Trc10)
                );
                assert_eq!(
                    protocol_deployment_id(chain, crate::registry::TokenStandard::Trc10, valid)
                        .unwrap(),
                    format!("{}:trc-10:{valid}", chain.str_id())
                );
            }
        }
        for invalid in [
            "0",
            "01",
            "-1",
            "+1",
            "1.0",
            "1e6",
            "１００２０００",
            "9223372036854775808",
        ] {
            assert!(
                validate_protocol_identifier(
                    Chain::Tron,
                    crate::registry::TokenStandard::Trc10,
                    invalid
                )
                .is_err(),
                "{invalid}"
            );
        }
        assert!(
            validate_protocol_identifier(
                Chain::Ethereum,
                crate::registry::TokenStandard::Trc10,
                "1002000"
            )
            .is_err()
        );
    }

    #[test]
    fn alternate_evm_standard_stays_on_the_deployment_and_matching_requires_it() {
        use crate::registry::Chain;
        let mut file = parse_token_file(SAMPLE).unwrap();
        file.deployments[1].chain_id = Chain::BnbChain;
        let entries = load_catalog(&file, &empty_file());
        let token = &entries[1];
        assert_eq!(
            Chain::BnbChain.token_standards(),
            [
                crate::registry::TokenStandard::Erc20,
                crate::registry::TokenStandard::Bep20
            ]
        );
        assert_eq!(
            token.token_standard,
            Some(crate::registry::TokenStandard::Erc20)
        );
        let mut holding = token.holding_template();
        holding.canonicalize().unwrap();
        assert_eq!(
            holding.token_standard,
            Some(crate::registry::TokenStandard::Erc20)
        );
        assert!(token.matches_holding(&holding));
        holding.token_standard = Some(crate::registry::TokenStandard::Bep20);
        assert!(!token.matches_holding(&holding));
    }

    #[test]
    #[should_panic(expected = "duplicate protocol identifier")]
    fn changing_a_standard_alias_cannot_duplicate_a_catalog_asset() {
        use crate::registry::Chain;
        let mut file = parse_token_file(SAMPLE).unwrap();
        file.deployments[1].chain_id = Chain::BnbChain;
        file.deployments.push(TomlDeployment {
            token_id: "usdc".into(),
            chain_id: Chain::BnbChain,
            standard: Some(crate::registry::TokenStandard::Bep20),
            contract: file.deployments[1].contract.clone(),
            decimals: 6,
        });
        load_catalog(&file, &empty_file());
    }

    #[test]
    fn protocol_validation_rejects_unknown_standards_wrong_networks_and_wrong_identifier_shapes() {
        use crate::registry::Chain;
        let address = "0x1111111111111111111111111111111111111111";
        for (chain, standard, identifier) in [
            (Chain::Solana, "ERC-20", address),
            (Chain::Ethereum, "SPL", "11111111111111111111111111111111"),
            (Chain::Tron, "TRC-20", "1002000"),
            (Chain::Tron, "TRC-10", "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
            (Chain::Tron, "TRC-10", "001002000"),
            (Chain::Tron, "TRC-10", "0"),
            (Chain::Aptos, "AIP-21", "0x1::coin::T"),
            (Chain::Aptos, "Aptos Coin", "0x1"),
            (Chain::Aptos, "Aptos Coin", "0x1::coin"),
        ] {
            let standard = crate::registry::TokenStandard::parse(standard).unwrap();
            assert!(
                validate_protocol_identifier(chain, standard, identifier).is_err(),
                "{chain} {standard} {identifier}"
            );
        }
        assert_eq!(
            validate_protocol_identifier(
                Chain::Aptos,
                crate::registry::TokenStandard::AptosCoin,
                "0x001::coin::T"
            )
            .unwrap(),
            "0x1::coin::T"
        );
        assert_eq!(
            Chain::Aptos.token_standard_for_identifier("0x1::coin::T"),
            Some(crate::registry::TokenStandard::AptosCoin)
        );
        assert_eq!(
            validate_protocol_identifier(
                Chain::Aptos,
                crate::registry::TokenStandard::AptosCoin,
                "0X001::coin::T"
            )
            .unwrap(),
            "0x1::coin::T"
        );
        assert_eq!(
            validate_protocol_identifier(
                Chain::Aptos,
                crate::registry::TokenStandard::AptosCoin,
                "ABC::coin::T"
            )
            .unwrap(),
            "0xabc::coin::T"
        );
    }

    #[test]
    fn deployment_references_do_not_depend_on_table_order() {
        let mut file = parse_token_file(SAMPLE).unwrap();
        file.tokens.reverse();
        let entries = load_catalog(&file, &empty_file());
        assert_eq!(entries[0].token_id, "ether");
        assert_eq!(entries[0].symbol, "ETH");
        assert_eq!(entries[0].deployment_id, "ethereum:native");
        assert_eq!(entries[1].symbol, "USDC");
        assert_eq!(entries[1].decimals, 6);
        assert_eq!(
            entries,
            load_catalog(&parse_token_file(SAMPLE).unwrap(), &empty_file())
        );
    }

    #[test]
    fn broken_token_references_and_legacy_shapes_are_refused() {
        for (file, reason) in [
            (
                SAMPLE.replace("token_id = \"ether\"", "token_id = \"unknown\""),
                "unknown deployment token_id",
            ),
            (
                SAMPLE.replace("\nid = \"ether\"", "\nid = \"usdc\""),
                "duplicate token id",
            ),
            (
                SAMPLE.replace("token_id = \"ether\"", "token_id = \"usdc\""),
                "has no deployment",
            ),
            (
                SAMPLE.replace("token_id = \"ether\"\n", ""),
                "missing field `token_id`",
            ),
            (
                SAMPLE.replace("chain_id =", "network ="),
                "unknown field `network`",
            ),
            (
                format!("{SAMPLE}\n[[tokens.deployments]]\nnetwork = \"ethereum\""),
                "unknown field `deployments`",
            ),
            (
                SAMPLE.replacen("tags = []", "tags = [\"Stablecoin\"]", 1),
                "unknown variant `Stablecoin`",
            ),
            (
                SAMPLE.replacen("tags = []", "tags = [\"meme\", \"meme\"]", 1),
                "token usdc repeats a tag",
            ),
        ] {
            let error = parse_token_file(&file).unwrap_err();
            assert!(error.contains(reason), "{error}");
        }
    }

    #[test]
    fn flat_deployments_still_enforce_network_and_asset_integrity() {
        for file in [
            SAMPLE.replace("chain_id = \"ethereum\"", "chain_id = \"unknown\""),
            SAMPLE.replace("chain_id = \"ethereum\"", "chain_id = \"ethereum-sepolia\""),
            SAMPLE.replace("decimals = 6", "decimals = 39"),
            SAMPLE.replace("0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48", "bad-contract"),
        ] {
            assert!(
                std::panic::catch_unwind(|| {
                    load_catalog(&parse_token_file(&file).unwrap(), &empty_file())
                })
                .is_err()
            );
        }
        let mut duplicate = parse_token_file(SAMPLE).unwrap();
        duplicate
            .deployments
            .push(parse_token_file(SAMPLE).unwrap().deployments.remove(0));
        assert!(std::panic::catch_unwind(|| load_catalog(&duplicate, &empty_file())).is_err());
        assert!(
            std::panic::catch_unwind(|| {
                load_catalog(
                    &parse_token_file(SAMPLE).unwrap(),
                    &parse_token_file(SAMPLE).unwrap(),
                )
            })
            .is_err()
        );
        // Testnet assets still cannot borrow a mainnet market identity.
        let testnet = SAMPLE
            .replace("chain_id = \"ethereum\"", "chain_id = \"ethereum-sepolia\"")
            .replace("description = \"A coin.\"\n", "");
        assert!(
            std::panic::catch_unwind(|| {
                load_catalog(&empty_file(), &parse_token_file(&testnet).unwrap())
            })
            .is_err()
        );
    }

    /// A token's non-deployment facts are one fact, whatever it is deployed on.
    ///
    /// They were columns on every deployment row, so a token on ten chains
    /// carried ten names and ten colours — and DAI's had already come apart:
    /// "Dai" in orange on Ethereum, "Dai Stablecoin" in yellow on Base and
    /// Polygon. The join makes that unrepresentable; this asserts it.
    #[test]
    fn every_deployment_of_a_token_agrees_about_the_token() {
        let mut seen: HashMap<&str, &TokenDeploymentEntry> = HashMap::new();
        for entry in CATALOG.iter() {
            let first = seen.entry(entry.token_id.as_str()).or_insert(entry);
            for (field, a, b) in [
                ("name", &first.name, &entry.name),
                ("coingecko_id", &first.coingecko_id, &entry.coingecko_id),
                (
                    "coinpaprika_id",
                    &first.coinpaprika_id,
                    &entry.coinpaprika_id,
                ),
                ("artwork_name", &first.artwork_name, &entry.artwork_name),
            ] {
                assert_eq!(
                    a, b,
                    "{}'s {field} differs between {} and {}",
                    entry.symbol, first.chain_id, entry.chain_id
                );
            }
            assert_eq!(first.color, entry.color, "{}'s color differs", entry.symbol);
            assert_eq!(first.tags, entry.tags, "{}'s tags differ", entry.symbol);
        }
    }

    /// Asset identity does not determine deployment precision.
    #[test]
    fn deployment_precision_is_independent_of_asset_identity() {
        let mut file = parse_token_file(SAMPLE).unwrap();
        let mut second = parse_token_file(SAMPLE).unwrap().deployments.remove(1);
        second.chain_id = crate::registry::Chain::Arbitrum;
        second.decimals = 9;
        file.deployments.push(second);
        let entries = load_catalog(&file, &empty_file());
        assert_eq!(entries[1].token_id, entries[2].token_id);
        assert_eq!(entries[1].decimals, 6);
        assert_eq!(entries[2].decimals, 9);
    }

    /// The contract is the id now, so it has to be spelled the way every
    /// lookup spells it: `deployment_id_for` builds the same string from a
    /// normalized address, and a row that disagrees is a row nothing resolves.
    #[test]
    fn every_catalog_contract_is_already_normalized() {
        for entry in CATALOG.iter().filter(|e| !e.is_native()) {
            let chain = entry.chain_id;
            assert_eq!(
                normalize_token_identifier(Some(entry.contract.clone()), chain).as_deref(),
                Some(entry.contract.as_str()),
                "{} is not in normalized form",
                entry.deployment_id
            );
        }
    }

    #[test]
    fn every_declared_deployment_reaches_the_catalog() {
        assert_eq!(
            CATALOG.len(),
            FILES.0.deployments.len() + FILES.1.deployments.len()
        );
    }

    #[test]
    #[should_panic(expected = "token usdc has no description")]
    fn a_mainnet_token_says_what_it_is() {
        let file = SAMPLE.replacen("description = \"A coin.\"\n", "", 1);
        load_catalog(&parse_token_file(&file).unwrap(), &empty_file());
    }

    #[test]
    #[should_panic(expected = "testnet token usdc has a description")]
    fn a_test_coin_says_nothing_of_its_own() {
        let testnet = SAMPLE.replace("chain_id = \"ethereum\"", "chain_id = \"ethereum-sepolia\"");
        load_catalog(&empty_file(), &parse_token_file(&testnet).unwrap());
    }

    /// Known Tokens lists each listed deployment once, under its own token,
    /// and each token once.
    #[test]
    fn every_deployment_is_known_under_its_token_once() {
        let mut tokens = std::collections::HashSet::new();
        let mut deployments = std::collections::HashSet::new();
        for known in built_in_known_tokens() {
            assert!(tokens.insert(known.token_id.as_str()), "{}", known.token_id);
            assert!(known.is_built_in);
            for entry in &known.deployments {
                assert_eq!(entry.token_id, known.token_id);
                assert!(deployments.insert(entry.deployment_id.as_str()));
            }
        }
        let listed: std::collections::HashSet<&str> = CATALOG
            .iter()
            .filter(|entry| entry.is_native() || entry.chain_id.hosts_tokens())
            .map(|entry| entry.deployment_id.as_str())
            .collect();
        assert_eq!(deployments, listed);
    }

    /// ETH is one token on Ethereum, its rollups and Starknet, and Ethereum's
    /// own coin comes first: a native coin is a known token like any other.
    #[test]
    fn a_coin_native_to_many_networks_is_one_known_token() {
        let eth = built_in_known_tokens()
            .iter()
            .find(|known| known.token_id == "ethereum")
            .expect("ETH is known");
        assert_eq!(eth.deployments[0].deployment_id, "ethereum:native");
        assert!(
            eth.deployments
                .iter()
                .any(|d| d.chain_id == crate::registry::Chain::Arbitrum && d.is_native())
        );
        assert!(
            eth.deployments
                .iter()
                .any(|d| d.chain_id == crate::registry::Chain::Starknet && !d.is_native())
        );
        assert!(!eth.description.is_empty() && !eth.supply.is_empty());
    }

    /// A test coin is known, with no description of its own.
    #[test]
    fn a_test_coin_is_known_without_a_description() {
        let test_btc = built_in_known_tokens()
            .iter()
            .find(|known| known.token_id == "bitcoin-testnet")
            .expect("test bitcoin is known");
        assert!(test_btc.description.is_empty() && test_btc.supply.is_empty());
        assert!(test_btc.deployments.iter().all(|d| d.is_native()));
    }
}

/// Display precision resolved by deployment; unknown history has no native assumption.
pub(crate) fn token_display_decimals(
    deployment_id: Option<String>,
    custom_decimals: Option<u32>,
) -> u32 {
    deployment_id
        .as_deref()
        .and_then(deployment)
        .map(|t| t.decimals)
        .or(custom_decimals)
        .unwrap_or(18)
        .min(38)
}

/// Resolve known deployments by their actual standard. Unknown identifiers
/// use the network's identifier shape; explicit deployments use
/// `protocol_deployment_id` and never lose their own protocol.
pub fn deployment_id_for(chain: crate::registry::Chain, contract: Option<&str>) -> Option<String> {
    let Some(contract) = contract else {
        return Some(deployment_id(chain, None, ""));
    };
    let normalized = normalize_token_identifier(Some(contract.into()), chain)?;
    if let Some(token) = catalog()
        .iter()
        .find(|t| t.chain_id == chain && t.contract == normalized && !t.is_native())
    {
        return Some(token.deployment_id.clone());
    }
    protocol_deployment_id(
        chain,
        chain.token_standard_for_identifier(&normalized)?,
        &normalized,
    )
}

#[cfg(test)]
mod provider_identity_tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn each_provider_listing_belongs_to_one_catalog_token() {
        let catalog = parse_token_file(TOKENS_TOML).unwrap();
        for provider in ["CoinGecko", "CoinPaprika"] {
            let mut owners = HashMap::new();
            for token in &catalog.tokens {
                let id = match provider {
                    "CoinGecko" => &token.coingecko_id,
                    _ => &token.coinpaprika_id,
                };
                if !id.is_empty() {
                    assert!(
                        owners.insert(id, &token.id).is_none(),
                        "{provider} listing {id} is claimed by multiple token identities"
                    );
                }
            }
        }
    }

    #[test]
    fn both_provider_ids_are_lowercase_and_trimmed() {
        for file in [TOKENS_TOML, TESTNET_TOKENS_TOML] {
            for token in parse_token_file(file).unwrap().tokens {
                for id in [token.coingecko_id, token.coinpaprika_id] {
                    assert_eq!(id.trim().to_lowercase(), id);
                }
            }
        }
    }
}
