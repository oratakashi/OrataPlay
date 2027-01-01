//! Memuat kelas, menyusun hierarki dan tabel method, dan resolusi.

use orata_dex_testkit::*;
use orata_vm::{ErrorKind, InvokeKind, Linker, Target};

mod support;
use support::*;

const OBJECT: &str = "Ljava/lang/Object;";

#[test]
fn bootstrap_links_and_has_every_error_class() {
    let mut linker = Linker::new(&[parse(BOOTSTRAP)]).unwrap();
    for dex in parse(BOOTSTRAP).dex_files() {
        for class in dex.class_defs() {
            let name = dex.type_descriptor(class.unwrap().class).unwrap();
            load(&mut linker, Linker::BOOT, &name.to_string());
        }
    }
    let error = load(&mut linker, Linker::BOOT, "Ljava/lang/Error;");
    for kind in ErrorKind::ALL {
        let mut class = load(&mut linker, Linker::BOOT, kind.descriptor());
        while class != error {
            class = linker.class(class).superclass.expect("turunan Error");
        }
    }
}

/// Offset yang diandalkan `core-oj`, dari ADR 0001.
#[test]
fn vm_known_fields_have_the_documented_offsets() {
    let mut linker = Linker::new(&[parse(BOOTSTRAP)]).unwrap();
    let object = load(&mut linker, Linker::BOOT, OBJECT);
    let string = load(&mut linker, Linker::BOOT, "Ljava/lang/String;");
    for (class, name, ty, offset) in [
        (object, "shadow$_klass_", "Ljava/lang/Class;", 0),
        (object, "shadow$_monitor_", "I", 4),
        (string, "count", "I", 8),
        (string, "hash", "I", 12),
    ] {
        let field = linker.find_field(class, class, name, ty, false).unwrap();
        assert_eq!(linker.field(field).offset, offset, "{name}");
    }
    assert_eq!(linker.class(object).instance_size, 8);
}

#[test]
fn fields_follow_the_superclass_without_padding() {
    let mut base = Class::new("La/Base;");
    base.fields = vec![
        field("flag", "Z", PUBLIC),
        field("shared", "I", PUBLIC | STATIC),
        field("name", OBJECT, PUBLIC),
    ];
    let mut child = class("La/Child;", "La/Base;");
    child.fields = vec![
        field("wide", "J", PUBLIC),
        field("small", "S", PUBLIC),
        field("tiny", "B", PUBLIC),
        field("other", OBJECT, PUBLIC),
    ];
    let data = dex(vec![base, child]);
    let (mut linker, app) = linker(&data);
    let child = load(&mut linker, app, "La/Child;");
    let offset = |linker: &Linker<'_>, name: &str, ty: &str| {
        let field = linker.find_field(child, child, name, ty, false).unwrap();
        linker.field(field).offset
    };
    // Base: name di 8, flag di 12. Child mulai di 13.
    assert_eq!(offset(&linker, "name", OBJECT), 8);
    assert_eq!(offset(&linker, "flag", "Z"), 12);
    assert_eq!(offset(&linker, "other", OBJECT), 16);
    assert_eq!(offset(&linker, "wide", "J"), 24);
    // Celah 13..16 dan 20..24 diisi field kecil.
    assert_eq!(offset(&linker, "small", "S"), 14);
    assert_eq!(offset(&linker, "tiny", "B"), 13);
    assert_eq!(linker.class(child).instance_size, 32);
    assert_eq!(linker.class(child).reference_offsets, [0, 8, 16]);

    let shared = linker
        .find_field(child, child, "shared", "I", true)
        .unwrap();
    assert_eq!(linker.field(shared).offset, 0);
}

/// Jawabannya berasal dari program yang sama yang dijalankan di JVM.
#[test]
fn method_selection_matches_the_jvm() {
    let (mut linker, app) = linker(DISPATCH);
    let expected = include_str!("fixtures/dispatch/expected.txt");
    for line in expected.lines() {
        let [receiver, ty, name, result] = line.split(' ').collect::<Vec<_>>()[..] else {
            panic!("baris rusak: {line}");
        };
        let receiver = load(&mut linker, app, &format!("L{receiver};"));
        let ty = load(&mut linker, app, &format!("L{ty};"));
        let kind = if linker.class(ty).is_interface() {
            InvokeKind::Interface
        } else {
            InvokeKind::Virtual
        };
        let resolved = linker
            .find_method(ty, ty, name, "()Ljava/lang/String;", kind)
            .unwrap_or_else(|error| panic!("{line}: {error}"));
        let selected = linker.select_method(receiver, resolved, kind).unwrap();
        let class = linker.descriptor(linker.method(selected).class);
        assert_eq!(class, format!("L{result};"), "{line}");
    }
}

