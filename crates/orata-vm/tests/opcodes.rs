//! Satu kasus atau lebih untuk setiap opcode, dibuat dengan pembuat DEX. Semua kasus
//! diulang dalam mode stres GC, dan kode yang tidak sah harus ditolak tanpa panic.

use std::collections::BTreeSet;

use orata_dex::{DexContainer, Item, Opcode};
use orata_dex_testkit::{Class, Code, Dex, Ids, Method, PRIVATE, PUBLIC, STATIC, Try, build};
use orata_vm::{HeapConfig, RunError, Value, Vm};

mod support;
use support::*;

const OPS: &str = "La/Ops;";
const OBJECT: &str = "Ljava/lang/Object;";
const RUNTIME: &str = "Ljava/lang/RuntimeException;";

// Encoder instruksi; nama mengikuti format di spesifikasi DEX.

fn op(opcode: Opcode) -> u16 {
    opcode as u16
}

fn x11(code: u16, a: u16) -> Vec<u16> {
    vec![code | a << 8]
}

fn x12(code: u16, a: u16, b: u16) -> Vec<u16> {
    vec![code | a << 8 | b << 12]
}

fn x21(code: u16, a: u16, word: u16) -> Vec<u16> {
    vec![code | a << 8, word]
}

fn x31(code: u16, a: u16, value: u32) -> Vec<u16> {
    vec![code | a << 8, value as u16, (value >> 16) as u16]
}

fn x22(code: u16, a: u16, b: u16, word: u16) -> Vec<u16> {
    vec![code | a << 8 | b << 12, word]
}

fn x23(code: u16, a: u16, b: u16, c: u16) -> Vec<u16> {
    vec![code | a << 8, b | c << 8]
}

fn invoke(opcode: Opcode, method: u32, registers: &[u16]) -> Vec<u16> {
    let mut nibbles = [0u16; 5];
    nibbles[..registers.len()].copy_from_slice(registers);
    let [c, d, e, f, g] = nibbles;
    let first = op(opcode) | (registers.len() as u16) << 12 | g << 8;
    vec![first, method as u16, c | d << 4 | e << 8 | f << 12]
}

fn range(opcode: Opcode, index: u32, first: u16, count: u16) -> Vec<u16> {
    vec![op(opcode) | count << 8, index as u16, first]
}

fn konst(register: u16, value: i32) -> Vec<u16> {
    x31(op(Opcode::Const), register, value as u32)
}

fn wide(register: u16, value: u64) -> Vec<u16> {
    let mut words = vec![op(Opcode::ConstWide) | register << 8];
    words.extend((0..4).map(|part| (value >> (16 * part)) as u16));
    words
}

/// `int-to-long v0, vA` lalu `return-wide v0`.
fn return_int(register: u16) -> Vec<u16> {
    [
        x12(op(Opcode::IntToLong), 0, register),
        x11(op(Opcode::ReturnWide), 0),
    ]
    .concat()
}

fn return_wide(register: u16) -> Vec<u16> {
    x11(op(Opcode::ReturnWide), register)
}

struct Cases {
    methods: Vec<Method>,
    expected: Vec<(String, i64)>,
}

impl Cases {
    fn add(
        &mut self,
        name: &str,
        expected: i64,
        emit: impl Fn(&Ids) -> Vec<u16> + 'static,
    ) -> &mut Code {
        let name = format!("c{}_{name}", self.methods.len());
        let code = Code::new(24, 8, emit);
        self.methods
            .push(Method::new(&name, "()J", PUBLIC | STATIC, Some(code)));
        self.expected.push((name, expected));
        self.methods.last_mut().unwrap().code.as_mut().unwrap()
    }
}

fn int_result(op: u8, x: i32, y: i32) -> i32 {
    let (a, b) = (i64::from(x), i64::from(y));
    let value = match op {
        0 => a + b,
        1 => a - b,
        2 => a * b,
        3 => a / b,
        4 => a % b,
        5 => a & b,
        6 => a | b,
        7 => a ^ b,
        8 => a << (b & 31),
        9 => a >> (b & 31),
        _ => i64::from((x as u32) >> (b & 31)),
    };
    value as i32
}

fn long_result(op: u8, x: i64, y: i64) -> i64 {
    let (a, b) = (i128::from(x), i128::from(y));
    let value = match op {
        0 => a + b,
        1 => a - b,
        2 => a * b,
        3 => a / b,
        4 => a % b,
        5 => a & b,
        6 => a | b,
        7 => a ^ b,
        8 => a << (b & 63),
        9 => a >> (b & 63),
        _ => i128::from((x as u64) >> (b & 63)),
    };
    value as i64
}

