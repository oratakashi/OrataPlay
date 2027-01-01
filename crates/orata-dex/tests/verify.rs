//! Pemeriksaan method sebelum dijalankan, lapis 2 di ADR 0005.

use orata_dex::{DexContainer, DexError};
use orata_dex_testkit::*;

fn verify_with(registers: u16, tries: Vec<Try>, units: Vec<u16>) -> Result<(), DexError> {
    let mut code = Code::new(registers, 0, move |ids| {
        // Tabel tipe yang dipakai tes: urutannya tetap karena nama lain tidak berubah.
        ids.ty("I");
        ids.ty("[I");
        ids.ty("[J");
        ids.method("La;", "run", "()V");
        units.clone()
    });
    code.tries = tries;
    let mut class = Class::new("La;");
    class.methods = vec![Method::new("run", "()V", PUBLIC | STATIC, Some(code))];
    let mut dex = Dex::new(39);
    dex.classes = vec![class];
    let data = build(&dex);
    let container = DexContainer::parse(&data).unwrap();
    let dex = &container.dex_files()[0];
    let class = dex.class_data(&dex.class_def(0).unwrap()).unwrap();
    let code = dex.code(class.direct_methods[0].code_off.unwrap()).unwrap();
    dex.verify_code(&code)
}

fn verify(registers: u16, units: &[u16]) -> Result<(), DexError> {
    verify_with(registers, Vec::new(), units.to_vec())
}

#[track_caller]
fn rejected(result: Result<(), DexError>, at: u32, expected: &str) {
    match result {
        Err(DexError::BadInstruction { pc, reason }) => {
            assert_eq!((pc, reason), (at, expected));
        }
        other => panic!("seharusnya ditolak karena {expected}: {other:?}"),
    }
}

const RETURN: u16 = 0x000e;
// Urutan tabel tipe di atas: I, La;, Ljava/lang/Object;, V, [I, [J.
const TYPE_INT: u16 = 0;
const TYPE_A: u16 = 1;
const TYPE_INT_ARRAY: u16 = 4;
const TYPE_LONG_ARRAY: u16 = 5;

#[test]
fn registers_stay_inside_the_frame() {
    let outside = "register di luar frame";
    assert_eq!(verify(2, &[0x1012, RETURN]), Ok(())); // const/4 v0
    assert_eq!(verify(2, &[0x0112, RETURN]), Ok(())); // const/4 v1
    rejected(verify(2, &[0x0212, RETURN]), 0, outside);
    // const-wide/16 memakai pasangan register.
    assert_eq!(verify(2, &[0x0016, 1, RETURN]), Ok(()));
    rejected(verify(2, &[0x0116, 1, RETURN]), 0, outside);
    // add-long v0, v0, v1: hanya operand terakhir yang melewati batas.
    rejected(verify(2, &[0x009b, 0x0100, RETURN]), 0, outside);
    // shl-long v0, v0, v1: jumlah geseran adalah int biasa.
    assert_eq!(verify(2, &[0x00a3, 0x0100, RETURN]), Ok(()));
    // move/16 v0, v65535.
    rejected(verify(2, &[0x0003, 0, 0xffff, RETURN]), 0, outside);
    // invoke-static {v2} dan invoke-static/range {v1, v2}.
    rejected(verify(2, &[0x1071, 0, 0x0002, RETURN]), 0, outside);
    rejected(verify(2, &[0x0277, 0, 1, RETURN]), 0, outside);
    assert_eq!(verify(2, &[0x0277, 0, 0, RETURN]), Ok(()));
    rejected(verify(2, &[0xff77, 0, 0xffff, RETURN]), 0, outside);
}

#[test]
fn unknown_and_truncated_instructions_are_rejected() {
    rejected(verify(1, &[0x003e, RETURN]), 0, "opcode tidak dikenal");
    // Kode yang tidak bisa dicapai tetap harus bisa dibaca.
    rejected(verify(1, &[RETURN, 0x0073]), 1, "opcode tidak dikenal");
    rejected(verify(1, &[0x0018, 0, 0]), 0, "terpotong oleh akhir kode");
    let truncated = "payload terpotong oleh akhir kode";
    rejected(verify(1, &[RETURN, 0, 0x0100, 2, 0, 0, 1, 0]), 2, truncated);
    rejected(verify(1, &[RETURN, 0, 0x0200, 0xffff]), 2, truncated);
    rejected(
        verify(1, &[RETURN, 0, 0x0300, 8, 0xffff, 0xffff]),
        2,
        truncated,
    );
    rejected(
        verify(6, &[0x6071, 0, 0, RETURN]),
        0,
        "jumlah argumen lebih dari 5",
    );
}

