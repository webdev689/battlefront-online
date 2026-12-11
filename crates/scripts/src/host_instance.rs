//! A script the host runs (an instance): started in globals of its own with its objects (`makeEnv`), its main thread
//! and the threads it creates resumed at each service (`serviceStep`), and let go when it ends (`drop`).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use indexmap::IndexMap;

use crate::host::{Battle, Shared, SharedRef};
use crate::host_object::{HostObject, give, one};
use crate::host_values::{js_falsy, js_number, js_string};
use crate::machine::{Called, Environment, ScriptThread, Scripts, Step};
use crate::value::{HostValue, LuaRef, Record};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    New,
    Running,
    Over,
}

/// An event waiting for the script to take it (`GetEvent`): the function to call and its arguments.
pub(crate) struct Event {
    pub function: LuaRef,
    pub parameters: Vec<HostValue>,
}

/// A thread a script created (`Create_Thread`).
pub(crate) struct ThreadEntry {
    pub id: f64,
    pub argument: HostValue,
    pub values: IndexMap<Vec<u8>, HostValue>,
    /// Out of the entry while it runs.
    pub thread: Option<ScriptThread>,
}

pub(crate) type ThreadRef = Rc<RefCell<ThreadEntry>>;

pub(crate) struct Instance {
    pub sid: Option<u32>,
    pub name: Vec<u8>,
    pub key: Vec<u8>,
    pub state: State,
    pub next: f64,
    pub story: bool,
    pub events: VecDeque<Event>,
    pub parameters: HostValue,
    pub values: IndexMap<Vec<u8>, HostValue>,
    pub exit: bool,
    pub threads: Vec<ThreadRef>,
    pub thread_ids: f64,
    pub running: Option<ThreadRef>,
    pub environment: Option<Environment>,
    pub thread: Option<ScriptThread>,
    pub rate: f64,
    pub services: u32,
}

pub(crate) type InstanceRef = Rc<RefCell<Instance>>;

impl Instance {
    /// A script served for the battle, not for an object.
    pub fn global(name: &[u8], key: &[u8]) -> InstanceRef {
        Rc::new(RefCell::new(Self {
            sid: None,
            name: name.to_vec(),
            key: key.to_vec(),
            state: State::New,
            next: 0.0,
            story: false,
            events: VecDeque::new(),
            parameters: HostValue::Nil,
            values: IndexMap::new(),
            exit: false,
            threads: Vec::new(),
            thread_ids: 0.0,
            running: None,
            environment: None,
            thread: None,
            rate: 1.0,
            services: 0,
        }))
    }

    pub fn is_new(&self) -> bool {
        self.state == State::New
    }

    pub fn is_running(&self) -> bool {
        self.state == State::Running
    }

    pub fn is_over(&self) -> bool {
        self.state == State::Over
    }

    pub fn environment(&self) -> Option<Environment> {
        self.environment
    }
}

/// `start`: the instance's script run in new globals and its `Base_Definitions` called; false where it has no script
/// or failed, which ends it.
pub(crate) fn start<W: Battle>(scripts: &mut Scripts<'_>, shared: &SharedRef<W>, instance: &InstanceRef) -> bool {
    let key = instance.borrow().key.clone();
    let Some(source) = shared.library.source(&key).map(<[u8]>::to_vec) else {
        instance.borrow_mut().state = State::Over;
        return false;
    };
    {
        let mut inst = instance.borrow_mut();
        inst.events.clear();
        inst.values.clear();
        inst.exit = false;
        inst.threads.clear();
        inst.thread_ids = 0.0;
        inst.running = None;
    }
    let environment = make_environment(scripts, shared, instance);
    shared.state.borrow_mut().current = Some(Rc::clone(instance));
    let name = instance.borrow().name.clone();
    let failed = match scripts.run(&source, &name, environment) {
        Some(error) => Some([b"load: ".as_slice(), &error].concat()),
        None => match scripts.call(environment, b"Base_Definitions", &[]) {
            Called::Failed(error) => Some([b"Base_Definitions: ".as_slice(), &error].concat()),
            _ => None,
        },
    };
    let begun = match failed {
        Some(error) => {
            shared.state.borrow_mut().errors.insert(name, error);
            end(scripts, instance);
            false
        }
        None => started(scripts, instance),
    };
    shared.state.borrow_mut().current = None;
    begun
}

