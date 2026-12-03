//! The sites a wallet is connected to: each page origin the user let read
//! the wallet and ask it to sign, and when.
use rusqlite::params;

use super::WalletDatabase;
use super::connection::{now_secs, with_conn};
use super::error::DbError;

/// Connect `origin` to `wallet_id`, keeping when it first connected.
pub(crate) fn dapp_connection_save(
    database: &WalletDatabase,
    wallet_id: &str,
    origin: &str,
) -> Result<(), DbError> {
    with_conn(database, |conn| {
        conn.execute(
            "INSERT OR IGNORE INTO dapp_connections (wallet_id, origin, connected_at)
             VALUES (?1, ?2, ?3)",
            params![wallet_id, origin, now_secs()],
        )
        .map_err(DbError::from)?;
        Ok(())
    })
}

/// The origins `wallet_id` is connected to, with when each connected, the
/// latest first.
pub(crate) fn dapp_connections_for_wallet(
    database: &WalletDatabase,
    wallet_id: &str,
) -> Result<Vec<(String, i64)>, DbError> {
    with_conn(database, |conn| {
        let mut statement = conn
            .prepare(
                "SELECT origin, connected_at FROM dapp_connections WHERE wallet_id = ?1
                 ORDER BY connected_at DESC, origin",
            )
            .map_err(DbError::from)?;
        let rows = statement
            .query_map(params![wallet_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(DbError::from)?;
        rows.collect::<Result<_, _>>().map_err(DbError::from)
    })
}

pub(crate) fn dapp_connection_delete(
    database: &WalletDatabase,
    wallet_id: &str,
    origin: &str,
) -> Result<(), DbError> {
    with_conn(database, |conn| {
        conn.execute(
            "DELETE FROM dapp_connections WHERE wallet_id = ?1 AND origin = ?2",
            params![wallet_id, origin],
        )
        .map_err(DbError::from)?;
        Ok(())
    })
}