fn arithmetic(cases: &mut Cases) {
    let byte = |opcode: Opcode, offset: u8| opcode as u16 + u16::from(offset);
    for index in 0..11u8 {
        for (x, y) in [(7, -3), (i32::MIN, -1), (-100, 33)] {
            let expected = int_result(index, x, y).into();
            let three = byte(Opcode::AddInt, index);
            cases.add("int", expected, move |_| {
                [konst(2, x), konst(3, y), x23(three, 4, 2, 3), return_int(4)].concat()
            });
            let two = byte(Opcode::AddInt2Addr, index);
            cases.add("int2", expected, move |_| {
                [konst(2, x), konst(3, y), x12(two, 2, 3), return_int(2)].concat()
            });
        }
    }
    for index in 0..11u8 {
        for (x, y) in [(1i64 << 40, -3i64), (i64::MIN, -1), (-100, 65)] {
            let expected = long_result(index, x, y);
            let shift = index >= 8;
            let second = move |register| {
                if shift {
                    konst(register, y as i32)
                } else {
                    wide(register, y as u64)
                }
            };
            let three = byte(Opcode::AddLong, index);
            cases.add("long", expected, move |_| {
                let x = wide(2, x as u64);
                [x, second(4), x23(three, 6, 2, 4), return_wide(6)].concat()
            });
            let two = byte(Opcode::AddLong2Addr, index);
            cases.add("long2", expected, move |_| {
                let x = wide(2, x as u64);
                [x, second(4), x12(two, 2, 4), return_wide(2)].concat()
            });
        }
    }
    let float: [fn(f32, f32) -> f32; 5] = [
        |a, b| a + b,
        |a, b| a - b,
        |a, b| a * b,
        |a, b| a / b,
        |a, b| a % b,
    ];
    let double: [fn(f64, f64) -> f64; 5] = [
        |a, b| a + b,
        |a, b| a - b,
        |a, b| a * b,
        |a, b| a / b,
        |a, b| a % b,
    ];
    for index in 0..5u8 {
        for (x, y) in [(7.5f32, -2.0f32), (1.0, 0.0)] {
            let expected = (float[usize::from(index)](x, y).to_bits() as i32).into();
            let (x, y) = (x.to_bits() as i32, y.to_bits() as i32);
            let three = byte(Opcode::AddFloat, index);
            cases.add("float", expected, move |_| {
                [konst(2, x), konst(3, y), x23(three, 4, 2, 3), return_int(4)].concat()
            });
            let two = byte(Opcode::AddFloat2Addr, index);
            cases.add("float2", expected, move |_| {
                [konst(2, x), konst(3, y), x12(two, 2, 3), return_int(2)].concat()
            });
        }
        for (x, y) in [(7.5f64, -2.0f64), (1.0, 0.0)] {
            let expected = double[usize::from(index)](x, y).to_bits() as i64;
            let (x, y) = (x.to_bits(), y.to_bits());
            let three = byte(Opcode::AddDouble, index);
            cases.add("double", expected, move |_| {
                [wide(2, x), wide(4, y), x23(three, 6, 2, 4), return_wide(6)].concat()
            });
            let two = byte(Opcode::AddDouble2Addr, index);
            cases.add("double2", expected, move |_| {
                [wide(2, x), wide(4, y), x12(two, 2, 4), return_wide(2)].concat()
            });
        }
    }
    // Urutan operasi literal: add, rsub, mul, div, rem, and, or, xor, shl, shr, ushr.
    for index in 0..11u8 {
        for (x, literal) in [(1000, -7), (i32::MIN, -1), (-9, 35)] {
            let expected = match index {
                1 => int_result(1, literal, x),
                _ => int_result(index, x, literal),
            };
            let short = byte(Opcode::AddIntLit8, index);
            cases.add("lit8", expected.into(), move |_| {
                let literal = u16::from(literal as i8 as u8);
                let binary = vec![short | 4 << 8, 2 | literal << 8];
                [konst(2, x), binary, return_int(4)].concat()
            });
            if index < 8 {
                let long = byte(Opcode::AddIntLit16, index);
                cases.add("lit16", expected.into(), move |_| {
                    let binary = x22(long, 4, 2, literal as u16);
                    [konst(2, x), binary, return_int(4)].concat()
                });
            }
        }
    }
}

