//! Objek, field, string, objek `Class`, dan garbage collector.

use orata_dex_testkit::{Class, Code, Field, Method, PUBLIC, STATIC, Value as Constant};
use orata_vm::{ClassId, FieldRef, Handle, HeapConfig, Value, Vm, VmError};

mod support;
use support::*;

const MB: usize = 1 << 20;
const OBJECT: &str = "Ljava/lang/Object;";

fn app() -> Vec<u8> {
    let mut node = Class::new("La/Node;");
    node.fields = vec![
        field("next", "La/Node;", PUBLIC),
        field("other", OBJECT, PUBLIC),
        field("value", "I", PUBLIC),
        field("head", "La/Node;", PUBLIC | STATIC),
    ];
    let mut finalized = class("La/Finalized;", "La/Node;");
    let code = Code::new(1, 0, |_| vec![0x000e]);
    finalized.methods = vec![Method::new("finalize", "()V", 0x4, Some(code))];

    let mut constants = Class::new("La/Constants;");
    let constant = |name: &str, ty: &str, value: Constant| Field {
        value: Some(value),
        ..field(name, ty, PUBLIC | STATIC)
    };
    let text = "Ljava/lang/String;";
    constants.fields = vec![
        constant("flag", "Z", Constant::Boolean(true)),
        constant("small", "B", Constant::Byte(-2)),
        constant("letter", "C", Constant::Char(0x20ac)),
        constant("short", "S", Constant::Short(-300)),
        constant("number", "I", Constant::Int(-70_000)),
        constant("wide", "J", Constant::Long(-5_000_000_000)),
        constant("single", "F", Constant::Float(1.5)),
        constant("double", "D", Constant::Double(-2.25)),
        constant("nothing", OBJECT, Constant::Null),
        constant(
            "text",
            text,
            Constant::String("h\u{20ac}\0\u{1F600}".into()),
        ),
        constant(
            "type",
            "Ljava/lang/Class;",
            Constant::Type("[La/Node;".into()),
        ),
        field("unset", "I", PUBLIC | STATIC),
    ];
    let mut wrong = Class::new("La/Wrong;");
    wrong.fields = vec![constant(
        "type",
        "Ljava/lang/Class;",
        Constant::Type("La/Missing;".into()),
    )];
    dex(vec![node, finalized, constants, wrong])
}

struct Test<'a> {
    vm: Vm<'a>,
    loader: orata_vm::LoaderId,
}

impl<'a> Test<'a> {
    fn new(data: &'a [u8], limit: usize, stress: bool) -> Self {
        let (linker, loader) = linker(data);
        let vm = Vm::new(linker, HeapConfig { limit, stress }).unwrap();
        Self { vm, loader }
    }

    fn class(&mut self, name: &str) -> ClassId {
        let loader = self.loader;
        load(self.vm.linker_mut(), loader, name)
    }

    fn field(&mut self, class: &str, name: &str, ty: &str, is_static: bool) -> FieldRef {
        let class = self.class(class);
        let linker = self.vm.linker();
        linker
            .find_field(class, class, name, ty, is_static)
            .unwrap()
    }

    fn new_object(&mut self, class: &str) -> Handle {
        let class = self.class(class);
        self.vm.new_object(class).unwrap()
    }

    fn array(&mut self, class: &str, length: i32) -> Handle {
        let class = self.class(class);
        self.vm.new_array(class, length).unwrap()
    }

    fn reference(&mut self, kind: &str, referent: Handle, queue: Handle) -> Handle {
        let object = self.new_object(&format!("Ljava/lang/ref/{kind}Reference;"));
        let field = self.reference_field("referent", OBJECT);
        self.vm
            .set_field(object, field, Value::Reference(referent))
            .unwrap();
        let field = self.reference_field("queue", "Ljava/lang/ref/ReferenceQueue;");
        self.vm
            .set_field(object, field, Value::Reference(queue))
            .unwrap();
        object
    }

    fn reference_field(&mut self, name: &str, ty: &str) -> FieldRef {
        self.field("Ljava/lang/ref/Reference;", name, ty, false)
    }

    fn get_reference(&mut self, object: Handle, field: FieldRef) -> Handle {
        match self.vm.get_field(object, field).unwrap() {
            Value::Reference(handle) => handle,
            other => panic!("{other:?}"),
        }
    }

