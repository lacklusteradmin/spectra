use crate::wallet_db::WalletDatabase;
use crate::wallet_db::error::DbError;
use std::sync::{Arc, mpsc};
use std::time::Duration;

fn path() -> crate::test_support::TempPath {
    crate::test_support::temp_path("spectra-connection.sqlite")
}

#[test]
fn one_blocked_database_does_not_block_another_database() {
    let (a_path, b_path) = (path(), path());
    let a = WalletDatabase::new(&a_path.string());
    let b = WalletDatabase::new(&b_path.string());
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        a.with_connection(|_| {
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            Ok::<_, DbError>(())
        })
    });
    started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let (done_tx, done_rx) = mpsc::channel();
    let second = std::thread::spawn(move || {
        let result = b.with_connection(|conn| {
            conn.query_row("SELECT 1", [], |row| row.get::<_, i32>(0))
                .map_err(DbError::from)
        });
        done_tx.send(result).unwrap();
    });
    let result = done_rx.recv_timeout(Duration::from_secs(5));
    release_tx.send(()).unwrap();
    worker.join().unwrap().unwrap();
    second.join().unwrap();
    assert_eq!(result.unwrap().unwrap(), 1);
}

#[test]
fn cloned_handle_keeps_connection_until_last_owner_releases_it() {
    let scratch = path();
    let path = scratch.string();
    let first = WalletDatabase::new(&path);
    let second = first.clone();
    assert!(Arc::ptr_eq(&first, &second));
    first
        .with_connection(|conn| {
            conn.execute_batch("CREATE TEMP TABLE lifetime_marker (id INTEGER)")
                .map_err(DbError::from)
        })
        .unwrap();
    let weak = Arc::downgrade(&first);
    drop(first);
    assert!(weak.upgrade().is_some());
    drop(second);
    assert!(weak.upgrade().is_none());
    let reopened = WalletDatabase::new(&path);
    reopened
        .with_connection(|conn| {
            let count: i32 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_temp_master WHERE name = 'lifetime_marker'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 0);
            Ok::<_, DbError>(())
        })
        .unwrap();
}

#[tokio::test]
async fn service_holds_connection_until_rebind_or_drop() {
    let service = crate::service::WalletService::new(vec![]).unwrap();
    let scratch = path();
    let first_path = scratch.string();
    service.opened(first_path.clone()).await.unwrap();
    let weak = Arc::downgrade(&service.state_binding.connection().await.unwrap());
    assert!(weak.upgrade().is_some());
    let scratch = path();
    service.opened(scratch.string()).await.unwrap();
    assert!(weak.upgrade().is_none());
    let active = Arc::downgrade(&service.state_binding.connection().await.unwrap());
    drop(service);
    assert!(active.upgrade().is_none());
}

/// The history table takes only a record a page can read: a JSON payload
/// with a text id and a known status. Anything else is refused on write,
/// before it can reach a page.
#[test]
fn a_history_row_without_a_text_id_or_with_an_unknown_status_is_refused() {
    let scratch = path();
    let database = WalletDatabase::new(&scratch.string());
    database
        .with_connection(|conn| {
            let insert = |payload: &str| {
                conn.execute(
                    "INSERT INTO history_records (id, chain_id, created_at, payload)
                     VALUES ('row', 'bitcoin', 0, ?1)",
                    [payload],
                )
            };
            for payload in [
                "{}",
                r#"{"id":42,"kind":"receive","status":"confirmed"}"#,
                r#"{"id":"row","kind":"receive","status":"unknown"}"#,
            ] {
                let refused = insert(payload).unwrap_err().to_string();
                assert!(
                    refused.contains("CHECK constraint failed"),
                    "{payload}: {refused}"
                );
            }
            let count = |conn: &rusqlite::Connection| {
                conn.query_row("SELECT count(*) FROM history_records", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap()
            };
            assert_eq!(count(conn), 0);
            insert(r#"{"id":"row","kind":"receive","status":"confirmed"}"#).unwrap();
            assert_eq!(count(conn), 1);
            Ok::<_, DbError>(())
        })
        .unwrap();
}
