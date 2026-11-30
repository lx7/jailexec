use nix::{
    sys::signal::{Signal, kill},
    unistd::Pid,
};
use std::{
    env,
    ffi::OsString,
    io::{self, Read, Write},
    os::unix::process::ExitStatusExt,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

fn jailexec() -> Command {
    let cargo_bin_path = OsString::from(env!("CARGO_BIN_EXE_jailexec"));
    Command::new(env::var_os("JAILEXEC").unwrap_or(cargo_bin_path))
}

fn jailexec_busybox(args: &[&str]) -> Command {
    let busybox = env::var_os("JAILEXEC_BUSYBOX").expect("JAILEXEC_BUSYBOX names a static busybox");
    let mut command = jailexec();
    command.arg("--").arg(busybox).args(args);
    command
}

fn running_jail() -> Child {
    let script = "echo ready; exec \"$JAILEXEC_BUSYBOX\" sleep 10";
    let mut jail = jailexec_busybox(&["sh", "-c", script])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = jail.stdout.as_mut().unwrap();
    stdout.read_exact(&mut [0; 6]).unwrap();
    jail
}

fn send_signal(child: &Child, signal: Signal) {
    kill(Pid::from_raw(child.id() as i32), signal).unwrap();
}

#[test]
fn has_privileges() {
    let output = jailexec_busybox(&["true"]).output().unwrap();

    assert!(
        output.status.success(),
        "needs root or a user namespace: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

mod supervision {
    use super::*;

    #[test]
    fn prints_usage() {
        let output = jailexec().output().unwrap();

        assert_eq!(output.status.code(), Some(125));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("usage:"));
    }

    #[test]
    fn program_exit_code_gets_passed_through() {
        let output = jailexec_busybox(&["sh", "-c", "exit 7"]).output().unwrap();

        assert_eq!(output.status.code(), Some(7));
    }

    #[test]
    fn program_reads_stdin_and_writes_stdout() {
        let (stdin, mut input) = io::pipe().unwrap();
        input.write_all(b"hi\n").unwrap();
        drop(input);

        let output = jailexec_busybox(&["cat"]).stdin(stdin).output().unwrap();

        assert_eq!(output.stdout, b"hi\n");
    }

    #[test]
    fn missing_program_exits_127() {
        let output = jailexec().args(["--", "/nonexistent"]).output().unwrap();

        assert_eq!(output.status.code(), Some(127));
        assert!(String::from_utf8_lossy(&output.stderr).contains("/nonexistent"));
    }

    #[test]
    fn signal_gets_raised_on_self() {
        let output = jailexec_busybox(&["sh", "-c", "ulimit -s 256; f() { f; }; f"])
            .output()
            .unwrap();

        assert_eq!(output.status.signal(), Some(libc::SIGSEGV));
    }

    #[test]
    fn program_dies_with_jailexec() {
        let mut jail = running_jail();
        let mut stdout = jail.stdout.take().unwrap();

        send_signal(&jail, Signal::SIGKILL);
        let killed = Instant::now();
        stdout.read_to_end(&mut Vec::new()).unwrap();

        assert!(killed.elapsed() < Duration::from_secs(5));
        jail.wait().unwrap();
    }
}

mod pid_namespace {
    use super::*;

    #[test]
    fn program_is_pid_2_under_init_pid_1() {
        let output = jailexec_busybox(&["sh", "-c", "echo $$ $PPID"])
            .output()
            .unwrap();

        assert_eq!(output.stdout, b"2 1\n");
    }

    #[test]
    fn program_cannot_signal_host_processes() {
        let host_pid = std::process::id().to_string();
        let output = jailexec_busybox(&["kill", "-0", &host_pid])
            .output()
            .unwrap();

        assert_ne!(output.status.code(), Some(0));
    }
}

mod signal_forwarding {
    use super::*;

    #[test]
    fn sigterm_stops_a_program_without_handler() {
        let mut jail = running_jail();

        send_signal(&jail, Signal::SIGTERM);

        assert_eq!(jail.wait().unwrap().signal(), Some(libc::SIGTERM));
    }

    #[test]
    fn program_starts_with_no_blocked_signals() {
        let output = jailexec_busybox(&["grep", "SigBlk", "/proc/self/status"])
            .output()
            .unwrap();

        assert_eq!(output.stdout, b"SigBlk:\t0000000000000000\n");
    }
}