    fn live(&mut self) -> usize {
        self.vm.collect();
        self.vm.stats().objects
    }
}

fn int(value: Value) -> i32 {
    match value {
        Value::Int(value) => value,
        other => panic!("{other:?}"),
    }
}

#[test]
fn static_constants_are_applied_with_the_class_object() {
    let data = app();
    let mut test = Test::new(&data, 8 * MB, true);
    let expected = [
        ("flag", "Z", Value::Boolean(true)),
        ("small", "B", Value::Byte(-2)),
        ("letter", "C", Value::Char(0x20ac)),
        ("short", "S", Value::Short(-300)),
        ("number", "I", Value::Int(-70_000)),
        ("wide", "J", Value::Long(-5_000_000_000)),
        ("single", "F", Value::Float(1.5)),
        ("double", "D", Value::Double(-2.25)),
        ("nothing", OBJECT, Value::Reference(Handle::NULL)),
        ("unset", "I", Value::Int(0)),
    ];
    for (name, ty, value) in expected {
        let field = test.field("La/Constants;", name, ty, true);
        let actual = test.vm.get_static(field).unwrap();
        match (actual, value) {
            (Value::Reference(a), Value::Reference(b)) => assert!(test.vm.is_same(a, b)),
            _ => assert_eq!(actual, value, "{name}"),
        }
    }
    test.vm.collect();
    let text = test.field("La/Constants;", "text", "Ljava/lang/String;", true);
    let Value::Reference(text) = test.vm.get_static(text).unwrap() else {
        panic!();
    };
    let units: Vec<u16> = "h\u{20ac}\0\u{1F600}".encode_utf16().collect();
    assert_eq!(test.vm.string(text).unwrap(), units);
    let same = test.vm.intern_units(&units).unwrap();
    assert!(test.vm.is_same(text, same));

    let field = test.field("La/Constants;", "type", "Ljava/lang/Class;", true);
    let Value::Reference(actual) = test.vm.get_static(field).unwrap() else {
        panic!();
    };
    let array = test.class("[La/Node;");
    let class_object = test.vm.class_object(array).unwrap();
    assert!(test.vm.is_same(actual, class_object));

    let wrong = test.class("La/Wrong;");
    for _ in 0..2 {
        let error = test.vm.class_object(wrong).unwrap_err();
        assert!(matches!(error, VmError::Link(_)), "{error}");
    }
}

#[test]
fn class_objects_carry_what_java_reads() {
    let data = app();
    let mut test = Test::new(&data, 8 * MB, true);
    let finalized = test.class("La/Finalized;");
    let node = test.class("La/Node;");
    let array = test.class("[I");
    let int_class = test.class("I");
    let class_class = test.class("Ljava/lang/Class;");

    let object = test.vm.class_object(finalized).unwrap();
    assert_eq!(test.vm.class_of(object).unwrap(), class_class);
    let read = |test: &mut Test<'_>, object, name: &str, ty: &str| {
        let field = test.field("Ljava/lang/Class;", name, ty, false);
        test.vm.get_field(object, field).unwrap()
    };
    let superclass = |test: &mut Test<'_>, object| {
        let Value::Reference(handle) = read(test, object, "superClass", "Ljava/lang/Class;") else {
            panic!();
        };
        handle
    };
    let parent = superclass(&mut test, object);
    let expected = test.vm.class_object(node).unwrap();
    assert!(test.vm.is_same(parent, expected));
    let root = superclass(&mut test, parent);
    let top = superclass(&mut test, root);
    assert!(test.vm.is_null(top));
    assert_eq!(read(&mut test, object, "accessFlags", "I"), Value::Int(1));

    let array = test.vm.class_object(array).unwrap();
    let component = read(&mut test, array, "componentType", "Ljava/lang/Class;");
    let Value::Reference(component) = component else {
        panic!();
    };
    let expected = test.vm.class_object(int_class).unwrap();
    assert!(test.vm.is_same(component, expected));
    let primitive = int(read(&mut test, component, "primitiveType", "I"));
    assert_eq!(primitive, 5 | 2 << 16);
}

