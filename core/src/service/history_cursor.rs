//! History pagination cursor surface for `WalletService`.
//!
//! These methods are thin, synchronous delegations to `self.history_pagination`
//! (cursor/page/exhaustion bookkeeping for the per-(chain, wallet) history
//! feed) — bookkeeping, not a chain read, which is why they are not in
//! [`super::network`].

use super::*;

/// Where the next history page for one (chain, wallet) starts.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryCursor {
    /// Cursor chains (the UTXO family). `None` before the first fetch.
    pub next_cursor: Option<String>,
    /// Page-numbered chains (EVM). Zero before the first fetch.
    pub next_page: u32,
    /// Every page has been fetched. No further request until a reset.
    pub is_exhausted: bool,
}

impl WalletService {
    /// Where the next history fetch for this (chain, wallet) starts.
    pub fn history_cursor(
        &self,
        chain_id: crate::registry::Chain,
        wallet_id: String,
    ) -> HistoryCursor {
        HistoryCursor {
            next_cursor: self.history_pagination.cursor(chain_id, &wallet_id),
            next_page: self.history_pagination.page(chain_id, &wallet_id),
            is_exhausted: self.history_pagination.is_exhausted(chain_id, &wallet_id),
        }
    }

    /// Wallets whose family's history feed has had a page read and has
    /// pages left, for the transaction snapshot. A front end asks nothing per
    /// wallet.
    pub(crate) async fn wallets_with_more_history_now(&self) -> Vec<String> {
        self.wallet_state
            .read()
            .await
            .wallets
            .iter()
            .filter(|wallet| {
                self.history_pagination
                    .has_more(wallet.family(), &wallet.id)
            })
            .map(|wallet| wallet.id.clone())
            .collect()
    }

    /// Wallets whose network's nodes cut their history, with where, for
    /// the transaction snapshot.
    async fn truncated_history_now(&self) -> Vec<crate::service::TruncatedHistory> {
        self.wallet_state
            .read()
            .await
            .wallets
            .iter()
            .filter_map(|wallet| {
                Some(crate::service::TruncatedHistory {
                    wallet_id: wallet.id.clone(),
                    kept_since_unix: self
                        .history_pagination
                        .truncated_before(wallet.family(), &wallet.id)?,
                })
            })
            .collect()
    }

    /// What the transaction snapshot says of history beyond its records:
    /// which wallets have more of it, which failed to read it last, and
    /// which the network's nodes cut short.
    pub(crate) async fn history_status_now(
        &self,
    ) -> (
        Vec<String>,
        Vec<String>,
        Vec<crate::service::TruncatedHistory>,
    ) {
        (
            self.wallets_with_more_history_now().await,
            self.diagnostic_runs.wallets_with_failed_history(),
            self.truncated_history_now().await,
        )
    }
}

// Core-internal cursor writes. Not exported: `history_bitcoin` and
// `history_refresh` call these, no front end does.
impl WalletService {
    /// Record the cursor returned after a successful cursor-based fetch, and
    /// where the source cut the history if it did. Pass `None` when the
    /// chain confirms there are no more pages — this marks the chain as
    /// exhausted.
    pub fn advance_history_cursor(
        &self,
        chain_id: crate::registry::Chain,
        wallet_id: String,
        next_cursor: Option<String>,
        truncated_before: Option<f64>,
    ) -> Result<(), SpectraBridgeError> {
        Ok(self.history_pagination.advance_cursor_checked(
            chain_id,
            &wallet_id,
            next_cursor,
            truncated_before,
        )?)
    }

