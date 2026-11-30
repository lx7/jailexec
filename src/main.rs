mod config;

use anyhow::{Context, Result, bail};
use config::{Config, USAGE};
use nix::{
    errno::Errno,
    sched::{CloneFlags, unshare},
    sys::{
        prctl::set_pdeathsig,
        resource::{Resource, setrlimit},
        signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, raise, sigaction, signal},
        wait::{WaitStatus, waitpid},
    },
    unistd::{ForkResult, fork},
};
use std::{
    env,
    io::{self, PipeReader, PipeWriter, Read, Write},
    os::unix::process::CommandExt,
    process::{self, Command, ExitCode},
    sync::atomic::{AtomicI32, Ordering},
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
    forward_signals().context("forward signals")?;

    supervise(|| report_exit(init(config), writer)).context("supervise init")?;
    handle_exit(reader)
}

fn init(config: &Config) -> io::Result<WaitStatus> {
    set_pdeathsig(Signal::SIGKILL)?;
    supervise(|| exec(config))
}

fn exec(config: &Config) -> ! {
    let error = Command::new(&config.program).args(&config.args).exec();
    eprintln!("{NAME}: {}: {error}", config.program.display());
    let not_found = error.kind() == io::ErrorKind::NotFound;
    process::exit(if not_found { 127 } else { 126 })
}

fn supervise(run_child: impl FnOnce()) -> io::Result<WaitStatus> {
    // SAFETY: jailexec is single-threaded, no lock can be held at this point.
    let child = match unsafe { fork() }? {
        ForkResult::Child => {
            run_child();
            process::exit(0)
        }
        ForkResult::Parent { child } => child,
    };
    FORWARD_TO.store(child.as_raw(), Ordering::Relaxed);

    loop {
        match waitpid(None, None) {
            Ok(status) if status.pid() == Some(child) => return Ok(status),
            Ok(_) | Err(Errno::EINTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

static FORWARD_TO: AtomicI32 = AtomicI32::new(0);

extern "C" fn forward(signal: libc::c_int) {
    let child = FORWARD_TO.load(Ordering::Relaxed);
    if child > 0 {
        // SAFETY: kill is async-signal-safe and takes plain integers.
        unsafe { libc::kill(child, signal) };
    }
}

fn forward_signals() -> nix::Result<()> {
    use Signal::*;
    // Forward all signals except the ones that concern the parent (SIGCHLD, SIGPIPE, SIGKILL, etc.)
    let forwarded = [
        SIGHUP, SIGINT, SIGQUIT, SIGUSR1, SIGUSR2, SIGALRM, SIGTERM, SIGSTKFLT, SIGCONT, SIGTSTP,
        SIGTTIN, SIGTTOU, SIGURG, SIGXCPU, SIGXFSZ, SIGVTALRM, SIGPROF, SIGWINCH, SIGIO, SIGPWR,
    ];
    let action = SigAction::new(
        SigHandler::Handler(forward),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    for signal in forwarded {
        // SAFETY: `forward` only loads an atomic and calls kill; both are
        // async-signal-safe.
        unsafe { sigaction(signal, &action) }?;
    }
    Ok(())
}

fn report_exit(result: io::Result<WaitStatus>, mut pipe: PipeWriter) {
    let msg = match result {
        Ok(WaitStatus::Exited(_, code)) => code,
        Ok(WaitStatus::Signaled(_, sig, _)) => -(sig as i32),
        Ok(_) => 125,
        Err(error) => {
            eprintln!("{NAME}: supervise program: {error}");
            125
        }
    };
    let _ = pipe.write_all(&msg.to_ne_bytes());
}

fn handle_exit(mut pipe: PipeReader) -> Result<ExitCode> {
    let mut raw = [0; 4];
    pipe.read_exact(&mut raw).context("no exit status")?;

    match i32::from_ne_bytes(raw) {
        code @ 0..=255 => Ok(ExitCode::from(code as u8)),
        status @ -64..=-1 => {
            if let Ok(sig) = Signal::try_from(-status) {
                let _ = setrlimit(Resource::RLIMIT_CORE, 0, 0);
                // SAFETY: SigDfl installs no handler, so no code runs in signal context.
                let _ = unsafe { signal(sig, SigHandler::SigDfl) };
                let _ = raise(sig);
            }
            Ok(ExitCode::from((128 - status) as u8))
        }
        other => bail!("invalid exit status {other}"),
    }
}
