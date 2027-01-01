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