/// The script's own objects: `Script`, `ThreadValue`, `Create_Thread` and `GetEvent`.
fn make_environment<W: Battle>(
    scripts: &mut Scripts<'_>,
    shared: &SharedRef<W>,
    instance: &InstanceRef,
) -> Environment {
    let name = instance.borrow().name.clone();
    let mut values = Record::new();
    let script = HostObject::new(&name)
        .method("Get_Name", move |_, _| one(HostValue::text(&name)))
        .method("Debug_Should_Issue_Event_Alert", |_, _| one(HostValue::Boolean(false)))
        .absent("Script");
    values.insert("Script", script.into_value());
    values.insert("ThreadValue", thread_value(instance));
    values.insert("Create_Thread", create_thread(shared, instance));
    values.insert("GetEvent", get_event(instance));
    let environment = scripts.environment(&values);
    instance.borrow_mut().environment = Some(environment);
    environment
}

/// The values of the thread running, or of the script where its main thread runs.
fn with_values<T>(instance: &InstanceRef, use_values: impl FnOnce(&mut IndexMap<Vec<u8>, HostValue>) -> T) -> T {
    let running = instance.borrow().running.clone();
    match running {
        Some(thread) => use_values(&mut thread.borrow_mut().values),
        None => use_values(&mut instance.borrow_mut().values),
    }
}

fn thread_value(instance: &InstanceRef) -> HostValue {
    let get = |instance: InstanceRef| {
        move |_: &mut Scripts<'_>, arguments: Vec<HostValue>| {
            let key = js_string(arguments.first().unwrap_or(&HostValue::Nil));
            give(with_values(&instance, |values| values.get(&key).cloned()))
        }
    };
    let (set, reset) = (Rc::clone(instance), Rc::clone(instance));
    HostObject::new("ThreadValue")
        .called(get(Rc::clone(instance)))
        .method("Get", get(Rc::clone(instance)))
        .method("Set", move |_, arguments| {
            let key = js_string(arguments.first().unwrap_or(&HostValue::Nil));
            let value = arguments.get(1).cloned().unwrap_or(HostValue::Nil);
            with_values(&set, |values| values.insert(key, value));
            Ok(Vec::new())
        })
        .method("Reset", move |_, _| {
            with_values(&reset, IndexMap::clear);
            Ok(Vec::new())
        })
        .into_value()
}

fn create_thread<W: Battle>(shared: &SharedRef<W>, instance: &InstanceRef) -> HostValue {
    let (made, active, killed, shared) =
        (Rc::clone(instance), Rc::clone(instance), Rc::clone(instance), Rc::clone(shared));
    HostObject::new("Create_Thread")
        .called(move |scripts, arguments| {
            let name = js_string(arguments.first().unwrap_or(&HostValue::Nil));
            let environment = made.borrow().environment;
            let Some(thread) = environment.and_then(|environment| scripts.thread(environment, &name)) else {
                return one(HostValue::Number(-1.0));
            };
            let mut inst = made.borrow_mut();
            inst.thread_ids += 1.0;
            let id = inst.thread_ids;
            let argument = arguments.get(1).cloned().unwrap_or(HostValue::Nil);
            let entry = ThreadEntry { id, argument, values: IndexMap::new(), thread: Some(thread) };
            inst.threads.push(Rc::new(RefCell::new(entry)));
            one(HostValue::Number(id))
        })
        .method("Is_Thread_Active", move |_, arguments| {
            let id = arguments.first().cloned().unwrap_or(HostValue::Nil);
            let found = active.borrow().threads.iter().any(|thread| HostValue::Number(thread.borrow().id) == id);
            one(HostValue::Boolean(found))
        })
        .method("Kill", move |_, arguments| {
            kill(&shared, &killed, arguments.first().unwrap_or(&HostValue::Nil));
            Ok(Vec::new())
        })
        .into_value()
}

/// `Kill(id)`: a thread of the script ended, unless it is the one running. A service already under way resumes it
/// still, as the reference's does from its copy of the list.
pub(crate) fn kill<W>(shared: &Shared<W>, instance: &InstanceRef, id: &HostValue) {
    let mut inst = instance.borrow_mut();
    let running = inst.running.clone();
    let place = inst.threads.iter().position(|thread| HostValue::Number(thread.borrow().id) == *id);
    if let Some(place) =
        place.filter(|&place| !running.as_ref().is_some_and(|thread| Rc::ptr_eq(thread, &inst.threads[place])))
    {
        let thread = inst.threads.remove(place);
        shared.state.borrow_mut().killed.push(thread);
    }
}

fn get_event(instance: &InstanceRef) -> HostValue {
    let (taken, reset, parameters) = (Rc::clone(instance), Rc::clone(instance), Rc::clone(instance));
    HostObject::new("GetEvent")
        .method("Reset", move |_, _| {
            reset.borrow_mut().events.clear();
            Ok(Vec::new())
        })
        .called(move |_, _| {
            let mut inst = taken.borrow_mut();
            let event = inst.events.pop_front();
            inst.parameters = event.as_ref().map_or(HostValue::Nil, |event| HostValue::List(event.parameters.clone()));
            give(event.map(|event| HostValue::Function(event.function)))
        })
        .method("Params", move |_, _| give(Some(parameters.borrow().parameters.clone())))
        .into_value()
}

