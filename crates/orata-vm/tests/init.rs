//! Urutan inisialisasi kelas, JLS 12.4.2, dan registry native method.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Barrier, Condvar, Mutex};
use std::task::Poll;
use std::time::Duration;

use orata_dex_testkit::*;
use orata_vm::{
    ClassId, ErrorKind, InitHost, InitState, InitStates, Linker, MethodRef, NativeRegistry,
    ThreadId, initialize,
};

mod support;
use support::*;

#[derive(Debug, PartialEq)]
enum Thrown {
    Boom,
    Wrapped(Box<Thrown>),
    Erroneous(ClassId),
}

type Action<'a> = Box<dyn Fn(&Host<'_>, &str) -> Result<(), Thrown> + Send + Sync + 'a>;

struct Host<'a> {
    linker: &'a Linker<'a>,
    names: std::collections::HashMap<MethodRef, String>,
    states: Mutex<InitStates>,
    changed: Condvar,
    ran: Mutex<Vec<String>>,
    action: Action<'a>,
}

impl<'a> Host<'a> {
    fn new(linker: &'a Linker<'a>, classes: &[ClassId], action: Action<'a>) -> Self {
        let names = classes
            .iter()
            .filter_map(|&class| {
                let method = linker.class_initializer(class)?;
                Some((method, linker.descriptor(class)))
            })
            .collect();
        Self {
            linker,
            names,
            states: Mutex::default(),
            changed: Condvar::new(),
            ran: Mutex::default(),
            action,
        }
    }

    fn ran(&self) -> Vec<String> {
        self.ran.lock().unwrap().clone()
    }

    fn state(&self, class: ClassId) -> InitState {
        self.states.lock().unwrap().get(class)
    }
}

impl InitHost for &Host<'_> {
    type Throwable = Thrown;

    fn linker(&self) -> &Linker<'_> {
        self.linker
    }

    fn with_states<R>(&mut self, mut step: impl FnMut(&mut InitStates) -> Poll<R>) -> R {
        let mut states = self.states.lock().unwrap();
        loop {
            if let Poll::Ready(result) = step(&mut states) {
                self.changed.notify_all();
                return result;
            }
            states = self.changed.wait(states).unwrap();
        }
    }

    fn run_clinit(&mut self, method: MethodRef) -> Result<(), Thrown> {
        let name = &self.names[&method];
        self.ran.lock().unwrap().push(name.clone());
        (self.action)(self, name)
    }

    fn erroneous(&mut self, class: ClassId) -> Thrown {
        Thrown::Erroneous(class)
    }

    fn wrap(&mut self, thrown: Thrown) -> Thrown {
        Thrown::Wrapped(Box::new(thrown))
    }
}

fn with_clinit(mut class: Class) -> Class {
    class.methods.push(method("<clinit>", STATIC | CONSTRUCTOR));
    class
}

/// `Child extends Parent implements Plain, Defaults`, semuanya punya `<clinit>`.
fn hierarchy() -> Vec<u8> {
    let mut plain = interface("La/Plain;", &[]);
    plain.methods = vec![method("a", PUBLIC | ABSTRACT)];
    let mut defaults = interface("La/Defaults;", &[]);
    defaults.methods = vec![method("b", PUBLIC)];
    dex(vec![
        with_clinit(plain),
        with_clinit(defaults),
        with_clinit(Class::new("La/Parent;")),
        with_clinit(implements(
            class("La/Child;", "La/Parent;"),
            &["La/Plain;", "La/Defaults;"],
        )),
    ])
}

const NAMES: [&str; 4] = ["La/Child;", "La/Parent;", "La/Defaults;", "La/Plain;"];
const MAIN: ThreadId = ThreadId(1);

fn load_all(linker: &mut Linker<'_>, app: orata_vm::LoaderId) -> [ClassId; 4] {
    NAMES.map(|name| load(linker, app, name))
}

#[test]
fn superclass_and_default_interfaces_run_first_and_once() {
    let data = hierarchy();
    let (mut linker, app) = linker(&data);
    let classes = load_all(&mut linker, app);
    let host = Host::new(&linker, &classes, Box::new(|_, _| Ok(())));
    initialize(&mut &host, MAIN, classes[0]).unwrap();
    initialize(&mut &host, MAIN, classes[0]).unwrap();
    assert_eq!(host.ran(), ["La/Parent;", "La/Defaults;", "La/Child;"]);
    // Interface tanpa default method baru diinisialisasi saat dipakai sendiri.
    assert_eq!(host.state(classes[3]), InitState::NotStarted);
    initialize(&mut &host, MAIN, classes[3]).unwrap();
    assert_eq!(host.ran().last().unwrap(), "La/Plain;");
}