#[test]
fn fields_arrays_and_their_errors() {
    let data = app();
    let mut test = Test::new(&data, 8 * MB, true);
    let node = test.new_object("La/Finalized;");
    let value = test.field("La/Node;", "value", "I", false);
    let next = test.field("La/Node;", "next", "La/Node;", false);
    assert_eq!(test.vm.get_field(node, value).unwrap(), Value::Int(0));
    test.vm.set_field(node, value, Value::Int(7)).unwrap();
    assert_eq!(test.vm.get_field(node, value).unwrap(), Value::Int(7));

    let invalid = |result: Result<(), VmError>| {
        assert!(matches!(result, Err(VmError::Invalid(_))), "{result:?}");
    };
    invalid(test.vm.set_field(node, value, Value::Reference(node)));
    invalid(test.vm.set_field(node, next, Value::Int(1)));
    let other = test.new_object(OBJECT);
    invalid(test.vm.set_field(other, value, Value::Int(1)));
    invalid(test.vm.set_static(value, Value::Int(1)));
    assert_eq!(
        test.vm.set_field(Handle::NULL, value, Value::Int(1)),
        Err(VmError::NullPointer)
    );

    for (name, sample) in [
        ("[Z", Value::Boolean(true)),
        ("[B", Value::Byte(-1)),
        ("[C", Value::Char(9)),
        ("[S", Value::Short(-9)),
        ("[I", Value::Int(-1)),
        ("[J", Value::Long(i64::MIN)),
        ("[F", Value::Float(0.5)),
        ("[D", Value::Double(0.25)),
    ] {
        let array = test.array(name, 3);
        test.vm.array_set(array, 2, sample).unwrap();
        test.vm.collect();
        assert_eq!(test.vm.array_get(array, 2).unwrap(), sample, "{name}");
        assert_eq!(test.vm.array_length(array).unwrap(), 3);
        for index in [-1, 3] {
            let result = test.vm.array_get(array, index);
            let error = VmError::ArrayIndexOutOfBounds { index, length: 3 };
            assert_eq!(result, Err(error));
        }
    }
    let ints = test.class("[I");
    assert_eq!(
        test.vm.new_array(ints, -1),
        Err(VmError::NegativeArraySize(-1))
    );
    assert_eq!(test.vm.new_array(ints, i32::MAX), Err(VmError::OutOfMemory));
    invalid(test.vm.array_length(node).map(drop));
    let string = test.class("Ljava/lang/String;");
    invalid(test.vm.new_object(string).map(drop));
    invalid(test.vm.new_object(ints).map(drop));
}

#[test]
fn strings_and_weak_interning() {
    let data = app();
    let mut test = Test::new(&data, 8 * MB, true);
    let before = test.live();
    test.vm.scope(|vm| {
        for text in ["", "ascii", "caf\u{e9}", "a\0b", "\u{1F600}"] {
            let units: Vec<u16> = text.encode_utf16().collect();
            let string = vm.new_string(&units).unwrap();
            assert_eq!(vm.string(string).unwrap(), units);
            let interned = vm.intern_units(&units).unwrap();
            assert!(!vm.is_same(string, interned));
            let again = vm.intern(string).unwrap();
            assert!(vm.is_same(again, interned));
        }
    });
    // Objek `Class` milik String dibuat sekali dan tetap hidup.
    assert_eq!(test.live(), before + 1);
    // Entri intern sudah hilang, jadi string baru menjadi wakilnya.
    let string = test.vm.new_string(&[b'a'.into()]).unwrap();
    let interned = test.vm.intern(string).unwrap();
    assert!(test.vm.is_same(string, interned));
}

#[test]
fn only_reachable_objects_survive() {
    let data = app();
    let mut test = Test::new(&data, 8 * MB, true);
    let next = test.field("La/Node;", "next", "La/Node;", false);
    let head = test.field("La/Node;", "head", "La/Node;", true);
    // Buat dulu objek `Class` yang dibutuhkan.
    test.vm.scope(|vm| {
        vm.get_static(head).unwrap();
    });
    test.array("[Ljava/lang/Object;", 1);
    let before = test.live();

    let global = test.vm.scope(|vm| {
        let class = vm.linker().field(head).class;
        let [a, b, c, d] = [(); 4].map(|()| vm.new_object(class).unwrap());
        // a -> b lewat global, c lewat static, d tidak dirujuk.
        vm.set_field(a, next, Value::Reference(b)).unwrap();
        vm.set_field(b, next, Value::Reference(a)).unwrap();
        vm.set_static(head, Value::Reference(c)).unwrap();
        let _ = d;
        vm.global(a)
    });
    assert_eq!(test.live(), before + 3);
    test.vm.release(global);
    assert_eq!(test.live(), before + 1);
    test.vm
        .set_static(head, Value::Reference(Handle::NULL))
        .unwrap();
    assert_eq!(test.live(), before);
}