fn conversions(cases: &mut Cases) {
    use Opcode::*;
    let int = |v: i32| u64::from(v as u32);
    let single = |v: f32| u64::from(v.to_bits());
    // (opcode, operand, sumber lebar, hasil, hasil lebar)
    let table = [
        (NegInt, int(i32::MIN), false, int(i32::MIN), false),
        (NotInt, int(5), false, int(-6), false),
        (NegLong, 5, true, -5i64 as u64, true),
        (NotLong, 5, true, -6i64 as u64, true),
        (NegFloat, single(1.5), false, single(-1.5), false),
        (NegDouble, 1.5f64.to_bits(), true, (-1.5f64).to_bits(), true),
        (IntToLong, int(-2), false, -2i64 as u64, true),
        (IntToFloat, int(-2), false, single(-2.0), false),
        (IntToDouble, int(-2), false, (-2.0f64).to_bits(), true),
        (LongToInt, 0x1_0000_0003, true, int(3), false),
        (LongToFloat, -2i64 as u64, true, single(-2.0), false),
        (LongToDouble, -2i64 as u64, true, (-2.0f64).to_bits(), true),
        (FloatToInt, single(f32::NAN), false, int(0), false),
        (FloatToLong, single(-1e30), false, i64::MIN as u64, true),
        (FloatToDouble, single(1.5), false, 1.5f64.to_bits(), true),
        (DoubleToInt, 1e30f64.to_bits(), true, int(i32::MAX), false),
        (DoubleToLong, (-2.9f64).to_bits(), true, -2i64 as u64, true),
        (DoubleToFloat, 1.5f64.to_bits(), true, single(1.5), false),
        (IntToByte, int(0x181), false, int(-127), false),
        (IntToChar, int(-1), false, int(0xffff), false),
        (IntToShort, int(0x1_8000), false, int(-0x8000), false),
    ];
    for (opcode, operand, from_wide, result, to_wide) in table {
        let expected = if to_wide {
            result as i64
        } else {
            i64::from(result as u32 as i32)
        };
        cases.add("unary", expected, move |_| {
            let load = if from_wide {
                wide(2, operand)
            } else {
                konst(2, operand as i32)
            };
            let end = if to_wide {
                return_wide(4)
            } else {
                return_int(4)
            };
            [load, x12(op(opcode), 4, 2), end].concat()
        });
    }
    let nan = single(f32::NAN) as i32;
    for (opcode, x, y, expected) in [
        (CmplFloat, nan, 0, -1),
        (CmpgFloat, nan, 0, 1),
        (CmplFloat, single(2.0) as i32, single(1.0) as i32, 1),
    ] {
        cases.add("cmpf", expected, move |_| {
            let compare = x23(op(opcode), 4, 2, 3);
            [konst(2, x), konst(3, y), compare, return_int(4)].concat()
        });
    }
    for (opcode, x, y, expected) in [
        (CmplDouble, f64::NAN.to_bits(), 0, -1),
        (CmpgDouble, f64::NAN.to_bits(), 0, 1),
        (CmpgDouble, 1.0f64.to_bits(), 1.0f64.to_bits(), 0),
        (CmpLong, -1i64 as u64, 1, -1),
    ] {
        cases.add("cmpw", expected, move |_| {
            let compare = x23(op(opcode), 6, 2, 4);
            [wide(2, x), wide(4, y), compare, return_int(6)].concat()
        });
    }
}

/// `test` diakhiri sebuah `if` dua unit; hasilnya 1 kalau lompatannya diambil.
fn branch(test: Vec<u16>) -> Vec<u16> {
    let not_taken = [konst(2, 0), return_int(2)].concat();
    let taken = [konst(2, 1), return_int(2)].concat();
    // Offset dihitung dari awal instruksi `if`.
    let offset = 2 + not_taken.len() as u16;
    let mut test = test;
    *test.last_mut().unwrap() = offset;
    [test, not_taken, taken].concat()
}

fn control(cases: &mut Cases) {
    use Opcode::*;
    for (opcode, results) in [
        (IfEq, [0, 1, 0]),
        (IfNe, [1, 0, 1]),
        (IfLt, [1, 0, 0]),
        (IfGe, [0, 1, 1]),
        (IfGt, [0, 0, 1]),
        (IfLe, [1, 1, 0]),
    ] {
        for (x, expected) in [-1, 0, 1].into_iter().zip(results) {
            cases.add("if", expected, move |_| {
                let test = [konst(2, x), konst(3, 0), x22(op(opcode), 2, 3, 0)];
                branch(test.concat())
            });
            let zero = op(opcode) + (op(IfEqz) - op(IfEq));
            cases.add("ifz", expected, move |_| {
                branch([konst(2, x), x21(zero, 2, 0)].concat())
            });
        }
    }
    cases.add("nop_goto", 7, |_| {
        [
            vec![op(Nop)],
            // goto +2 melompati satu instruksi rusak yang tidak pernah dicapai.
            vec![op(Goto) | 2 << 8],
            vec![op(Nop)],
            vec![op(Goto16), 3],
            vec![op(Nop)],
            vec![op(Goto32), 4, 0],
            vec![op(Nop)],
            konst(2, 7),
            return_int(2),
        ]
        .concat()
    });
    for (value, expected) in [(10, 1), (11, 2), (12, 0), (i32::MIN, 0)] {
        for (opcode, payload) in [
            // packed-switch: kunci 10 dan 11.
            (PackedSwitch, vec![0x0100, 2, 10, 0]),
            (SparseSwitch, vec![0x0200, 2, 10, 0, 11, 0]),
        ] {
            cases.add("switch", expected, move |_| {
                // const (3), switch (3), lalu tiga jalur masing-masing 5 unit.
                let arm = |result| [konst(2, result), return_int(2)].concat();
                let head = konst(3, value);
                let payload_at = head.len() + 3 + 3 * arm(0).len();
                let padding = payload_at % 2;
                let switch = x31(op(opcode), 3, (payload_at + padding - head.len()) as u32);
                let mut table = payload.clone();
                for target in [1u16, 2] {
                    table.extend([3 + target * arm(0).len() as u16, 0]);
                }
                let mut words = [head, switch, arm(0), arm(1), arm(2)].concat();
                words.extend(vec![op(Nop); padding]);
                words.extend(table);
                words
            });
        }
    }
}

