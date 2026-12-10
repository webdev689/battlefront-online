//! What the host gives its natives: a value of its own, shared, which a native reaches through the machine (the files
//! `require` loads, the engine a script's calls reach). It is the host's, not the state's: a saved state does not
//! hold it, and a machine restored into keeps its own.

use std::any::Any;
use std::fmt;
use std::rc::Rc;

use crate::machine::Machine;

#[derive(Clone, Default)]
pub(crate) struct Host(Option<Rc<dyn Any>>);

impl fmt::Debug for Host {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(if self.0.is_some() { "Host(given)" } else { "Host(none)" })
    }
}

impl Machine {
    /// Gives the natives a value of the host's.
    pub fn set_host(&mut self, host: Rc<dyn Any>) {
        self.host = Host(Some(host));
    }

    /// The host's value, if it is one of this type.
    #[must_use]
    pub fn host<T: 'static>(&self) -> Option<Rc<T>> {
        self.host.0.clone()?.downcast::<T>().ok()
    }
}
