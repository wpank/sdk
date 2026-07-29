//! Events emitted by custom value operations.

use commonware_codec::{Encode, EncodeSize, Error, Read, ReadExt, Write};
use nunchi_common::{Address, Event};

/// Topic for events that set a custom value.
pub const VALUE_SET_EVENT: &[u8] = b"custom.value_set.v1";
/// Topic for events that clear a custom value.
pub const VALUE_CLEARED_EVENT: &[u8] = b"custom.value_cleared.v1";

/// Payload for a custom-value-set event.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValueSet {
    /// Account whose value was set.
    pub account_id: Address,
    /// New value stored for the account.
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

/// Payload for a custom-value-cleared event.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValueCleared {
    /// Account whose value was cleared.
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

/// Create an event recording that a custom value was set.
pub fn value_set_event(value: ValueSet) -> Event {
    Event::new(bytes::Bytes::from_static(VALUE_SET_EVENT), value.encode())
}

/// Create an event recording that a custom value was cleared.
pub fn value_cleared_event(value: ValueCleared) -> Event {
    Event::new(
        bytes::Bytes::from_static(VALUE_CLEARED_EVENT),
        value.encode(),
    )
}