fn constants_and_moves(cases: &mut Cases) {
    use Opcode::*;
    cases.add("const4", -8, |_| {
        [vec![op(Const4) | 2 << 8 | 0x8 << 12], return_int(2)].concat()
    });
    cases.add("const16", -300, |_| {
        [x21(op(Const16), 2, -300i16 as u16), return_int(2)].concat()
    });
    cases.add("high16", i64::from(0x7fff_0000), |_| {
        [x21(op(ConstHigh16), 2, 0x7fff), return_int(2)].concat()
    });
    cases.add("wide16", -2, |_| {
        [x21(op(ConstWide16), 2, -2i16 as u16), return_wide(2)].concat()
    });
    cases.add("wide32", -70_000, |_| {
        [x31(op(ConstWide32), 2, -70_000i32 as u32), return_wide(2)].concat()
    });
    cases.add("widehigh", 1 << 48, |_| {
        [x21(op(ConstWideHigh16), 2, 1), return_wide(2)].concat()
    });
    for (opcode, source, target) in [(Move, 2, 3), (MoveFrom16, 2, 20)] {
        cases.add("move", 9, move |_| {
            let first = match opcode {
                Move => x12(op(opcode), target, source),
                _ => x21(op(opcode), target, source),
            };
            let back = x21(op(MoveFrom16), 4, target);
            [konst(source, 9), first, back, return_int(4)].concat()
        });
    }
    cases.add("move16", 9, |_| {
        let moved = vec![op(Move16), 20, 2];
        let back = x21(op(MoveFrom16), 4, 20);
        [konst(2, 9), moved, back, return_int(4)].concat()
    });
    cases.add("movewide", 1 << 40, |_| {
        [
            wide(2, 1 << 40),
            x12(op(MoveWide), 4, 2),
            x21(op(MoveWideFrom16), 20, 4),
            vec![op(MoveWide16), 6, 20],
            return_wide(6),
        ]
        .concat()
    });
    // Referensi yang dipindahkan tetap referensi: panjang array masih terbaca.
    cases.add("moveobject", 3, |ids| {
        [
            konst(2, 3),
            x22(op(NewArray), 3, 2, ids.ty("[I") as u16),
            x12(op(MoveObject), 4, 3),
            x21(op(MoveObjectFrom16), 20, 4),
            vec![op(MoveObject16), 5, 20],
            x12(op(ArrayLength), 6, 5),
            return_int(6),
        ]
        .concat()
    });
    for (name, load) in [
        ("string", ConstString),
        ("jumbo", ConstStringJumbo),
        ("class", ConstClass),
    ] {
        // Dua kali memuat konstanta yang sama menghasilkan objek yang sama.
        cases.add(name, 1, move |ids| {
            let constant = |register| match load {
                ConstString => x21(op(load), register, ids.string("halo") as u16),
                ConstStringJumbo => x31(op(load), register, ids.string("halo")),
                _ => x21(op(load), register, ids.ty("[La/Ops;") as u16),
            };
            let test = [constant(2), constant(3), x22(op(IfEq), 2, 3, 0)];
            branch(test.concat())
        });
    }
}

/// Untuk tiap varian: descriptor, nilai yang disimpan, dan nilai yang terbaca.
const KINDS: [(&str, i64, i64); 7] = [
    ("I", -70_000, -70_000),
    ("J", -5_000_000_000, -5_000_000_000),
    (OBJECT, 0, 1),
    ("Z", 1, 1),
    ("B", 0x181, -127),
    ("C", -1, 0xffff),
    ("S", 0x1_8000, -0x8000),
];

/// Menyimpan `value` di v2, lewat `put` dan `get`, lalu mengembalikan yang terbaca.
/// Untuk referensi, nilainya objek baru dan hasilnya 1 kalau yang terbaca objek itu.
fn round_trip(ids: &Ids, kind: usize, put: Vec<u16>, get: Vec<u16>) -> Vec<u16> {
    let (_, value, _) = KINDS[kind];
    let load = match kind {
        1 => wide(2, value as u64),
        2 => x21(op(Opcode::NewInstance), 2, ids.ty(OBJECT) as u16),
        _ => konst(2, value as i32),
    };
    let end = match kind {
        1 => return_wide(4),
        2 => branch(x22(op(Opcode::IfEq), 2, 4, 0)),
        _ => return_int(4),
    };
    [load, put, get, end].concat()
}