#[test]
fn super_calls_skip_the_override() {
    let (mut linker, app) = linker(DISPATCH);
    let child = load(&mut linker, app, "Ldemo/Main$Child;");
    let base = load(&mut linker, app, "Lbase/Base;");
    let who = linker
        .find_method(
            child,
            base,
            "who",
            "()Ljava/lang/String;",
            InvokeKind::Super,
        )
        .unwrap();
    let selected = linker.select_method(child, who, InvokeKind::Super).unwrap();
    assert_eq!(linker.method(selected).class, base);
}

#[test]
fn arrays_and_primitives() {
    let data = dex(vec![Class::new("La/Item;"), {
        let mut hidden = Class::new("La/Hidden;");
        hidden.access_flags = 0;
        hidden
    }]);
    let (mut linker, app) = linker(&data);
    let object = load(&mut linker, app, OBJECT);
    let array = load(&mut linker, app, "[[La/Item;");
    let inner = linker.class(array).component.unwrap();
    assert_eq!(linker.descriptor(inner), "[La/Item;");
    assert_eq!(linker.class(array).superclass, Some(object));
    assert_eq!(linker.class(array).loader, app);
    assert!(linker.class(array).is_public());
    assert_eq!(linker.class(array).all_interfaces.len(), 2);
    assert_eq!(linker.class(array).vtable, linker.class(object).vtable);
    let hidden = load(&mut linker, app, "[La/Hidden;");
    assert!(!linker.class(hidden).is_public());

    // Array primitif milik boot loader, dari loader mana pun dimintanya.
    let ints = load(&mut linker, app, "[I");
    assert_eq!(ints, load(&mut linker, Linker::BOOT, "[I"));
    assert!(
        linker
            .class(linker.class(ints).component.unwrap())
            .is_primitive
    );

    for name in ["[La/Missing;", "[V", "[", "[Q", "La/Missing;"] {
        fails(linker.load_class(app, name), ErrorKind::NoClassDefFound);
    }
    let deep = "[".repeat(256) + "I";
    fails(linker.load_class(app, &deep), ErrorKind::NoClassDefFound);
    load(&mut linker, app, &("[".repeat(255) + "I"));
}

#[test]
fn parent_loader_wins_and_siblings_stay_separate() {
    let mut parent_object = class("Lshared/A;", OBJECT);
    parent_object.fields = vec![field("fromParent", "I", PUBLIC)];
    let parent = dex(vec![parent_object]);
    let child = dex(vec![Class::new("Lshared/A;"), Class::new("Lchild/B;")]);
    let mut linker = Linker::new(&[parse(BOOTSTRAP)]).unwrap();
    let parent_loader = linker.add_loader(Linker::BOOT, &[parse(&parent)]).unwrap();
    let first = linker.add_loader(parent_loader, &[parse(&child)]).unwrap();
    let second = linker.add_loader(parent_loader, &[parse(&child)]).unwrap();

    let shared = load(&mut linker, first, "Lshared/A;");
    assert_eq!(linker.class(shared).loader, parent_loader);
    assert_eq!(shared, load(&mut linker, second, "Lshared/A;"));
    assert_ne!(
        load(&mut linker, first, "Lchild/B;"),
        load(&mut linker, second, "Lchild/B;")
    );
    // Induk tidak melihat kelas anak.
    fails(
        linker.load_class(parent_loader, "Lchild/B;"),
        ErrorKind::NoClassDefFound,
    );
}

