//! The Nearblocks adapter: a NEAR account's transfers, which a NEAR node
//! does not index.

use crate::api::error::{ApiError, OrDecode};
use futures::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::history_page::{HistoryAmount, HistoryEntry, HistoryOutcome};
use crate::api::http::HttpClient;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NearHistoryEntry {
    pub txid: String,
    pub timestamp_ns: u64,
    /// The receipt's predecessor and receiver.
    pub from: String,
    pub to: String,
    pub amount_yocto: String,
    pub is_incoming: bool,
}

impl NearHistoryEntry {
    pub(crate) fn history_entry(self) -> Option<crate::api::history_page::HistoryEntry> {
        Some(crate::api::history_page::HistoryEntry {
            txid: self.txid,
            contract: None,
            amount: crate::api::history_page::HistoryAmount::unit_digits(&self.amount_yocto)?,
            incoming: self.is_incoming,
            outcome: crate::api::history_page::HistoryOutcome::Confirmed,
            block_height: None,
            timestamp: Some(self.timestamp_ns as f64 / 1e9),
            counterparty: if self.is_incoming { self.from } else { self.to },
        })
    }
}

pub struct NearblocksClient {
    pub(crate) endpoints: std::sync::Arc<Vec<String>>,
    pub(crate) client: std::sync::Arc<HttpClient>,
}

impl NearblocksClient {
    pub fn new(endpoints: std::sync::Arc<Vec<String>>) -> Self {
        Self {
            endpoints,
            client: HttpClient::shared(),
        }
    }

    /// The tokens the account holds, from its complete FT inventory.
    pub async fn fetch_ft_holdings(
        &self,
        account: &str,
    ) -> Result<Vec<crate::api::HeldToken>, ApiError> {
        Ok(self
            .fetch_ft_inventory(account)
            .await?
            .into_iter()
            .filter(|token| token.balance_raw > 0)
            .collect())
    }

    /// Every token contract the account's inventory names, held or emptied.
    pub(crate) async fn fetch_ft_contracts(&self, account: &str) -> Result<Vec<String>, ApiError> {
        Ok(self
            .fetch_ft_inventory(account)
            .await?
            .into_iter()
            .map(|token| token.contract)
            .collect())
    }

    /// Read the complete FT inventory through v3's opaque cursor, a zero
    /// balance included. A partial inventory is refused because absence is
    /// interpreted as a zero holding.
    async fn fetch_ft_inventory(
        &self,
        account: &str,
    ) -> Result<Vec<crate::api::HeldToken>, ApiError> {
        let mut cursor: Option<String> = None;
        let mut seen = std::collections::HashSet::new();
        let mut held = Vec::new();
        for _ in 0..40 {
            let suffix = cursor
                .as_deref()
                .map(|value| format!("&next={}", crate::api::history_page::query_value(value)))
                .unwrap_or_default();
            let response: Value = self
                .client
                .get_path(
                    &self.endpoints,
                    &format!("/accounts/{account}/assets/fts?limit=250{suffix}"),
                )
                .await?;
            let rows = response["data"]
                .as_array()
                .or_decode("NEAR inventory: missing data")?;
            if rows.len() > 250 {
                return Err(ApiError::decode(
                    "NEAR inventory exceeds requested page size",
                ));
            }
            for row in rows {
                let contract = row["contract"]
                    .as_str()
                    .or_decode("NEAR inventory: missing contract")?;
                if !seen.insert(contract.to_string()) {
                    return Err(ApiError::decode("NEAR inventory repeats a contract"));
                }
                let balance_raw = row["amount"]
                    .as_str()
                    .and_then(|value| value.parse::<u128>().ok())
                    .or_decode("NEAR inventory: invalid amount")?;
                let decimals = near_ft_decimals(&row["meta"])?;
                held.push(crate::api::HeldToken {
                    standard: None,
                    contract: contract.into(),
                    balance_raw,
                    decimals: Some(decimals),
                });
            }
            let next = next_page(&response, 250)?;
            if next.is_none() {
                return Ok(held);
            }
            if next == cursor {
                return Err(ApiError::decode("NEAR inventory repeats its cursor"));
            }
            cursor = next;
        }
        Err(ApiError::Rejected(
            "NEAR inventory exceeds 10000 contracts; cannot read the complete list".into(),
        ))
    }

