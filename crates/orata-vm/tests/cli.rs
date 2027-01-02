use std::process::Command;

fn orata_vm(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_orata-vm"))
        .args(args)
        .output()
        .expect("orata-vm bisa dijalankan")
}

#[test]
fn version_succeeds() {
    let output = orata_vm(&["--version"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("orata-vm "));
}

#[test]
fn unknown_command_fails_with_its_name() {
    let output = orata_vm(&["belum-ada"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("belum-ada"));
}

fn fixture(name: &str) -> String {
    format!(
        "{}/../orata-dex/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[test]
fn disasm_prints_every_method() {
    let output = orata_vm(&["disasm", &fixture("d8/d8-041.dex")]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.starts_with("# DEX 0, versi 041"));
    assert!(text.contains("Lfixture/Features;.packed:(Lfixture/Level;)I"));
    assert!(text.contains("invoke-polymorphic {"));
    assert!(text.contains("-> ")); // Handler dari blok try.
    assert!(!text.contains("ditolak"));
}

#[test]
fn disasm_marks_methods_that_cannot_run() {
    let output = orata_vm(&["disasm", &fixture("d8/all-opcodes.dex")]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("# DEX 1, versi 041"));
    assert!(text.contains("# ditolak: instruksi di "));
}

#[test]
fn natives_marks_status_and_boot() {
    use orata_dex_testkit::{Class, Dex, Method, NATIVE, build};

    let mut object = Class::new("Ljava/lang/Object;");
    object.superclass = None;
    for (name, descriptor) in [("hashCode", "()I"), ("lain", "()V"), ("notify", "()V")] {
        object
            .methods
            .push(Method::new(name, descriptor, NATIVE, None));
    }
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let dex = dir.join("natives.dex");
    let log = dir.join("natives.log");
    let mut file = Dex::new(39);
    file.classes.push(object);
    std::fs::write(&dex, build(&file)).unwrap();
    std::fs::write(
        &log,
        "orata-vm: native method belum ada: Ljava/lang/Object;.lain:()V\n  Ljava/lang/Object;.hashCode:()I\n",
    )
    .unwrap();
    let (dex, log) = (dex.to_str().unwrap(), log.to_str().unwrap());

    let output = orata_vm(&["natives", "--log", log, dex]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "ada\tya\tLjava/lang/Object;.hashCode:()I\n\
         belum\tya\tLjava/lang/Object;.lain:()V\n\
         ada\t-\tLjava/lang/Object;.notify:()V\n"
    );
    let output = orata_vm(&["natives", dex]);
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("ada\t?\t"));
    assert_eq!(orata_vm(&["natives"]).status.code(), Some(2));
}

#[test]
fn disasm_reports_bad_input() {
    for path in [fixture("d8/make.ps1"), fixture("tidak-ada.dex")] {
        let output = orata_vm(&["disasm", &path]);
        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&output.stderr).contains(&path));
    }
    assert_eq!(orata_vm(&["disasm"]).status.code(), Some(2));
}

const MINI: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../java/bootstrap/bootstrap.dex"
);

fn program(name: &str) -> String {
    format!(
        "{}/tests/fixtures/programs/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[test]
fn run_traces_calls_on_stderr() {
    let output = orata_vm(&[
        "run",
        "--boot",
        MINI,
        "--trace",
        &program("java.dex"),
        "Finally",
    ]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("LFinally;.main:"));
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("2\n1\n"));
}

#[test]
fn run_reports_bad_input() {
    let dex = program("java.dex");
    let output = orata_vm(&["run", "--boot", MINI, &dex, "TidakAda"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("TidakAda"));
    let bad: [&[&str]; 3] = [
        &["run"],
        &["run", &dex],
        &["run", "--heap-mb", "x", &dex, "Finally"],
    ];
    for arguments in bad {
        assert_eq!(orata_vm(arguments).status.code(), Some(2));
    }
}

#[test]
fn boot_accepts_a_folder_and_is_required() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../java/bootstrap");
    let program = &program("java.dex");
    let output = orata_vm(&["run", "--boot", folder, program, "Bits"]);
    assert_eq!(output.status.code(), Some(0));
    let output = orata_vm(&["run", "--boot", "tidak-ada.dex", program, "Bits"]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("tidak-ada.dex"));
    let output = Command::new(env!("CARGO_BIN_EXE_orata-vm"))
        .args(["run", program, "Bits"])
        .env_remove("ORATA_BOOT")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).contains("ORATA_BOOT"));
}