fn memory(cases: &mut Cases) {
    use Opcode::*;
    for (kind, (ty, _, expected)) in KINDS.into_iter().enumerate() {
        let offset = kind as u16;
        cases.add("array", expected, move |ids| {
            let array = format!("[{ty}");
            let setup = [
                konst(6, 4),
                x22(op(NewArray), 7, 6, ids.ty(&array) as u16),
                konst(8, 2),
            ]
            .concat();
            let put = x23(op(Aput) + offset, 2, 7, 8);
            let get = x23(op(Aget) + offset, 4, 7, 8);
            [setup, round_trip(ids, kind, put, get)].concat()
        });
        let name = format!("f{kind}");
        cases.add("instance", expected, move |ids| {
            let field = ids.field("La/Box;", &name, ty) as u16;
            let object = x21(op(NewInstance), 7, ids.ty("La/Box;") as u16);
            let put = x22(op(Iput) + offset, 2, 7, field);
            let get = x22(op(Iget) + offset, 4, 7, field);
            [object, round_trip(ids, kind, put, get)].concat()
        });
        let name = format!("s{kind}");
        cases.add("static", expected, move |ids| {
            let field = ids.field("La/Box;", &name, ty) as u16;
            let put = x21(op(Sput) + offset, 2, field);
            let get = x21(op(Sget) + offset, 4, field);
            round_trip(ids, kind, put, get)
        });
    }
    cases.add("filled", 12, |ids| {
        let array = ids.ty("[I");
        [
            konst(2, 5),
            konst(3, 7),
            invoke(FilledNewArray, array, &[2, 3]),
            x11(op(MoveResultObject), 4),
            konst(5, 1),
            x23(op(Aget), 6, 4, 5),
            range(FilledNewArrayRange, array, 2, 2),
            x11(op(MoveResultObject), 7),
            konst(5, 0),
            x23(op(Aget), 8, 7, 5),
            x12(op(AddInt2Addr), 6, 8),
            return_int(6),
        ]
        .concat()
    });
    cases.add("fill", -2 + 300, |ids| {
        let head = [konst(2, 2), x22(op(NewArray), 3, 2, ids.ty("[S") as u16)].concat();
        let tail = [
            konst(4, 0),
            x23(op(AgetShort), 5, 3, 4),
            konst(4, 1),
            x23(op(AgetShort), 6, 3, 4),
            x12(op(AddInt2Addr), 5, 6),
            return_int(5),
        ]
        .concat();
        let at = head.len() + 3 + tail.len();
        let padding = at % 2;
        let fill = x31(op(FillArrayData), 3, (at + padding - head.len()) as u32);
        let data = vec![0x0300, 2, 2, 0, -2i16 as u16, 300];
        [head, fill, tail, vec![op(Nop); padding], data].concat()
    });
    for (value, expected) in [("La/Sub;", 1), (OBJECT, 0)] {
        cases.add("instanceof", expected, move |ids| {
            [
                x21(op(NewInstance), 2, ids.ty(value) as u16),
                x22(op(InstanceOf), 3, 2, ids.ty("La/Base;") as u16),
                return_int(3),
            ]
            .concat()
        });
    }
    cases.add("checkcast", 4, |ids| {
        [
            x21(op(NewInstance), 2, ids.ty("La/Sub;") as u16),
            x21(op(CheckCast), 2, ids.ty("La/Base;") as u16),
            konst(3, 4),
            return_int(3),
        ]
        .concat()
    });
    cases.add("monitor", 1, |ids| {
        [
            x21(op(NewInstance), 2, ids.ty(OBJECT) as u16),
            x11(op(MonitorEnter), 2),
            x11(op(MonitorEnter), 2),
            x11(op(MonitorExit), 2),
            x11(op(MonitorExit), 2),
            konst(3, 1),
            return_int(3),
        ]
        .concat()
    });
    // Rekursi yang melewati batas thin lock menjadi monitor penuh.
    cases.add("recursion", 1, |ids| {
        let setup = [
            x21(op(NewInstance), 2, ids.ty(OBJECT) as u16),
            konst(3, 0),
            konst(4, 20_000),
        ]
        .concat();
        let add = vec![op(AddIntLit8) | 3 << 8, 3 | 1 << 8];
        // Dua loop: masuk 20000 kali, lalu keluar 20000 kali.
        let enter = [x11(op(MonitorEnter), 2), add.clone()].concat();
        let exit = [x11(op(MonitorExit), 2), add].concat();
        let again = |body: &[u16]| x22(op(IfLt), 3, 4, (body.len() as u16).wrapping_neg());
        let (first, second) = (again(&enter), again(&exit));
        let reset = konst(3, 0);
        [
            setup,
            enter,
            first,
            reset,
            exit,
            second,
            konst(5, 1),
            return_int(5),
        ]
        .concat()
    });
}