    pub async fn fetch_ft_history_page(
        &self,
        account: &str,
        cursor: Option<&str>,
    ) -> Result<crate::api::HistoryPage<HistoryEntry>, ApiError> {
        let suffix = cursor
            .map(|value| format!("&next={}", crate::api::history_page::query_value(value)))
            .unwrap_or_default();
        let response: Value = self
            .client
            .get_path(
                &self.endpoints,
                &format!("/accounts/{account}/ft-txns?limit=50{suffix}"),
            )
            .await?;
        let rows = response["data"]
            .as_array()
            .or_decode("NEAR FT history: missing data")?;
        if rows.len() > 50 {
            return Err(ApiError::decode(
                "NEAR FT history exceeds requested page size",
            ));
        }
        // Account activities locate origins; complete transaction activities
        // determine amounts even when an origin is split across account pages.
        let mut unique = std::collections::BTreeSet::new();
        for row in rows {
            unique.insert(
                row["transaction_hash"]
                    .as_str()
                    .filter(|value| !value.is_empty())
                    .or_decode("NEAR FT history: missing transaction hash")?
                    .to_string(),
            );
        }
        let account = account.to_string();
        let batches: Vec<Result<Vec<HistoryEntry>, ApiError>> = stream::iter(unique).map(|hash| {
            let client = self.client.clone(); let endpoints = self.endpoints.clone(); let account = account.clone();
            async move {
                let full: Value = client.get_path(&endpoints, &format!("/txns/{hash}/fts")).await?;
                let activities = full["data"].as_array().or_decode("NEAR FT transaction: missing activities")?;
                if activities.len() > 10000 || full.pointer("/meta/next_page").is_some_and(|next| !next.is_null()) { return Err(ApiError::Rejected("NEAR FT transaction activity list is incomplete or exceeds 10000 events".into())); }
                near_ft_history(activities, &account, &hash)
            }
        }).buffer_unordered(4).collect().await;
        let mut items = Vec::new();
        for batch in batches {
            items.extend(batch?);
        }
        Ok(crate::api::HistoryPage {
            items,
            next_cursor: next_page(&response, 50)?,
            truncated_before: None,
        })
    }

    /// A page of the account's NEAR transfers, newest first, from
    /// Nearblocks' receipt list.
    pub async fn fetch_history_page(
        &self,
        account_id: &str,
        cursor: Option<&str>,
    ) -> Result<crate::api::HistoryPage<NearHistoryEntry>, ApiError> {
        let suffix = cursor
            .map(|value| format!("&next={}", crate::api::history_page::query_value(value)))
            .unwrap_or_default();
        let page: Value = self
            .client
            .get_path(
                &self.endpoints,
                &format!("/accounts/{account_id}/receipts?limit=50{suffix}"),
            )
            .await?;
        let receipts = page["data"]
            .as_array()
            .or_decode("NEAR history: response has no data")?;
        if receipts.len() > 50 {
            return Err(ApiError::Decode(
                "NEAR history exceeds requested page size".into(),
            ));
        }
        let next_cursor = next_page(&page, 50)?;
        let hashes: std::collections::BTreeSet<String> = receipts
            .iter()
            .map(|receipt| {
                receipt["transaction_hash"]
                    .as_str()
                    .filter(|hash| !hash.is_empty())
                    .map(str::to_string)
                    .or_decode("NEAR history: missing origin transaction")
            })
            .collect::<Result<_, _>>()?;
        let fetched: Vec<_> = stream::iter(hashes)
            .map(|hash| {
                let client = self.client.clone();
                let endpoints = self.endpoints.clone();
                let account = account_id.to_string();
                async move {
                    let detail: Value = client
                        .get_path(&endpoints, &format!("/txns/{hash}/receipts"))
                        .await?;
                    near_history_from_transaction(&detail["data"], &hash, &account)
                }
            })
            .buffer_unordered(4)
            .collect()
            .await;
        let mut items = Vec::new();
        for entry in fetched {
            if let Some(entry) = entry? {
                items.push(entry);
            }
        }
        Ok(crate::api::HistoryPage {
            items,
            next_cursor,
            truncated_before: None,
        })
    }
}