/// `started`: the script's main thread made and its rate read; false where it has no `main`, which ends it.
fn started(scripts: &mut Scripts<'_>, instance: &InstanceRef) -> bool {
    let environment = instance.borrow().environment;
    let Some(environment) = environment else { return false };
    let thread = scripts.thread(environment, b"main");
    let story = instance.borrow().story;
    if thread.is_none() && !story {
        let mut inst = instance.borrow_mut();
        drop_parts(scripts, &mut inst);
        inst.state = State::Over;
        return false;
    }
    let rate = scripts.read(environment, b"ServiceRate");
    let (least, fallback) = if story { (1.0 / 30.0, 0.2) } else { (0.05, 1.0) };
    let rate = if js_falsy(&HostValue::Number(js_number(&rate))) { fallback } else { js_number(&rate) };
    let mut inst = instance.borrow_mut();
    inst.thread = thread;
    inst.rate = js::max(least, rate);
    inst.state = State::Running;
    inst.services = 0;
    true
}

/// `drop` and over: the instance let go and ended.
fn end(scripts: &mut Scripts<'_>, instance: &InstanceRef) {
    let mut inst = instance.borrow_mut();
    drop_parts(scripts, &mut inst);
    inst.state = State::Over;
}

/// `drop`: the script's threads, events and globals let go.
pub(crate) fn drop_parts(scripts: &mut Scripts<'_>, inst: &mut Instance) {
    if let Some(thread) = inst.thread.take() {
        scripts.free_thread(thread);
    }
    for thread in std::mem::take(&mut inst.threads) {
        if let Some(thread) = thread.borrow_mut().thread.take() {
            scripts.free_thread(thread);
        }
    }
    inst.events.clear();
    if let Some(environment) = inst.environment.take() {
        scripts.free_environment(environment);
    }
}

/// `serviceStep`: the main thread resumed, then each of the script's threads; a script whose main ended, yielded
/// false or called `_ScriptExit` ends.
pub(crate) fn service<W: Battle>(scripts: &mut Scripts<'_>, shared: &SharedRef<W>, instance: &InstanceRef) {
    shared.state.borrow_mut().current = Some(Rc::clone(instance));
    let main = instance.borrow_mut().thread.take();
    let mut step = None;
    if let Some(mut main) = main {
        step = Some(scripts.resume(&mut main, &[]));
        instance.borrow_mut().thread = Some(main);
    }
    let threads = instance.borrow().threads.clone();
    for entry in threads {
        instance.borrow_mut().running = Some(Rc::clone(&entry));
        let (thread, argument) = {
            let mut entry = entry.borrow_mut();
            (entry.thread.take(), entry.argument.clone())
        };
        let Some(mut thread) = thread else { continue };
        let resumed = scripts.resume(&mut thread, std::slice::from_ref(&argument));
        entry.borrow_mut().thread = Some(thread);
        instance.borrow_mut().running = None;
        let ended = !matches!(resumed, Step::Yielded(ref value) if *value != HostValue::Boolean(false));
        if ended {
            let mut inst = instance.borrow_mut();
            if let Step::Failed(error) = resumed.clone()
                && !inst.exit
            {
                shared.state.borrow_mut().errors.insert([inst.name.as_slice(), b" (thread)"].concat(), error);
            }
            inst.threads.retain(|thread| !Rc::ptr_eq(thread, &entry));
            if let Some(thread) = entry.borrow_mut().thread.take() {
                scripts.free_thread(thread);
            }
        }
    }
    shared.state.borrow_mut().current = None;
    instance.borrow_mut().running = None;
    for killed in std::mem::take(&mut shared.state.borrow_mut().killed) {
        if let Some(thread) = killed.borrow_mut().thread.take() {
            scripts.free_thread(thread);
        }
    }
    let mut inst = instance.borrow_mut();
    inst.services += 1;
    if let Some(Step::Failed(error)) = &step
        && !inst.exit
    {
        shared.state.borrow_mut().errors.insert(inst.name.clone(), error.clone());
    }
    let ended = match &step {
        Some(Step::Ended | Step::Failed(_)) => true,
        Some(Step::Yielded(value)) => *value == HostValue::Boolean(false),
        None => false,
    };
    if ended || inst.exit {
        drop_parts(scripts, &mut inst);
        inst.state = State::Over;
    }
}