fn calls(cases: &mut Cases) {
    use Opcode::*;
    // Base.get() = 1, Sub.get() = 2, Sub.parent() memakai invoke-super.
    let virtual_call = |opcode: Opcode, class: &'static str, name: &'static str| {
        move |ids: &Ids| {
            let method = ids.method(class, name, "()I");
            let object = x21(op(NewInstance), 2, ids.ty("La/Sub;") as u16);
            let call = match opcode {
                InvokeVirtualRange | InvokeInterfaceRange => range(opcode, method, 2, 1),
                _ => invoke(opcode, method, &[2]),
            };
            let result = x11(op(MoveResult), 3);
            [object, call, result, return_int(3)].concat()
        }
    };
    cases.add("virtual", 2, virtual_call(InvokeVirtual, "La/Base;", "get"));
    cases.add(
        "virtualr",
        2,
        virtual_call(InvokeVirtualRange, "La/Base;", "get"),
    );
    cases.add(
        "interface",
        2,
        virtual_call(InvokeInterface, "La/Get;", "get"),
    );
    cases.add(
        "interfacer",
        2,
        virtual_call(InvokeInterfaceRange, "La/Get;", "get"),
    );
    cases.add(
        "direct",
        5,
        virtual_call(InvokeVirtual, "La/Sub;", "direct"),
    );
    cases.add(
        "directr",
        5,
        virtual_call(InvokeVirtual, "La/Sub;", "directRange"),
    );
    cases.add("super", 1, virtual_call(InvokeVirtual, "La/Sub;", "parent"));
    cases.add(
        "superr",
        1,
        virtual_call(InvokeVirtual, "La/Sub;", "parentRange"),
    );
    for opcode in [InvokeStatic, InvokeStaticRange] {
        cases.add("static", 1 << 41, move |ids| {
            let method = ids.method(OPS, "twice", "(J)J");
            let call = match opcode {
                InvokeStatic => invoke(opcode, method, &[2, 3]),
                _ => range(opcode, method, 2, 2),
            };
            let result = x11(op(MoveResultWide), 4);
            [wide(2, 1 << 40), call, result, return_wide(4)].concat()
        });
    }
    cases.add("object", 6, |ids| {
        let method = ids.method(OPS, "array", "()[I");
        [
            invoke(InvokeStatic, method, &[]),
            x11(op(MoveResultObject), 2),
            x12(op(ArrayLength), 3, 2),
            return_int(3),
        ]
        .concat()
    });

    let thrower = |ids: &Ids| {
        let class = ids.ty(RUNTIME) as u16;
        let init = ids.method(RUNTIME, "<init>", "()V");
        [
            x21(op(NewInstance), 2, class),
            invoke(InvokeDirect, init, &[2]),
            x11(op(Throw), 2),
        ]
        .concat()
    };
    for (catch, expected) in [(Some(RUNTIME), 1), (None, 2)] {
        let code = cases.add("catch", expected, move |ids| {
            if let Some(class) = catch {
                ids.ty(class);
            }
            let handler = |result| [x11(op(MoveException), 3), konst(4, result), return_int(4)];
            // Rentang try: 0..6. Handler bertipe di 6, catch-all di 12.
            [thrower(ids), handler(1).concat(), handler(2).concat()].concat()
        });
        let typed = catch.map(|class| (class.to_owned(), 6));
        let try_item: Try = (0, 6, typed.into_iter().collect(), Some(12));
        code.tries = vec![try_item];
    }
}

fn helper_method(name: &str, descriptor: &str, flags: u32, code: Code) -> Method {
    Method::new(name, descriptor, flags, Some(code))
}

/// Method `()I` yang mengembalikan `value`.
fn getter(name: &str, flags: u32, value: u16) -> Method {
    let code = Code::new(2, 0, move |_| {
        [
            x21(op(Opcode::Const16), 0, value),
            x11(op(Opcode::Return), 0),
        ]
        .concat()
    });
    helper_method(name, "()I", flags, code)
}

fn helpers() -> Vec<Class> {
    let mut boxed = Class::new("La/Box;");
    for (kind, (ty, ..)) in KINDS.into_iter().enumerate() {
        boxed.fields.push(field(&format!("f{kind}"), ty, PUBLIC));
        let name = format!("s{kind}");
        boxed.fields.push(field(&name, ty, PUBLIC | STATIC));
    }
    let mut get = interface("La/Get;", &[]);
    get.methods = vec![Method::new("get", "()I", PUBLIC | 0x400, None)];
    let mut base = Class::new("La/Base;");
    base.methods = vec![getter("get", PUBLIC, 1)];
    let mut sub = implements(class("La/Sub;", "La/Base;"), &["La/Get;"]);
    let up = |name: &str, ranged: bool| {
        let code = Code::new(2, 1, move |ids| {
            let method = ids.method("La/Base;", "get", "()I");
            let call = if ranged {
                range(Opcode::InvokeSuperRange, method, 1, 1)
            } else {
                invoke(Opcode::InvokeSuper, method, &[1])
            };
            let result = x11(op(Opcode::MoveResult), 0);
            [call, result, x11(op(Opcode::Return), 0)].concat()
        });
        helper_method(name, "()I", PUBLIC, code)
    };
    // `invoke-direct` ke method private hanya boleh dari kelasnya sendiri.
    let direct = |name: &str, ranged: bool| {
        let code = Code::new(2, 1, move |ids| {
            let method = ids.method("La/Sub;", "secret", "()I");
            let call = if ranged {
                range(Opcode::InvokeDirectRange, method, 1, 1)
            } else {
                invoke(Opcode::InvokeDirect, method, &[1])
            };
            let result = x11(op(Opcode::MoveResult), 0);
            [call, result, x11(op(Opcode::Return), 0)].concat()
        });
        helper_method(name, "()I", PUBLIC, code)
    };
    sub.methods = vec![
        getter("secret", PRIVATE, 5),
        direct("direct", false),
        direct("directRange", true),
        getter("get", PUBLIC, 2),
        up("parent", false),
        up("parentRange", true),
    ];
    vec![boxed, get, base, sub]
}