/// The cursor of the page after `response`, which asked for `limit` rows.
/// Nearblocks leaves `meta` out of a page holding fewer rows than were asked
/// for, the whole list on one page; a page as full as the limit without it
/// cannot say whether more follow.
fn next_page(response: &Value, limit: usize) -> Result<Option<String>, ApiError> {
    if response.get("meta").is_none()
        && response["data"]
            .as_array()
            .is_some_and(|rows| rows.len() < limit)
    {
        return Ok(None);
    }
    let meta = response["meta"]
        .as_object()
        .or_decode("NEAR response: missing pagination metadata")?;
    match meta.get("next_page") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) if !value.is_empty() => Ok(Some(value.clone())),
        _ => Err(ApiError::decode("NEAR response: invalid next cursor")),
    }
}

fn near_ft_decimals(meta: &Value) -> Result<u8, ApiError> {
    let value = meta["decimals"]
        .as_u64()
        .or_else(|| meta["decimals"].as_str()?.parse().ok())
        .or_decode("NEAR FT: missing precision")?;
    crate::api::checked_token_decimals(u128::from(value))
}

#[derive(Default)]
struct NearFtTotal {
    received: u128,
    spent: u128,
    decimals: u8,
    timestamp: u64,
    senders: std::collections::BTreeSet<String>,
    recipients: std::collections::BTreeSet<String>,
}

fn near_ft_history(
    rows: &[Value],
    account: &str,
    txid: &str,
) -> Result<Vec<HistoryEntry>, ApiError> {
    let mut totals = std::collections::BTreeMap::<String, NearFtTotal>::new();
    let mut events = std::collections::HashSet::new();
    for row in rows {
        if row["affected_account_id"].as_str() != Some(account) {
            continue;
        }
        if !matches!(row["cause"].as_str(), Some("TRANSFER" | "MINT" | "BURN")) {
            continue;
        }
        let raw = row["delta_amount"]
            .as_str()
            .or_decode("NEAR FT history: missing amount")?;
        let incoming = !raw.starts_with('-');
        let amount: u128 = raw
            .strip_prefix('-')
            .unwrap_or(raw)
            .parse()
            .map_err(ApiError::decode)?;
        if amount == 0 {
            continue;
        }
        let contract = row["contract_account_id"]
            .as_str()
            .or_decode("NEAR FT history: missing contract")?;
        if row["meta"]["contract"]
            .as_str()
            .is_some_and(|value| value != contract)
        {
            return Err(ApiError::decode("NEAR FT metadata contract mismatch"));
        }
        let receipt = row["receipt_id"]
            .as_str()
            .filter(|value| !value.is_empty())
            .or_decode("NEAR FT history: missing receipt identity")?;
        let index = row["event_index"]
            .as_u64()
            .or_decode("NEAR FT history: missing event index")?;
        let event_type = row["event_type"]
            .as_u64()
            .or_decode("NEAR FT history: missing event type")?;
        if !events.insert((receipt, index, event_type, contract)) {
            return Err(ApiError::decode("NEAR FT transaction repeats an activity"));
        }
        let timestamp = crate::api::time::confirmed_history_time(
            row["block_timestamp"]
                .as_str()
                .and_then(|value| value.parse().ok()),
            txid,
        )?;
        let decimals = near_ft_decimals(&row["meta"])?;
        let total = totals
            .entry(contract.into())
            .or_insert_with(|| NearFtTotal {
                decimals,
                timestamp,
                ..Default::default()
            });
        if total.decimals != decimals {
            return Err(ApiError::decode(
                "NEAR FT transaction has inconsistent precision",
            ));
        }
        total.timestamp = total.timestamp.max(timestamp);
        let leg = if incoming {
            &mut total.received
        } else {
            &mut total.spent
        };
        *leg = leg
            .checked_add(amount)
            .or_decode("NEAR FT transaction amount overflow")?;
        if let Some(other) = row["involved_account_id"]
            .as_str()
            .filter(|other| *other != account)
        {
            if incoming {
                total.senders.insert(other.into());
            } else {
                total.recipients.insert(other.into());
            }
        }
    }
    Ok(totals
        .into_iter()
        .filter(|(_, total)| total.received != total.spent)
        .map(|(contract, total)| {
            let incoming = total.received > total.spent;
            let peers = if incoming {
                total.senders
            } else {
                total.recipients
            };
            HistoryEntry {
                txid: txid.to_string(),
                amount: HistoryAmount::Decimal(crate::amount::decimal::from_units(
                    total.received.abs_diff(total.spent),
                    u32::from(total.decimals),
                )),
                contract: Some(contract),
                incoming,
                outcome: HistoryOutcome::Confirmed,
                block_height: None,
                timestamp: Some(total.timestamp as f64 / 1e9),
                // One other party is named; several are not one counterparty.
                counterparty: if peers.len() == 1 {
                    peers.into_iter().next().unwrap_or_default()
                } else {
                    String::new()
                },
            }
        })
        .collect())
}

