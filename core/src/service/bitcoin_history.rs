//! Esplora pagination shared by a single address and an HD account.
//!
//! Provider pages and UI pages are different sizes. The opaque core cursor
//! retains unconsumed rows and each address's provider cursor. Complete block
//! cohorts are merged before being displayed, so an HD transfer split across
//! addresses or provider pages is counted exactly once.

use crate::api::utxo::UtxoHistoryEntry;
use crate::api::{HistoryPage, error::ApiError};
use crate::registry::Chain;
use crate::store::wallet_domain::{TransactionKind, TransactionStatus};
use futures::{StreamExt, TryStreamExt, stream};
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::future::Future;

/// One transfer of a Bitcoin wallet's history, netted over its addresses.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BitcoinHistorySnapshot {
    pub txid: String,
    /// The net movement, as an exact decimal in BTC.
    pub amount_btc: String,
    pub kind: TransactionKind,
    pub status: TransactionStatus,
    pub block_height: Option<i64>,
    pub created_at_unix: f64,
}

#[derive(Serialize, Deserialize)]
struct AddressCursor {
    address: String,
    after: Option<String>,
    exhausted: bool,
    rows: VecDeque<UtxoHistoryEntry>,
    visited: HashSet<String>,
}

#[derive(Serialize, Deserialize)]
struct Cursor {
    network: Chain,
    sources: Vec<AddressCursor>,
    ready: VecDeque<BitcoinHistorySnapshot>,
}

fn height(row: &UtxoHistoryEntry) -> u64 {
    if row.confirmed {
        row.block_height.unwrap_or(0)
    } else {
        u64::MAX
    }
}

async fn refill<F, Fut>(
    source: &mut AddressCursor,
    fetch: &F,
    remaining: &mut usize,
) -> Result<(), ApiError>
where
    F: Fn(String, Option<String>) -> Fut,
    Fut: Future<Output = Result<crate::api::HistoryPage<UtxoHistoryEntry>, ApiError>>,
{
    if *remaining == 0 {
        return Err(ApiError::Rejected(
            "history page exceeded 256 provider requests; refresh a smaller address scope".into(),
        ));
    }
    *remaining -= 1;
    let rows = fetch(source.address.clone(), source.after.clone()).await?;
    accept_page(source, rows)
}

fn accept_page(
    source: &mut AddressCursor,
    page: crate::api::HistoryPage<UtxoHistoryEntry>,
) -> Result<(), ApiError> {
    let rows = page.items;
    if rows
        .iter()
        .any(|r| r.txid.is_empty() || (r.confirmed && r.block_height.is_none()))
    {
        return Err(ApiError::Decode(
            "bitcoin history: provider returned an incomplete transaction".into(),
        ));
    }
    if rows
        .windows(2)
        .any(|pair| height(&pair[0]) < height(&pair[1]))
    {
        return Err(ApiError::Decode(
            "bitcoin history: provider page is not in descending block order".into(),
        ));
    }
    if let Some(next) = &page.next_cursor
        && !source.visited.insert(next.clone())
    {
        return Err(ApiError::Decode(
            "history provider repeated a pagination cursor".into(),
        ));
    }
    source.exhausted = page.next_cursor.is_none();
    source.after = page.next_cursor;
    source.rows.extend(rows);
    Ok(())
}

