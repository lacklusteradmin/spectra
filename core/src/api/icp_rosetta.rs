//! The ICP Rosetta adapter: ledger balances and history, the construction
//! calls that return what to sign, and submission of a signed envelope.

use crate::api::error::{ApiError, OrDecode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::http::{HttpClient, RetryProfile, race};

// ── Public result types

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IcpBalance {
    /// E8s (1 ICP = 100_000_000 e8s).
    pub e8s: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IcpHistoryEntry {
    pub block_index: u64,
    pub timestamp_ns: u64,
    pub from: String,
    pub to: String,
    pub amount_e8s: u64,
    pub fee_e8s: u64,
    pub is_incoming: bool,
}

impl IcpHistoryEntry {
    /// The ledger names a transfer by its block index, not a hash.
    pub(crate) fn history_entry(self) -> Option<crate::api::history_page::HistoryEntry> {
        Some(crate::api::history_page::HistoryEntry {
            txid: self.block_index.to_string(),
            contract: None,
            amount: crate::api::history_page::HistoryAmount::Units(self.amount_e8s.into()),
            incoming: self.is_incoming,
            outcome: crate::api::history_page::HistoryOutcome::Confirmed,
            block_height: None,
            timestamp: Some(self.timestamp_ns as f64 / 1e9),
            counterparty: if self.is_incoming { self.from } else { self.to },
        })
    }
}

// ── Client (Rosetta-based for read, direct for write)

pub struct IcpClient {
    /// Rosetta API endpoint (https://rosetta-api.internetcomputer.org).
    rosetta_endpoints: std::sync::Arc<Vec<String>>,
    client: std::sync::Arc<HttpClient>,
}

impl IcpClient {
    pub fn new(rosetta_endpoints: std::sync::Arc<Vec<String>>) -> Self {
        Self {
            rosetta_endpoints,
            client: HttpClient::shared(),
        }
    }

    async fn rosetta_post<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        body: &Value,
    ) -> Result<T, ApiError> {
        let is_submit = path == "/construction/submit";
        let path = path.to_string();
        let body = std::sync::Arc::new(body.clone());
        race(&self.rosetta_endpoints, |base| {
            let client = self.client.clone();
            let url = format!("{}{}", base.trim_end_matches('/'), path);
            let body = std::sync::Arc::clone(&body);
            async move {
                client
                    .post_json(
                        &url,
                        &*body,
                        if is_submit {
                            RetryProfile::ChainWrite
                        } else {
                            RetryProfile::ChainRead
                        },
                    )
                    .await
            }
        })
        .await
    }
}
// ICP fetch paths (via Rosetta): balance and history.

use serde_json::json;

/// Rosetta's name for the ICP ledger, sent with every construction call.
pub(crate) fn network_identifier() -> Value {
    json!({"blockchain":"Internet Computer","network":crate::registry::Chain::Icp.icp_ledger_id().expect("ICP registry")})
}

impl IcpClient {
    pub(crate) async fn fetch_transaction_status(
        &self,
        hash: &str,
    ) -> Result<crate::api::transaction_status::TransactionStatus, ApiError> {
        crate::api::transaction_status::validate_hex_hash(hash)?;
        let response: Value = self
            .rosetta_post(
                "/search/transactions",
                &json!({
                    "network_identifier":network_identifier(),
                    "transaction_identifier":{"hash":hash},"limit":2
                }),
            )
            .await?;
        icp_transaction_status(&response, hash)
    }

    pub async fn fetch_balance(&self, account_address: &str) -> Result<IcpBalance, ApiError> {
        let resp: Value = self
            .rosetta_post(
                "/account/balance",
                &json!({
                    "network_identifier": network_identifier(),
                    "account_identifier": {"address": account_address}
                }),
            )
            .await?;
        let e8s: u64 = resp
            .pointer("/balances/0/value")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse().ok())
            .or_decode("ICP balance")?;
        Ok(IcpBalance { e8s })
    }

    pub async fn fetch_history_page(
        &self,
        account_address: &str,
        cursor: Option<&str>,
    ) -> Result<crate::api::HistoryPage<IcpHistoryEntry>, ApiError> {
        let offset = cursor
            .map(|value| value.parse::<u64>().map_err(ApiError::invalid))
            .transpose()?
            .unwrap_or(0);
        let resp: Value = self
            .rosetta_post(
                "/search/transactions",
                &json!({
                    "network_identifier": network_identifier(),
                    "account_identifier": {"address": account_address},
                    "limit": 50, "offset": offset
                }),
            )
            .await?;

        let txs = resp
            .get("transactions")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let next_cursor = resp
            .get("next_offset")
            .and_then(Value::as_u64)
            .map(|value| value.to_string());
        if next_cursor.as_deref() == cursor {
            return Err(ApiError::Decode("Rosetta repeated a history cursor".into()));
        }
        if txs.len() == 50 && next_cursor.is_none() {
            let total = resp
                .get("total_count")
                .and_then(Value::as_u64)
                .or_decode("Rosetta: full page has no completeness metadata")?;
            if total > offset + txs.len() as u64 {
                return Err(ApiError::Decode(
                    "Rosetta omitted a history continuation".into(),
                ));
            }
        }
        Ok(crate::api::HistoryPage {
            items: icp_history_from_transactions(&txs, account_address)?,
            next_cursor,
            truncated_before: None,
        })
    }
}

