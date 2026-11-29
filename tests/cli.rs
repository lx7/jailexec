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

fn jail(args: &[&str]) -> Output {
    jail_command(args).output().unwrap()
}

fn jail_command(args: &[&str]) -> Command {
    let busybox = env::var_os("JAILEXEC_BUSYBOX").expect("JAILEXEC_BUSYBOX names a static busybox");
    let mut command = jailexec();
    command.arg("--").arg(busybox).args(args);
    command
}

#[test]
#[ignore = "needs root"]
fn program_exit_code_gets_passed_through() {
    let output = jail(&["sh", "-c", "exit 7"]);

    assert_eq!(output.status.code(), Some(7));
}

#[test]
#[ignore = "needs root"]
fn program_reads_stdin_and_writes_stdout() {
    let (stdin, mut input) = io::pipe().unwrap();
    input.write_all(b"hi\n").unwrap();
    drop(input);

    let output = jail_command(&["cat"]).stdin(stdin).output().unwrap();

    assert_eq!(output.stdout, b"hi\n");
}

#[test]
#[ignore = "needs root"]
fn missing_program_exits_127() {
    let output = jailexec().args(["--", "/nonexistent"]).output().unwrap();

    assert_eq!(output.status.code(), Some(127));
    assert!(String::from_utf8_lossy(&output.stderr).contains("/nonexistent"));
}

#[test]
#[ignore = "needs root"]
fn signal_gets_raised_on_self() {
    let output = jail(&["sh", "-c", "ulimit -s 256; f() { f; }; f"]);

    assert_eq!(output.status.signal(), Some(libc::SIGSEGV));
}

#[test]
#[ignore = "needs root"]
fn program_is_pid_1() {
    let output = jail(&["sh", "-c", "echo $$"]);

    assert_eq!(output.stdout, b"1\n");
}

#[test]
#[ignore = "needs root"]
fn program_cannot_signal_host_processes() {
    let host_pid = std::process::id().to_string();
    let output = jail(&["kill", "-0", &host_pid]);

    assert_ne!(output.status.code(), Some(0));
}

#[test]
fn prints_usage() {
    let output = jailexec().output().expect("jailexec should start");

    assert_eq!(output.status.code(), Some(125));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("usage:"));
}