#[test]
fn broken_hierarchies_produce_the_java_error() {
    let mut finished = Class::new("La/Final;");
    finished.access_flags = PUBLIC | FINAL;
    let mut sealed = Class::new("La/Sealed;");
    sealed.methods = vec![method("run", PUBLIC | FINAL)];
    let mut overrides = class("La/Overrides;", "La/Sealed;");
    overrides.methods = vec![method("run", PUBLIC)];
    let mut hidden = Class::new("Lb/Hidden;");
    hidden.access_flags = 0;
    let mut root = Class::new("La/Rootless;");
    root.superclass = None;
    let data = dex(vec![
        finished,
        sealed,
        overrides,
        hidden,
        root,
        Class::new("La/Plain;"),
        interface("La/Face;", &[]),
        class("La/ExtendsFinal;", "La/Final;"),
        class("La/ExtendsFace;", "La/Face;"),
        implements(Class::new("La/ImplementsClass;"), &["La/Plain;"]),
        class("La/ExtendsHidden;", "Lb/Hidden;"),
        class("La/Orphan;", "La/Missing;"),
        class("La/Grandchild;", "La/Orphan;"),
    ]);
    let (mut linker, app) = linker(&data);
    for (name, kind) in [
        ("La/ExtendsFinal;", ErrorKind::Verify),
        ("La/ExtendsFace;", ErrorKind::IncompatibleClassChange),
        ("La/ImplementsClass;", ErrorKind::IncompatibleClassChange),
        ("La/ExtendsHidden;", ErrorKind::IllegalAccess),
        ("La/Overrides;", ErrorKind::Linkage),
        ("La/Rootless;", ErrorKind::Linkage),
        ("La/Grandchild;", ErrorKind::NoClassDefFound),
    ] {
        let first = fails(linker.load_class(app, name), kind);
        // Gagal kedua kali dengan cara yang sama.
        assert_eq!(fails(linker.load_class(app, name), kind), first);
    }
    let message = fails(
        linker.load_class(app, "La/Orphan;"),
        ErrorKind::NoClassDefFound,
    );
    assert_eq!(message, "La/Missing;");
}

/// Setiap DEX sah sendirian, tetapi bersama-sama hierarkinya berputar.
#[test]
fn circular_hierarchies_are_detected() {
    let first = dex(vec![
        class("La/A;", "La/B;"),
        interface("La/I;", &["La/J;"]),
    ]);
    let second = dex(vec![
        class("La/B;", "La/A;"),
        interface("La/J;", &["La/I;"]),
    ]);
    let mut linker = Linker::new(&[parse(BOOTSTRAP)]).unwrap();
    let app = linker
        .add_loader(Linker::BOOT, &[parse(&first), parse(&second)])
        .unwrap();
    fails(linker.load_class(app, "La/A;"), ErrorKind::ClassCircularity);
    fails(linker.load_class(app, "La/J;"), ErrorKind::ClassCircularity);
}

#[test]
fn very_deep_hierarchies_do_not_exhaust_the_stack() {
    let name = |index: u32| format!("La/C{index:05};");
    let mut classes = vec![Class::new(&name(0))];
    classes.extend((1..5_000).map(|index| class(&name(index), &name(index - 1))));
    let data = dex(classes);
    let (mut linker, app) = linker(&data);
    load(&mut linker, app, &name(4_999));
}

#[test]
fn missing_and_conflicting_implementations_fail_at_invocation() {
    let face = |name: &str, flags: u32| {
        let mut face = interface(name, &[]);
        face.methods = vec![method("run", flags)];
        face
    };
    let data = dex(vec![
        face("La/Abstract;", PUBLIC | ABSTRACT),
        face("La/One;", PUBLIC),
        face("La/Two;", PUBLIC),
        implements(Class::new("La/Missing;"), &["La/Abstract;"]),
        implements(Class::new("La/Both;"), &["La/One;", "La/Two;"]),
        Class::new("La/Unrelated;"),
    ]);
    let (mut linker, app) = linker(&data);
    let select = |linker: &mut Linker<'_>, receiver: &str, face: &str| {
        let receiver = load(linker, app, receiver);
        let face = load(linker, app, face);
        let kind = InvokeKind::Interface;
        let resolved = linker.find_method(receiver, face, "run", "()V", kind)?;
        linker.select_method(receiver, resolved, kind)
    };
    let result = select(&mut linker, "La/Missing;", "La/Abstract;");
    fails(result, ErrorKind::AbstractMethod);
    let result = select(&mut linker, "La/Both;", "La/One;");
    fails(result, ErrorKind::IncompatibleClassChange);
    let result = select(&mut linker, "La/Unrelated;", "La/One;");
    fails(result, ErrorKind::IncompatibleClassChange);

    // Method tanpa implementasi tetap ada di vtable kelas.
    let missing = load(&mut linker, app, "La/Missing;");
    let slot = linker.class(missing).vtable.last().unwrap();
    assert!(matches!(slot.target, Target::Abstract(_)));
    let both = load(&mut linker, app, "La/Both;");
    let slot = linker.class(both).vtable.last().unwrap();
    assert!(matches!(slot.target, Target::Conflict(_)));
}