#[test]
fn a_long_list_does_not_exhaust_the_stack() {
    let data = app();
    let mut test = Test::new(&data, 64 * MB, false);
    let next = test.field("La/Node;", "next", "La/Node;", false);
    let node = test.class("La/Node;");
    let mut head = test.vm.new_object(node).unwrap();
    for _ in 0..500_000 {
        head = test
            .vm
            .scope_keeping(|vm| {
                let new = vm.new_object(node)?;
                vm.set_field(new, next, Value::Reference(head))?;
                Ok(new)
            })
            .unwrap();
        // Hanya kepala baru yang perlu tetap menjadi root.
    }
    assert!(test.live() > 500_000);
}

/// AC 3 Fase 0: 1 GB alokasi sementara dalam heap 64 MB.
#[test]
fn a_gigabyte_of_garbage_fits_in_64_mb() {
    let data = app();
    let mut test = Test::new(&data, 64 * MB, false);
    let bytes = test.class("[B");
    let node = test.class("La/Node;");
    let value = test.field("La/Node;", "value", "I", false);
    let keeper = test.vm.new_object(node).unwrap();
    test.vm.set_field(keeper, value, Value::Int(42)).unwrap();

    let mut allocated = 0usize;
    let mut round = 0;
    while allocated < 1024 * MB {
        test.vm.scope(|vm| {
            // Campuran objek kecil, sedang, dan besar.
            let length = [40, 3_000, 30_000, 400_000][round % 4];
            let array = vm.new_array(bytes, length).unwrap();
            assert_eq!(vm.array_get(array, length - 1).unwrap(), Value::Byte(0));
            vm.array_set(array, length - 1, Value::Byte(1)).unwrap();
            vm.new_object(node).unwrap();
            allocated += length as usize;
        });
        round += 1;
    }
    let stats = test.vm.stats();
    assert!(stats.committed <= 64 * MB, "{stats:?}");
    assert!(stats.collections > 10, "{stats:?}");
    assert_eq!(test.vm.get_field(keeper, value).unwrap(), Value::Int(42));
}

#[test]
fn garbage_is_collected_before_the_heap_is_full() {
    let data = app();
    let mut test = Test::new(&data, 64 * MB, false);
    let bytes = test.class("[B");
    for _ in 0..4_000 {
        test.vm.scope(|vm| {
            vm.new_array(bytes, 30_000).unwrap();
        });
    }
    // 120 MB sampah tidak boleh mengisi heap sampai batasnya dulu.
    let stats = test.vm.stats();
    assert!(stats.committed <= 32 * MB, "{stats:?}");
}

#[test]
fn out_of_memory_keeps_the_vm_usable() {
    let data = app();
    let mut test = Test::new(&data, 2 * MB, false);
    let bytes = test.class("[B");
    let error = test.vm.scope(|vm| {
        loop {
            if let Err(error) = vm.new_array(bytes, 10_000) {
                break error;
            }
        }
    });
    assert_eq!(error, VmError::OutOfMemory);
    // Objek besar dan kecil sama-sama bisa dialokasikan lagi.
    test.array("[B", MB as i32);
    test.new_object("La/Node;");

    let error = test.vm.scope(|vm| {
        loop {
            if let Err(error) = vm.new_array(bytes, 16) {
                break error;
            }
        }
    });
    assert_eq!(error, VmError::OutOfMemory);
    // Heap penuh, tetapi exception-nya sudah ada.
    let full = test.vm.stats().objects;
    let oom = test.vm.out_of_memory_error();
    let class = test.vm.class_of(oom).unwrap();
    assert_eq!(
        test.vm.linker().descriptor(class),
        "Ljava/lang/OutOfMemoryError;"
    );
    assert_eq!(test.vm.stats().objects, full);
}