/// Read every receipt in the originating transaction before presenting its
/// net amount. The account cursor may split one origin across pages; repeating
/// that origin still returns the same complete amount rather than partial legs.
fn near_history_from_transaction(
    root: &Value,
    txid: &str,
    account: &str,
) -> Result<Option<NearHistoryEntry>, ApiError> {
    let mut pending = vec![root];
    let mut seen = std::collections::HashSet::new();
    let mut received = 0u128;
    let mut sent = 0u128;
    let mut incoming_from = std::collections::BTreeSet::new();
    let mut outgoing_to = std::collections::BTreeSet::new();
    let timestamp = root
        .pointer("/block/block_timestamp")
        .and_then(Value::as_str)
        .and_then(|time| time.parse().ok());
    let timestamp_ns = crate::api::time::confirmed_history_time(timestamp, txid)?;
    while let Some(receipt) = pending.pop() {
        let id = receipt["receipt_id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .or_decode("NEAR detail: missing receipt id")?;
        if !seen.insert(id) {
            continue;
        }
        if seen.len() > 1000 {
            return Err(ApiError::Rejected(
                "NEAR transaction exceeds 1000 receipts".into(),
            ));
        }
        let children = receipt["receipts"]
            .as_array()
            .or_decode("NEAR detail: incomplete receipt tree")?;
        pending.extend(children);
        let success = receipt
            .pointer("/outcome/status")
            .and_then(Value::as_bool)
            .or_decode("NEAR detail: receipt has no execution outcome")?;
        let predecessor = receipt["predecessor_account_id"]
            .as_str()
            .or_decode("NEAR detail: missing predecessor")?;
        let receiver = receipt["receiver_account_id"]
            .as_str()
            .or_decode("NEAR detail: missing receiver")?;
        if !success || predecessor == "system" || (predecessor == account) == (receiver == account)
        {
            continue;
        }
        let actions = receipt["actions"]
            .as_array()
            .or_decode("NEAR detail: missing actions")?;
        let mut deposit = 0u128;
        for action in actions {
            if !matches!(
                action["action"].as_str(),
                Some("TRANSFER" | "FUNCTION_CALL")
            ) {
                continue;
            }
            let amount = action
                .pointer("/args/deposit")
                .and_then(Value::as_str)
                .and_then(|amount| amount.parse::<u128>().ok())
                .or_decode("NEAR detail: malformed attached deposit")?;
            deposit = deposit
                .checked_add(amount)
                .or_decode("NEAR attached deposit overflow")?;
        }
        if receiver == account {
            received = received
                .checked_add(deposit)
                .or_decode("NEAR received amount overflow")?;
            if deposit > 0 {
                incoming_from.insert(predecessor.to_string());
            }
        } else {
            sent = sent
                .checked_add(deposit)
                .or_decode("NEAR sent amount overflow")?;
            if deposit > 0 {
                outgoing_to.insert(receiver.to_string());
            }
        }
    }
    if received == sent {
        return Ok(None);
    }
    let is_incoming = received > sent;
    Ok(Some(NearHistoryEntry {
        txid: txid.into(),
        timestamp_ns,
        from: if is_incoming && incoming_from.len() == 1 {
            incoming_from.into_iter().next().unwrap()
        } else if !is_incoming {
            account.into()
        } else {
            String::new()
        },
        to: if !is_incoming && outgoing_to.len() == 1 {
            outgoing_to.into_iter().next().unwrap()
        } else if is_incoming {
            account.into()
        } else {
            String::new()
        },
        amount_yocto: received.abs_diff(sent).to_string(),
        is_incoming,
    }))
}

#[cfg(test)]
mod history_tests {
    use super::*;
    use serde_json::json;

    fn receipt(
        id: &str,
        from: &str,
        to: &str,
        amount: &str,
        success: bool,
        children: Vec<Value>,
    ) -> Value {
        json!({"receipt_id":id,"predecessor_account_id":from,"receiver_account_id":to,"actions":[{"action":"TRANSFER","args":{"deposit":amount}}],"outcome":{"status":success},"receipts":children,"block":{"block_timestamp":"1790508277775082937"}})
    }
    #[test]
    fn complete_origin_receipts_are_netted_exactly_without_refunds() {
        let root = receipt(
            "root",
            "me.near",
            "contract.near",
            "1",
            true,
            vec![
                receipt(
                    "received",
                    "contract.near",
                    "me.near",
                    "9007199254740993000001",
                    true,
                    vec![],
                ),
                receipt("refund", "system", "me.near", "999999", true, vec![]),
                receipt("failed", "me.near", "them.near", "100", false, vec![]),
            ],
        );
        let row = near_history_from_transaction(&root, "origin", "me.near")
            .unwrap()
            .unwrap();
        assert_eq!(row.amount_yocto, "9007199254740993000000");
        assert!(row.is_incoming);
        assert_eq!(row.from, "contract.near");
        // Re-reading the same origin on another provider page is identical.
        assert_eq!(
            serde_json::to_value(&row).unwrap(),
            serde_json::to_value(
                near_history_from_transaction(&root, "origin", "me.near")
                    .unwrap()
                    .unwrap()
            )
            .unwrap()
        );
        let mut incomplete = root;
        incomplete["receipts"][0]["outcome"] = Value::Null;
        assert!(near_history_from_transaction(&incomplete, "origin", "me.near").is_err());
    }

    #[test]
    fn ft_history_uses_signed_integer_deltas_and_requires_real_precision() {
        let mut row = json!({"cause":"TRANSFER","affected_account_id":"me.near","involved_account_id":"them.near","delta_amount":"-9007199254740993000000","transaction_hash":"hash","receipt_id":"receipt","event_index":1,"event_type":1,"block_timestamp":"1791130826972666500","contract_account_id":"token.near","meta":{"decimals":6}});
        let entries = near_ft_history(&[row.clone()], "me.near", "hash").unwrap();
        assert_eq!(
            entries[0].amount,
            HistoryAmount::Decimal("9007199254740993".into())
        );
        assert!(!entries[0].incoming);
        row["meta"]["decimals"] = json!(39);
        assert!(near_ft_history(&[row], "me.near", "hash").is_err());
    }
}

#[cfg(test)]
mod paging_tests {
    use super::*;
    use serde_json::json;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

    const OWNER: &str = "me.near";

    fn origin() -> String {
        "H".repeat(44)
    }

    fn transfer(id: &str, from: &str, to: &str, amount: &str, children: Vec<Value>) -> Value {
        json!({"receipt_id": id, "predecessor_account_id": from, "receiver_account_id": to,
               "actions": [{"action": "TRANSFER", "args": {"deposit": amount}}],
               "outcome": {"status": true}, "receipts": children,
               "block": {"block_timestamp": "1700000000000000000"}})
    }

    fn token_activity(index: u64, delta: &str) -> Value {
        json!({"affected_account_id": OWNER, "involved_account_id": "other.near",
               "contract_account_id": "token.near", "delta_amount": delta, "cause": "TRANSFER",
               "receipt_id": format!("ft-{index}"), "event_index": index, "event_type": 1,
               "block_timestamp": "1700000000000000000", "meta": {"decimals": 6},
               "transaction_hash": origin()})
    }

    /// Nearblocks: the account's receipt and token lists name one origin on
    /// every row, fifty to a page with a cursor to the next, and the origin's
    /// complete receipts and token activity.
    async fn provider() -> MockServer {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(|request: &Request| {
                let continued = request.url.query_pairs().any(|(key, _)| key == "next");
                let path = request.url.path().to_string();
                let body = if path == format!("/accounts/{OWNER}/receipts") {
                    let rows = vec![json!({"transaction_hash": origin()}); if continued { 1 } else { 50 }];
                    json!({"data": rows, "meta": {"next_page": if continued { Value::Null } else { "native-next".into() }}})
                } else if path == format!("/accounts/{OWNER}/ft-txns") {
                    let rows: Vec<_> = if continued {
                        vec![token_activity(51, "123")]
                    } else {
                        (0..50).map(|index| token_activity(index, "1")).collect()
                    };
                    json!({"data": rows, "meta": {"next_page": if continued { Value::Null } else { "ft-next".into() }}})
                } else if path == format!("/txns/{}/receipts", origin()) {
                    let child = transfer("child", OWNER, "contract.near", "3000000000000000000000000", vec![]);
                    json!({"data": transfer("root", "other.near", OWNER, "10000000000000000000000000", vec![child])})
                } else if path == format!("/txns/{}/fts", origin()) {
                    json!({"data": [token_activity(0, "9000000"), token_activity(1, "-2000000")]})
                } else {
                    return ResponseTemplate::new(404);
                };
                ResponseTemplate::new(200).set_body_json(body)
            })
            .mount(&server)
            .await;
        server
    }

    async fn requests(server: &MockServer, path: &str) -> Vec<String> {
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|request| request.url.path() == path)
            .map(|request| request.url.query().unwrap_or_default().to_string())
            .collect()
    }

    /// Fifty receipts of one origin on a page read that origin once and give
    /// one row; the page's cursor is the next request's `next`, and the last
    /// page names none. Each page reads its origins afresh.
    #[tokio::test]
    async fn a_receipt_page_reads_each_origin_once_and_follows_the_cursor() {
        let server = provider().await;
        let client = NearblocksClient::new(std::sync::Arc::new(vec![server.uri()]));
        let first = client.fetch_history_page(OWNER, None).await.unwrap();
        assert_eq!(first.next_cursor.as_deref(), Some("native-next"));
        let amounts: Vec<_> = first
            .items
            .iter()
            .map(|row| row.amount_yocto.as_str())
            .collect();
        assert_eq!(amounts, ["7000000000000000000000000"]);
        assert!(first.items[0].is_incoming);
        let second = client
            .fetch_history_page(OWNER, first.next_cursor.as_deref())
            .await
            .unwrap();
        assert_eq!(second.next_cursor, None);
        assert_eq!(
            serde_json::to_value(&second.items).unwrap(),
            serde_json::to_value(&first.items).unwrap()
        );
        assert_eq!(
            requests(&server, &format!("/accounts/{OWNER}/receipts")).await,
            ["limit=50", "limit=50&next=native-next"]
        );
        assert_eq!(
            requests(&server, &format!("/txns/{}/receipts", origin()))
                .await
                .len(),
            2
        );
    }

    /// The same for token activity: a page of fifty rows of one origin reads
    /// that origin's complete activity once, netted to one row.
    #[tokio::test]
    async fn a_token_page_reads_each_origin_once_and_follows_the_cursor() {
        let server = provider().await;
        let client = NearblocksClient::new(std::sync::Arc::new(vec![server.uri()]));
        let first = client.fetch_ft_history_page(OWNER, None).await.unwrap();
        assert_eq!(first.next_cursor.as_deref(), Some("ft-next"));
        let amounts: Vec<_> = first.items.iter().map(|row| row.amount.clone()).collect();
        assert_eq!(amounts, [HistoryAmount::Decimal("7".into())]);
        let second = client
            .fetch_ft_history_page(OWNER, first.next_cursor.as_deref())
            .await
            .unwrap();
        assert_eq!(second.next_cursor, None);
        assert_eq!(second.items, first.items);
        assert_eq!(
            requests(&server, &format!("/accounts/{OWNER}/ft-txns")).await,
            ["limit=50", "limit=50&next=ft-next"]
        );
        assert_eq!(
            requests(&server, &format!("/txns/{}/fts", origin()))
                .await
                .len(),
            2
        );
    }
}