#[test]
fn resolution_checks_kind_and_access() {
    let mut target = Class::new("La/Target;");
    target.methods = vec![
        method("open", PUBLIC),
        method("secret", PRIVATE),
        method("local", 0),
        method("shared", PUBLIC | STATIC),
    ];
    target.fields = vec![
        field("open", "I", PUBLIC),
        field("secret", "I", PRIVATE),
        field("guarded", "I", 0x4),
    ];
    let mut face = interface("La/Face;", &[]);
    face.fields = vec![field("constant", "I", PUBLIC | STATIC | FINAL)];
    let data = dex(vec![
        target,
        face,
        class("La/Sub;", "La/Target;"),
        implements(class("Lb/Far;", "La/Target;"), &["La/Face;"]),
        Class::new("Lb/Stranger;"),
    ]);
    let (mut linker, app) = linker(&data);
    let target = load(&mut linker, app, "La/Target;");
    let sub = load(&mut linker, app, "La/Sub;");
    let far = load(&mut linker, app, "Lb/Far;");
    let stranger = load(&mut linker, app, "Lb/Stranger;");
    let face = load(&mut linker, app, "La/Face;");

    let find = |from, name, kind| linker.find_method(from, sub, name, "()V", kind);
    assert!(find(stranger, "open", InvokeKind::Virtual).is_ok());
    assert!(find(sub, "local", InvokeKind::Virtual).is_ok());
    fails(
        find(far, "local", InvokeKind::Virtual),
        ErrorKind::IllegalAccess,
    );
    fails(
        find(sub, "secret", InvokeKind::Direct),
        ErrorKind::IllegalAccess,
    );
    assert!(find(target, "secret", InvokeKind::Direct).is_ok());
    assert!(find(stranger, "shared", InvokeKind::Static).is_ok());
    let wrong = ErrorKind::IncompatibleClassChange;
    fails(find(stranger, "shared", InvokeKind::Virtual), wrong);
    fails(find(stranger, "open", InvokeKind::Static), wrong);
    fails(find(stranger, "open", InvokeKind::Interface), wrong);
    fails(
        find(stranger, "nothing", InvokeKind::Virtual),
        ErrorKind::NoSuchMethod,
    );
    // Konstruktor tidak diwariskan dari Object.
    fails(
        find(stranger, "<init>", InvokeKind::Direct),
        ErrorKind::NoSuchMethod,
    );

    let field = |from, name, is_static| linker.find_field(from, far, name, "I", is_static);
    assert!(field(stranger, "open", false).is_ok());
    assert!(field(far, "guarded", false).is_ok());
    assert!(field(far, "constant", true).is_ok());
    fails(field(stranger, "guarded", false), ErrorKind::IllegalAccess);
    fails(field(far, "secret", false), ErrorKind::IllegalAccess);
    fails(field(far, "open", true), wrong);
    fails(field(far, "nothing", false), ErrorKind::NoSuchField);
    let constant = field(face, "constant", true).unwrap();
    assert_eq!(linker.field(constant).class, face);
}

#[test]
fn references_in_code_are_resolved() {
    let mut target = Class::new("La/Target;");
    target.methods = vec![method("open", PUBLIC | STATIC)];
    target.fields = vec![field("value", "I", PUBLIC | STATIC)];
    let mut caller = Class::new("La/Caller;");
    let code = Code::new(1, 0, |ids| {
        let method = ids.method("La/Target;", "open", "()V");
        let field = ids.field("La/Target;", "value", "I");
        // invoke-static, sget v0, return-void
        vec![0x0071, method as u16, 0, 0x0060, field as u16, 0x000e]
    });
    caller.methods = vec![Method::new("run", "()V", PUBLIC | STATIC, Some(code))];
    let data = dex(vec![target, caller]);
    let (mut linker, app) = linker(&data);
    let caller = load(&mut linker, app, "La/Caller;");

    let container = parse(&data);
    let file = &container.dex_files()[0];
    let method = (0..file.header().method_ids.size)
        .map(orata_dex::MethodIdx)
        .find(|index| file.method_signature(*index).unwrap() == "La/Target;.open:()V")
        .unwrap();
    let resolved = linker
        .resolve_method(caller, method, InvokeKind::Static)
        .unwrap();
    assert_eq!(linker.method_name(resolved), "La/Target;.open:()V");
    let field = linker
        .resolve_field(caller, orata_dex::FieldIdx(0), true)
        .unwrap();
    assert_eq!(linker.field_name(field), "value");
}

