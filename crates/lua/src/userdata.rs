//! Userdata: values the host makes, each holding a number of the host's and a metatable the host gives (`Udata`).
//! Lua compares them by identity and may key tables by them, as 5.0 does; it cannot set their metatables, as 5.0's
//! `setmetatable` takes tables alone. Their metatables have no `__gc`, which 5.0 calls as they are freed.

use crate::heap::size;
use crate::machine::Machine;
use crate::value::{TableId, UserdataId, Value};

/// A userdata's number of the host's and its metatable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Userdata {
    pub host: u64,
    pub metatable: Option<TableId>,
}

impl Machine {
    /// A new userdata, held by nothing until Lua or the host keeps it.
    pub fn new_userdata(&mut self, host: u64, metatable: Option<TableId>) -> Value {
        self.heap.charge(size::USERDATA);
        Value::Userdata(UserdataId(self.heap.userdata_mut().add(Userdata { host, metatable })))
    }

    /// A userdata's number and metatable.
    #[must_use]
    pub fn userdata(&self, userdata: UserdataId) -> Userdata {
        self.heap.userdata()[userdata.0]
    }
}