pub(crate) async fn page<F, Fut>(
    network: Chain,
    addresses: &[String],
    previous: Option<&str>,
    limit: usize,
    fetch: F,
) -> Result<HistoryPage<BitcoinHistorySnapshot>, ApiError>
where
    F: Fn(String, Option<String>) -> Fut,
    Fut: Future<Output = Result<crate::api::HistoryPage<UtxoHistoryEntry>, ApiError>>,
{
    if addresses.is_empty() || limit == 0 {
        return Err(ApiError::Decode(
            "bitcoin history: empty scope or page size".into(),
        ));
    }
    let mut cursor = match previous {
        Some(raw) => {
            let saved: Cursor = serde_json::from_str(raw)
                .map_err(|e| ApiError::Decode(format!("bitcoin history cursor: {e}")))?;
            if saved.network != network
                || !saved
                    .sources
                    .iter()
                    .map(|s| &s.address)
                    .eq(addresses.iter())
            {
                return Err(ApiError::Decode(
                    "bitcoin history scope changed; refresh before loading more".into(),
                ));
            }
            saved
        }
        None => Cursor {
            network,
            ready: VecDeque::new(),
            sources: addresses
                .iter()
                .map(|address| AddressCursor {
                    address: address.clone(),
                    after: None,
                    exhausted: false,
                    rows: VecDeque::new(),
                    visited: HashSet::new(),
                })
                .collect(),
        },
    };
    let mut items = Vec::new();
    let mut remaining_requests = 256usize;
    while items.len() < limit {
        if let Some(item) = cursor.ready.pop_front() {
            items.push(item);
            continue;
        }
        // Keep the HD fan-out bounded without paying one network round trip
        // per address in sequence. Each future exclusively owns its cursor.
        let mut requests = Vec::new();
        for (index, source) in cursor.sources.iter().enumerate() {
            if source.rows.is_empty() && !source.exhausted {
                requests.push((index, fetch(source.address.clone(), source.after.clone())));
            }
        }
        if requests.len() > remaining_requests {
            return Err(ApiError::Rejected(
                "history page exceeded 256 provider requests".into(),
            ));
        }
        remaining_requests -= requests.len();
        let pages = stream::iter(requests)
            .map(|(index, request)| async move { request.await.map(|rows| (index, rows)) })
            .buffer_unordered(4)
            .try_collect::<Vec<_>>()
            .await?;
        for (index, rows) in pages {
            accept_page(&mut cursor.sources[index], rows)?;
        }
        let Some(top) = cursor
            .sources
            .iter()
            .filter_map(|s| s.rows.front().map(height))
            .max()
        else {
            break;
        };
        let mut cohort = Vec::new();
        for source in &mut cursor.sources {
            loop {
                while source.rows.front().is_some_and(|r| height(r) == top) {
                    cohort.push(source.rows.pop_front().unwrap());
                }
                if source.rows.is_empty() && !source.exhausted {
                    refill(source, &fetch, &mut remaining_requests).await?;
                } else {
                    break;
                }
            }
        }
        // Sum in satoshis before conversion; floats must not decide whether
        // an internal transfer has a zero net change.
        let mut grouped = std::collections::BTreeMap::<String, (i128, UtxoHistoryEntry)>::new();
        for row in cohort {
            let entry = grouped.entry(row.txid.clone()).or_insert((0, row.clone()));
            entry.0 += i128::from(row.net_sats);
        }
        let mut merged = grouped
            .into_values()
            .filter(|(net, _)| *net != 0)
            .map(|(net, row)| BitcoinHistorySnapshot {
                txid: row.txid,
                amount_btc: crate::amount::decimal::from_units(
                    net.unsigned_abs(),
                    u32::from(network.native_decimals()),
                ),
                kind: if net > 0 {
                    TransactionKind::Receive
                } else {
                    TransactionKind::Send
                },
                status: if row.confirmed {
                    TransactionStatus::Confirmed
                } else {
                    TransactionStatus::Pending
                },
                block_height: row.block_height.map(|h| h as i64),
                created_at_unix: row.block_time.unwrap_or(0) as f64,
            })
            .collect::<Vec<_>>();
        merged.sort_by(|a, b| {
            b.created_at_unix
                .total_cmp(&a.created_at_unix)
                .then_with(|| a.txid.cmp(&b.txid))
        });
        cursor.ready.extend(merged);
    }
    let more = !cursor.ready.is_empty()
        || cursor
            .sources
            .iter()
            .any(|s| !s.exhausted || !s.rows.is_empty());
    let next_cursor = more.then(|| serde_json::to_string(&cursor)).transpose()?;
    Ok(HistoryPage {
        items,
        next_cursor,
        truncated_before: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rows(count: u64) -> Vec<UtxoHistoryEntry> {
        (1..=count)
            .rev()
            .map(|i| UtxoHistoryEntry {
                txid: format!("{i:064x}"),
                confirmed: true,
                block_height: Some(i),
                block_time: Some(i),
                net_sats: 100,
                fee_sats: None,
            })
            .collect()
    }
    fn provider(
        all: Vec<UtxoHistoryEntry>,
        after: Option<String>,
    ) -> crate::api::HistoryPage<UtxoHistoryEntry> {
        let start = after
            .map(|id| all.iter().position(|r| r.txid == id).unwrap() + 1)
            .unwrap_or(0);
        let items = all.into_iter().skip(start).take(25).collect::<Vec<_>>();
        let next_cursor = (items.len() == 25).then(|| items.last().unwrap().txid.clone());
        crate::api::HistoryPage {
            items,
            next_cursor,
            truncated_before: None,
        }
    }
    #[tokio::test]
    async fn pages_do_not_repeat_or_drop_rows_at_provider_boundaries() {
        for count in [0, 10, 20, 25, 26, 50, 61] {
            let mut cursor = None;
            let mut seen = Vec::new();
            let calls = std::sync::Mutex::new(Vec::new());
            for _ in 0..10 {
                let result = page(
                    Chain::Bitcoin,
                    &["a".into()],
                    cursor.as_deref(),
                    10,
                    |_, after| {
                        calls.lock().unwrap().push(after.clone());
                        std::future::ready(Ok(provider(rows(count), after)))
                    },
                )
                .await
                .unwrap();
                seen.extend(result.items.into_iter().map(|i| i.txid));
                cursor = result.next_cursor;
                if cursor.is_none() {
                    break;
                }
            }
            assert!(cursor.is_none());
            assert_eq!(
                seen,
                rows(count).into_iter().map(|r| r.txid).collect::<Vec<_>>()
            );
            let calls = calls.into_inner().unwrap();
            assert_eq!(calls.iter().filter(|c| c.is_none()).count(), 1);
            assert_eq!(calls.len(), count as usize / 25 + 1);
        }
    }

    #[tokio::test]
    async fn peercoin_account_history_uses_six_decimal_units_and_network_bound_cursors() {
        for chain in [Chain::Peercoin, Chain::PeercoinTestnet] {
            let mut a = rows(2);
            a[0].net_sats = 1_123_456;
            a[1].net_sats = -500_000;
            let b = a
                .iter()
                .map(|row| {
                    let mut row = row.clone();
                    row.net_sats = 100_000;
                    row
                })
                .collect::<Vec<_>>();
            let fetch = |address: String, after| {
                std::future::ready(Ok(provider(
                    if address == "a" { a.clone() } else { b.clone() },
                    after,
                )))
            };
            let first = page(chain, &["a".into(), "b".into()], None, 1, fetch)
                .await
                .unwrap();
            assert_eq!(first.items[0].amount_btc, "1.223456");
            assert_eq!(first.items[0].kind, TransactionKind::Receive);
            let next = page(
                chain,
                &["a".into(), "b".into()],
                first.next_cursor.as_deref(),
                1,
                fetch,
            )
            .await
            .unwrap();
            assert_eq!(next.items[0].amount_btc, "0.4");
            assert_eq!(next.items[0].kind, TransactionKind::Send);
            let other = if chain.is_testnet() {
                Chain::Peercoin
            } else {
                Chain::PeercoinTestnet
            };
            assert!(
                page(
                    other,
                    &["a".into(), "b".into()],
                    first.next_cursor.as_deref(),
                    1,
                    fetch
                )
                .await
                .is_err()
            );
        }
    }
    #[tokio::test]
    async fn hd_cohort_crossing_a_provider_page_is_merged_before_ui_pagination() {
        let mut a = rows(30);
        for r in &mut a {
            r.block_height = Some(100);
        }
        let mut b = a.clone();
        for r in &mut b {
            r.net_sats = -99;
        }
        // The same block may arrive in different transaction order per address.
        b.reverse();
        let mut cursor = None;
        let mut items = Vec::new();
        loop {
            let p = page(
                Chain::Bitcoin,
                &["a".into(), "b".into()],
                cursor.as_deref(),
                10,
                |address, after| {
                    std::future::ready(Ok(provider(
                        if address == "a" { a.clone() } else { b.clone() },
                        after,
                    )))
                },
            )
            .await
            .unwrap();
            items.extend(p.items);
            cursor = p.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        assert_eq!(items.len(), 30);
        assert!(
            items
                .iter()
                .all(|r| r.amount_btc == "0.00000001" && r.kind == TransactionKind::Receive)
        );
        assert_eq!(
            items.iter().map(|r| &r.txid).collect::<HashSet<_>>().len(),
            30
        );
    }
    #[tokio::test]
    async fn failures_and_repeated_cursors_do_not_claim_exhaustion() {
        let p = page(Chain::Bitcoin, &["a".into()], None, 10, |_, after| {
            std::future::ready(Ok(provider(rows(50), after)))
        })
        .await
        .unwrap();
        assert!(
            page(
                Chain::BitcoinTestnet4,
                &["a".into()],
                p.next_cursor.as_deref(),
                10,
                |_, _| std::future::ready(Ok(crate::api::HistoryPage {
                    items: vec![],
                    next_cursor: None,
                    truncated_before: None,
                }))
            )
            .await
            .is_err()
        );
        assert!(
            page(
                Chain::Bitcoin,
                &["a".into()],
                p.next_cursor.as_deref(),
                100,
                |_, _| std::future::ready(Err(ApiError::Decode("offline".into())))
            )
            .await
            .is_err()
        );
        assert!(
            page(Chain::Bitcoin, &["a".into()], None, 100, |_, _| {
                std::future::ready(Ok(provider(rows(25), None)))
            })
            .await
            .is_err()
        );
    }
}
