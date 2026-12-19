use std::process::Command;

#[test]
fn smoke_check_runs_without_a_desktop() {
    let result = Command::new(env!("CARGO_BIN_EXE_rustbuddy"))
        .arg("--smoke-test")
        .status()
        .unwrap();
    assert!(result.success());
}
