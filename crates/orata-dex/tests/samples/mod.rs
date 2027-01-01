//! DEX contoh yang memakai semua struktur, untuk tes dan korpus fuzzing.

use orata_dex::{Format, IndexKind, Opcode};
use orata_dex_testkit::*;

fn annotation(ty: &str, elements: Vec<(&str, Value)>) -> Annotation {
    Annotation {
        visibility: 1,
        ty: ty.to_owned(),
        elements: elements
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    }
}

fn field(name: &str, ty: &str, access_flags: u32, value: Option<Value>) -> Field {
    Field {
        name: name.to_owned(),
        ty: ty.to_owned(),
        access_flags,
        value,
    }
}

pub fn full(version: u16) -> Dex {
    let object = "Ljava/lang/Object;";
    let mut shape = Class::new("Ldemo/Shape;");
    shape.access_flags = PUBLIC | INTERFACE | ABSTRACT;
    shape.methods = vec![Method::new("area", "()D", PUBLIC | ABSTRACT, None)];

    let mut main = Class::new("Ldemo/Main;");
    main.interfaces = vec!["Ldemo/Shape;".to_owned()];
    main.source_file = Some("Main.kt".to_owned());
    main.annotations = vec![
        annotation("Ldemo/B;", vec![("value", Value::Int(7))]),
        annotation(
            "Ldemo/A;",
            vec![
                ("z", Value::Array(vec![Value::Null, Value::Byte(-1)])),
                ("a", Value::Annotation(annotation("Ldemo/B;", vec![]))),
            ],
        ),
    ];
    let constant = PUBLIC | STATIC;
    main.fields = vec![
        field("bool", "Z", constant, Some(Value::Boolean(true))),
        field("byte", "B", constant, Some(Value::Byte(-128))),
        field("short", "S", constant, Some(Value::Short(-300))),
        field("char", "C", constant, Some(Value::Char(0xffff))),
        field("int", "I", constant, Some(Value::Int(i32::MIN))),
        field("long", "J", constant, Some(Value::Long(1 << 40))),
        field("float", "F", constant, Some(Value::Float(1.5))),
        field("double", "D", constant, Some(Value::Double(-0.1))),
        field(
            "text",
            "Ljava/lang/String;",
            constant,
            Some(Value::String("halo \0 é 😀".to_owned())),
        ),
        field(
            "type",
            "Ljava/lang/Class;",
            constant,
            Some(Value::Type("[I".to_owned())),
        ),
        field("zero", "[[I", constant, None),
        field("instance", "J", PRIVATE, None),
    ];

    let mut constructor = Code::new(1, 1, move |ids| {
        let target = ids.method(object, "<init>", "()V");
        // invoke-direct {v0}, lalu return-void.
        vec![0x1070, target as u16, 0, 0x0e]
    });
    constructor.lines = vec![(0, 3)];
    let mut run = Code::new(6, 0, |_| vec![0, 0, 0, 0, 0x0e]);
    run.tries = vec![
        (0, 2, vec![("Ljava/lang/Error;".to_owned(), 3)], Some(4)),
        (2, 3, vec![], Some(4)),
        (3, 4, vec![("Ljava/lang/Error;".to_owned(), 4)], None),
    ];
    run.lines = vec![(0, 10), (2, 300), (4, 11)];
    let mut run = Method::new(
        "run",
        "(JLjava/lang/String;[I)V",
        PUBLIC | STATIC,
        Some(run),
    );
    run.annotations = vec![annotation("Ldemo/B;", vec![])];
    run.parameter_annotations = vec![vec![], vec![annotation("Ldemo/B;", vec![])], vec![]];
    main.methods = vec![
        Method::new("<init>", "()V", PUBLIC | CONSTRUCTOR, Some(constructor)),
        run,
        Method::new("area", "()D", PUBLIC | NATIVE, None),
    ];

    let mut dex = Dex::new(version);
    dex.classes = vec![shape, main];
    if version >= 38 {
        let member =
            |name: &str, ty: &str| ("Ldemo/Main;".to_owned(), name.to_owned(), ty.to_owned());
        dex.method_handles = vec![
            (4, member("run", "(JLjava/lang/String;[I)V")),
            (1, member("int", "I")),
        ];
        dex.call_sites = vec![CallSite {
            bootstrap: 0,
            name: "apply".to_owned(),
            method_type: "()Ldemo/Shape;".to_owned(),
            arguments: vec![Value::MethodType("(J)V".to_owned()), Value::MethodHandle(1)],
        }];
    }
    dex
}