#[test]
fn weak_soft_and_phantom_references() {
    let data = app();
    let mut test = Test::new(&data, 4 * MB, true);
    let referent_field = test.reference_field("referent", OBJECT);
    let pending = test.reference_field("pendingNext", "Ljava/lang/ref/Reference;");
    let queue = test.new_object("Ljava/lang/ref/ReferenceQueue;");
    let strong = test.new_object("La/Node;");
    let weak_live = test.reference("Weak", strong, queue);
    let weak = test.reference("Weak", Handle::NULL, queue);
    let soft = test.reference("Soft", Handle::NULL, queue);
    let phantom = test.reference("Phantom", Handle::NULL, queue);
    let silent = test.reference("Weak", Handle::NULL, Handle::NULL);
    // Referent dibuat di scope sendiri supaya hanya reference yang merujuknya.
    for reference in [weak, soft, phantom, silent] {
        test.vm.scope(|vm| {
            let string = vm.new_string(&[1, 2, 3]).unwrap();
            vm.set_field(reference, referent_field, Value::Reference(string))
                .unwrap();
        });
    }
    test.vm.collect();

    // Heap masih longgar, jadi soft reference dipertahankan.
    test.vm.scope(|vm| {
        let Value::Reference(target) = vm.get_field(soft, referent_field).unwrap() else {
            panic!();
        };
        assert!(!vm.is_null(target));
    });
    // Mode stres menjalankan GC di tiap alokasi, jadi daftar sudah bisa terisi.
    let live = test.get_reference(weak_live, referent_field);
    assert!(test.vm.is_same(live, strong));
    for reference in [weak, silent] {
        let target = test.get_reference(reference, referent_field);
        assert!(test.vm.is_null(target));
    }

    let mut cleared = Vec::new();
    let head = test.vm.take_cleared_references();
    let mut current = head;
    loop {
        cleared.push(current);
        current = test.get_reference(current, pending);
        if test.vm.is_same(current, head) {
            break;
        }
    }
    let contains = |test: &Test<'_>, wanted| cleared.iter().any(|&c| test.vm.is_same(c, wanted));
    assert!(contains(&test, weak) && contains(&test, phantom));
    assert!(!contains(&test, silent) && !contains(&test, soft));
    let empty = test.vm.take_cleared_references();
    assert!(test.vm.is_null(empty));
}

#[test]
fn soft_references_survive_until_memory_runs_low() {
    let data = app();
    let mut test = Test::new(&data, 2 * MB, false);
    let referent = test.reference_field("referent", OBJECT);
    let bytes = test.class("[B");
    let soft = test.reference("Soft", Handle::NULL, Handle::NULL);
    test.vm.scope(|vm| {
        let array = vm.new_array(bytes, 1_000_000).unwrap();
        vm.set_field(soft, referent, Value::Reference(array))
            .unwrap();
    });
    let is_cleared = |test: &mut Test<'_>| {
        test.vm.scope(|vm| {
            let Value::Reference(target) = vm.get_field(soft, referent).unwrap() else {
                panic!();
            };
            vm.is_null(target)
        })
    };
    test.vm.collect();
    assert!(!is_cleared(&mut test));
    // Array kedua hanya muat kalau yang pertama dilepas.
    test.array("[B", 1_200_000);
    assert!(is_cleared(&mut test));
}

#[test]
fn finalizable_objects_are_handed_over_once() {
    let data = app();
    let mut test = Test::new(&data, 4 * MB, true);
    let referent = test.reference_field("referent", OBJECT);
    let value = test.field("La/Node;", "value", "I", false);
    let queue = test.new_object("Ljava/lang/ref/ReferenceQueue;");
    let weak = test.reference("Weak", Handle::NULL, queue);
    let phantom = test.reference("Phantom", Handle::NULL, queue);
    let class = test.class("La/Finalized;");
    test.vm.scope(|vm| {
        let object = vm.new_object(class).unwrap();
        vm.set_field(object, value, Value::Int(9)).unwrap();
        for reference in [weak, phantom] {
            vm.set_field(reference, referent, Value::Reference(object))
                .unwrap();
        }
    });
    test.vm.collect();
    // Weak dikosongkan sebelum finalizer, phantom belum.
    let target = test.get_reference(weak, referent);
    assert!(test.vm.is_null(target));
    test.vm.scope(|vm| {
        let Value::Reference(target) = vm.get_field(phantom, referent).unwrap() else {
            panic!();
        };
        assert!(!vm.is_null(target));
    });

    let before = test.live();
    test.vm.scope(|vm| {
        let object = vm.take_finalizable().unwrap();
        assert_eq!(vm.get_field(object, value).unwrap(), Value::Int(9));
        assert!(vm.take_finalizable().is_none());
    });
    // Finalizer sudah diserahkan, jadi GC berikutnya membebaskan objeknya.
    assert_eq!(test.live(), before - 1);
    test.vm.scope(|vm| {
        let Value::Reference(target) = vm.get_field(phantom, referent).unwrap() else {
            panic!();
        };
        assert!(vm.is_null(target));
    });
    assert!(test.vm.take_finalizable().is_none());
}