#[test]
fn compiler_output_links() {
    let data = include_bytes!("../../orata-dex/tests/fixtures/d8/d8-039.dex");
    let (mut linker, app) = linker(data);
    for name in ["Lfixture/Circle;", "Lfixture/Rect;", "Lfixture/Level;"] {
        load(&mut linker, app, name);
    }
    // Butuh kotlin-stdlib yang belum ada di bootstrap.
    let missing = linker.load_class(
        app,
        "Lfixture/Features$flow$lambda$0$$inlined$filterIsInstance$1;",
    );
    assert!(missing.is_err());
}

/// DEX yang rusak tetapi lolos parser tidak boleh membuat linker panic.
#[test]
fn mutated_files_never_panic() {
    let mut random = 0x0123_4567_89ab_cdef_u64;
    let mut below = |limit: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        usize::try_from(random % limit as u64).unwrap()
    };
    let mut accepted = 0;
    for _ in 0..1_500 {
        let mut data = DISPATCH.to_vec();
        for _ in 0..=below(3) {
            let at = below(data.len());
            data[at] = match below(3) {
                0 => 0,
                1 => data[at] ^ (1 << below(8)),
                _ => below(256) as u8,
            };
        }
        fix_checksum(&mut data);
        let Ok(container) = orata_dex::DexContainer::parse(&data) else {
            continue;
        };
        accepted += 1;
        support::link_everything::run(&container);
    }
    assert!(accepted > 150, "{accepted}");
}

/// Nomor DEX milik kelas tidak boleh ditebak dari method pertamanya.
#[test]
fn resolution_works_when_the_first_method_has_no_code() {
    let mut target = Class::new("La/Target;");
    target.methods = vec![method("open", PUBLIC | STATIC)];
    let mut caller = Class::new("La/Caller;");
    let code = Code::new(0, 0, |ids| {
        vec![
            0x0071,
            ids.method("La/Target;", "open", "()V") as u16,
            0,
            0x000e,
        ]
    });
    caller.methods = vec![
        method("first", PUBLIC | STATIC | NATIVE),
        Method::new("second", "()V", PUBLIC | STATIC, Some(code)),
    ];
    let data = dex(vec![target, caller]);
    let (mut linker, app) = linker(&data);
    let caller = load(&mut linker, app, "La/Caller;");
    let container = parse(&data);
    let file = &container.dex_files()[0];
    let index = (0..file.header().method_ids.size)
        .map(orata_dex::MethodIdx)
        .find(|index| file.method_signature(*index).unwrap() == "La/Target;.open:()V")
        .unwrap();
    linker
        .resolve_method(caller, index, InvokeKind::Static)
        .unwrap();
}

/// Linker mengandalkan parser untuk dua hal ini: tanpa yang pertama, `A extends [A`
/// membuat pemuatan array dan elemennya saling menunggu tanpa akhir.
#[test]
fn the_parser_guarantees_what_the_linker_relies_on() {
    let mut twice = Class::new("La/Twice;");
    twice.methods = vec![method("run", PUBLIC | FINAL), method("run", PUBLIC | FINAL)];
    for class in [class("La/A;", "[La/A;"), twice] {
        assert!(orata_dex::DexContainer::parse(&dex(vec![class])).is_err());
    }
}

#[test]
fn illegal_access_flags_are_rejected() {
    let member = |method_flags: u32| {
        let mut class = Class::new("La/Bad;");
        class.methods = vec![method("run", method_flags)];
        class
    };
    let with_field = |mut class: Class, flags: u32| {
        class.fields = vec![field("value", "I", flags)];
        class
    };
    let flagged = |flags: u32| {
        let mut class = Class::new("La/Bad;");
        class.access_flags = flags;
        class
    };
    let mut in_interface = interface("La/Bad;", &[]);
    in_interface.methods = vec![method("run", 0)];
    let mut constructor = Class::new("La/Bad;");
    constructor.methods = vec![method("<init>", PUBLIC | CONSTRUCTOR | FINAL)];
    for bad in [
        flagged(PUBLIC | INTERFACE),
        flagged(PUBLIC | ABSTRACT | FINAL),
        with_field(Class::new("La/Bad;"), PUBLIC | PRIVATE),
        with_field(Class::new("La/Bad;"), PUBLIC | FINAL | 0x40),
        with_field(interface("La/Bad;", &[]), PUBLIC),
        member(PUBLIC | PRIVATE),
        member(PUBLIC | ABSTRACT | FINAL),
        in_interface,
        constructor,
    ] {
        let data = dex(vec![bad]);
        let (mut linker, app) = linker(&data);
        fails(linker.load_class(app, "La/Bad;"), ErrorKind::ClassFormat);
    }
}
