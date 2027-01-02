//! AC 1 Fase 0: program Java dan Kotlin memberi stdout dan exit code yang sama dengan JVM.
//! Jawaban di `fixtures/programs` berasal dari JVM; lihat `make.ps1` di sana.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use orata_dex::{DexContainer, FieldIdx, MethodIdx};
use orata_vm::{InvokeKind, Linker};

const BOOTSTRAP: &[u8] = include_bytes!("../../../java/bootstrap/bootstrap.dex");
const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/programs");
/// Core library mini, dipakai karena image `core-oj` tidak ada di repo dan CI.
const MINI: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../java/bootstrap/bootstrap.dex"
);

fn read(name: &str) -> Vec<u8> {
    let path = format!("{FIXTURES}/{name}");
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// `(dex, kelas, exit code)` per baris.
fn programs() -> Vec<(String, String, i32)> {
    let list = String::from_utf8(read("programs.txt")).unwrap();
    list.lines()
        .map(|line| {
            let mut parts = line.split(' ');
            let mut part = || parts.next().expect("tiga kolom").to_owned();
            (part(), part(), part().parse().expect("exit code"))
        })
        .collect()
}

/// `Err` berisi alasan program ini tidak cocok.
fn run(dex: &str, class: &str, status: i32, options: &[&str]) -> Result<(), String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orata-vm"))
        .arg("run")
        .args(options)
        .args([format!("{FIXTURES}/{dex}"), class.to_owned()])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("orata-vm bisa dijalankan");
    let drain = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            bytes
        })
    };
    let stdout = drain(Box::new(child.stdout.take().unwrap()));
    let stderr = drain(Box::new(child.stderr.take().unwrap()));
    let deadline = Instant::now() + Duration::from_secs(120);
    let exit = loop {
        if let Some(exit) = child.try_wait().unwrap() {
            break exit;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            return Err(format!("{class}: menggantung"));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let (stdout, stderr) = (stdout.join().unwrap(), stderr.join().unwrap());
    let (actual, expected) = (
        String::from_utf8_lossy(&stdout),
        String::from_utf8(read(&format!("expected/{class}.txt"))).unwrap(),
    );
    if actual == expected && exit.code() == Some(status) {
        return Ok(());
    }
    let line = actual
        .lines()
        .zip(expected.lines())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| actual.lines().count().min(expected.lines().count()));
    Err(format!(
        "{class}: exit {:?} (harus {status}), beda mulai baris {}\n  ada:   {:?}\n  harus: {:?}\n{}",
        exit.code(),
        line + 1,
        actual.lines().nth(line).unwrap_or("<habis>"),
        expected.lines().nth(line).unwrap_or("<habis>"),
        String::from_utf8_lossy(&stderr)
            .chars()
            .take(1500)
            .collect::<String>(),
    ))
}

fn run_all(options: &[&str]) {
    let programs = programs();
    assert!(programs.len() >= 40, "AC 1 meminta minimal 40 program");
    let failures: Vec<String> = programs
        .iter()
        .filter_map(|(dex, class, status)| run(dex, class, *status, options).err())
        .collect();
    assert!(
        failures.is_empty(),
        "{} dari {} gagal:\n{}",
        failures.len(),
        programs.len(),
        failures.join("\n")
    );
}

#[test]
fn programs_match_the_jvm() {
    run_all(&["--boot", MINI]);
}

/// Di atas `core-oj` asli: isi `ORATA_BOOT` dengan folder `boot` milik system image.
#[test]
fn programs_match_the_jvm_on_core_oj() {
    match std::env::var("ORATA_BOOT") {
        Ok(boot) => run_all(&["--boot", &boot]),
        Err(_) => eprintln!("dilewati: ORATA_BOOT tidak diisi"),
    }
}

/// Heap kecil membuat GC berjalan di tengah program.
#[test]
fn programs_match_the_jvm_with_a_small_heap() {
    run_all(&["--boot", MINI, "--heap-mb", "4"]);
}

/// GC di setiap alokasi, untuk referensi yang lupa dijadikan root.
#[test]
fn programs_match_the_jvm_under_gc_stress() {
    run_all(&["--boot", MINI, "--gc-stress"]);
}