#[test]
fn indexes_must_exist() {
    for (units, kind) in [
        (vec![0x001a, 999, RETURN], "string"),
        (vec![0x001b, 0, 1, RETURN], "string"),
        (vec![0x001c, 999, RETURN], "type"),
        (vec![0x0060, 999, RETURN], "field"),
        (vec![0x0071, 999, 0, RETURN], "method"),
        (vec![0x00fc, 0, 0, RETURN], "call_site"),
        (vec![0x00fe, 0, RETURN], "method_handle"),
        (vec![0x00ff, 999, RETURN], "proto"),
        (vec![0x10fa, 0, 0, 999, RETURN], "proto"),
    ] {
        match verify(1, &units) {
            Err(DexError::IndexOutOfRange { kind: actual, .. }) => assert_eq!(actual, kind),
            other => panic!("{kind}: {other:?}"),
        }
    }
}

#[test]
fn created_types_must_fit_the_instruction() {
    assert_eq!(verify(1, &[0x0022, TYPE_A, RETURN]), Ok(()));
    for ty in [TYPE_INT, TYPE_INT_ARRAY] {
        let reason = "new-instance untuk tipe yang bukan kelas";
        rejected(verify(1, &[0x0022, ty, RETURN]), 0, reason);
    }
    assert_eq!(verify(1, &[0x0023, TYPE_LONG_ARRAY, RETURN]), Ok(()));
    rejected(
        verify(1, &[0x0023, TYPE_A, RETURN]),
        0,
        "tipe array bukan array",
    );
    assert_eq!(verify(1, &[0x1024, TYPE_INT_ARRAY, 0, RETURN]), Ok(()));
    rejected(
        verify(2, &[0x2024, TYPE_LONG_ARRAY, 0x10, RETURN]),
        0,
        "filled-new-array dengan elemen 64 bit",
    );
}

#[test]
fn branches_land_on_instructions() {
    // goto melewati satu instruksi dua unit.
    assert_eq!(verify(1, &[0x0328, 0x0013, 1, RETURN]), Ok(()));
    let middle = "lompatan bukan ke awal instruksi";
    rejected(verify(1, &[0x0228, 0x0013, 1, RETURN]), 0, middle);
    rejected(verify(1, &[0xff28, RETURN]), 0, "lompatan ke luar kode");
    rejected(verify(1, &[0x7f28, RETURN]), 0, middle);
    rejected(
        verify(1, &[0x0028, RETURN]),
        0,
        "lompatan ke dirinya sendiri",
    );
    // goto/32 boleh menuju dirinya sendiri.
    assert_eq!(verify(1, &[0x002a, 0, 0]), Ok(()));
    // Lompatan dari kode mati juga diperiksa.
    rejected(verify(1, &[RETURN, 0x7f28]), 1, middle);
    // if-eqz ke move-result setelah invoke.
    rejected(
        verify(1, &[0x0038, 5, 0x0071, 0, 0, 0x000a, RETURN]),
        0,
        "lompatan ke move-result atau move-exception",
    );
}

#[test]
fn execution_never_leaves_the_code() {
    let end = "eksekusi melewati akhir kode";
    rejected(verify(1, &[0]), 0, end);
    rejected(
        verify(1, &[0x0038, 2]),
        0,
        "lompatan bukan ke awal instruksi",
    );
    rejected(verify(1, &[0x0228, RETURN, 0x0038, 0xffff]), 2, end);
    // Kode mati boleh berakhir tanpa return, sama seperti di ART.
    assert_eq!(verify(1, &[RETURN, 0]), Ok(()));
    // Payload tidak boleh dijalankan, baik lewat urutan maupun lompatan.
    let data = [0x0300, 1, 0, 0];
    let payload = "eksekusi masuk ke payload";
    rejected(verify(1, &[&[0, 0], &data[..]].concat()), 2, payload);
    rejected(
        verify(1, &[&[0x0228, RETURN], &data[..]].concat()),
        2,
        payload,
    );
    assert_eq!(verify(1, &[&[RETURN, 0], &data[..]].concat()), Ok(()));
}

/// `packed-switch v0` di alamat 0, `return-void` di 3, payload di 4.
fn packed(payload: &[u16]) -> Vec<u16> {
    [&[0x002b, 4, 0, RETURN], payload].concat()
}

