//! Generic interval-aware oracle data store for Nunchi chains.
//!
//! The oracle stores opaque `(NamespaceId, IntervalKey) -> payload` records in
//! authenticated state. Writers submit signed [`Transaction`]s carrying an
//! [`OracleOperation::AppendRecord`] that specifies a [`NamespaceId`],
//! [`IntervalKey`], opaque `payload` bytes, and an optional `proof`.
//! The namespace and interval key together form a two-dimensional bucket
//! address.
//!
//! Consumers query by namespace (or writer) and an inclusive interval range
//! through [`OracleLedger`], which validates requests and loads matching
//! [`OracleRecord`]s from the underlying [`OracleDB`].
//!
//! The oracle **never interprets** payloads or proofs; semantics are entirely
//! up to the consuming module. For example, a price-feed writer might post
//! TWAP values under a known namespace at each epoch bucket, while the
//! consuming module interprets the payload as a fixed-point price and the
//! proof as a BLS threshold signature.
//!
//! ## Bounds
//!
//! * [`MAX_RECORDS_PER_BUCKET`] -- maximum number of records stored in a single
//!   `(namespace, interval)` bucket. Writes that would exceed this limit are
//!   rejected with [`OracleError::IndexFull`].
//! * [`MAX_QUERY_INTERVALS`] -- maximum span of interval keys a single query
//!   may cover. Queries exceeding this span return
//!   [`OracleError::InvalidQuery`].
//!
//! ## Status
//!
//! **Alpha** -- API surface may change without notice.

mod db;
mod genesis;
mod ledger;
#[cfg(test)]
mod tests;
mod transaction;
mod types;

pub use db::OracleDB;
pub use genesis::OracleGenesis;
pub use ledger::{OracleError, OracleLedger};
pub use nunchi_common::{AccountSignature, Authorization};
pub use transaction::{OracleOperation, Transaction, TransactionPayload};
pub use types::{
    IntervalKey, NamespaceId, OracleRecord, RecordId, MAX_PAYLOAD_SIZE, MAX_PROOF_SIZE,
    MAX_QUERY_INTERVALS, MAX_RECORDS_PER_BUCKET,
};

/// Domain separator used for oracle transaction signatures and state keys.
pub const ORACLE_NAMESPACE: &[u8] = b"_NUNCHI_ORACLE";
