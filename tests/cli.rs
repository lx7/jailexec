use std::{env, ffi::OsString, process::Command};

fn jailexec() -> Command {
    let cargo_bin_path = OsString::from(env!("CARGO_BIN_EXE_jailexec"));
    Command::new(env::var_os("JAILEXEC").unwrap_or(cargo_bin_path))
}

#[test]
fn prints_usage() {
    let output = jailexec().output().expect("jailexec should start");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("usage:"));
}