#[test]
fn switch_tables_are_checked() {
    assert_eq!(verify(1, &packed(&[0x0100, 1, 0, 0, 3, 0])), Ok(()));
    assert_eq!(verify(1, &packed(&[0x0100, 0, 0, 0])), Ok(()));
    rejected(
        verify(1, &packed(&[0x0100, 1, 0, 0, 2, 0])),
        0,
        "lompatan bukan ke awal instruksi",
    );
    let mismatch = "jenis payload tidak cocok";
    rejected(verify(1, &packed(&[0x0200, 0])), 0, mismatch);
    rejected(verify(1, &packed(&[0x0300, 4, 0, 0])), 0, mismatch);
    // Kunci pertama i32::MAX dengan dua target.
    rejected(
        verify(1, &packed(&[0x0100, 2, 0xffff, 0x7fff, 3, 0, 3, 0])),
        0,
        "kunci packed-switch melewati batas int",
    );
    let sparse = |first, second| {
        let keys = [0x002c, 4, 0, RETURN, 0x0200, 2, first, 0, second, 0];
        verify(1, &[&keys[..], &[3, 0, 3, 0]].concat())
    };
    assert_eq!(sparse(1, 2), Ok(()));
    rejected(sparse(2, 2), 0, "kunci sparse-switch tidak terurut");
    // Payload di alamat ganjil.
    rejected(
        verify(1, &[0x002b, 5, 0, RETURN, RETURN, 0x0100, 0, 0, 0]),
        0,
        "payload tidak selaras 4 byte",
    );
    rejected(
        verify(1, &[0x002b, 3, 0, RETURN]),
        0,
        "offset payload tidak menunjuk payload",
    );
    // Dua switch memakai tabel yang sama.
    let shared = [0x002b, 8, 0, 0x002b, 5, 0, RETURN, 0, 0x0100, 0, 0, 0];
    rejected(verify(1, &shared), 3, "tabel switch dipakai dua kali");
}

#[test]
fn array_data_width_is_checked() {
    let fill = |width| verify(1, &[0x0026, 4, 0, RETURN, 0x0300, width, 0, 0]);
    for width in [1, 2, 4, 8] {
        assert_eq!(fill(width), Ok(()));
    }
    for width in [0, 3, 16] {
        rejected(fill(width), 0, "lebar elemen array tidak valid");
    }
}

#[test]
fn results_follow_the_call_that_made_them() {
    assert_eq!(verify(1, &[0x0071, 0, 0, 0x000a, RETURN]), Ok(()));
    let orphan = "move-result tanpa hasil sebelumnya";
    rejected(verify(1, &[0, 0x000a, RETURN]), 1, orphan);
    rejected(verify(1, &[0x0071, 0, 0, 0, 0x000a, RETURN]), 4, orphan);
    let start = "method dimulai dengan move-result atau move-exception";
    rejected(verify(1, &[0x000a, RETURN]), 0, start);
    rejected(verify(1, &[0x000d, RETURN]), 0, start);
    rejected(
        verify(1, &[0x0070, 0, 0, RETURN]),
        0,
        "invoke tanpa objek penerima",
    );
}

#[test]
fn handlers_are_checked() {
    // invoke-static di 0, return di 3, move-exception di 4, return di 5.
    let units = vec![0x0071, 0, 0, RETURN, 0x000d, RETURN];
    let with = |start, end, handler, units: &[u16]| {
        verify_with(1, vec![(start, end, vec![], Some(handler))], units.to_vec())
    };
    assert_eq!(with(0, 3, 4, &units), Ok(()));
    let cut = "rentang try memotong instruksi";
    rejected(with(1, 3, 4, &units), 1, cut);
    rejected(with(0, 2, 4, &units), 0, cut);
    let place = "handler dimulai di tempat yang salah";
    rejected(with(0, 3, 1, &units), 1, place);
    let result = [0x0071, 0, 0, 0x000a, RETURN];
    rejected(with(0, 3, 3, &result), 3, place);
    // move-exception hanya boleh dicapai sebagai awal handler.
    rejected(
        verify(1, &[0, 0x000d, RETURN]),
        1,
        "move-exception di luar awal handler",
    );
    // Handler yang bisa dicapai ikut ditelusuri, yang tidak bisa dibiarkan.
    let open = [0x0071, 0, 0, RETURN, 0x000d];
    rejected(with(0, 3, 4, &open), 4, "eksekusi melewati akhir kode");
    assert_eq!(with(3, 4, 4, &open), Ok(()));
}

/// Setiap `switch` di sini memakai tabel besar yang sama. Tanpa batas, biayanya kuadratik.
#[test]
fn shared_tables_do_not_slow_verification() {
    let switches = 20_000_u32;
    let table = switches * 3 + 2;
    let mut units = Vec::new();
    for index in 0..switches {
        let offset = table - index * 3;
        units.extend([0x002b, offset as u16, (offset >> 16) as u16]);
    }
    units.extend([RETURN, 0, 0x0100, 0xffff, 0, 0]);
    units.extend(std::iter::repeat_n(0, 0xffff * 2));
    let start = std::time::Instant::now();
    assert!(verify(1, &units).is_err());
    assert!(start.elapsed().as_secs() < 5);
}
