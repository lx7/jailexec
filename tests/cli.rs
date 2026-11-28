use std::{
    env,
    ffi::OsString,
    io::{self, Write},
    os::unix::process::ExitStatusExt,
    process::{Command, Output},
};

fn jailexec() -> Command {
    let cargo_bin_path = OsString::from(env!("CARGO_BIN_EXE_jailexec"));
    Command::new(env::var_os("JAILEXEC").unwrap_or(cargo_bin_path))
}

fn run(args: &[&str]) -> Output {
    jailexec()
        .args(args)
        .output()
        .expect("jailexec should start")
}

#[test]
fn program_exit_code_gets_passed_through() {
    let output = run(&["--", "sh", "-c", "exit 7"]);

    assert_eq!(output.status.code(), Some(7));
}

#[test]
fn program_reads_stdin_and_writes_stdout() {
    let (stdin, mut input) = io::pipe().unwrap();
    input.write_all(b"hi\n").unwrap();
    drop(input);

    let output = jailexec()
        .args(["--", "cat"])
        .stdin(stdin)
        .output()
        .unwrap();

    assert_eq!(output.stdout, b"hi\n");
}

#[test]
fn missing_program_exits_127() {
    let output = run(&["--", "/nonexistent"]);

    assert_eq!(output.status.code(), Some(127));
    assert!(String::from_utf8_lossy(&output.stderr).contains("/nonexistent"));
}

#[test]
fn signal_gets_raised_on_self() {
    let output = run(&["--", "sh", "-c", "kill -TERM $$"]);

    assert_eq!(output.status.signal(), Some(libc::SIGTERM));
}

#[test]
fn prints_usage() {
    let output = jailexec().output().expect("jailexec should start");

    assert_eq!(output.status.code(), Some(125));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("usage:"));
}
