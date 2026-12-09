//! The coins a wallet holds back from its sends: each frozen outpoint, by
//! wallet and network.
use rusqlite::params;

use super::WalletDatabase;
use super::connection::with_conn;
use super::error::DbError;

/// Freeze or thaw `txid:vout` of `wallet_id` on `chain_id`.
pub(crate) fn frozen_coin_set(
    database: &WalletDatabase,
    wallet_id: &str,
    chain_id: &str,
    txid: &str,
    vout: u32,
    frozen: bool,
) -> Result<(), DbError> {
    with_conn(database, |conn| {
        if frozen {
            conn.execute(
                "INSERT OR IGNORE INTO frozen_coins (wallet_id, chain_id, txid, vout)
                 VALUES (?1, ?2, ?3, ?4)",
                params![wallet_id, chain_id, txid, vout],
            )
        } else {
            conn.execute(
                "DELETE FROM frozen_coins
                 WHERE wallet_id = ?1 AND chain_id = ?2 AND txid = ?3 AND vout = ?4",
                params![wallet_id, chain_id, txid, vout],
            )
        }
        .map_err(DbError::from)?;
        Ok(())
    })
}

/// The outpoints `wallet_id` holds back on `chain_id`.
pub(crate) fn frozen_coins(
    database: &WalletDatabase,
    wallet_id: &str,
    chain_id: &str,
) -> Result<Vec<(String, u32)>, DbError> {
    with_conn(database, |conn| {
        let mut statement = conn
            .prepare(
                "SELECT txid, vout FROM frozen_coins WHERE wallet_id = ?1 AND chain_id = ?2
                 ORDER BY txid, vout",
            )
            .map_err(DbError::from)?;
        let rows = statement
            .query_map(params![wallet_id, chain_id], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .map_err(DbError::from)?;
        rows.collect::<Result<_, _>>().map_err(DbError::from)
    })
}
