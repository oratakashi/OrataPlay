//! Aritmetika, konversi, dan perbandingan. Semua nilai dibawa sebagai bit 64.
//!
//! `as` dari float ke integer di Rust sudah sama dengan Java: NaN menjadi 0 dan nilai di
//! luar rentang dijepit.

fn int(op: u8, x: i32, y: i32) -> Option<i32> {
    Some(match op {
        0 => x.wrapping_add(y),
        1 => x.wrapping_sub(y),
        2 => x.wrapping_mul(y),
        3 | 4 if y == 0 => return None,
        3 => x.wrapping_div(y),
        4 => x.wrapping_rem(y),
        5 => x & y,
        6 => x | y,
        7 => x ^ y,
        // Rust memakai 5 bit terbawah, sama dengan Java.
        8 => x.wrapping_shl(y as u32),
        9 => x.wrapping_shr(y as u32),
        _ => (x as u32).wrapping_shr(y as u32) as i32,
    })
}

fn long(op: u8, x: i64, y: i64) -> Option<i64> {
    Some(match op {
        0 => x.wrapping_add(y),
        1 => x.wrapping_sub(y),
        2 => x.wrapping_mul(y),
        3 | 4 if y == 0 => return None,
        3 => x.wrapping_div(y),
        4 => x.wrapping_rem(y),
        5 => x & y,
        6 => x | y,
        7 => x ^ y,
        8 => x.wrapping_shl(y as u32),
        9 => x.wrapping_shr(y as u32),
        _ => (x as u64).wrapping_shr(y as u32) as i64,
    })
}

fn float(op: u8, x: f32, y: f32) -> f32 {
    match op {
        0 => x + y,
        1 => x - y,
        2 => x * y,
        3 => x / y,
        _ => x % y,
    }
}

fn double(op: u8, x: f64, y: f64) -> f64 {
    match op {
        0 => x + y,
        1 => x - y,
        2 => x * y,
        3 => x / y,
        _ => x % y,
    }
}

/// `op` adalah urutan di tabel opcode mulai `add-int`: 11 int, 11 long, 5 float, 5 double.
/// `None` berarti pembagian integer dengan nol.
pub(super) fn binary(op: u8, x: u64, y: u64) -> Option<u64> {
    let f = |bits: u64| f32::from_bits(bits as u32);
    Some(match op {
        0..=10 => int(op, x as i32, y as i32)? as u32 as u64,
        11..=21 => long(op - 11, x as i64, y as i64)? as u64,
        22..=26 => float(op - 22, f(x), f(y)).to_bits().into(),
        _ => double(op - 27, f64::from_bits(x), f64::from_bits(y)).to_bits(),
    })
}

/// `opcode` dari `neg-int` (0x7b) sampai `int-to-short` (0x8f).
pub(super) fn unary(opcode: u8, x: u64) -> u64 {
    let i = x as i32;
    let l = x as i64;
    let f = f32::from_bits(x as u32);
    let d = f64::from_bits(x);
    let word = |value: i32| u64::from(value as u32);
    let single = |value: f32| u64::from(value.to_bits());
    match opcode {
        0x7b => word(i.wrapping_neg()),
        0x7c => word(!i),
        0x7d => l.wrapping_neg() as u64,
        0x7e => !l as u64,
        0x7f => single(-f),
        0x80 => (-d).to_bits(),
        0x81 => i64::from(i) as u64,
        0x82 => single(i as f32),
        0x83 => f64::from(i).to_bits(),
        0x84 => word(l as i32),
        0x85 => single(l as f32),
        0x86 => (l as f64).to_bits(),
        0x87 => word(f as i32),
        0x88 => f as i64 as u64,
        0x89 => f64::from(f).to_bits(),
        0x8a => word(d as i32),
        0x8b => d as i64 as u64,
        0x8c => single(d as f32),
        0x8d => word((i as i8).into()),
        0x8e => word((i as u16).into()),
        _ => word((i as i16).into()),
    }
}

/// `cmpl-float` (0x2d) sampai `cmp-long` (0x31).
pub(super) fn compare(opcode: u8, x: u64, y: u64) -> i32 {
    let order = match opcode {
        0x2d | 0x2e => f32::from_bits(x as u32).partial_cmp(&f32::from_bits(y as u32)),
        0x2f | 0x30 => f64::from_bits(x).partial_cmp(&f64::from_bits(y)),
        _ => Some((x as i64).cmp(&(y as i64))),
    };
    match order {
        Some(order) => order as i32,
        // NaN: `cmpg` menghasilkan 1, `cmpl` -1.
        None if matches!(opcode, 0x2e | 0x30) => 1,
        None => -1,
    }
}
