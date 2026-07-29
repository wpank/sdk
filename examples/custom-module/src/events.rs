//! Event types and helpers emitted by the custom module ledger.
//!
//! Each successful [`crate::CustomLedger::apply_transaction`] call emits
//! exactly one event: either [`ValueSet`] (for
//! [`CustomOperation::SetValue`](crate::CustomOperation::SetValue)) or
//! [`ValueCleared`] (for
//! [`CustomOperation::ClearValue`](crate::CustomOperation::ClearValue)).
//! On error, no events are emitted.

use commonware_codec::{Encode, EncodeSize, Error, Read, ReadExt, Write};
use nunchi_common::{Address, Event};

/// Event topic for [`ValueSet`] events.
pub const VALUE_SET_EVENT: &[u8] = b"custom.value_set.v1";
/// Event topic for [`ValueCleared`] events.
pub const VALUE_CLEARED_EVENT: &[u8] = b"custom.value_cleared.v1";

/// Event payload recording that an account's custom value was set.
///
/// Emitted by [`crate::CustomLedger::apply_transaction`] when the operation is
/// [`CustomOperation::SetValue`](crate::CustomOperation::SetValue).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValueSet {
    /// The account whose value was set.
    pub account_id: Address,
    /// The new value that was written.
    pub value: u64,
}

impl Write for ValueSet {
    fn write(&self, buf: &mut impl bytes::BufMut) {
        self.account_id.write(buf);
        self.value.write(buf);
    }
}

impl Read for ValueSet {
    type Cfg = ();

    fn read_cfg(buf: &mut impl bytes::Buf, _: &Self::Cfg) -> Result<Self, Error> {
        Ok(Self {
            account_id: Address::read(buf)?,
            value: u64::read(buf)?,
        })
    }
}

impl EncodeSize for ValueSet {
    fn encode_size(&self) -> usize {
        self.account_id.encode_size() + self.value.encode_size()
    }
}

/// Event payload recording that an account's custom value was cleared.
///
/// Emitted by [`crate::CustomLedger::apply_transaction`] when the operation is
/// [`CustomOperation::ClearValue`](crate::CustomOperation::ClearValue).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValueCleared {
    /// The account whose value was cleared.
    pub account_id: Address,
}

impl Write for ValueCleared {
    fn write(&self, buf: &mut impl bytes::BufMut) {
        self.account_id.write(buf);
    }
}

impl Read for ValueCleared {
    type Cfg = ();

    fn read_cfg(buf: &mut impl bytes::Buf, _: &Self::Cfg) -> Result<Self, Error> {
        Ok(Self {
            account_id: Address::read(buf)?,
        })
    }
}

impl EncodeSize for ValueCleared {
    fn encode_size(&self) -> usize {
        self.account_id.encode_size()
    }
}

/// Construct a [`VALUE_SET_EVENT`] from the given payload.
pub fn value_set_event(value: ValueSet) -> Event {
    Event::new(bytes::Bytes::from_static(VALUE_SET_EVENT), value.encode())
}

/// Construct a [`VALUE_CLEARED_EVENT`] from the given payload.
pub fn value_cleared_event(value: ValueCleared) -> Event {
    Event::new(
        bytes::Bytes::from_static(VALUE_CLEARED_EVENT),
        value.encode(),
    )
}
