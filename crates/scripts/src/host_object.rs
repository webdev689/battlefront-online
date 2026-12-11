//! The host's objects for scripts (the reference's object literals marked `__wrap`): a name, values and methods by
//! name, what calling the object calls, and what it answers for a method it lacks (`absent`, `__missing`).

use std::rc::Rc;

use indexmap::IndexMap;

use crate::engine::{EngineFunction, EngineObject, EngineRef, Member, Returned, engine_lacks_method};
use crate::machine::Scripts;
use crate::value::HostValue;

/// An object the host made.
pub(crate) struct HostObject {
    name: Option<Vec<u8>>,
    members: IndexMap<&'static str, Member>,
    call: Option<EngineFunction>,
    /// The kind `absent` answers for: a method doing nothing for a name in capitals the kind does not lack.
    absent: Option<&'static str>,
}

impl HostObject {
    pub fn new(name: impl AsRef<[u8]>) -> Self {
        Self { name: Some(name.as_ref().to_vec()), members: IndexMap::new(), call: None, absent: None }
    }

    pub fn method(
        mut self,
        name: &'static str,
        method: impl Fn(&mut Scripts<'_>, Vec<HostValue>) -> Returned + 'static,
    ) -> Self {
        self.members.insert(name, Member::Method(EngineFunction::new(method)));
        self
    }

    pub fn called(mut self, function: impl Fn(&mut Scripts<'_>, Vec<HostValue>) -> Returned + 'static) -> Self {
        self.call = Some(EngineFunction::new(function));
        self
    }

    pub fn absent(mut self, kind: &'static str) -> Self {
        self.absent = Some(kind);
        self
    }

    pub fn into_value(self) -> HostValue {
        HostValue::Object(EngineRef(Rc::new(self)))
    }
}

/// A method doing nothing and giving nothing.
pub(crate) fn nothing(_: &mut Scripts<'_>, _: Vec<HostValue>) -> Returned {
    Ok(Vec::new())
}

/// One result.
pub(crate) fn one(value: HostValue) -> Returned {
    Ok(vec![value])
}

/// A value the reference keeps, given back: none where it keeps nothing (`undefined`), else the one.
pub(crate) fn give(value: Option<HostValue>) -> Returned {
    Ok(value.filter(|value| *value != HostValue::Nil).into_iter().collect())
}

impl EngineObject for HostObject {
    fn name(&self) -> Option<Vec<u8>> {
        self.name.clone()
    }

    fn member(&self, key: &[u8]) -> Member {
        if let Some(member) = std::str::from_utf8(key).ok().and_then(|key| self.members.get(key)) {
            return member.clone();
        }
        match self.absent {
            Some(kind) if key.first().is_some_and(u8::is_ascii_uppercase) => {
                let lacks = std::str::from_utf8(key).is_ok_and(|key| engine_lacks_method(kind, key));
                if lacks { Member::Nothing } else { Member::Method(EngineFunction::new(nothing)) }
            }
            _ => Member::Nothing,
        }
    }

    fn call(&self) -> Option<EngineFunction> {
        self.call.clone()
    }
}
