#![allow(clippy::expect_used, reason = "test code fails loudly")]

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn emit(input: &str, types_module: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_wesley-zod"))
        .args(["--types-module", types_module])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start the target binary");
    child
        .stdin
        .take()
        .expect("piped standard input")
        .write_all(input.as_bytes())
        .expect("write fixture IR");
    child.wait_with_output().expect("read target result")
}

#[test]
fn emits_recursive_objects_discriminated_union_and_inference_checks() {
    let fixture = include_str!("fixtures/model.json");
    let generated = emit(fixture, "./model.types");
    assert!(
        generated.status.success(),
        "target should accept published L1 IR: {}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let repeat = emit(fixture, "./model.types");
    assert_eq!(
        generated.stdout, repeat.stdout,
        "deterministic source bytes"
    );
    let code = String::from_utf8(generated.stdout).expect("Unicode TypeScript");
    for expected in [
        "export const Node",
        ".lazy(",
        ".discriminatedUnion(",
        "export const Filter",
        ".optional(",
        ".infer<typeof Node>",
    ] {
        assert!(code.contains(expected), "expected {expected} in {code}");
    }
}

#[test]
fn refuses_an_unsupported_ir_version_without_emitting_source() {
    let generated = emit(r#"{"version":"2.0.0","types":[]}"#, "./model.types");
    assert!(!generated.status.success());
    assert_eq!(generated.stdout, Vec::<u8>::new());
    assert!(
        String::from_utf8_lossy(&generated.stderr).contains("Unsupported Wesley IR schema version"),
        "expected the version diagnostic, got {}",
        String::from_utf8_lossy(&generated.stderr)
    );
}
