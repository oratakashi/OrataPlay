//! Tes terarah: isi yang terbaca benar, dan setiap aturan menolak pelanggarannya.

use orata_dex::{DexContainer, DexError, DexFile, EncodedValue, MethodHandle, MethodHandleKind};
use orata_dex_testkit::{
    Annotation, Class, Code, Dex, Field, Method, PRIVATE, PUBLIC, STATIC, Value, build,
    fix_checksum,
};

mod samples;
mod walk;

fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

fn put_u32(data: &mut [u8], at: usize, value: u32) {
    data[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn reject(dex: &Dex) -> DexError {
    DexContainer::parse(&build(dex)).expect_err("harus ditolak")
}

/// Mengubah file sah, memperbaiki checksum-nya, lalu mengharapkan penolakan.
fn reject_edit(edit: impl FnOnce(&mut Vec<u8>)) -> DexError {
    let mut data = build(&samples::full(39));
    edit(&mut data);
    fix_checksum(&mut data);
    DexContainer::parse(&data).expect_err("harus ditolak")
}

fn reason(error: DexError) -> &'static str {
    match error {
        DexError::Malformed { reason, .. } => reason,
        other => panic!("bukan Malformed: {other:?}"),
    }
}

fn one_class(edit: impl FnOnce(&mut Class)) -> Dex {
    let mut class = Class::new("La;");
    edit(&mut class);
    let mut dex = Dex::new(39);
    dex.classes = vec![class];
    dex
}

fn return_void(registers: u16) -> Option<Code> {
    Some(Code::new(registers, 0, |_| vec![0x0e]))
}

#[test]
fn every_version_is_readable() {
    for data in samples::all() {
        let container = DexContainer::parse(&data).unwrap();
        walk::read_everything(&container);
    }
}

#[test]
fn reads_back_what_was_written() {
    let data = build(&samples::full(39));
    let container = DexContainer::parse(&data).unwrap();
    let dex: &DexFile<'_> = &container.dex_files()[0];
    let class = dex.class_def(1).unwrap();
    let name = |ty| dex.type_descriptor(ty).unwrap().to_string();
    assert_eq!(name(class.class), "Ldemo/Main;");
    assert_eq!(name(class.superclass.unwrap()), "Ljava/lang/Object;");
    assert_eq!(class.interfaces.len(), 1);
    let source = dex.string(class.source_file.unwrap()).unwrap();
    assert_eq!(source.to_string(), "Main.kt");

    let members = dex.class_data(&class).unwrap();
    assert_eq!(members.static_fields.len(), 11);
    assert_eq!(members.instance_fields.len(), 1);
    let mut values = Vec::new();
    for (field, value) in members
        .static_fields
        .iter()
        .zip(dex.static_values(&class).unwrap())
    {
        let field = dex.field(field.field).unwrap();
        let value = match value {
            EncodedValue::String(text) => dex.string(text).unwrap().to_string(),
            EncodedValue::Type(ty) => name(ty),
            other => format!("{other:?}"),
        };
        values.push(format!("{}={value}", dex.string(field.name).unwrap()));
    }
    assert_eq!(
        values,
        [
            "bool=Boolean(true)",
            "byte=Byte(-128)",
            "char=Char(65535)",
            "double=Double(-0.1)",
            "float=Float(1.5)",
            "int=Int(-2147483648)",
            "long=Long(1099511627776)",
            "short=Short(-300)",
            "text=halo \0 é 😀",
            "type=[I",
        ]
    );

    let run = members
        .direct_methods
        .iter()
        .find(|method| {
            let id = dex.method(method.method).unwrap();
            dex.string(id.name).unwrap().as_bytes() == b"run"
        })
        .unwrap();
    let code = dex.code(run.code_off.unwrap()).unwrap();
    assert_eq!((code.registers_size, code.ins_size), (6, 4));
    assert_eq!(
        code.instructions.iter().collect::<Vec<_>>(),
        [0, 0, 0, 0, 0x0e]
    );
    let tries: Vec<_> = code
        .tries
        .iter()
        .map(|item| (item.start, item.end, &code.handlers[item.handler]))
        .collect();
    assert_eq!((tries[0].0, tries[0].1), (0, 2));
    assert_eq!(name(tries[0].2.typed[0].0), "Ljava/lang/Error;");
    assert_eq!(tries[0].2.catch_all, Some(4));
    assert!(tries[1].2.typed.is_empty());
    assert_eq!(tries[2].2.catch_all, None);

    let debug = dex.debug_info(&code).unwrap().unwrap();
    let lines: Vec<_> = (0..5).map(|address| debug.line_at(address)).collect();
    assert_eq!(lines, [10, 10, 300, 300, 11].map(Some));
    assert_eq!(debug.parameter_names, [None; 3]);

    let annotations = dex.annotations(&class).unwrap();
    assert_eq!(annotations.class.len(), 2);
    assert_eq!(annotations.class[0].value.elements.len(), 2);
    assert_eq!(annotations.methods.len(), 1);
    let parameters = &annotations.parameters[0].annotations;
    assert_eq!(
        parameters.iter().map(Vec::len).collect::<Vec<_>>(),
        [0, 1, 0]
    );

    assert!(matches!(
        dex.method_handle(1),
        Ok(MethodHandle::Field(MethodHandleKind::StaticGet, _))
    ));
    let call_site = dex.call_site(0).unwrap();
    assert_eq!(dex.string(call_site.name).unwrap().to_string(), "apply");
    assert_eq!(call_site.arguments.len(), 2);
}

#[test]
fn header_is_checked() {
    let parse = |edit: fn(&mut Vec<u8>)| {
        let mut data = build(&samples::full(39));
        edit(&mut data);
        DexContainer::parse(&data).unwrap_err()
    };
    assert_eq!(parse(|d| d[0] = b'D'), DexError::BadMagic { offset: 0 });
    assert_eq!(
        parse(|d| d[6] = b'6'),
        DexError::UnsupportedVersion { version: *b"036" }
    );
    assert!(matches!(
        parse(|d| *d.last_mut().unwrap() ^= 1),
        DexError::BadChecksum { .. }
    ));
    let field = |error| match error {
        DexError::BadHeader { field, .. } => field,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        field(reject_edit(|d| put_u32(d, 0x24, 0x78))),
        "header_size"
    );
    assert_eq!(
        field(reject_edit(|d| put_u32(d, 0x28, 0x7856_3412))),
        "endian_tag"
    );
    assert_eq!(
        field(reject_edit(|d| put_u32(d, 0x40, 0x1_0000))),
        "type_ids_size"
    );
    assert!(DexContainer::parse(&[]).is_err());
}

#[test]
fn container_header_is_checked() {
    for (at, value) in [(0x70, 0x78), (0x70, u32::MAX), (0x74, 4)] {
        let mut data = samples::all().pop().unwrap();
        put_u32(&mut data, at, value);
        fix_checksum(&mut data);
        let error = DexContainer::parse(&data).unwrap_err();
        assert!(matches!(error, DexError::BadHeader { .. }), "{error:?}");
    }
    // DEX kedua harus menyebut ukuran container yang sama.
    let mut data = samples::all().pop().unwrap();
    let second = u32_at(&data, 32) as usize;
    let size = u32_at(&data, 0x70);
    data.extend([0; 4]);
    put_u32(&mut data, second + 0x70, size + 4);
    fix_checksum(&mut data);
    assert!(DexContainer::parse(&data).is_err());
}

#[test]
fn sections_must_fit() {
    // Ukuran dan offset setiap tabel di header, mulai dari string_ids.
    for table in 0..6 {
        let at = 0x38 + table * 8;
        for (at, value) in [
            (at, 0x4000_0000),
            (at, u32::MAX),
            (at + 4, 2),
            (at + 4, u32::MAX - 3),
        ] {
            reject_edit(|data| put_u32(data, at, value));
        }
    }
    reject_edit(|data| put_u32(data, 0x34, u32::MAX - 3));
    reject_edit(|data| put_u32(data, 0x34, 0));
}

#[test]
fn tables_must_be_sorted() {
    // Menukar dua entri pertama di tiap tabel: letak di header, lalu lebar entri.
    for (table, stride, kind) in [
        (0x3c, 4, "string"),
        (0x44, 4, "type"),
        (0x4c, 12, "proto"),
        (0x54, 8, "field"),
        (0x5c, 8, "method"),
    ] {
        let error = reject_edit(|data| {
            let start = u32_at(data, table) as usize;
            let (first, second) = data[start..start + 2 * stride].split_at_mut(stride);
            first.swap_with_slice(second);
        });
        assert_eq!(error, DexError::NotSorted { kind, index: 1 });
    }
}

#[test]
fn class_rules() {
    let twice = |names: [&str; 2], supers: [&str; 2]| {
        let mut dex = Dex::new(39);
        dex.classes = names.into_iter().map(Class::new).collect();
        for (class, superclass) in dex.classes.iter_mut().zip(supers) {
            class.superclass = Some(superclass.to_owned());
        }
        reason(reject(&dex))
    };
    let object = "Ljava/lang/Object;";
    assert_eq!(
        twice(["La;", "La;"], [object; 2]),
        "kelas didefinisikan dua kali"
    );
    assert_eq!(
        twice(["La;", "Lb;"], ["Lb;", "La;"]),
        "supertype didefinisikan belakangan"
    );
    assert_eq!(
        reason(reject(&one_class(|c| c.superclass = Some("[I".to_owned())))),
        "supertype bukan kelas"
    );
    assert_eq!(
        reason(reject(&one_class(
            |c| c.interfaces = vec!["Lb;".to_owned(); 2]
        ))),
        "interface disebut dua kali"
    );
    assert_eq!(
        reason(reject(&one_class(|c| c.name = "La".to_owned()))),
        "descriptor tidak valid"
    );
}

#[test]
fn field_rules() {
    let with = |name: &str, ty: &str, value| {
        reason(reject(&one_class(|class| {
            class.fields = vec![Field {
                name: name.to_owned(),
                ty: ty.to_owned(),
                access_flags: STATIC,
                value,
            }];
        })))
    };
    assert_eq!(with("a", "V", None), "bertipe void");
    assert_eq!(with("a.b", "I", None), "nama tidak valid");
    for (ty, value) in [
        ("I", Value::Long(1)),
        ("I", Value::Null),
        ("J", Value::Int(1)),
        ("Ljava/lang/Object;", Value::String("a".to_owned())),
        ("[I", Value::Array(vec![])),
    ] {
        assert_eq!(
            with("a", ty, Some(value)),
            "nilai tidak cocok dengan tipe field"
        );
    }
}

#[test]
fn method_rules() {
    let with = |name: &str, descriptor: &str, flags, code| {
        reason(reject(&one_class(|class| {
            class.methods = vec![Method::new(name, descriptor, flags, code)];
        })))
    };
    let constructor = "flag tidak cocok dengan nama konstruktor";
    assert_eq!(with("<init>", "()V", PRIVATE, return_void(1)), constructor);
    assert_eq!(
        with("<clinit>", "()V", PRIVATE, return_void(1)),
        constructor
    );
    assert_eq!(
        with("<lain>", "()V", STATIC, return_void(0)),
        "nama tidak valid"
    );
    assert_eq!(with("a", "()V", PUBLIC, None), "tidak punya kode");
    assert_eq!(
        with("a", "()V", STATIC | 0x100, return_void(0)),
        "abstract atau native, tetapi punya kode"
    );
    assert_eq!(
        with("a", "(V)V", PUBLIC, return_void(2)),
        "parameter bertipe void"
    );
    assert_eq!(
        with("a", "(JI)V", PUBLIC, return_void(3)),
        "ins_size melebihi registers_size"
    );
    assert_eq!(
        with("a", "()V", PUBLIC, Some(Code::new(1, 0, |_| vec![]))),
        "tidak ada instruksi"
    );
    assert_eq!(
        with("a", "()V", PUBLIC, Some(Code::new(1, 6, |_| vec![0x0e]))),
        "outs_size melebihi registers_size"
    );
}

#[test]
fn try_rules() {
    let with = |tries: Vec<(u32, u32, Option<u32>)>| {
        let mut code = Code::new(1, 0, |_| vec![0, 0, 0, 0x0e]);
        code.tries = tries
            .into_iter()
            .map(|(start, end, handler)| (start, end, vec![], handler))
            .collect();
        reason(reject(&one_class(|class| {
            class.methods = vec![Method::new("a", "()V", PUBLIC, Some(code))];
        })))
    };
    let range = "rentang try tidak valid";
    assert_eq!(with(vec![(0, 0, Some(0))]), range);
    assert_eq!(with(vec![(0, 5, Some(0))]), range);
    assert_eq!(with(vec![(1, 3, Some(0)), (2, 4, Some(0))]), range);
    assert_eq!(with(vec![(0, 1, Some(4))]), "alamat handler di luar kode");
}

#[test]
fn nesting_is_limited() {
    let nested = |depth| {
        let value = (0..depth).fold(Value::Null, |value, _| Value::Array(vec![value]));
        let annotation = Annotation {
            visibility: 1,
            ty: "Lb;".to_owned(),
            elements: vec![("a".to_owned(), value)],
        };
        build(&one_class(|class| class.annotations = vec![annotation]))
    };
    DexContainer::parse(&nested(64)).unwrap();
    let error = DexContainer::parse(&nested(65)).unwrap_err();
    assert_eq!(reason(error), "bersarang terlalu dalam");
    // Pembuat DEX sendiri rekursif, jadi ia diberi stack besar. Parser tetap memakai
    // stack biasa.
    let deep = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || nested(5000))
        .unwrap();
    DexContainer::parse(&deep.join().unwrap()).unwrap_err();
}

/// File kecil yang merujuk satu item besar ribuan kali harus ditolak dengan cepat.
#[test]
fn shared_items_cannot_cause_quadratic_work() {
    let file = |methods: u32, units: usize| {
        build(&one_class(|class| {
            class.methods = (0..methods)
                .map(|index| {
                    let code = Code::new(1, 0, move |_| vec![0; units]);
                    Method::new(&format!("m{index}"), "()V", PUBLIC, Some(code))
                })
                .collect();
        }))
    };
    // Berbagi kode kecil itu wajar: `d8` juga melakukannya.
    DexContainer::parse(&file(1_000, 20)).unwrap();
    let data = file(1_000, 10_000);
    assert!(data.len() < 100_000);
    assert_eq!(
        DexContainer::parse(&data).unwrap_err(),
        DexError::TooComplex
    );
}
