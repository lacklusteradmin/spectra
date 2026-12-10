use crate::service::WalletService;
use crate::store::persistence_models::TransactionRecord;

fn tmp_db(tag: &str) -> crate::test_support::TempPath {
    crate::test_support::temp_path(&format!("spectra-tx-store-{tag}.sqlite"))
}

async fn opened(tag: &str) -> (std::sync::Arc<WalletService>, crate::test_support::TempPath) {
    let service = WalletService::new(Vec::new()).expect("service");
    let db = tmp_db(tag);
    service.opened(db.string()).await.expect("open");
    (service, db)
}

fn record(id: &str, wallet: &str, status: &str) -> TransactionRecord {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "walletId": wallet,
        "kind": "send",
        "status": status,
        "walletName": "W",
        "assetDisplayName": "Bitcoin",
        "symbol": "BTC",
        "chainId": "bitcoin",
        "amount": "1",
        "address": "bc1qexample",
        "transactionHash": format!("hash-{id}"),
        "createdAtUnix": 0.0,
    }))
    .expect("fixture must match TransactionRecord")
}

/// Clearing deletes what it cannot decode: a record written by another build
/// would otherwise fail a reset after its wallets were already removed.
#[tokio::test]
async fn clearing_removes_records_this_build_cannot_read() {
    let (service, scratch) = opened("clear-unreadable").await;
    let db = scratch.string();
    rusqlite::Connection::open(&db)
        .expect("open")
        .execute(
            "INSERT INTO history_records (id, chain_id, created_at, payload)
             VALUES ('old', 'bitcoin', 0, '{\"id\":\"old\",\"kind\":\"send\",\"status\":\"pending\"}')",
            [],
        )
        .expect("insert");
    assert!(
        service.transactions().await.is_err(),
        "fixture must not decode"
    );

    crate::wallet_db::history_clear(&crate::wallet_db::WalletDatabase::new(&db)).expect("clear");
    assert!(service.transactions().await.expect("read").is_empty());
}

/// Without a bound store the error says what to do, rather than reading
/// somewhere nobody will look.
#[tokio::test]
async fn reads_require_an_opened_store() {
    let service = WalletService::new(Vec::new()).expect("service");
    let error = service.transactions().await.expect_err("must refuse");
    assert!(
        error.to_string().contains("open_state"),
        "unhelpful error: {error}"
    );
}

/// A record is indexed under its own Unix time, which it keeps.
#[tokio::test]
async fn created_at_uses_unix_time_in_payload_and_index() {
    let (service, scratch) = opened("epoch").await;
    let db = scratch.string();
    let mut dated = record("tx1", "w1", "confirmed");
    dated.created_at_unix = 1_700_000_000.0;
    service
        .upsert_history_records(vec![dated])
        .await
        .expect("upsert");

    let index: f64 = rusqlite::Connection::open(&db)
        .expect("open")
        .query_row("SELECT created_at FROM history_records", [], |row| {
            row.get(0)
        })
        .expect("index");
    assert_eq!(index, 1_700_000_000.0);
    assert_eq!(
        service.transactions().await.expect("read")[0].created_at_unix,
        1_700_000_000.0
    );
}