fn ops_class(mut methods: Vec<Method>) -> Class {
    let twice = Code::new(4, 0, |_| {
        [
            x23(op(Opcode::AddLong), 0, 2, 2),
            x11(op(Opcode::ReturnWide), 0),
        ]
        .concat()
    });
    let array = Code::new(2, 0, |ids| {
        [
            konst(0, 6),
            x22(op(Opcode::NewArray), 1, 0, ids.ty("[I") as u16),
            x11(op(Opcode::ReturnObject), 1),
        ]
        .concat()
    });
    let nothing = Code::new(0, 0, |_| vec![op(Opcode::ReturnVoid)]);
    methods.extend([
        helper_method("twice", "(J)J", PUBLIC | STATIC, twice),
        helper_method("array", "()[I", PUBLIC | STATIC, array),
        helper_method("nothing", "()V", PUBLIC | STATIC, nothing),
    ]);
    let mut class = Class::new(OPS);
    class.methods = methods;
    class
}

fn build_dex(classes: Vec<Class>) -> Vec<u8> {
    let mut dex = Dex::new(39);
    dex.classes = classes;
    build(&dex)
}

fn used_opcodes(data: &[u8]) -> BTreeSet<u8> {
    let container = DexContainer::parse(data).unwrap();
    let mut used = BTreeSet::new();
    for dex in container.dex_files() {
        for class in dex.class_defs() {
            let data = dex.class_data(&class.unwrap()).unwrap();
            let methods = data.direct_methods.iter().chain(&data.virtual_methods);
            for offset in methods.filter_map(|method| method.code_off) {
                let code = dex.code(offset).unwrap();
                for (_, item) in code.instructions.items() {
                    if let Item::Instruction(instruction) = item.unwrap() {
                        used.insert(instruction.opcode as u8);
                    }
                }
            }
        }
    }
    used
}

#[test]
fn every_opcode_runs() {
    let mut cases = Cases {
        methods: Vec::new(),
        expected: Vec::new(),
    };
    arithmetic(&mut cases);
    conversions(&mut cases);
    control(&mut cases);
    constants_and_moves(&mut cases);
    memory(&mut cases);
    calls(&mut cases);
    let mut classes = helpers();
    classes.push(ops_class(cases.methods));
    let data = build_dex(classes);

    // `invoke-polymorphic` dites di `varhandle.rs`; sisanya ditunda (ADR 0007).
    let later = [
        Opcode::InvokePolymorphic,
        Opcode::InvokePolymorphicRange,
        Opcode::InvokeCustom,
        Opcode::InvokeCustomRange,
        Opcode::ConstMethodHandle,
        Opcode::ConstMethodType,
    ];
    let used = used_opcodes(&data);
    let missing: Vec<_> = Opcode::ALL
        .iter()
        .filter(|opcode| !later.contains(opcode) && !used.contains(&(**opcode as u8)))
        .collect();
    assert!(missing.is_empty(), "belum dites: {missing:?}");

    for stress in [false, true] {
        let (linker, app) = linker(&data);
        let config = HeapConfig {
            limit: 16 << 20,
            stress,
        };
        let mut vm = Vm::new(linker, config).unwrap();
        let class = load(vm.linker_mut(), app, OPS);
        assert_eq!(vm.run(class, "nothing", "()V", &[]), Ok(None));
        let wrong: Vec<_> = cases
            .expected
            .iter()
            .filter_map(|(name, expected)| {
                let actual = vm.run(class, name, "()J", &[]);
                (actual != Ok(Some(Value::Long(*expected))))
                    .then(|| format!("{name}: {actual:?}, seharusnya {expected}"))
            })
            .collect();
        assert!(wrong.is_empty(), "stress={stress}\n{}", wrong.join("\n"));
    }
}

