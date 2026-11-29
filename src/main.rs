macro_rules! fail {
    ($($message:tt)*) => { return Err(format!($($message)*)) };
}

mod config;

use config::{Config, USAGE};
use nix::{
    sched::{CloneFlags, unshare},
    sys::{
        resource::{Resource, setrlimit},
        signal::{self, SigHandler, SigSet, Signal, raise},
    },
};
use std::{
    env, io,
    os::unix::process::ExitStatusExt,
    process::{Command, ExitCode, ExitStatus},
};

const NAME: &str = env!("CARGO_BIN_NAME");

fn main() -> ExitCode {
    let config = match Config::parse(env::args_os().skip(1)) {
        Ok(config) => config,
        Err(message) => {
            eprintln!("{NAME}: {message}\n{USAGE}");
            return ExitCode::from(125);
        }
    };

    if let Err(error) = unshare(CloneFlags::CLONE_NEWPID) {
        eprintln!("{NAME}: unshare PID namespace: {error}");
        return ExitCode::from(125);
    }

    let status = match Command::new(&config.program).args(&config.args).status() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("{NAME}: {}: {error}", config.program.display());
            let not_found = error.kind() == io::ErrorKind::NotFound;
            return ExitCode::from(if not_found { 127 } else { 126 });
        }
    };

    exit(status)
}

fn exit(status: ExitStatus) -> ExitCode {
    if let Some(code) = status.code() {
        return ExitCode::from(code as u8);
    }
    let Some(sig) = status.signal() else {
        return ExitCode::from(125);
    };

    if let Ok(sig) = Signal::try_from(sig) {
        let _ = setrlimit(Resource::RLIMIT_CORE, 0, 0);
        // SAFETY: SigDfl installs no handler, so no code runs in signal context.
        let _ = unsafe { signal::signal(sig, SigHandler::SigDfl) };
        let _ = SigSet::from(sig).thread_unblock();
        let _ = raise(sig);
    }
    ExitCode::from(128 + sig as u8)
}