#[cfg(test)]
mod inventory_tests {
    use super::*;
    use serde_json::json;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

    /// An inventory of two pages, the second behind an opaque cursor that
    /// needs escaping, its token at `decimals`.
    async fn inventory(decimals: u64) -> Result<Vec<crate::api::HeldToken>, ApiError> {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(move |request: &Request| {
                assert_eq!(request.url.path(), "/accounts/holder.near/assets/fts");
                let next = request
                    .url
                    .query_pairs()
                    .find(|(key, _)| key == "next")
                    .map(|(_, value)| value.into_owned());
                ResponseTemplate::new(200).set_body_json(match next.as_deref() {
                    None => json!({"data": [{"contract": "first.near", "amount": "1000000",
                        "meta": {"decimals": 6}}], "meta": {"next_page": "opaque+/="}}),
                    Some("opaque+/=") => json!({"data": [{"contract": "second.near",
                        "amount": "2500000", "meta": {"decimals": decimals}}],
                        "meta": {"next_page": null}}),
                    Some(other) => panic!("unexpected cursor {other}"),
                })
            })
            .mount(&server)
            .await;
        NearblocksClient::new(std::sync::Arc::new(vec![server.uri()]))
            .fetch_ft_holdings("holder.near")
            .await
    }

    /// One page of holdings, as `assets/fts?limit=250` answers it.
    async fn one_page(page: Value) -> Result<Vec<crate::api::HeldToken>, ApiError> {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(ResponseTemplate::new(200).set_body_json(page))
            .expect(1)
            .mount(&server)
            .await;
        NearblocksClient::new(std::sync::Arc::new(vec![server.uri()]))
            .fetch_ft_holdings("holder.near")
            .await
    }