/// Lolos pemeriksaan struktur, tetapi melanggar tipe: harus gagal sebagai exception Java
/// sebelum menyentuh memori.
#[test]
fn type_confusion_is_rejected() {
    use Opcode::*;
    let mut cases = Cases {
        methods: Vec::new(),
        expected: Vec::new(),
    };
    let new = |ids: &Ids, register, ty: &str| x21(op(NewInstance), register, ids.ty(ty) as u16);
    let array = |ids: &Ids, register, ty: &str| {
        [
            konst(0, 2),
            x22(op(NewArray), register, 0, ids.ty(ty) as u16),
        ]
        .concat()
    };
    // Angka ditulis ke field referensi akan memalsukan pointer.
    cases.add("VerifyError", 0, move |ids| {
        let field = ids.field("La/Box;", "f2", OBJECT) as u16;
        let put = x22(op(Iput), 2, 3, field);
        [new(ids, 3, "La/Box;"), konst(2, 64), put, return_int(2)].concat()
    });
    cases.add("VerifyError", 0, move |ids| {
        let put = x23(op(Aput), 2, 3, 0);
        let target = array(ids, 3, "[Ljava/lang/Object;");
        [konst(2, 64), target, put, return_int(2)].concat()
    });
    cases.add("VerifyError", 0, move |ids| {
        let target = array(ids, 3, "[Ljava/lang/Object;");
        let data = vec![0x0300, 4, 2, 0, 64, 0, 64, 0];
        let tail = [konst(2, 0), return_int(2)].concat();
        let at = target.len() + 3 + tail.len();
        let padding = at % 2;
        let fill = x31(op(FillArrayData), 3, (at + padding - target.len()) as u32);
        [target, fill, tail, vec![op(Nop); padding], data].concat()
    });
    // Field milik kelas lain.
    cases.add("VerifyError", 0, move |ids| {
        let field = ids.field("La/Box;", "f0", "I") as u16;
        let get = x22(op(Iget), 2, 3, field);
        [new(ids, 3, OBJECT), get, return_int(2)].concat()
    });
    cases.add("VerifyError", 0, move |ids| {
        let method = ids.method("La/Base;", "get", "()I");
        let call = invoke(InvokeVirtual, method, &[3]);
        [new(ids, 3, OBJECT), call, konst(2, 0), return_int(2)].concat()
    });
    cases.add("VerifyError", 0, move |ids| {
        let method = ids.method(OPS, "twice", "(J)J");
        [
            invoke(InvokeStatic, method, &[2]),
            konst(2, 0),
            return_int(2),
        ]
        .concat()
    });
    cases.add("VerifyError", 0, move |ids| {
        [new(ids, 3, OBJECT), x11(op(Throw), 3)].concat()
    });
    // Angka yang dipakai sebagai objek terbaca `null`.
    cases.add("NullPointerException", 0, |_| {
        [konst(3, 64), x12(op(ArrayLength), 2, 3), return_int(2)].concat()
    });
    cases.add("IllegalMonitorStateException", 0, move |ids| {
        let exit = x11(op(MonitorExit), 3);
        [new(ids, 3, OBJECT), exit, return_int(2)].concat()
    });
    let mut classes = helpers();
    classes.push(ops_class(cases.methods));
    let data = build_dex(classes);
    let (linker, app) = linker(&data);
    let mut vm = Vm::new(linker, HeapConfig::default()).unwrap();
    let class = load(vm.linker_mut(), app, OPS);
    for (name, _) in &cases.expected {
        let kind = name.split_once('_').unwrap().1;
        match vm.run(class, name, "()J", &[]) {
            Err(RunError::Uncaught(trace)) => assert!(trace.contains(kind), "{name}: {trace}"),
            other => panic!("{name}: {other:?}"),
        }
    }
}

/// `<clinit>` berantai memakai stack host, jadi kedalamannya dibatasi.
#[test]
fn deep_class_initialization_overflows_safely() {
    let name = |index: u16| format!("La/C{index:04};");
    let classes: Vec<_> = (0..1000u16)
        .map(|index| {
            let mut class = Class::new(&name(index));
            class.fields = vec![field("x", "I", PUBLIC | STATIC)];
            let next = name((index + 1).min(999));
            let code = Code::new(1, 0, move |ids| {
                let field = ids.field(&next, "x", "I") as u16;
                [
                    x21(op(Opcode::Sget), 0, field),
                    vec![op(Opcode::ReturnVoid)],
                ]
                .concat()
            });
            class.methods = vec![helper_method("<clinit>", "()V", STATIC | 0x1_0000, code)];
            if index == 0 {
                let code = Code::new(2, 0, |_| [konst(0, 0), return_int(0)].concat());
                let main = helper_method("main", "()J", PUBLIC | STATIC, code);
                class.methods.push(main);
            }
            class
        })
        .collect();
    let data = build_dex(classes);
    let (linker, app) = linker(&data);
    let mut vm = Vm::new(linker, HeapConfig::default()).unwrap();
    let class = load(vm.linker_mut(), app, &name(0));
    match vm.run(class, "main", "()J", &[]) {
        Err(RunError::Uncaught(trace)) => assert!(trace.contains("StackOverflowError"), "{trace}"),
        other => panic!("{other:?}"),
    }
}