/// Satu file per versi yang didukung, ditambah container berisi dua DEX.
#[allow(dead_code)] // Tidak semua tes memakai setiap contoh.
pub fn all() -> Vec<Vec<u8>> {
    let mut files: Vec<_> = [35, 37, 38, 39, 40, 41]
        .into_iter()
        .map(|version| build(&full(version)))
        .collect();
    let mut second = Dex::new(41);
    second.classes = vec![Class::new("Ldemo/Second;")];
    files.push(build_container(&[full(41), second]));
    files
}

/// Satu method berisi setiap opcode dengan beberapa pola operand, di container v41
/// dengan dua DEX. Kodenya tidak bisa dijalankan, hanya untuk decoder.
#[allow(dead_code)]
pub fn all_opcodes() -> Vec<u8> {
    let mut class = Class::new("Ldemo/Opcodes;");
    let code = Code::new(16, 5, |ids| {
        let mut units = Vec::new();
        for opcode in Opcode::ALL {
            let info = opcode.info();
            let index = match info.index {
                IndexKind::None | IndexKind::CallSite | IndexKind::MethodHandle => 0,
                IndexKind::String => ids.string("tab\t \"kutip\" \\ é"),
                IndexKind::Type => ids.ty("[Ljava/lang/String;"),
                IndexKind::Field => ids.field("Ldemo/Opcodes;", "nilai", "[J"),
                IndexKind::Method | IndexKind::MethodAndProto => {
                    ids.method("Ldemo/Opcodes;", "panggil", "(I[JLjava/lang/String;)D")
                }
                IndexKind::Proto => ids.proto("(JF)V"),
            } as u16;
            for (high, rest) in [
                (0x21, [0x7001, 0x4321, 0x0005, 0x1234]),
                (0x5f, [0xfffe, 0xba98, 0xffff, 0x8000]),
                (0x80, [0x8000, 0x8000, 0x0001, 0xfff0]),
                (0x0f, [0x0102, 0x0001, 0x7fff, 0x0000]),
            ] {
                // Bentuk pendek menerima maksimal 5 argumen.
                let high = match info.format {
                    Format::F35c | Format::F45cc => high % 0x60,
                    _ => high,
                };
                if *opcode == Opcode::Nop && high < 4 {
                    continue;
                }
                let mut unit = vec![u16::from_le_bytes([*opcode as u8, high])];
                unit.extend(rest);
                if info.index != IndexKind::None {
                    unit[1] = index;
                }
                if info.format == Format::F31c {
                    unit[2] = 0;
                }
                if info.index == IndexKind::MethodAndProto {
                    unit[3] = ids.proto("(JF)V") as u16;
                }
                unit.truncate(info.format.units() as usize);
                units.extend(unit);
            }
        }
        if units.len() % 2 == 1 {
            units.push(0);
        }
        units.extend([0x0100, 2, 0xffff, 0xffff, 3, 0, 0xfffd, 0xffff]);
        units.extend([0x0200, 1, 7, 0, 0x10, 0]);
        units.extend([0x0300, 1, 3, 0, 0x0201, 0x0003]);
        units.push(0x000e);
        units
    });
    class.methods = vec![Method::new("semua", "()V", PUBLIC | STATIC, Some(code))];
    let mut dex = Dex::new(41);
    dex.classes = vec![class];
    build_container(&[full(41), dex])
}