    fn holdings(count: usize) -> Vec<Value> {
        (0..count)
            .map(|index| {
                json!({"contract": format!("t{index}.near"), "amount": "1",
                "meta": {"decimals": 6}})
            })
            .collect()
    }

    /// Nearblocks answers a list shorter than the limit with no `meta`
    /// (2026-12-10); a full page without one could be followed by more.
    #[tokio::test]
    async fn a_page_without_meta_ends_the_list_only_when_short_of_the_limit() {
        let held = one_page(json!({"data": holdings(4)})).await.unwrap();
        assert_eq!(held.len(), 4);
        let error = one_page(json!({"data": holdings(250)})).await.unwrap_err();
        assert!(
            error.to_string().contains("missing pagination metadata"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn the_ft_inventory_is_read_through_its_cursor_to_the_last_page() {
        let held = inventory(6).await.unwrap();
        assert_eq!(
            held.iter()
                .map(|token| (token.contract.as_str(), token.balance_raw, token.decimals))
                .collect::<Vec<_>>(),
            [
                ("first.near", 1_000_000, Some(6)),
                ("second.near", 2_500_000, Some(6))
            ]
        );
    }

    /// No amount is scaled past 38 places, so a token claiming more refuses
    /// the inventory rather than reading as some other amount.
    #[tokio::test]
    async fn a_token_past_38_decimals_refuses_the_inventory() {
        let error = inventory(39).await.unwrap_err().to_string();
        assert!(error.contains("precision limit (38)"), "{error}");
    }
}