#[test]
#[should_panic(expected = "scope")]
fn a_handle_cannot_outlive_its_scope() {
    let data = app();
    let mut test = Test::new(&data, 2 * MB, false);
    let node = test.class("La/Node;");
    let stale = test.vm.scope(|vm| vm.new_object(node).unwrap());
    test.vm.new_object(node).unwrap();
    test.vm.is_null(stale);
}

/// Graf acak dibandingkan dengan model di Rust, dengan GC di setiap alokasi.
#[test]
fn random_graphs_match_a_model() {
    const ROOTS: usize = 12;
    let data = app();
    let mut test = Test::new(&data, 8 * MB, true);
    let next = test.field("La/Node;", "next", "La/Node;", false);
    let other = test.field("La/Node;", "other", OBJECT, false);
    let value = test.field("La/Node;", "value", "I", false);
    let node = test.class("La/Node;");
    let arrays = test.class("[Ljava/lang/Object;");
    let roots = test.vm.new_array(arrays, ROOTS as i32).unwrap();
    let scratch = test.vm.new_array(arrays, 1).unwrap();
    test.vm.scope(|vm| {
        vm.new_object(node).unwrap();
    });
    let baseline = test.live();

    let mut random = 0x9e37_79b9_7f4a_7c15_u64;
    let mut below = move |limit: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        usize::try_from(random % limit as u64).unwrap()
    };
    // Per objek: nilai, `next`, `other`.
    let mut model: Vec<(i32, Option<usize>, Option<usize>)> = Vec::new();
    let mut slots = [None::<usize>; ROOTS];
    for step in 0..3_000 {
        test.vm.scope(|vm| {
            let at = below(ROOTS);
            let load = |vm: &mut Vm<'_>, index: usize| match vm.array_get(roots, index as i32) {
                Ok(Value::Reference(handle)) => handle,
                other => panic!("{other:?}"),
            };
            match below(4) {
                0 => {
                    let object = vm.new_object(node).unwrap();
                    vm.set_field(object, value, Value::Int(step)).unwrap();
                    vm.array_set(roots, at as i32, Value::Reference(object))
                        .unwrap();
                    slots[at] = Some(model.len());
                    model.push((step, None, None));
                }
                1 => {
                    vm.array_set(roots, at as i32, Value::Reference(Handle::NULL))
                        .unwrap();
                    slots[at] = None;
                }
                choice => {
                    let to = below(ROOTS);
                    let (Some(from), target) = (slots[at], slots[to]) else {
                        return;
                    };
                    let object = load(vm, at);
                    let target_handle = load(vm, to);
                    let field = if choice == 2 { next } else { other };
                    vm.set_field(object, field, Value::Reference(target_handle))
                        .unwrap();
                    if choice == 2 {
                        model[from].1 = target;
                    } else {
                        model[from].2 = target;
                    }
                }
            }
            // Telusuri dari root dan bandingkan isinya.
            if step % 100 != 99 {
                return;
            }
            let mut seen = std::collections::HashSet::new();
            let mut work: Vec<(usize, Handle)> = (0..ROOTS)
                .filter_map(|slot| Some((slots[slot]?, load(vm, slot))))
                .collect();
            while let Some((id, object)) = work.pop() {
                if !seen.insert(id) {
                    continue;
                }
                let (expected, a, b) = model[id];
                assert_eq!(vm.get_field(object, value).unwrap(), Value::Int(expected));
                for (field, target) in [(next, a), (other, b)] {
                    let Value::Reference(handle) = vm.get_field(object, field).unwrap() else {
                        panic!();
                    };
                    assert_eq!(vm.is_null(handle), target.is_none());
                    if let Some(target) = target {
                        work.push((target, handle));
                    }
                }
            }
            vm.array_set(scratch, 0, Value::Reference(Handle::NULL))
                .unwrap();
            vm.collect();
            // Semua handle di scope ini menunjuk objek yang terjangkau.
            assert_eq!(vm.stats().objects, baseline + seen.len(), "langkah {step}");
        });
    }
}
