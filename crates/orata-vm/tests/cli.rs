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
fn disasm_reports_bad_input() {
    for path in [fixture("d8/make.ps1"), fixture("tidak-ada.dex")] {
        let output = orata_vm(&["disasm", &path]);
        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&output.stderr).contains(&path));
    }
    assert_eq!(orata_vm(&["disasm"]).status.code(), Some(2));
}

fn program(name: &str) -> String {
    format!(
        "{}/tests/fixtures/programs/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[test]
fn run_traces_calls_on_stderr() {
    let output = orata_vm(&["run", "--trace", &program("java.dex"), "Finally"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("LFinally;.main:"));
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("2\n1\n"));
}

#[test]
fn run_reports_bad_input() {
    let dex = program("java.dex");
    let output = orata_vm(&["run", &dex, "TidakAda"]);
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