fn icp_transaction_status(
    response: &Value,
    hash: &str,
) -> Result<crate::api::transaction_status::TransactionStatus, ApiError> {
    use crate::api::transaction_status::TransactionStatus;
    let rows = response["transactions"]
        .as_array()
        .or_decode("ICP status: missing transaction results")?;
    let Some(row) = rows.first() else {
        return Ok(TransactionStatus::Pending);
    };
    if rows.len() != 1
        || !row
            .pointer("/transaction/transaction_identifier/hash")
            .and_then(Value::as_str)
            .is_some_and(|actual| actual.eq_ignore_ascii_case(hash))
    {
        return Err(ApiError::decode("ICP status: transaction hash mismatch"));
    }
    let operations = row
        .pointer("/transaction/operations")
        .and_then(Value::as_array)
        .filter(|rows| !rows.is_empty())
        .or_decode("ICP status: missing completed ledger operations")?;
    if operations
        .iter()
        .any(|op| op["status"].as_str() != Some("COMPLETED"))
    {
        return Err(ApiError::decode(
            "ICP status: ledger operation is not completed",
        ));
    }
    Ok(TransactionStatus::Confirmed {
        succeeded: true,
        block: Some(
            row.pointer("/block_identifier/index")
                .and_then(Value::as_u64)
                .or_decode("ICP status: missing block index")?,
        ),
    })
}

/// What each ledger transaction moved into or out of `account_address`,
/// fee excluded.
///
/// Read as the account's own balance change across the transfer, mint and
/// burn operations, so an approval — which moves nothing — is not a send.
///
/// Every ledger block has a time, so a transaction without one was misread.
fn icp_history_from_transactions(
    txs: &[Value],
    account_address: &str,
) -> Result<Vec<IcpHistoryEntry>, ApiError> {
    let mut entries = Vec::new();
    for item in txs {
        let block_index: u64 = item
            .pointer("/block_identifier/index")
            .and_then(Value::as_u64)
            .or_decode("ICP block index")?;
        let timestamp = item
            .pointer("/transaction/metadata/timestamp")
            .and_then(Value::as_u64);
        let mut delta: i128 = 0;
        let mut counterparty = String::new();
        let mut fee_e8s: u64 = 0;
        for op in item
            .pointer("/transaction/operations")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let addr = op
                .pointer("/account/address")
                .and_then(Value::as_str)
                .unwrap_or("");
            // An approval moves nothing and states no amount; every
            // operation this reads states one.
            let kind = op.get("type").and_then(Value::as_str).unwrap_or("");
            if !matches!(kind, "TRANSACTION" | "MINT" | "BURN" | "FEE") {
                continue;
            }
            let value: i128 = op
                .pointer("/amount/value")
                .and_then(Value::as_str)
                .and_then(|s| s.parse().ok())
                .or_decode("ICP operation amount")?;
            match kind {
                "TRANSACTION" | "MINT" | "BURN" if addr == account_address => delta += value,
                "TRANSACTION" => counterparty = addr.to_string(),
                "FEE" => {
                    fee_e8s = u64::try_from(value.unsigned_abs())
                        .ok()
                        .or_decode("ICP fee")?
                }
                _ => {}
            }
        }
        if delta == 0 {
            continue;
        }
        let Ok(amount_e8s) = u64::try_from(delta.unsigned_abs()) else {
            continue;
        };
        let timestamp_ns =
            crate::api::time::confirmed_history_time(timestamp, &block_index.to_string())?;
        let is_incoming = delta > 0;
        let (from, to) = if is_incoming {
            (counterparty, account_address.to_string())
        } else {
            (account_address.to_string(), counterparty)
        };
        entries.push(IcpHistoryEntry {
            block_index,
            timestamp_ns,
            from,
            to,
            amount_e8s,
            fee_e8s,
            is_incoming,
        });
    }
    Ok(entries)
}