    /// Record the page just fetched, and whether it was the last one.
    ///
    /// For the page-based family (EVM), where a page number is absolute rather
    /// than a cursor. One write, so a reader never sees half an update.
    pub fn set_history_page(
        &self,
        chain_id: crate::registry::Chain,
        wallet_id: String,
        page: u32,
        is_exhausted: bool,
    ) -> Result<(), SpectraBridgeError> {
        Ok(self
            .history_pagination
            .set_page_checked(chain_id, &wallet_id, page, is_exhausted)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Chain;

    /// A wallet has more history only once a page has been read and pages
    /// remain; a failed read is reported until a read works.
    #[tokio::test]
    async fn more_history_needs_a_page_read_and_a_failed_read_is_reported() {
        use crate::service::{HistoryRefreshOutcome, HistoryWalletDiagnostics};
        let path = std::env::temp_dir()
            .join(format!("history-status-{}.sqlite", crate::store::new_id()))
            .to_string_lossy()
            .into_owned();
        let database = crate::wallet_db::WalletDatabase::new(&path);
        for (id, chain, address) in [
            ("btc", Chain::Bitcoin, "bc1qreceive"),
            (
                "eth",
                Chain::Ethereum,
                "0x1111111111111111111111111111111111111111",
            ),
        ] {
            crate::wallet_db::wallet_upsert(
                &database,
                &crate::store::state::WalletState::single_address(
                    id, id, chain, address, None, true,
                ),
            )
            .unwrap();
        }
        drop(database);
        let service = WalletService::new(vec![]).unwrap();
        service.opened(path.clone()).await.unwrap();
        let none: Vec<String> = Vec::new();
        assert_eq!(
            service.history_status_now().await,
            (none.clone(), none.clone(), Vec::new())
        );

        service
            .advance_history_cursor(Chain::Bitcoin, "btc".into(), Some("next".into()), None)
            .unwrap();
        service
            .set_history_page(Chain::Ethereum, "eth".into(), 1, true)
            .unwrap();
        assert_eq!(service.wallets_with_more_history_now().await, ["btc"]);

        let run = |error: Option<&str>| HistoryRefreshOutcome {
            wallets_refreshed: u32::from(error.is_none()),
            wallets_failed: u32::from(error.is_some()),
            added: 0,
            updated: 0,
            exhausted: false,
            diagnostics: vec![HistoryWalletDiagnostics {
                wallet_id: "eth".into(),
                identifier: "0x1111111111111111111111111111111111111111".into(),
                source_used: "none".into(),
                transaction_count: 0,
                next_cursor: None,
                error: error.map(Into::into),
            }],
        };
        let failed = || async {
            service
                .transaction_snapshot()
                .await
                .unwrap()
                .wallets_with_failed_history
        };
        service
            .record_history_run(Chain::Ethereum, &Ok(run(Some("timed out"))))
            .await;
        assert_eq!(failed().await, ["eth"]);
        service
            .record_history_run(Chain::Ethereum, &Ok(run(None)))
            .await;
        assert_eq!(failed().await, none);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn pagination_updates_and_resets_do_not_cross_wallet_or_chain_boundaries() {
        let service = WalletService::new(vec![]).unwrap();
        service
            .advance_history_cursor(
                crate::registry::Chain::Bitcoin,
                "a".into(),
                Some("next".into()),
                None,
            )
            .unwrap();
        service
            .set_history_page(crate::registry::Chain::Ethereum, "a".into(), 4, true)
            .unwrap();
        service
            .set_history_page(crate::registry::Chain::Ethereum, "b".into(), 2, false)
            .unwrap();
        assert_eq!(
            service
                .history_cursor(crate::registry::Chain::Bitcoin, "a".into())
                .next_cursor
                .as_deref(),
            Some("next")
        );
        assert!(
            service
                .history_cursor(crate::registry::Chain::Ethereum, "a".into())
                .is_exhausted
        );
        service.history_pagination.reset_all_for_wallet("a");
        assert_eq!(
            service
                .history_cursor(crate::registry::Chain::Ethereum, "a".into())
                .next_page,
            0
        );
        assert_eq!(
            service
                .history_cursor(crate::registry::Chain::Ethereum, "b".into())
                .next_page,
            2
        );
        assert!(
            service
                .history_cursor(crate::registry::Chain::Bitcoin, "a".into())
                .next_cursor
                .is_none()
        );
    }
}