/// API platform yang tidak ada di core library mini. Jawaban `Platform` dari JVM
/// (`core/make.ps1`), jawaban `Props`, `Loop`, `Parcels`, `Pipa`, `Res`, `Xml`, `Theme`, dan `App` ditulis tangan. Empat yang terakhir butuh `ORATA_SYSTEM`: folder
/// image berisi `system/framework`.
#[test]
fn platform_programs_on_core_oj() {
    let Ok(boot) = std::env::var("ORATA_BOOT") else {
        eprintln!("dilewati: ORATA_BOOT tidak diisi");
        return;
    };
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/core");
    let data = Path::new(env!("CARGO_TARGET_TMPDIR")).join("data");
    let mut classes = vec![
        "Platform", "Props", "Files", "Loop", "Parcels", "Proxies", "Patterns", "Pipa",
    ];
    match std::env::var_os("ORATA_SYSTEM") {
        // `run` membaca `ORATA_SYSTEM` sendiri.
        Some(_) => classes.extend([
            "Res",
            "Xml",
            "Theme",
            "App",
            "Services",
            "Icu",
            "Launch",
            "Draw",
            "Text",
            "Transform",
            "Pointer",
        ]),
        None => {
            eprintln!(
                "Res, Xml, Theme, App, Services, Icu, dan Launch dilewati: ORATA_SYSTEM kosong"
            )
        }
    }
    for class in classes {
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_orata-vm"))
            .args(["run", "--boot", &boot, "--data"])
            .arg(&data)
            // Hanya `App` yang membacanya.
            .args(["--apk", &format!("{folder}/../app/app.apk")])
            .args([&format!("{folder}/core.dex"), class])
            .output()
            .expect("orata-vm bisa dijalankan");
        let expected = std::fs::read_to_string(format!("{folder}/{class}.txt")).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected.replace('\r', ""),
            "{class}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// Batas lingkup `java/bootstrap`: setiap method dan field JDK yang dirujuk program uji,
/// termasuk lewat `kotlin-stdlib`. Yang diawali `!` belum ada.
#[test]
fn jdk_references_match_the_list() {
    let mut referenced = BTreeSet::new();
    for dex in ["java.dex", "kotlin.dex"] {
        let (boot, app) = (read(dex), BOOTSTRAP);
        let (app, boot) = (
            DexContainer::parse(&boot).unwrap(),
            DexContainer::parse(app).unwrap(),
        );
        let mut linker = Linker::new(&[boot]).unwrap();
        for file in app.dex_files() {
            let text = |index| file.string(index).unwrap().to_string();
            let class_name = |index| file.type_descriptor(index).unwrap().to_string();
            for index in 0.. {
                let Ok(method) = file.method(MethodIdx(index)) else {
                    break;
                };
                let owner = class_name(method.class);
                if !owner.starts_with("Ljava/") {
                    continue;
                }
                let (name, proto) = (
                    text(method.name),
                    file.proto_signature(method.proto).unwrap(),
                );
                let found = linker.load_class(Linker::BOOT, &owner).is_ok_and(|class| {
                    [
                        InvokeKind::Virtual,
                        InvokeKind::Interface,
                        InvokeKind::Static,
                        InvokeKind::Direct,
                    ]
                    .into_iter()
                    .any(|kind| {
                        linker
                            .find_method(class, class, &name, &proto, kind)
                            .is_ok()
                    })
                });
                referenced.insert((format!("{owner}.{name}:{proto}"), found));
            }
            for index in 0.. {
                let Ok(field) = file.field(FieldIdx(index)) else {
                    break;
                };
                let owner = class_name(field.class);
                if !owner.starts_with("Ljava/") {
                    continue;
                }
                let (name, ty) = (text(field.name), class_name(field.ty));
                let found = linker.load_class(Linker::BOOT, &owner).is_ok_and(|class| {
                    [false, true].into_iter().any(|is_static| {
                        linker
                            .find_field(class, class, &name, &ty, is_static)
                            .is_ok()
                    })
                });
                referenced.insert((format!("{owner}.{name}:{ty}"), found));
            }
        }
    }
    let actual: String = referenced
        .iter()
        .map(|(reference, found)| format!("{}{reference}\n", if *found { "" } else { "!" }))
        .collect();
    let path = format!("{FIXTURES}/jdk-refs.txt");
    if std::env::var_os("ORATA_BLESS").is_some() {
        std::fs::write(&path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        actual == expected.replace("\r\n", "\n"),
        "{path} tidak cocok; jalankan dengan ORATA_BLESS=1 lalu periksa bedanya"
    );
}