/// Rosetta's currency for the ledger's own coin.
fn icp_currency() -> Value {
    let chain = crate::registry::Chain::Icp;
    json!({"symbol": chain.coin_symbol(), "decimals": chain.native_decimals()})
}

impl IcpClient {
    /// The fee Rosetta's construction API suggests for a ledger transfer of
    /// `amount` e8s from `sender` to `recipient` that pays `fee`: preprocess,
    /// then metadata. `None` unless it suggests exactly one fee, in ICP.
    pub(crate) async fn suggested_transfer_fee(
        &self,
        sender: &str,
        recipient: &str,
        amount: u64,
        fee: u64,
    ) -> Result<Option<u64>, ApiError> {
        let currency = icp_currency();
        let operations = json!([
            {"operation_identifier":{"index":0},"type":"TRANSACTION","account":{"address":sender},"amount":{"value":format!("-{amount}"),"currency":currency}},
            {"operation_identifier":{"index":1},"type":"TRANSACTION","account":{"address":recipient},"amount":{"value":amount.to_string(),"currency":currency}},
            {"operation_identifier":{"index":2},"type":"FEE","account":{"address":sender},"amount":{"value":format!("-{fee}"),"currency":currency}}
        ]);
        let preprocess: Value = self
            .rosetta_post(
                "/construction/preprocess",
                &json!({"network_identifier":network_identifier(),"operations":operations}),
            )
            .await?;
        // Rosetta's `options` are optional, and the ICP node answers none
        // for a transfer (2026-11-26): metadata is asked without them then.
        let mut request = json!({"network_identifier":network_identifier()});
        if let Some(options) = preprocess.get("options") {
            request["options"] = options.clone();
        }
        let metadata: Value = self
            .rosetta_post("/construction/metadata", &request)
            .await?;
        let fees = metadata["suggested_fee"]
            .as_array()
            .or_decode("Missing ICP suggested fee")?;
        Ok(match fees.as_slice() {
            [suggested] if suggested["currency"] == currency => suggested["value"]
                .as_str()
                .and_then(|value| value.parse().ok()),
            _ => None,
        })
    }

    /// Submit a signed ledger transfer: the CBOR of its `TRANSACTION`
    /// request set. Returns the transaction hash.
    pub(crate) async fn submit_signed_transaction(
        &self,
        signed: &[u8],
    ) -> Result<String, ApiError> {
        let body = json!({
            "network_identifier": network_identifier(),
            "signed_transaction": hex::encode(signed),
        });
        let submit: Value = self.rosetta_post("/construction/submit", &body).await?;
        let txid = submit
            .pointer("/transaction_identifier/hash")
            .and_then(Value::as_str)
            .or_decode("submit: missing transaction hash")?;
        if txid.len() != 64 || !txid.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ApiError::Decode("submit: invalid transaction hash".into()));
        }
        Ok(txid.to_lowercase())
    }
}

