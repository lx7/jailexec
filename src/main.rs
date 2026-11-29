mod config;

use anyhow::{Context, Result};
use config::{Config, USAGE};
use nix::{
    sched::{CloneFlags, unshare},
    sys::{
        resource::{Resource, setrlimit},
        signal::{self, SigHandler, SigSet, Signal, raise},
        wait::waitpid,
    },
    unistd::{ForkResult, fork},
};
use std::{
    env,
    io::{self, PipeReader, PipeWriter, Read, Write},
    os::unix::process::ExitStatusExt,
    process::{self, Command, ExitCode},
};

const NAME: &str = env!("CARGO_BIN_NAME");

fn main() -> ExitCode {
    let config = match Config::parse(env::args_os().skip(1)) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{NAME}: {error:#}\n{USAGE}");
            return ExitCode::from(125);
        }
    };
    run(&config).unwrap_or_else(|error| {
        eprintln!("{NAME}: {error:#}");
        ExitCode::from(125)
    })
}

fn run(config: &Config) -> Result<ExitCode> {
    unshare(CloneFlags::CLONE_NEWPID).context("unshare PID namespace")?;
    let (reader, writer) = io::pipe().context("pipe")?;

    // SAFETY: jailexec is single-threaded, no lock can be held at this point.
    match unsafe { fork() }.context("fork init")? {
        ForkResult::Child => {
            drop(reader);
            init(config, writer);
            process::exit(0)
        }
        ForkResult::Parent { child } => {
            drop(writer);
            waitpid(child, None).context("wait for init")?;
            handle_exit(reader)
        }
    }
}

fn init(config: &Config, mut report: PipeWriter) {
    let msg = match Command::new(&config.program).args(&config.args).status() {
        Ok(status) if let Some(code) = status.code() => code,
        Ok(status) if let Some(sig) = status.signal() => -sig,
        Ok(_) => 125,
        Err(error) => {
            eprintln!("{NAME}: {}: {error}", config.program.display());
            if error.kind() == io::ErrorKind::NotFound {
                127
            } else {
                126
            }
        }
    };
    let _ = report.write_all(&msg.to_ne_bytes());
}

fn handle_exit(mut report: PipeReader) -> Result<ExitCode> {
    let mut raw = [0; 4];
    report.read_exact(&mut raw).context("no exit status")?;
    let status = i32::from_ne_bytes(raw);
    if status >= 0 {
        return Ok(ExitCode::from(status as u8));
    }
    let sig = -status;

    if let Ok(sig) = Signal::try_from(sig) {
        let _ = setrlimit(Resource::RLIMIT_CORE, 0, 0);
        // SAFETY: SigDfl installs no handler, so no code runs in signal context.
        let _ = unsafe { signal::signal(sig, SigHandler::SigDfl) };
        let _ = SigSet::from(sig).thread_unblock();
        let _ = raise(sig);
    }
    Ok(ExitCode::from(128 + sig as u8))
}
