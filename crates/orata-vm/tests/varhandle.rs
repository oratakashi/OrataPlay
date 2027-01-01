//! `VarHandle` lewat `invoke-polymorphic`, dibandingkan dengan jawaban JVM.

use orata_vm::{HeapConfig, Value, Vm};

mod support;
use support::*;

const DEX: &[u8] = include_bytes!("fixtures/varhandle/varhandle.dex");
const EXPECTED: &str = include_str!("fixtures/varhandle/expected.txt");

fn run(stress: bool) {
    let (linker, app) = linker(DEX);
    let config = HeapConfig {
        limit: 32 << 20,
        stress,
    };
    let mut vm = Vm::new(linker, config).unwrap();
    let class = load(vm.linker_mut(), app, "Ldemo/Handles;");
    let mut wrong = Vec::new();
    for line in EXPECTED.lines() {
        let (name, expected) = line.split_once('=').unwrap();
        let expected = Value::Long(expected.parse().unwrap());
        match vm.run(class, name, "()J", &[]) {
            Ok(Some(value)) if value == expected => {}
            other => wrong.push(format!("{name}: {other:?}, seharusnya {expected:?}")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn matches_the_jvm() {
    run(false);
}

#[test]
fn matches_the_jvm_under_gc_stress() {
    run(true);
}