impl IcpClient {
    pub(crate) async fn verify_network(&self) -> Result<(), ApiError> {
        let response: Value = self
            .rosetta_post("/network/list", &json!({"metadata":{}}))
            .await?;
        if !response["network_identifiers"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row == &network_identifier()))
        {
            return Err(ApiError::Decode(
                "ICP endpoint does not serve the configured ledger".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;

    const ME: &str = "d4685b31b51450508aff0331584df7692a84467b680326f5c5f7d30ae711682f";
    const THEM: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";

    fn tx(index: u64, ops: Value) -> Value {
        json!({
            "block_identifier": {"index": index},
            "transaction": {"metadata": {"timestamp": 1u64}, "operations": ops}
        })
    }
    fn op(kind: &str, address: &str, value: &str) -> Value {
        json!({"type": kind, "account": {"address": address}, "amount": {"value": value}})
    }

    /// Rosetta `/search/transactions` operation shapes.
    #[test]
    fn transfers_mints_and_burns_are_the_accounts_own_change() {
        let txs = [
            tx(
                1,
                json!([
                    op("TRANSACTION", ME, "-150000000"),
                    op("TRANSACTION", THEM, "150000000"),
                    op("FEE", ME, "-10000")
                ]),
            ),
            tx(
                2,
                json!([
                    op("TRANSACTION", THEM, "-5"),
                    op("TRANSACTION", ME, "5"),
                    op("FEE", THEM, "-10000")
                ]),
            ),
            tx(3, json!([op("MINT", ME, "700")])),
            tx(4, json!([op("APPROVE", ME, "0"), op("FEE", ME, "-10000")])),
            tx(
                5,
                json!([op("TRANSACTION", THEM, "-9"), op("TRANSACTION", THEM, "9")]),
            ),
        ];
        let entries = icp_history_from_transactions(&txs, ME).unwrap();
        let got: Vec<(u64, bool, u64, &str)> = entries
            .iter()
            .map(|e| {
                let other = if e.is_incoming { &e.from } else { &e.to };
                (e.block_index, e.is_incoming, e.amount_e8s, other.as_str())
            })
            .collect();
        assert_eq!(
            got,
            [
                (1, false, 150_000_000, THEM),
                (2, true, 5, THEM),
                (3, true, 700, "")
            ]
        );
    }

    /// An amount the provider sent malformed is refused rather than read as
    /// 0; an approval, which states none, still moves nothing.
    #[test]
    fn a_malformed_amount_is_refused_rather_than_read_as_zero() {
        for bad in [op("TRANSACTION", ME, "lots"), op("FEE", ME, "")] {
            assert!(matches!(
                icp_history_from_transactions(&[tx(1, json!([bad]))], ME),
                Err(ApiError::Decode(_))
            ));
        }
        let approval = json!({"type": "APPROVE", "account": {"address": ME}});
        assert!(
            icp_history_from_transactions(&[tx(1, json!([approval]))], ME)
                .unwrap()
                .is_empty()
        );
    }
}

#[cfg(test)]
mod transaction_status_tests {
    use super::*;
    use crate::api::transaction_status::TransactionStatus;
    use serde_json::json;

    #[test]
    fn committed_membership_requires_the_exact_hash_and_completed_operations() {
        assert_eq!(
            icp_transaction_status(&json!({"transactions":[]}), "h").unwrap(),
            TransactionStatus::Pending
        );
        let mut response = json!({"transactions":[{"block_identifier":{"index":123},"transaction":{"transaction_identifier":{"hash":"h"},"operations":[{"status":"COMPLETED"}]}}]});
        assert_eq!(
            icp_transaction_status(&response, "h").unwrap(),
            TransactionStatus::Confirmed {
                succeeded: true,
                block: Some(123)
            }
        );
        assert!(icp_transaction_status(&response, "other").is_err());
        response["transactions"][0]["transaction"]["operations"][0]["status"] = json!("FAILED");
        assert!(icp_transaction_status(&response, "h").is_err());
    }
}
