//! Amounts: exact decimals as they cross the FFI, what a person typed, the
//! optional shared presentation front ends may use, and a `u128` amount's
//! serialized form.

pub mod decimal;
pub mod input;
pub mod presentation;
pub(crate) mod units_u128;
