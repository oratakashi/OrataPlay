//! Broker sungguhan menjalankan APK contoh di AppContainer sampai activity-nya resume.
//! Butuh system image: `ORATA_BOOT` dan `ORATA_SYSTEM`.

#![cfg(windows)]

use std::fs;
use std::path::Path;
use std::time::Duration;

use orata_broker::{Config, run};
use orata_sandbox::{DataRoot, Profile};

const PACKAGE: &str = "com.contoh.app";

#[test]
fn the_broker_sees_the_activity_resume() {
    let (Some(boot), Some(system)) = (
        std::env::var_os("ORATA_BOOT"),
        std::env::var_os("ORATA_SYSTEM"),
    ) else {
        eprintln!("dilewati: ORATA_BOOT atau ORATA_SYSTEM kosong");
        return;
    };
    let id = std::process::id();
    let root = std::env::temp_dir().join(format!("orata-runtime-{id}"));
    fs::create_dir(&root).unwrap();
    let home = root.join("data");
    let data = DataRoot::create(&home).unwrap();
    // Disalin, bukan di-link: file baru mewarisi ACL yang bisa dibaca aplikasi.
    copy(Path::new(&system), &data.image());
    copy(Path::new(&boot), &data.image().join("boot"));
    let dirs = data.app(&Profile::create(PACKAGE).unwrap()).unwrap();
    let exe = dirs.code.join("app.exe");
    fs::copy(env!("CARGO_BIN_EXE_orata-runtime"), &exe).unwrap();
    let apk = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../orata-vm/tests/fixtures/app/app.apk"
    );
    fs::copy(apk, dirs.code.join("base.apk")).unwrap();

    let config = Config {
        root: home.clone(),
        pipe: format!(r"\\.\pipe\orata-runtime-test-{id}"),
        idle: Duration::from_secs(3),
    };
    // Kembali setelah aplikasinya keluar dan broker menganggur.
    run(&config, Vec::new(), |apps, _| apps.start(PACKAGE, &exe))
        .unwrap()
        .unwrap();

    let log = fs::read_to_string(home.join("logs").join("broker.log")).unwrap();
    let errors = fs::read_to_string(dirs.data.join("runtime.log")).unwrap_or_default();
    let tail: Vec<&str> = errors.lines().rev().take(40).collect();
    let context = format!(
        "{log}\n{}",
        tail.into_iter().rev().collect::<Vec<_>>().join("\n")
    );
    assert!(log.contains("activity_resumed"), "{context}");
    assert!(log.contains("window_present"), "{context}");
    let exit = log
        .lines()
        .find(|line| line.contains("app_exit"))
        .expect(&context);
    assert!(
        exit.contains("com.contoh.app/.MainActivity Resumed"),
        "{context}"
    );
    fs::remove_dir_all(&root).unwrap();
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}
