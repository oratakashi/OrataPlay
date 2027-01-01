//! Program hasil `javac` dan `d8`, dibandingkan dengan jawaban JVM.

use orata_vm::{HeapConfig, RunError, Value, Vm};

mod support;
use support::*;

const DEX: &[u8] = include_bytes!("fixtures/interp/interp.dex");
const EXPECTED: &str = include_str!("fixtures/interp/expected.txt");

fn run(stress: bool, skip: &[&str]) {
    let (linker, app) = linker(DEX);
    let config = HeapConfig {
        limit: 32 << 20,
        stress,
    };
    let mut vm = Vm::new(linker, config).unwrap();
    let class = load(vm.linker_mut(), app, "Ldemo/Interp;");
    let mut wrong = Vec::new();
    for line in EXPECTED.lines() {
        let (name, expected) = line.split_once('=').unwrap();
        if skip.contains(&name) {
            continue;
        }
        let expected = Value::Long(expected.parse().unwrap());
        let actual = vm.run(class, name, "()J", &[]);
        if actual != Ok(Some(expected)) {
            wrong.push(match actual {
                Err(error) => format!("{name}: {error}"),
                Ok(value) => format!("{name}: {value:?}, seharusnya {expected:?}"),
            });
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn matches_the_jvm() {
    run(false, &[]);
}

/// GC di setiap alokasi. Kasus dengan puluhan ribu perulangan dilewati supaya tetap cepat.
#[test]
fn matches_the_jvm_under_gc_stress() {
    run(true, &[]);
}

#[test]
fn an_uncaught_exception_reports_a_stack_trace() {
    let (linker, app) = linker(DEX);
    let mut vm = Vm::new(linker, HeapConfig::default()).unwrap();
    let class = load(vm.linker_mut(), app, "Ldemo/Interp;");
    let Err(RunError::Uncaught(trace)) = vm.run(class, "thrower", "(I)I", &[Value::Int(1)]) else {
        panic!("seharusnya melempar");
    };
    let lines: Vec<_> = trace.lines().collect();
    assert_eq!(lines[0], "demo.Interp$Failure");
    assert_eq!(lines.len(), 3, "{trace}");
    assert!(
        lines[1].starts_with("\tat demo.Interp.thrower(Interp.java:"),
        "{trace}"
    );
}