#[test]
fn failure_is_wrapped_once_and_remembered() {
    let data = hierarchy();
    let (mut linker, app) = linker(&data);
    let classes = load_all(&mut linker, app);
    let [child, parent, ..] = classes;
    let action: Action<'_> = Box::new(|_, name| match name {
        "La/Parent;" => Err(Thrown::Boom),
        _ => Ok(()),
    });
    let host = Host::new(&linker, &classes, action);
    let first = initialize(&mut &host, MAIN, child);
    assert_eq!(first, Err(Thrown::Wrapped(Box::new(Thrown::Boom))));
    assert_eq!(host.state(parent), InitState::Failed);
    assert_eq!(host.state(child), InitState::Failed);
    for class in [child, parent] {
        let again = initialize(&mut &host, MAIN, class);
        assert_eq!(again, Err(Thrown::Erroneous(class)));
    }
    assert_eq!(host.ran(), ["La/Parent;"]);
}

#[test]
fn recursive_requests_from_the_same_thread_return() {
    let data = hierarchy();
    let (mut linker, app) = linker(&data);
    let classes = load_all(&mut linker, app);
    let linker = &linker;
    let action: Action<'_> = Box::new(|host, _| initialize(&mut &*host, MAIN, classes[0]));
    let host = Host::new(linker, &classes, action);
    initialize(&mut &host, MAIN, classes[0]).unwrap();
    assert_eq!(host.ran().len(), 3);
}

/// Thread kedua menunggu yang pertama selesai, lalu melihat hasilnya.
fn race(fail: bool) {
    let data = hierarchy();
    let (mut linker, app) = linker(&data);
    let classes = load_all(&mut linker, app);
    let started = Barrier::new(2);
    let finished = AtomicUsize::new(0);
    let action: Action<'_> = Box::new(|_, name| {
        if name == "La/Parent;" {
            started.wait();
            std::thread::sleep(Duration::from_millis(100));
            finished.store(1, Ordering::SeqCst);
            if fail {
                return Err(Thrown::Boom);
            }
        }
        Ok(())
    });
    let host = Host::new(&linker, &classes, action);
    let [child, parent, ..] = classes;
    std::thread::scope(|scope| {
        let first = scope.spawn(|| initialize(&mut &host, MAIN, child));
        started.wait();
        let second = initialize(&mut &host, ThreadId(2), parent);
        assert_eq!(finished.load(Ordering::SeqCst), 1, "tidak menunggu");
        let first = first.join().unwrap();
        if fail {
            assert!(matches!(first, Err(Thrown::Wrapped(_))));
            assert_eq!(second, Err(Thrown::Erroneous(parent)));
        } else {
            assert_eq!((first, second), (Ok(()), Ok(())));
        }
    });
    let parent_runs = host
        .ran()
        .iter()
        .filter(|name| *name == "La/Parent;")
        .count();
    assert_eq!(parent_runs, 1);
}

#[test]
fn another_thread_waits_for_success() {
    race(false);
}

#[test]
fn another_thread_waits_for_failure() {
    race(true);
}

#[test]
fn very_deep_hierarchies_initialize() {
    let name = |index: u32| format!("La/C{index:05};");
    let mut classes = vec![with_clinit(Class::new(&name(0)))];
    classes.extend((1..5_000).map(|index| with_clinit(class(&name(index), &name(index - 1)))));
    let data = dex(classes);
    let (mut linker, app) = linker(&data);
    let leaf = load(&mut linker, app, &name(4_999));
    let all: Vec<_> = (0..5_000)
        .map(|index| load(&mut linker, app, &name(index)))
        .collect();
    let host = Host::new(&linker, &all, Box::new(|_, _| Ok(())));
    initialize(&mut &host, MAIN, leaf).unwrap();
    assert_eq!(host.ran().len(), 5_000);
    assert_eq!(host.ran()[0], name(0));
}

#[test]
fn missing_native_methods_are_named() {
    let mut linker = Linker::new(&[parse(BOOTSTRAP)]).unwrap();
    let object = load(&mut linker, Linker::BOOT, "Ljava/lang/Object;");
    let hash = linker
        .find_method(
            object,
            object,
            "hashCode",
            "()I",
            orata_vm::InvokeKind::Virtual,
        )
        .unwrap();
    assert!(linker.method(hash).is_native());
    let mut registry = NativeRegistry::<u32>::default();
    let name = "Ljava/lang/Object;.hashCode:()I";
    let message = fails(registry.lookup(&linker, hash), ErrorKind::UnsatisfiedLink);
    assert_eq!(message, name);
    assert_eq!(registry.missing().collect::<Vec<_>>(), [name]);
    registry.register(name, 7);
    assert_eq!(registry.lookup(&linker, hash), Ok(&7));
}
